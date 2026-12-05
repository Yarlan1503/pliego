use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Rgb, RgbImage};
use pdfium_render::prelude::*;
use std::fmt::Write as _;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct Thumb {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}
#[derive(Clone, Debug)]
pub struct PageSpec {
    pub index: usize,
    pub turns: i32,
}

const MAX_PIXELS: u64 = 40_000_000;
const MAX_SIDE: u32 = 12_000;

fn reuse_bindings(
    result: Result<Box<dyn PdfiumLibraryBindings>, PdfiumError>,
) -> Result<Pdfium, PdfiumError> {
    match result {
        Ok(bindings) => Ok(Pdfium::new(bindings)),
        Err(PdfiumError::PdfiumLibraryBindingsAlreadyInitialized) => Ok(Pdfium::default()),
        Err(e) => Err(e),
    }
}

pub fn pdfium() -> Result<Pdfium, String> {
    static INIT: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = INIT
        .lock()
        .map_err(|_| "No se pudo inicializar PDFium.".to_string())?;
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let bundled = Pdfium::pdfium_platform_library_name_at_path(&dir.join("runtime"));
        if bundled.is_file() {
            return reuse_bindings(Pdfium::bind_to_library(&bundled)).map_err(|e| {
                format!(
                    "No se pudo cargar PDFium incluido ({}): {e}",
                    bundled.display()
                )
            });
        }
    }
    if let Some(path) = std::env::var_os("PLIEGO_PDFIUM").filter(|s| !s.is_empty()) {
        return reuse_bindings(Pdfium::bind_to_library(&path))
            .map_err(|e| format!("No se pudo cargar PDFium indicado en PLIEGO_PDFIUM: {e}"));
    }
    reuse_bindings(Pdfium::bind_to_system_library())
        .map_err(|e| format!("No se encontró PDFium. Instale la biblioteca o coloque la versión incluida en runtime: {e}"))
}

fn distinct(input: &Path, output: &Path) -> Result<(), String> {
    if input == output
        || (input
            .canonicalize()
            .ok()
            .zip(output.canonicalize().ok())
            .is_some_and(|(a, b)| a == b))
    {
        return Err("El archivo de salida no puede ser el original.".into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if let (Ok(a), Ok(b)) = (fs::metadata(input), fs::metadata(output))
            && a.dev() == b.dev()
            && a.ino() == b.ino()
        {
            return Err("El archivo de salida no puede ser el original.".into());
        }
    }
    Ok(())
}

fn open_pdf<'a>(p: &'a Pdfium, path: &Path) -> Result<PdfDocument<'a>, String> {
    p.load_pdf_from_file(path, None).map_err(|e| {
        format!(
            "No se pudo abrir el PDF {} (puede estar protegido o dañado): {e}",
            path.display()
        )
    })
}

struct CheckedWriter<W> {
    inner: W,
    error: Option<io::Error>,
}

impl<W: Write> CheckedWriter<W> {
    fn check<T>(&mut self, op: impl FnOnce(&mut W) -> io::Result<T>) -> io::Result<T> {
        if let Some(error) = &self.error {
            return Err(error.kind().into());
        }
        op(&mut self.inner).map_err(|error| {
            let kind = error.kind();
            self.error = Some(error);
            kind.into()
        })
    }
}

impl<W: Write> Write for CheckedWriter<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.check(|inner| inner.write(bytes))
    }

    fn write_all(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.check(|inner| inner.write_all(bytes))
    }

    fn flush(&mut self) -> io::Result<()> {
        self.check(Write::flush)
    }
}

pub(super) fn write_pdf_to<W: Write + 'static>(
    doc: &PdfDocument<'_>,
    writer: W,
) -> Result<(), PdfiumError> {
    // PDFium can return success even when the final write callback fails.
    let mut sink = CheckedWriter {
        inner: writer,
        error: None,
    };
    let status = doc.save_to_writer(&mut sink);
    match sink.error {
        Some(error) => Err(PdfiumError::IoError(error)),
        None => status,
    }
}

