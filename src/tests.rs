use crate::{engine, ocr, save};
use image::{Rgb, RgbImage};
use lopdf::{Document, Object, Stream, dictionary};
use std::{fs, path::Path, sync::Mutex};

// PDFium uses a native runtime. The bundle check invokes all these tests explicitly.
static ENGINE: Mutex<()> = Mutex::new(());
fn native_ready() -> std::sync::MutexGuard<'static, ()> {
    let lock = ENGINE.lock().unwrap_or_else(|e| e.into_inner());
    assert!(
        engine::pdfium().is_ok(),
        "configure PLIEGO_PDFIUM or provide the packaged PDFium library"
    );
    lock
}

#[test]
#[ignore = "requires PDFium and Tesseract on the regressed path"]
fn real_ocr_rejects_encryption_even_with_empty_user_password() {
    use lopdf::{EncryptionState, EncryptionVersion, Permissions};

    let _lock = native_ready();
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("protegido.pdf");
    let dst = dir.path().join("copia.pdf");
    let mut doc = Document::load_mem(include_bytes!("../tests/fixtures/ocr-mixto.pdf")).unwrap();
    let id = Object::string_literal("pliego-ocr-test");
    doc.trailer.set("ID", vec![id.clone(), id]);
    let state = EncryptionState::try_from(EncryptionVersion::V1 {
        document: &doc,
        owner_password: "propietario",
        user_password: "",
        permissions: Permissions::PRINTABLE,
    })
    .unwrap();
    doc.encrypt(&state).unwrap();
    doc.save(&src).unwrap();
    let original = fs::read(&src).unwrap();
    let loaded = Document::load(&src).unwrap();
    assert!(!loaded.is_encrypted() && loaded.was_encrypted());
    let error = save::pdf_copy(std::slice::from_ref(&src), &dst, |stage| {
        ocr::run_with_progress(&src, stage, "spa", |_, _| {}).map(|_| ())
    })
    .unwrap_err();
    assert!(error.contains("cifrados"), "{error}");
    assert!(!dst.exists());
    assert_eq!(fs::read(&src).unwrap(), original);
}

fn fixture(path: &Path, labels: &[&str], rotate_first: bool) {
    let mut doc = Document::with_version("1.5");
    let tree = doc.new_object_id();
    let face =
        doc.add_object(dictionary! {"Type"=>"Font", "Subtype"=>"Type1", "BaseFont"=>"Helvetica"});
    let mut kids = Vec::new();
    for (i, label) in labels.iter().enumerate() {
        let stream = doc.add_object(Stream::new(
            dictionary! {},
            format!("BT /F1 30 Tf 25 65 Td ({label}) Tj ET").into_bytes(),
        ));
        let page = doc.add_object(dictionary! {
            "Type"=>"Page", "Parent"=>tree, "MediaBox"=>vec![0.into(),0.into(),320.into(),160.into()],
            "Resources"=>dictionary!{"Font"=>dictionary!{"F1"=>face}}, "Contents"=>stream,
            "Rotate"=>if rotate_first && i==0 {90} else {0},
        });
        kids.push(Object::Reference(page));
    }
    doc.objects.insert(
        tree,
        Object::Dictionary(dictionary! {"Type"=>"Pages", "Count"=>kids.len() as i64, "Kids"=>kids}),
    );
    let cat = doc.add_object(dictionary! {"Type"=>"Catalog", "Pages"=>tree});
    doc.trailer.set("Root", cat);
    doc.save(path).unwrap();
}

fn contents(path: &Path) -> Vec<String> {
    let pdfium = engine::pdfium().unwrap();
    let doc = pdfium.load_pdf_from_file(path, None).unwrap();
    doc.pages()
        .iter()
        .map(|p| p.text().unwrap().all().trim().into())
        .collect()
}

