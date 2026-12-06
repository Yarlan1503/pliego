use std::{collections::HashSet, io::Cursor};

use image::{
    ColorType, DynamicImage, ImageDecoder,
    codecs::jpeg::{JpegDecoder, JpegEncoder},
};
use lopdf::{Document, Object, Stream};

const MAX_INPUT: usize = 24 * 1024 * 1024;
const MAX_SIDE: u32 = 8192;
const MAX_PIXELS: u64 = 16_000_000;

/// Only ordinary 8-bit baseline JPEGs. Decode no pixels until PDF and JPEG agree.
/// In particular image's JPEG decoder can expose a CMYK source as RGB output;
/// checking its output color alone would not establish the source color model.
fn ordinary_jpeg(data: &[u8], w: u32, h: u32, channels: u8) -> Option<()> {
    let mut rest = data.strip_prefix(&[0xff, 0xd8])?;
    let mut frame = false;
    loop {
        let (&marker, after) = rest.strip_prefix(&[0xff])?.split_first()?;
        let len = usize::from(u16::from_be_bytes(after.get(..2)?.try_into().ok()?));
        let segment = after.get(2..len)?;
        rest = after.get(len..)?;
        match marker {
            0xe0 if segment.starts_with(b"JFIF\0") => (),
            0xdb | 0xc4 | 0xdd => (), // Quantization, Huffman and restart tables.
            0xc0 if !frame => {
                if segment.len() != 6 + usize::from(channels) * 3
                    || segment[0] != 8
                    || u32::from(u16::from_be_bytes([segment[1], segment[2]])) != h
                    || u32::from(u16::from_be_bytes([segment[3], segment[4]])) != w
                    || segment[5] != channels
                {
                    return None;
                }
                // Conventional JFIF Y/Cb/Cr order or a single luminance component.
                for (i, c) in segment[6..].as_chunks::<3>().0.iter().enumerate() {
                    if (channels == 3 && c[0] != i as u8 + 1)
                        || !matches!(c[1], 0x11 | 0x21 | 0x12 | 0x22)
                    {
                        return None;
                    }
                }
                frame = true;
            }
            0xda if frame && segment.first() == Some(&channels) => {
                // One interleaved scan, ending in EOI. Do not feed the permissive
                // decoder a second frame, additional scans or truncated data.
                let entropy = rest.strip_suffix(&[0xff, 0xd9])?;
                let mut it = entropy.iter().copied();
                while let Some(byte) = it.next() {
                    if byte == 0xff && !matches!(it.next(), Some(0x00 | 0xd0..=0xd7)) {
                        return None;
                    }
                }
                return Some(());
            }
            _ => return None, // Includes Adobe transforms, ICC, EXIF and progressive frames.
        }
    }
}

fn is_dct_image(stream: &Stream) -> bool {
    let name = |key: &[u8]| stream.dict.get(key).ok()?.as_name().ok();
    name(b"Subtype") == Some(b"Image") && name(b"Filter") == Some(b"DCTDecode")
}

pub(super) fn has_dct_images(doc: &Document) -> bool {
    doc.objects
        .values()
        .any(|obj| obj.as_stream().is_ok_and(is_dct_image))
}

fn replacement(stream: &Stream, edge: u32, quality: u8) -> Option<(Vec<u8>, u32, u32)> {
    let d = &stream.dict;
    let name = |key: &[u8]| d.get(key).ok()?.as_name().ok();
    let dimension = |key: &[u8]| u32::try_from(d.get(key).ok()?.as_i64().ok()?).ok();
    if !is_dct_image(stream)
        || (d.has(b"Type") && name(b"Type")? != b"XObject")
        || dimension(b"BitsPerComponent")? != 8
        || stream.content.len() > MAX_INPUT
        || [
            b"Mask".as_slice(),
            b"SMask",
            b"ImageMask",
            b"SMaskInData",
            b"Matte",
            b"Decode",
            b"DecodeParms",
            b"F",
            b"FFilter",
            b"FDecodeParms",
            b"Alternates",
            b"OPI",
        ]
        .iter()
        .any(|k| d.has(k))
    {
        return None;
    }
    let (w, h) = (dimension(b"Width")?, dimension(b"Height")?);
    if w == 0 || h == 0 || w.max(h) > MAX_SIDE || u64::from(w) * u64::from(h) > MAX_PIXELS {
        return None;
    }
    let (channels, color) = match name(b"ColorSpace")? {
        b"DeviceRGB" => (3, ColorType::Rgb8),
        b"DeviceGray" => (1, ColorType::L8),
        _ => return None,
    };
    ordinary_jpeg(&stream.content, w, h, channels)?;
    let decoder = JpegDecoder::new(Cursor::new(&stream.content)).ok()?;
    if decoder.dimensions() != (w, h) || decoder.color_type() != color {
        return None;
    }
    let img = DynamicImage::from_decoder(decoder).ok()?;
    let scaled = if w.max(h) > edge {
        img.thumbnail(edge, edge)
    } else {
        img
    };
    let mut encoded = Vec::new();
    if scaled.color() != color {
        return None;
    }
    JpegEncoder::new_with_quality(&mut encoded, quality)
        .encode(
            scaled.as_bytes(),
            scaled.width(),
            scaled.height(),
            color.into(),
        )
        .ok()?;
    (encoded.len() < stream.content.len()).then(|| (encoded, scaled.width(), scaled.height()))
}