fn write_pdf(doc: &PdfDocument<'_>, path: &Path) -> Result<(), PdfiumError> {
    write_pdf_to(doc, fs::File::create(path).map_err(PdfiumError::IoError)?)
}

// PDFium page import does not preserve document-level interactive structures. Refuse
// those rather than silently producing a misleading document. This is deliberately conservative.
fn check_editable(path: &Path) -> Result<(), String> {
    let doc = lopdf::Document::load(path).map_err(|e| {
        format!(
            "No se pudo analizar {} para editarlo con seguridad: {e}",
            path.display()
        )
    })?;
    check_editable_doc(&doc, path)
}

fn check_editable_doc(doc: &lopdf::Document, path: &Path) -> Result<(), String> {
    if doc.is_encrypted() {
        return Err("No se pueden editar PDF cifrados o protegidos.".into());
    }
    for obj in doc.objects.values() {
        let dict = match obj {
            lopdf::Object::Dictionary(d) => Some(d),
            lopdf::Object::Stream(s) => Some(&s.dict),
            _ => None,
        };
        if dict.is_some_and(|dict| {
            dict.iter().any(|(key, value)| match key.as_slice() {
                b"AcroForm" | b"XFA" | b"Outlines" | b"Annots" | b"OpenAction" | b"AA"
                | b"ByteRange" | b"Perms" | b"Dests" | b"Names" | b"StructTreeRoot"
                | b"OCProperties" => true,
                b"FT" => value.as_name().ok() == Some(b"Sig"),
                _ => false,
            })
        }) {
            return Err(format!(
                "No se puede editar {} sin riesgo de perder firmas, formularios, marcadores, enlaces u otras funciones interactivas.",
                path.display()
            ));
        }
    }
    Ok(())
}

fn rotation_value(r: PdfPageRenderRotation) -> i32 {
    match r {
        PdfPageRenderRotation::None => 0,
        PdfPageRenderRotation::Degrees90 => 1,
        PdfPageRenderRotation::Degrees180 => 2,
        PdfPageRenderRotation::Degrees270 => 3,
    }
}
fn rotation(turns: i32) -> PdfPageRenderRotation {
    match turns.rem_euclid(4) {
        0 => PdfPageRenderRotation::None,
        1 => PdfPageRenderRotation::Degrees90,
        2 => PdfPageRenderRotation::Degrees180,
        _ => PdfPageRenderRotation::Degrees270,
    }
}
fn dimensions(page: &PdfPage<'_>, dpi: u32) -> Result<(u32, u32), String> {
    if !(1..=1200).contains(&dpi) {
        return Err("La resolución debe estar entre 1 y 1200 ppp.".into());
    }
    let w = (page.width().value as f64 * dpi as f64 / 72.0).ceil();
    let h = (page.height().value as f64 * dpi as f64 / 72.0).ceil();
    if !w.is_finite()
        || !h.is_finite()
        || w < 1.0
        || h < 1.0
        || w > MAX_SIDE as f64
        || h > MAX_SIDE as f64
        || w * h > MAX_PIXELS as f64
    {
        return Err("La página es demasiado grande para esta resolución; reduzca los ppp.".into());
    }
    Ok((w as u32, h as u32))
}

pub fn inspect(path: &Path) -> Result<(usize, Vec<Thumb>), String> {
    let p = pdfium()?;
    let doc = open_pdf(&p, path)?;
    let count = doc.pages().len() as usize;
    let mut thumbs = Vec::new();
    for i in 0..count.min(96) {
        let page = doc
            .pages()
            .get(i as i32)
            .map_err(|e| format!("No se pudo abrir la página {}: {e}", i + 1))?;
        let w = page.width().value as f64;
        let h = page.height().value as f64;
        if !w.is_finite() || !h.is_finite() || w <= 0.0 || h <= 0.0 {
            return Err(format!("La página {} tiene dimensiones inválidas.", i + 1));
        }
        let width = (180.0_f64 * (w / w.max(h))).round().max(1.0) as i32;
        let image = page
            .render_with_config(
                &PdfRenderConfig::new()
                    .set_target_width(width)
                    .set_maximum_height(180),
            )
            .and_then(|b| b.as_image())
            .map_err(|e| format!("No se pudo crear la miniatura de la página {}: {e}", i + 1))?
            .to_rgba8();
        thumbs.push(Thumb {
            width: image.width() as usize,
            height: image.height() as usize,
            rgba: image.into_raw(),
        });
    }
    Ok((count, thumbs))
}