#[test]
#[ignore = "requires PDFium; run with the bundled runtime"]
fn real_merge_reorder_rotate_and_extract_preserve_text() {
    let _lock = native_ready();
    let dir = tempfile::tempdir().unwrap();
    let path = |name: &str| dir.path().join(name);
    let a = path("trámite-a.pdf");
    let b = path("anexo-b.pdf");
    fixture(&a, &["A1", "A2"], true);
    fixture(&b, &["B1"], false);
    let originals = [fs::read(&a).unwrap(), fs::read(&b).unwrap()];
    let union = path("unión.pdf");
    let inputs = [a.clone(), b.clone()];
    save::pdf_copy(&inputs, &union, |tmp| engine::merge(&inputs, &[2, 1], tmp)).unwrap();
    assert_eq!(contents(&union), ["A1", "A2", "B1"]);
    let arrange = path("orden.pdf");
    save::pdf_copy(std::slice::from_ref(&union), &arrange, |tmp| {
        engine::arrange(
            &union,
            &[
                engine::PageSpec { index: 2, turns: 0 },
                engine::PageSpec { index: 0, turns: 1 },
                engine::PageSpec { index: 1, turns: 0 },
            ],
            tmp,
        )
    })
    .unwrap();
    assert_eq!(contents(&arrange), ["B1", "A1", "A2"]);
    let doc = Document::load(&arrange).unwrap();
    let pages = doc.get_pages();
    assert_eq!(
        doc.get_dictionary(pages[&2])
            .unwrap()
            .get(b"Rotate")
            .unwrap()
            .as_i64()
            .unwrap(),
        180
    );
    let selected = path("sólo dos.pdf");
    save::pdf_copy(std::slice::from_ref(&arrange), &selected, |tmp| {
        engine::arrange(
            &arrange,
            &[
                engine::PageSpec { index: 0, turns: 0 },
                engine::PageSpec { index: 2, turns: 0 },
            ],
            tmp,
        )
    })
    .unwrap();
    assert_eq!(contents(&selected), ["B1", "A2"]);
    assert_eq!([fs::read(a).unwrap(), fs::read(b).unwrap()], originals);
}

#[test]
#[ignore = "requires PDFium; run with the bundled runtime"]
fn real_merge_rejects_a_changed_page_count_without_publishing() {
    let _lock = native_ready();
    let dir = tempfile::tempdir().unwrap();
    let first = dir.path().join("acta.pdf");
    let second = dir.path().join("anexo.pdf");
    let output = dir.path().join("union.pdf");
    fixture(&first, &["A1", "A2"], false);
    fixture(&second, &["B1"], false);
    let inputs = [first.clone(), second.clone()];
    let expected = inputs
        .each_ref()
        .map(|p| engine::inspect_cover(p).unwrap().0);
    assert_eq!(expected, [2, 1]);

    // The editor of the source changed its page count after Pliego showed its range.
    fixture(&first, &["A1", "A2", "A3"], false);
    let originals = inputs.each_ref().map(|p| fs::read(p).unwrap());
    let result = save::pdf_copy(&inputs, &output, |tmp| {
        engine::merge(&inputs, &expected, tmp)
    });
    assert!(result.unwrap_err().contains("de 2 a 3"));
    assert!(!output.exists());
    assert_eq!(originals, inputs.each_ref().map(|p| fs::read(p).unwrap()));
}

#[test]
#[ignore = "requires PDFium; run with the bundled runtime"]
fn real_extract_two_then_three_never_changes_the_last_saved_copy() {
    let _lock = native_ready();
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("tramite.pdf");
    let saved = dir.path().join("paginas-2-y-4.pdf");
    let retry = dir.path().join("paginas-2-3-y-4.pdf");
    fixture(
        &source,
        &["Uno", "Dos", "Tres", "Cuatro", "Cinco", "Seis"],
        false,
    );
    let original = fs::read(&source).unwrap();
    let write = |out: &Path, pages: &[usize]| {
        let specs = pages
            .iter()
            .map(|&index| engine::PageSpec { index, turns: 0 })
            .collect::<Vec<_>>();
        save::pdf_copy(std::slice::from_ref(&source), out, |tmp| {
            engine::arrange(&source, &specs, tmp)
        })
    };

    write(&saved, &[1, 3]).unwrap();
    let saved_bytes = fs::read(&saved).unwrap();
    assert_eq!(contents(&saved), ["Dos", "Cuatro"]);
    assert!(write(&saved, &[1, 2, 3]).is_err());
    assert_eq!(fs::read(&saved).unwrap(), saved_bytes);
    assert!(write(&source, &[1, 2, 3]).is_err());

    write(&retry, &[1, 2, 3]).unwrap();
    assert_eq!(contents(&retry), ["Dos", "Tres", "Cuatro"]);
    assert_eq!(fs::read(&source).unwrap(), original);
    assert_eq!(fs::read(&saved).unwrap(), saved_bytes);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 3);
}

