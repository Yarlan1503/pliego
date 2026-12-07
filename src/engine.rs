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
pub struct PagePreview {
    pub size: [f32; 2],
    pub thumb: Option<Thumb>,
}
pub const THUMB_LIMIT: usize = 96;
#[derive(Clone, Debug)]
pub struct PageSpec {
    pub index: usize,
    pub turns: i32,
}

#[path = "page_transfer.rs"]
mod page_transfer;
pub use page_transfer::{
    PageDigest, combine_pages, extract_pages, inspect_transfer, split_every, transfer_page_detail,
};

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

fn open_editable<'a>(p: &'a Pdfium, path: &Path) -> Result<PdfDocument<'a>, String> {
    let bytes = read_pdf_bytes(path)?;
    check_editable_bytes(path, &bytes)?;
    open_pdf_bytes(p, path, bytes)
}

fn read_pdf_bytes(path: &Path) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|e| format!("No se pudo leer {}: {e}", path.display()))
}

fn check_editable_bytes(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let doc = lopdf::Document::load_mem(bytes)
        .map_err(|e| format!("No se pudo analizar {}: {e}", path.display()))?;
    check_editable_doc(&doc)
}

fn open_pdf_bytes<'a>(
    p: &'a Pdfium,
    path: &Path,
    bytes: Vec<u8>,
) -> Result<PdfDocument<'a>, String> {
    p.load_pdf_from_byte_vec(bytes, None)
        .map_err(|e| format!("No se pudo abrir {}: {e}", path.display()))
}