pub fn merge(inputs: &[PathBuf], out: &Path) -> Result<(), String> {
    if inputs.is_empty() {
        return Err("Seleccione al menos un PDF para unir.".into());
    }
    for path in inputs {
        distinct(path, out)?;
        check_editable(path)?;
    }
    let p = pdfium()?;
    let mut result = p
        .create_new_pdf()
        .map_err(|e| format!("No se pudo crear el PDF: {e}"))?;
    for path in inputs {
        let source = open_pdf(&p, path)?;
        if source.pages().is_empty() {
            return Err(format!("El PDF {} no contiene páginas.", path.display()));
        }
        result
            .pages_mut()
            .append(&source)
            .map_err(|e| format!("No se pudo añadir {}: {e}", path.display()))?;
    }
    write_pdf(&result, out).map_err(|e| format!("No se pudo guardar el PDF unido: {e}"))
}

pub fn arrange(input: &Path, pages: &[PageSpec], out: &Path) -> Result<(), String> {
    distinct(input, out)?;
    if pages.is_empty() {
        return Err("Seleccione al menos una página.".into());
    }
    check_editable(input)?;
    let p = pdfium()?;
    let source = open_pdf(&p, input)?;
    let mut result = p
        .create_new_pdf()
        .map_err(|e| format!("No se pudo crear el PDF: {e}"))?;
    let page_count = source.pages().len() as usize;
    if let Some(spec) = pages.iter().find(|spec| spec.index >= page_count) {
        return Err(format!(
            "La página {} no existe.",
            spec.index.saturating_add(1)
        ));
    }
    // One import preserves the requested order and lets PDFium share resources across pages.
    let mut selection = String::new();
    for spec in pages {
        if !selection.is_empty() {
            selection.push(',');
        }
        write!(&mut selection, "{}", spec.index + 1).expect("writing to String cannot fail");
    }
    result
        .pages_mut()
        .copy_pages_from_document(&source, &selection, 0)
        .map_err(|e| format!("No se pudieron copiar las páginas seleccionadas: {e}"))?;
    for (index, spec) in pages.iter().enumerate() {
        let turns = spec.turns.rem_euclid(4);
        if turns == 0 {
            continue;
        }
        let mut page = result
            .pages()
            .get(index as i32)
            .map_err(|e| format!("No se pudo abrir la página copiada: {e}"))?;
        let old = page
            .rotation()
            .map_err(|e| format!("No se pudo leer la rotación: {e}"))?;
        page.set_rotation(rotation(rotation_value(old) + turns));
    }
    write_pdf(&result, out).map_err(|e| format!("No se pudo guardar el PDF organizado: {e}"))
}

pub fn compress(input: &Path, out: &Path) -> Result<(u64, u64), String> {
    distinct(input, out)?;
    let original = fs::metadata(input)
        .map_err(|e| format!("No se pudo leer el archivo: {e}"))?
        .len();
    let mut doc =
        lopdf::Document::load(input).map_err(|e| format!("No se pudo abrir el PDF: {e}"))?;
    // Preserve signed, encrypted, and interactive documents byte-for-byte.
    if check_editable_doc(&doc, input).is_err() {
        fs::copy(input, out).map_err(|e| format!("No se pudo copiar el PDF sin cambios: {e}"))?;
        return Ok((original, original));
    }
    doc.compress();
    doc.save(out)
        .map_err(|e| format!("No se pudo guardar el PDF comprimido: {e}"))?;
    let compressed = fs::metadata(out)
        .map_err(|e| format!("No se pudo medir el resultado: {e}"))?
        .len();
    if compressed >= original {
        fs::copy(input, out).map_err(|e| format!("No se pudo conservar el PDF original: {e}"))?;
        Ok((original, original))
    } else {
        Ok((original, compressed))
    }
}