#[test]
#[ignore = "requires PDFium; run with the bundled runtime"]
fn real_compress_is_never_larger_and_keeps_text() {
    let _lock = native_ready();
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("antes.pdf");
    let output = dir.path().join("después.pdf");
    fixture(&input, &["Conservar texto", "Pagina dos"], false);
    let original = fs::read(&input).unwrap();
    let candidate = crate::compression::prepare(&input).unwrap();
    assert!(!output.exists());
    let level = crate::compression::Level::Lossless;
    candidate.publish(level, &output).unwrap();
    let (before, after) = (candidate.before, candidate.measurement(level).after);
    assert_eq!(before, original.len() as u64);
    assert_eq!(after, fs::metadata(&output).unwrap().len());
    assert!(after <= before);
    assert_eq!(contents(&output), ["Conservar texto", "Pagina dos"]);
    assert_eq!(fs::read(input).unwrap(), original);
}

#[test]
#[ignore = "requires PDFium; run with the bundled runtime"]
fn real_arrange_keeps_repeated_pages_and_their_independent_rotations() {
    let _lock = native_ready();
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("original.pdf");
    let output = dir.path().join("copia.pdf");
    fixture(&input, &["Primera", "Ultima"], true);
    let original = fs::read(&input).unwrap();
    let pages = [(1, 0), (0, 0), (0, -1)].map(|(index, turns)| engine::PageSpec { index, turns });
    save::pdf_copy(std::slice::from_ref(&input), &output, |tmp| {
        engine::arrange(&input, &pages, tmp)
    })
    .unwrap();
    assert_eq!(contents(&output), ["Ultima", "Primera", "Primera"]);
    let p = engine::pdfium().unwrap();
    let pdf = p.load_pdf_from_file(&output, None).unwrap();
    use pdfium_render::prelude::PdfPageRenderRotation as Rotation;
    let rotations: Vec<_> = pdf
        .pages()
        .iter()
        .map(|page| page.rotation().unwrap())
        .collect();
    assert_eq!(
        rotations,
        [Rotation::None, Rotation::Degrees90, Rotation::None]
    );
    assert_eq!(fs::read(input).unwrap(), original);
}

#[test]
#[ignore = "requires PDFium; run with the bundled runtime"]
fn real_photo_pdf_roundtrip_png_and_jpeg() {
    let _lock = native_ready();
    let dir = tempfile::tempdir().unwrap();
    let photo = dir.path().join("foto roja.png");
    let second = dir.path().join("foto azul.jpg");
    RgbImage::from_pixel(500, 250, Rgb([230, 20, 10]))
        .save(&photo)
        .unwrap();
    RgbImage::from_pixel(250, 500, Rgb([15, 20, 210]))
        .save(&second)
        .unwrap();
    let pdf = dir.path().join("fotos.pdf");
    let inputs = [photo, second];
    let originals = inputs.each_ref().map(|source| fs::read(source).unwrap());
    save::pdf_copy(&inputs, &pdf, |tmp| engine::photos(&inputs, tmp)).unwrap();
    let original_pdf = fs::read(&pdf).unwrap();
    let previews = engine::inspect(&pdf).unwrap();
    assert_eq!(previews.len(), 2);
    assert!(previews.iter().all(|p| p.thumb.is_some()));
    let out = dir.path().join("png");
    save::folder(&out, |tmp| {
        engine::export_images(&pdf, &[1], tmp, "png", 150)
    })
    .unwrap();
    let files = fs::read_dir(out)
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(files.len(), 1);
    let raster = image::open(files[0].path()).unwrap().to_rgb8();
    assert!(raster.width() >= 1200 && raster.height() >= 1600);
    let pixel = raster.get_pixel(raster.width() / 2, raster.height() / 2).0;
    assert!(
        pixel[2] > 160 && pixel[0] < 80,
        "unexpected center pixel: {pixel:?}"
    );
    let jpg = dir.path().join("jpg");
    save::folder(&jpg, |tmp| {
        engine::export_images(&pdf, &[0], tmp, "jpg", 150)
    })
    .unwrap();
    let file = fs::read_dir(jpg).unwrap().next().unwrap().unwrap().path();
    let raster = image::open(file).unwrap().to_rgb8();
    let pixel = raster.get_pixel(raster.width() / 2, raster.height() / 2).0;
    assert!(
        pixel[0] > 160 && pixel[2] < 80,
        "unexpected center pixel: {pixel:?}"
    );
    assert_eq!(fs::read(pdf).unwrap(), original_pdf);
    assert_eq!(inputs.map(|source| fs::read(source).unwrap()), originals);
}