pub(crate) fn check_editable_doc(doc: &lopdf::Document) -> Result<(), String> {
    if doc.is_encrypted() || doc.was_encrypted() {
        return Err("No se pueden editar PDF cifrados o protegidos.".into());
    }
    // A signature authenticates the original bytes, unlike ordinary form fields.
    let mut pending: Vec<_> = doc.objects.values().collect();
    while let Some(obj) = pending.pop() {
        let dict = match obj {
            lopdf::Object::Dictionary(d) => d,
            lopdf::Object::Stream(s) => &s.dict,
            lopdf::Object::Array(items) => {
                pending.extend(items);
                continue;
            }
            _ => continue,
        };
        if dict.has(b"ByteRange")
            || [b"Type".as_slice(), b"FT"].into_iter().any(|key| {
                dict.get_deref(key, doc)
                    .ok()
                    .and_then(|value| value.as_name().ok())
                    .is_some_and(|name| matches!(name, b"Sig" | b"DocTimeStamp"))
            })
        {
            return Err("No se pueden editar PDF con firmas digitales o campos de firma.".into());
        }
        pending.extend(dict.iter().map(|(_, value)| value));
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
pub fn raster_dimensions(width: f32, height: f32, dpi: u32) -> Result<(u32, u32), String> {
    if !(1..=1200).contains(&dpi) {
        return Err("La resolución debe estar entre 1 y 1200 ppp.".into());
    }
    let w = (width as f64 * dpi as f64 / 72.0).ceil();
    let h = (height as f64 * dpi as f64 / 72.0).ceil();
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

pub fn inspect(path: &Path) -> Result<Vec<PagePreview>, String> {
    let p = pdfium()?;
    let doc = open_pdf(&p, path)?;
    inspect_document(&doc)
}

fn inspect_document(doc: &PdfDocument<'_>) -> Result<Vec<PagePreview>, String> {
    let pages = doc.pages();
    let count = pages.len() as usize;
    let mut previews = Vec::with_capacity(count);
    for i in 0..count {
        previews.push(if i < THUMB_LIMIT {
            let page = pages
                .get(i as i32)
                .map_err(|e| format!("No se pudo abrir la página {}: {e}", i + 1))?;
            let size = preview_size(page.width().value, page.height().value, i)?;
            PagePreview {
                size,
                thumb: Some(render_preview(&page, i, size, 256)?),
            }
        } else {
            let rect = pages
                .page_size(i as i32)
                .map_err(|e| format!("No se pudo medir la página {}: {e}", i + 1))?;
            let size = preview_size(rect.width().value, rect.height().value, i)?;
            PagePreview { size, thumb: None }
        });
    }
    Ok(previews)
}

fn preview_size(w: f32, h: f32, index: usize) -> Result<[f32; 2], String> {
    if !w.is_finite() || !h.is_finite() || w <= 0.0_f32 || h <= 0.0_f32 {
        return Err(format!(
            "La página {} tiene dimensiones inválidas.",
            index + 1
        ));
    }
    Ok([w, h])
}

fn render_preview(
    page: &PdfPage<'_>,
    index: usize,
    [w, h]: [f32; 2],
    side: i32,
) -> Result<Thumb, String> {
    let pixels = |length: f32| (side as f32 * (length / w.max(h))).round().max(1.0) as i32;
    let image = page
        .render_with_config(&PdfRenderConfig::new().set_fixed_size(pixels(w), pixels(h)))
        .and_then(|b| b.as_image())
        .map_err(|e| format!("No se pudo previsualizar la página {}: {e}", index + 1))?
        .to_rgba8();
    Ok(Thumb {
        width: image.width() as usize,
        height: image.height() as usize,
        rgba: image.into_raw(),
    })
}

pub fn inspect_cover(path: &Path) -> Result<(usize, Result<Thumb, String>), String> {
    let p = pdfium()?;
    let doc = open_pdf(&p, path)?;
    let pages = doc.pages();
    let count = pages.len() as usize;
    if count == 0 {
        return Err("El PDF no contiene páginas.".into());
    }
    let cover = (|| {
        let page = pages
            .get(0)
            .map_err(|e| format!("No se pudo abrir la primera página: {e}"))?;
        let size = preview_size(page.width().value, page.height().value, 0)?;
        render_preview(&page, 0, size, 256)
    })();
    Ok((count, cover))
}

pub fn page_detail(path: &Path, index: usize) -> Result<Thumb, String> {
    let p = pdfium()?;
    let doc = open_pdf(&p, path)?;
    render_page_detail(&doc, index)
}

/// Render an already-verified snapshot, not a second open of a mutable path.
pub fn page_detail_from_bytes(bytes: &[u8], index: usize) -> Result<Thumb, String> {
    let p = pdfium()?;
    let doc = p
        .load_pdf_from_byte_slice(bytes, None)
        .map_err(|e| format!("No se pudo abrir el PDF para mostrar la vista previa: {e}"))?;
    render_page_detail(&doc, index)
}

fn render_page_detail(doc: &PdfDocument<'_>, index: usize) -> Result<Thumb, String> {
    let page = doc
        .pages()
        .get(index as i32)
        .map_err(|e| format!("No se pudo abrir la página {}: {e}", index + 1))?;
    let size = preview_size(page.width().value, page.height().value, index)?;
    render_preview(&page, index, size, 1600)
}

pub fn merge(inputs: &[PathBuf], expected_counts: &[usize], out: &Path) -> Result<(), String> {
    if inputs.is_empty() {
        return Err("Seleccione al menos un PDF para unir.".into());
    }
    if inputs.len() != expected_counts.len() {
        return Err("No se conoce el número de páginas de todos los PDFs.".into());
    }
    for path in inputs {
        distinct(path, out)?;
    }
    let p = pdfium()?;
    let mut result = p
        .create_new_pdf()
        .map_err(|e| format!("No se pudo crear el PDF: {e}"))?;
    for (path, &expected) in inputs.iter().zip(expected_counts) {
        let source = open_editable(&p, path)?;
        let actual = source.pages().len() as usize;
        if actual == 0 || actual != expected {
            let name = path
                .file_name()
                .unwrap_or(path.as_os_str())
                .to_string_lossy();
            return Err(format!(
                "Cambió el número de páginas de «{name}»: de {expected} a {actual}. Quítalo y vuelve a añadirlo para revisar los rangos."
            ));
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
    let p = pdfium()?;
    let source = open_editable(&p, input)?;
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

pub(crate) fn decode_photo(path: &Path) -> Result<DynamicImage, String> {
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
    let mut image = DynamicImage::from_decoder(decoder)
        .map_err(|e| format!("No se pudo decodificar {}: {e}", path.display()))?;
    image.apply_orientation(orientation);
    Ok(image)
}

fn turn_photo(image: DynamicImage, turns: i32) -> DynamicImage {
    match turns.rem_euclid(4) {
        0 => image,
        1 => image.rotate90(),
        2 => image.rotate180(),
        _ => image.rotate270(),
    }
}

pub fn photo_layout(width: f32, height: f32) -> [f32; 4] {
    if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
        return [0.0; 4];
    }
    let (w, h) = if width / height >= 612.0 / 792.0 {
        (612.0, height / width * 612.0)
    } else {
        (width / height * 792.0, 792.0)
    };
    [(612.0 - w) / 2.0, (792.0 - h) / 2.0, w, h]
}

pub fn photo_preview(path: &Path, side: u32) -> Result<Thumb, String> {
    if side == 0 {
        return Err("El tamaño de miniatura debe ser mayor que cero.".into());
    }
    let image = DynamicImage::ImageRgb8(flatten_on_white(decode_photo(path)?))
        .thumbnail(side, side)
        .into_rgba8();
    Ok(Thumb {
        width: image.width() as usize,
        height: image.height() as usize,
        rgba: image.into_raw(),
    })
}

#[cfg(test)]
pub fn photos(inputs: &[PathBuf], out: &Path) -> Result<(), String> {
    photos_with_turns(inputs, &[], out)
}

pub fn photos_with_turns(inputs: &[PathBuf], turns: &[i32], out: &Path) -> Result<(), String> {
    if inputs.is_empty() {
        return Err("Seleccione al menos una imagen JPG o PNG.".into());
    }
    if !turns.is_empty() && turns.len() != inputs.len() {
        return Err("Debe indicar el giro de cada imagen.".into());
    }
    for input in inputs {
        distinct(input, out)?;
    }
    let p = pdfium()?;
    let mut doc = p
        .create_new_pdf()
        .map_err(|e| format!("No se pudo crear el PDF: {e}"))?;
    for (i, path) in inputs.iter().enumerate() {
        let image = turn_photo(decode_photo(path)?, turns.get(i).copied().unwrap_or(0));
        let rgb = flatten_on_white(image);
        let (w, h) = rgb.dimensions();
        let img = DynamicImage::ImageRgb8(rgb);
        let [x, y, iw, ih] = photo_layout(w as f32, h as f32);
        let mut page = doc
            .pages_mut()
            .create_page_at_end(PdfPagePaperSize::new_custom(
                PdfPoints::new(612.0),
                PdfPoints::new(792.0),
            ))
            .map_err(|e| format!("No se pudo crear la página: {e}"))?;
        page.objects_mut()
            .create_image_object(
                PdfPoints::new(x),
                PdfPoints::new(y),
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
    let page_count = doc.pages().len() as usize;
    let paths: Vec<PathBuf> = pages
        .iter()
        .map(|&i| dir.join(format!("pagina-{:04}.{ext}", i + 1)))
        .collect();
    let mut unique = std::collections::HashSet::with_capacity(paths.len());
    if paths.iter().any(|path| !unique.insert(path.clone())) {
        return Err("La selección contiene páginas repetidas.".into());
    }
    for (&i, path) in pages.iter().zip(&paths) {
        if i >= page_count {
            return Err(format!("La página {} no existe.", i.saturating_add(1)));
        }
        distinct(input, path)?;
    }
    let mut outputs = Vec::with_capacity(pages.len());
    for (&i, path) in pages.iter().zip(paths) {
        let page = doc
            .pages()
            .get(i as i32)
            .map_err(|e| format!("No se pudo abrir la página {}: {e}", i + 1))?;
        let (w, h) = raster_dimensions(page.width().value, page.height().value, dpi)?;
        let image = page
            .render_with_config(&PdfRenderConfig::new().set_fixed_size(w as i32, h as i32))
            .and_then(|b| b.as_image())
            .map_err(|e| format!("No se pudo convertir la página {}: {e}", i + 1))?;
        if image.width() != w || image.height() != h {
            return Err(format!(
                "No se pudo obtener el tamaño exacto de la página {}.",
                i + 1
            ));
        }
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
    fn photo_geometry_and_raster_dimensions_are_consistent() {
        assert_eq!(photo_layout(1200.0, 600.0), [0.0, 243.0, 612.0, 306.0]);
        assert_eq!(photo_layout(600.0, 1200.0), [108.0, 0.0, 396.0, 792.0]);
        assert_eq!(photo_layout(0.0, 1.0), [0.0; 4]);
        assert_eq!(raster_dimensions(612.0, 792.0, 300).unwrap(), (2550, 3300));
        assert!(raster_dimensions(f32::NAN, 792.0, 300).is_err());
        assert!(raster_dimensions(612.0, 792.0, 0).is_err());
    }

    #[test]
    fn manual_photo_turns_are_per_image_and_wrap() {
        let image = DynamicImage::ImageRgb8(RgbImage::from_pixel(2, 3, Rgb([1, 2, 3])));
        let no_turn = turn_photo(image.clone(), 0);
        let clockwise = turn_photo(image.clone(), 1);
        let counterclockwise = turn_photo(image, -1);
        assert_eq!((no_turn.width(), no_turn.height()), (2, 3));
        assert_eq!((clockwise.width(), clockwise.height()), (3, 2));
        assert_eq!(
            (counterclockwise.width(), counterclockwise.height()),
            (3, 2)
        );
    }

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
        assert!(
            check_editable_doc(&lopdf::Document::load(&input).unwrap())
                .unwrap_err()
                .contains("firmas digitales")
        );
        let prepared = crate::compression::prepare(&input).unwrap();
        for level in crate::compression::Level::ALL {
            let measured = prepared.measurement(level);
            assert_eq!(measured.outcome, crate::compression::Outcome::Protected);
            assert_eq!(prepared.before, measured.after);
        }
        prepared
            .publish(crate::compression::Level::Maximum, &output)
            .unwrap();
        assert_eq!(fs::read(input).unwrap(), fs::read(output).unwrap());
    }
}