fn flatten_on_white(image: DynamicImage) -> RgbImage {
    if let DynamicImage::ImageRgb8(rgb) = image {
        return rgb;
    }
    let rgba = image.into_rgba8();
    let mut rgb = RgbImage::new(rgba.width(), rgba.height());
    for (pixel, dst) in rgba.pixels().zip(rgb.pixels_mut()) {
        let a = u32::from(pixel[3]);
        let white = 255 * (255 - a) + 127;
        *dst = Rgb([0, 1, 2].map(|i| ((u32::from(pixel[i]) * a + white) / 255) as u8));
    }
    rgb
}

pub fn photos(inputs: &[PathBuf], out: &Path) -> Result<(), String> {
    if inputs.is_empty() {
        return Err("Seleccione al menos una imagen JPG o PNG.".into());
    }
    for input in inputs {
        distinct(input, out)?;
    }
    let p = pdfium()?;
    let mut doc = p
        .create_new_pdf()
        .map_err(|e| format!("No se pudo crear el PDF: {e}"))?;
    for path in inputs {
        let mut reader = ImageReader::open(path)
            .map_err(|e| format!("No se pudo abrir {}: {e}", path.display()))?
            .with_guessed_format()
            .map_err(|e| format!("No se pudo identificar {}: {e}", path.display()))?;
        if !matches!(reader.format(), Some(ImageFormat::Jpeg | ImageFormat::Png)) {
            return Err(format!("{} no es una imagen JPG o PNG.", path.display()));
        }
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(MAX_SIDE);
        limits.max_image_height = Some(MAX_SIDE);
        limits.max_alloc = Some(256 * 1024 * 1024);
        reader.limits(limits);
        let mut decoder = reader
            .into_decoder()
            .map_err(|e| format!("No se pudo leer {}: {e}", path.display()))?;
        let (w, h) = decoder.dimensions();
        if w == 0 || h == 0 || u64::from(w) * u64::from(h) > MAX_PIXELS {
            return Err(format!("La imagen {} es demasiado grande.", path.display()));
        }
        let orientation = decoder
            .orientation()
            .map_err(|e| format!("No se pudo leer la orientación de {}: {e}", path.display()))?;
        let mut img = DynamicImage::from_decoder(decoder)
            .map_err(|e| format!("No se pudo decodificar {}: {e}", path.display()))?;
        img.apply_orientation(orientation);
        // Flatten transparency against white while keeping the original pixels.
        let rgb = flatten_on_white(img);
        let (w, h) = rgb.dimensions();
        let img = DynamicImage::ImageRgb8(rgb);
        let scale = (612.0_f32 / w as f32).min(792.0 / h as f32);
        let (iw, ih) = (w as f32 * scale, h as f32 * scale);
        let mut page = doc
            .pages_mut()
            .create_page_at_end(PdfPagePaperSize::new_custom(
                PdfPoints::new(612.0),
                PdfPoints::new(792.0),
            ))
            .map_err(|e| format!("No se pudo crear la página: {e}"))?;
        page.objects_mut()
            .create_image_object(
                PdfPoints::new((612.0 - iw) / 2.0),
                PdfPoints::new((792.0 - ih) / 2.0),
                &img,
                Some(PdfPoints::new(iw)),
                Some(PdfPoints::new(ih)),
            )
            .map_err(|e| format!("No se pudo incorporar {}: {e}", path.display()))?;
    }
    write_pdf(&doc, out).map_err(|e| format!("No se pudo guardar el PDF de fotos: {e}"))
}