pub(crate) fn optimize(doc: &mut Document, max_edge: u32, quality: u8) -> usize {
    if max_edge == 0 || !(1..=100).contains(&quality) {
        return 0;
    }
    // A soft mask is often itself an ordinary DeviceGray JPEG with no mask keys.
    let mut masks = HashSet::new();
    for obj in doc.objects.values() {
        let Object::Stream(stream) = obj else {
            continue;
        };
        for key in [b"Mask".as_slice(), b"SMask"] {
            if let Ok(value) = stream.dict.get(key)
                && let Ok((Some(id), _)) = doc.dereference(value)
            {
                masks.insert(id);
            }
        }
    }
    let mut changed = 0;
    for (id, obj) in &mut doc.objects {
        let Object::Stream(stream) = obj else {
            continue;
        };
        if !masks.contains(id)
            && let Some((bytes, w, h)) = replacement(stream, max_edge, quality)
        {
            stream.set_content(bytes);
            stream.dict.set("Width", i64::from(w));
            stream.dict.set("Height", i64::from(h));
            changed += 1;
        }
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::ExtendedColorType;
    use lopdf::dictionary;

    fn jpeg(gray: bool) -> Stream {
        jpeg_size(gray, 256, 128)
    }

    fn jpeg_size(gray: bool, width: u32, height: u32) -> Stream {
        let n = if gray { 1 } else { 3 };
        let pixels: Vec<_> = (0..width * height * n)
            .map(|i| (((i * 29) ^ (i / 7)) % 256) as u8)
            .collect();
        let mut bytes = Vec::new();
        JpegEncoder::new_with_quality(&mut bytes, 96)
            .encode(
                &pixels,
                width,
                height,
                if gray {
                    ExtendedColorType::L8
                } else {
                    ExtendedColorType::Rgb8
                },
            )
            .unwrap();
        Stream::new(
            dictionary! {"Type"=>"XObject", "Subtype"=>"Image", "Width"=>i64::from(width), "Height"=>i64::from(height), "BitsPerComponent"=>8,"ColorSpace"=>if gray {"DeviceGray"} else {"DeviceRGB"}, "Filter"=>"DCTDecode"},
            bytes,
        )
    }

    #[test]
    fn measures_distinct_presets_on_independent_copies() {
        let mut original = Document::new();
        let src = jpeg_size(false, 2048, 1024);
        let input_len = src.content.len();
        let id = original.add_object(src);
        let measure = |edge, quality| {
            let mut copy = original.clone();
            assert_eq!(optimize(&mut copy, edge, quality), 1);
            let s = copy.get_object(id).unwrap().as_stream().unwrap();
            assert_eq!(
                JpegDecoder::new(Cursor::new(&s.content))
                    .unwrap()
                    .dimensions(),
                (edge, edge / 2)
            );
            s.content.len()
        };
        let balanced = measure(1800, 82);
        let maximum = measure(1100, 60);
        eprintln!("JPEG bytes: original {input_len}, balanced {balanced}, maximum {maximum}");
        assert!(maximum < balanced && balanced < input_len);
    }

    #[test]
    fn shrinks_rgb_and_gray_only_when_smaller() {
        for gray in [false, true] {
            let src = jpeg(gray);
            let orig_len = src.content.len();
            let mut doc = Document::new();
            let id = doc.add_object(src);
            assert_eq!(optimize(&mut doc, 96, 65), 1);
            let s = doc.get_object(id).unwrap().as_stream().unwrap();
            let decoder = JpegDecoder::new(Cursor::new(&s.content)).unwrap();
            assert_eq!(decoder.dimensions(), (96, 48));
            assert_eq!(
                decoder.color_type(),
                if gray { ColorType::L8 } else { ColorType::Rgb8 }
            );
            assert_eq!(s.dict.get(b"Width").unwrap().as_i64().unwrap(), 96);
            assert_eq!(s.dict.get(b"Height").unwrap().as_i64().unwrap(), 48);
            assert!(s.content.len() < orig_len);
            let saved = s.content.clone();
            assert_eq!(optimize(&mut doc, 1800, 100), 0);
            assert_eq!(
                doc.get_object(id).unwrap().as_stream().unwrap().content,
                saved
            );
        }
    }

    #[test]
    fn skips_mask_owners_and_referenced_masks() {
        let mut doc = Document::new();
        for key in ["Mask", "SMask"] {
            let id = doc.add_object(jpeg(true));
            let indirect = doc.add_object(Object::Reference(id));
            let mut owner = jpeg(false);
            owner.dict.set(key, indirect);
            doc.add_object(owner);
        }
        let old = doc.objects.clone();
        assert_eq!(optimize(&mut doc, 64, 60), 0);
        assert_eq!(doc.objects, old);
    }

    #[test]
    fn skips_unsupported_streams_and_mismatched_or_excessive_dimensions() {
        let mut doc = Document::new();
        let src = jpeg(false);
        for (key, value) in [
            ("Width", 255.into()),
            ("Width", 8193.into()),
            ("Height", 0.into()),
            ("ColorSpace", Object::from("DeviceGray")),
            ("ColorSpace", Object::from("DeviceCMYK")),
            ("ImageMask", true.into()),
            ("Decode", Object::Array(vec![])),
            ("DecodeParms", dictionary! {}.into()),
            ("Subtype", Object::from("Form")),
            ("Filter", Object::from("FlateDecode")),
        ] {
            let mut bad = src.clone();
            bad.dict.set(key, value);
            doc.add_object(bad);
        }
        let mut broken = src.clone();
        broken.content.pop();
        doc.add_object(broken);
        let mut bad = src;
        bad.dict.set("Width", 8192);
        bad.dict.set("Height", 8192);
        doc.add_object(bad);
        let old = doc.objects.clone();
        assert_eq!(optimize(&mut doc, 64, 60), 0);
        assert_eq!(doc.objects, old);
    }
}