#[test]
#[ignore = "requires PDFium; run with the bundled runtime"]
fn real_photo_preview_and_export_follow_exif_and_per_occurrence_turns() {
    let _lock = native_ready();
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("comprobante.jpg");
    let raw = dir.path().join("sin-metadatos.jpg");
    let mut raster = RgbImage::from_pixel(120, 60, Rgb([245, 12, 12]));
    for pixel in raster.pixels_mut().skip(60 * 27) {
        *pixel = Rgb([12, 20, 240]);
    }
    raster.save(&raw).unwrap();
    let jpeg = fs::read(&raw).unwrap();
    // EXIF Orientation=6 (camera asks for a clockwise quarter turn).
    let app1 = b"\xff\xe1\x00\x22Exif\0\0II\x2a\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0";
    let source = [&jpeg[..2], app1, &jpeg[2..]].concat();
    fs::write(&input, &source).unwrap();
    let preview = engine::photo_preview(&input, 256).unwrap();
    assert!(
        preview.width < preview.height,
        "la vista previa respeta EXIF"
    );
    let out = dir.path().join("fotos.pdf");
    let inputs = [input.clone(), input.clone()];
    save::pdf_copy(&inputs, &out, |tmp| {
        engine::photos_with_turns(&inputs, &[0, 1], tmp)
    })
    .unwrap();
    let pages = engine::inspect(&out).unwrap();
    assert_eq!(pages.len(), 2);
    for p in &pages {
        assert_eq!(p.size, [612.0, 792.0]);
    }
    let first = pages[0].thumb.as_ref().unwrap();
    let second = pages[1].thumb.as_ref().unwrap();
    let middle_near_top = |t: &engine::Thumb| {
        let offset = (t.height / 8 * t.width + t.width / 2) * 4;
        t.rgba[offset..offset + 3] == [255, 255, 255]
    };
    assert!(!middle_near_top(first), "la foto vertical llena la altura");
    assert!(
        middle_near_top(second),
        "el segundo giro deja espacio arriba"
    );
    assert_eq!(fs::read(&input).unwrap(), source);
}

#[test]
#[ignore = "requires PDFium; run with the bundled runtime"]
fn real_covers_and_raster_sizes_match_the_source_page_order() {
    let _lock = native_ready();
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("mixto.pdf");
    fixture(&input, &["R1", "R2", "R3"], true);
    let original = fs::read(&input).unwrap();
    let (count, cover) = engine::inspect_cover(&input).unwrap();
    assert_eq!(count, 3);
    let cover = cover.unwrap();
    assert!(cover.width < cover.height);
    let sizes = engine::inspect(&input).unwrap();
    let output = dir.path().join("exportadas");
    save::folder(&output, |tmp| {
        engine::export_images(&input, &[0, 2], tmp, "png", 300)
    })
    .unwrap();
    for index in [0, 2] {
        let [w, h] = sizes[index].size;
        let actual =
            image::image_dimensions(output.join(format!("pagina-{:04}.png", index + 1))).unwrap();
        assert_eq!(actual, engine::raster_dimensions(w, h, 300).unwrap());
    }
    assert_eq!(fs::read_dir(&output).unwrap().count(), 2);
    assert_eq!(fs::read(&input).unwrap(), original);
}