pub fn export_images(
    input: &Path,
    pages: &[usize],
    dir: &Path,
    format: &str,
    dpi: u32,
) -> Result<Vec<PathBuf>, String> {
    if pages.is_empty() {
        return Err("Seleccione al menos una página.".into());
    }
    let (ext, fmt) = match format.to_ascii_lowercase().as_str() {
        "jpg" | "jpeg" => ("jpg", ImageFormat::Jpeg),
        "png" => ("png", ImageFormat::Png),
        _ => return Err("El formato debe ser JPG o PNG.".into()),
    };
    if !dir.is_dir() {
        return Err("La carpeta temporal de destino no existe.".into());
    }
    let p = pdfium()?;
    let doc = open_pdf(&p, input)?;
    let mut outputs = Vec::with_capacity(pages.len());
    let page_count = doc.pages().len() as usize;
    for (n, &i) in pages.iter().enumerate() {
        if i >= page_count {
            return Err(format!("La página {} no existe.", i.saturating_add(1)));
        }
        let page = doc
            .pages()
            .get(i as i32)
            .map_err(|e| format!("No se pudo abrir la página {}: {e}", i + 1))?;
        let (w, _h) = dimensions(&page, dpi)?;
        let image = page
            .render_with_config(&PdfRenderConfig::new().set_target_width(w as i32))
            .and_then(|b| b.as_image())
            .map_err(|e| format!("No se pudo convertir la página {}: {e}", i + 1))?;
        let path = dir.join(format!("pagina-{:04}-{:04}.{ext}", i + 1, n + 1));
        distinct(input, &path)?;
        if fmt == ImageFormat::Jpeg {
            flatten_on_white(image)
                .save_with_format(&path, fmt)
                .map_err(|e| format!("No se pudo guardar {}: {e}", path.display()))?;
        } else {
            image
                .save_with_format(&path, fmt)
                .map_err(|e| format!("No se pudo guardar {}: {e}", path.display()))?;
        }
        outputs.push(path);
    }
    Ok(outputs)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rotations_are_relative_and_wrap() {
        assert_eq!(rotation_value(rotation(-1)), 3);
        assert_eq!(rotation_value(rotation(5)), 1);
    }
    #[test]
    fn refuses_same_file() {
        let f = tempfile::NamedTempFile::new().unwrap();
        assert!(distinct(f.path(), f.path()).is_err());
    }
    #[test]
    fn flatten_on_white_preserves_opaque_pixels_and_blends_alpha() {
        let rgb = RgbImage::from_pixel(1, 1, Rgb([23, 87, 176]));
        assert_eq!(flatten_on_white(DynamicImage::ImageRgb8(rgb.clone())), rgb);
        let rgba = image::RgbaImage::from_raw(
            3,
            1,
            vec![23, 87, 176, 255, 23, 87, 176, 0, 0, 32, 128, 128],
        )
        .unwrap();
        assert_eq!(
            flatten_on_white(DynamicImage::ImageRgba8(rgba)).into_raw(),
            [23, 87, 176, 255, 255, 255, 127, 143, 191],
        );
    }
    #[test]
    fn signed_document_is_not_rewritten() {
        use lopdf::{Object, dictionary};
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("signed.pdf");
        let output = dir.path().join("result.pdf");
        let mut doc = lopdf::Document::with_version("1.7");
        let root = doc.add_object(dictionary! { "Type" => "Catalog" });
        doc.trailer.set("Root", Object::Reference(root));
        doc.add_object(dictionary! { "Type" => "Sig", "ByteRange" => vec![Object::Integer(0), Object::Integer(1), Object::Integer(2), Object::Integer(3)] });
        doc.save(&input).unwrap();
        assert!(check_editable(&input).is_err());
        let (a, b) = compress(&input, &output).unwrap();
        assert_eq!(a, b);
        assert_eq!(fs::read(input).unwrap(), fs::read(output).unwrap());
    }
}