#[test]
#[ignore = "requires PDFium; run with the bundled runtime"]
fn real_compression_levels_measure_the_bytes_they_will_save_and_keep_text() {
    use crate::compression::{Level, Outcome, prepare};
    let _lock = native_ready();
    let dir = tempfile::tempdir().unwrap();
    let original = dir.path().join("con-imagen.pdf");
    fixture(&original, &["Folio 9724", "Anexo"], false);
    let mut doc = Document::load(&original).unwrap();
    let first = doc.get_pages()[&1];
    let dims = (2100, 1400);
    let picture = RgbImage::from_fn(dims.0, dims.1, |x, y| {
        Rgb([
            (x.wrapping_mul(29) + y * 11) as u8,
            (x * 7 + y * 37) as u8,
            ((x * 31) ^ (y * 19)) as u8,
        ])
    });
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 96)
        .encode_image(&picture)
        .unwrap();
    let image = doc.add_object(Stream::new(
        dictionary! {
            "Type" => "XObject", "Subtype" => "Image", "Width" => dims.0, "Height" => dims.1,
            "ColorSpace" => "DeviceRGB", "BitsPerComponent" => 8, "Filter" => "DCTDecode",
        },
        jpeg,
    ));
    let draw = doc.add_object(Stream::new(
        dictionary! {},
        b"q 130 0 0 45 12 5 cm /Scan Do Q".to_vec(),
    ));
    let page = doc.get_dictionary_mut(first).unwrap();
    let old_draw = page.get(b"Contents").unwrap().clone();
    page.set("Contents", vec![old_draw, Object::Reference(draw)]);
    page.get_mut(b"Resources")
        .unwrap()
        .as_dict_mut()
        .unwrap()
        .set("XObject", dictionary! {"Scan" => image});
    doc.save(&original).unwrap();
    let before = fs::read(&original).unwrap();
    let output = prepare(&original).unwrap();
    let levels = Level::ALL.map(|level| output.measurement(level));
    assert_eq!(levels.map(|m| m.images), [0, 1, 1]);
    assert!(
        levels[2].after < levels[1].after && levels[1].after < levels[0].after,
        "{levels:?}"
    );
    assert_eq!(levels[2].outcome, Outcome::Reduced);
    for (level, m) in Level::ALL.into_iter().zip(levels) {
        let file = dir.path().join(format!("{}.pdf", level.label()));
        assert!(!file.exists());
        output.publish(level, &file).unwrap();
        assert_eq!(fs::metadata(&file).unwrap().len(), m.after);
        assert_eq!(contents(&file), ["Folio 9724", "Anexo"]);
        let rendered = engine::page_detail(&file, 0).unwrap();
        assert!(
            rendered
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .any(|[r, g, b, _]| r.abs_diff(*g) > 30 && g.abs_diff(*b) > 30)
        );
    }
    assert_eq!(fs::read(original).unwrap(), before);
}

#[test]
#[ignore = "requires PDFium and Tesseract; run with the bundled runtime"]
fn real_ocr_retains_native_text_and_makes_scan_searchable() {
    let _lock = native_ready();
    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("buscar.pdf");
    let given = dir.path().join("escaneo-mixto.pdf");
    let original = include_bytes!("../tests/fixtures/ocr-mixto.pdf");
    fs::write(&given, original).unwrap();
    let mut progress = Vec::new();
    let report = save::pdf_copy(std::slice::from_ref(&given), &output, |tmp| {
        ocr::run_with_progress(&given, tmp, "spa", |page, total| {
            progress.push((page, total))
        })
    })
    .unwrap();
    assert_eq!((report.processed, report.total), (1, 3));
    assert_eq!(report.omitted, [1, 3]);
    assert_eq!(progress, [(1, 3), (2, 3), (3, 3)]);
    assert_eq!(ocr::search_saved(&output, "4729").unwrap(), [2]);
    let extracted = contents(&output);
    assert!(extracted[0].contains("1936"));
    assert!(extracted[1].contains("4729"), "{extracted:?}");
    assert!(extracted[2].contains("8830"));
    let before = engine::inspect(&given).unwrap();
    let after = engine::inspect(&output).unwrap();
    assert_eq!(before.len(), 3);
    assert!(
        before.iter().zip(&after).all(|(a, b)| {
            let (a, b) = (a.thumb.as_ref().unwrap(), b.thumb.as_ref().unwrap());
            (a.width, a.height, &a.rgba) == (b.width, b.height, &b.rgba)
        }),
        "la capa OCR no debe cambiar los píxeles"
    );
    assert_eq!(fs::read(given).unwrap().as_slice(), original);
}

#[test]
#[ignore = "requires PDFium; run with the bundled runtime"]
fn real_page_detail_is_sharp_and_available_beyond_the_thumbnail_limit() {
    let _lock = native_ready();
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("mixto-largo.pdf");
    fixture(&input, &["Muestra"; engine::THUMB_LIMIT + 1], true);
    let original = fs::read(&input).unwrap();
    let previews = engine::inspect(&input).unwrap();
    assert_eq!(previews.len(), engine::THUMB_LIMIT + 1);
    assert_eq!(previews[0].size, [160.0, 320.0]);
    assert_eq!(previews[engine::THUMB_LIMIT].size, [320.0, 160.0]);
    let thumb = previews[0].thumb.as_ref().unwrap();
    assert_eq!((thumb.width, thumb.height), (128, 256));
    assert!(previews[engine::THUMB_LIMIT].thumb.is_none());
    let portrait = engine::page_detail(&input, 0).unwrap();
    assert_eq!((portrait.width, portrait.height), (800, 1600));
    let landscape = engine::page_detail(&input, engine::THUMB_LIMIT).unwrap();
    assert_eq!((landscape.width, landscape.height), (1600, 800));
    assert!(landscape.rgba.as_chunks::<4>().0.contains(&[0, 0, 0, 255]));
    assert_eq!(fs::read(input).unwrap(), original);
}

#[test]
#[ignore = "requires PDFium and Tesseract; run with the bundled runtime"]
fn real_ocr_processes_each_scan_and_copies_all_native_pdf_unchanged() {
    let _lock = native_ready();
    let dir = tempfile::tempdir().unwrap();
    let fixture_path = dir.path().join("mixto.pdf");
    fs::write(
        &fixture_path,
        include_bytes!("../tests/fixtures/ocr-mixto.pdf"),
    )
    .unwrap();
    let input = dir.path().join("dos-escaneos.pdf");
    engine::merge(&[fixture_path.clone(), fixture_path], &[3, 3], &input).unwrap();
    let output = dir.path().join("texto.pdf");
    let original = fs::read(&input).unwrap();
    let report = save::pdf_copy(std::slice::from_ref(&input), &output, |tmp| {
        ocr::run(&input, tmp, "spa")
    })
    .unwrap();
    assert_eq!((report.processed, report.total), (2, 6));
    let text = contents(&output);
    assert_eq!(text.len(), 6);
    assert!(
        text[1].contains("4729") && text[4].contains("4729"),
        "{text:?}"
    );
    assert_eq!(fs::read(&input).unwrap(), original);

    let input = dir.path().join("digital.pdf");
    let output = dir.path().join("digital-copia.pdf");
    fixture(&input, &["Texto existente", "Pagina dos"], false);
    let report = save::pdf_copy(std::slice::from_ref(&input), &output, |tmp| {
        ocr::run(&input, tmp, "spa")
    })
    .unwrap();
    assert_eq!((report.processed, report.total), (0, 2));
    assert_eq!(fs::read(input).unwrap(), fs::read(output).unwrap());
}

#[test]
#[ignore = "requires PDFium; run with the bundled runtime"]
fn real_pdf_write_error_in_last_block_does_not_publish_a_copy() {
    use std::io::{self, Write};

    struct FailAfter {
        file: fs::File,
        remaining: usize,
    }

    impl Write for FailAfter {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            if self.remaining == 0 {
                return Err(io::Error::other("fallo de escritura inyectado"));
            }
            let n = self.file.write(&bytes[..bytes.len().min(self.remaining)])?;
            self.remaining -= n;
            Ok(n)
        }

        fn flush(&mut self) -> io::Result<()> {
            self.file.flush()
        }
    }

    let _lock = native_ready();
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("original.pdf");
    let original = include_bytes!("../tests/fixtures/ocr-mixto.pdf");
    fs::write(&source, original).unwrap();
    let merged = dir.path().join("merged.pdf");
    engine::merge(&[source.clone(), source.clone()], &[3, 3], &merged).unwrap();
    let engine = engine::pdfium().unwrap();
    let pdf = engine.load_pdf_from_file(&merged, None).unwrap();
    let full_len = pdf.save_to_bytes().unwrap().len();
    assert!(full_len > 32_768, "la prueba necesita varios bloques");
    let output = dir.path().join("copia.pdf");
    let result = save::pdf_copy(std::slice::from_ref(&source), &output, |temp| {
        let writer = FailAfter {
            file: fs::File::create(temp).unwrap(),
            remaining: full_len - 1,
        };
        engine::write_pdf_to(&pdf, writer).map_err(|e| e.to_string())
    });
    assert!(
        !output.exists(),
        "se publicó una copia incompleta: {result:?}"
    );
    assert!(result.unwrap_err().contains("fallo de escritura inyectado"));
    assert_eq!(fs::read(source).unwrap().as_slice(), original);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
}
