//! OCR of pages without existing text. Pages containing both text and images are
//! deliberately skipped: adding OCR to those pages could duplicate existing text.
use image::ImageEncoder;
use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use lopdf::{Dictionary, Document, Object, ObjectId, Stream};
use pdfium_render::prelude::PdfRenderConfig;
use std::fs;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

const DPI: f64 = 200.0;
const MAX_PIXELS: f64 = 80_000_000.0;

fn err(context: &str, error: impl std::fmt::Display) -> String {
    format!("{context}: {error}")
}

fn executable() -> Result<PathBuf, String> {
    let configured = std::env::var_os("PLIEGO_TESSERACT");
    let name = if cfg!(windows) {
        "tesseract.exe"
    } else {
        "tesseract"
    };
    if let Some(path) = configured {
        let path = PathBuf::from(path);
        if !path.is_absolute() || !path.is_file() {
            return Err(
                "PLIEGO_TESSERACT debe ser una ruta absoluta a un ejecutable existente".into(),
            );
        }
        return Ok(path);
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let bundled = dir.join("runtime").join(name);
        if bundled.is_file() {
            return Ok(bundled);
        }
    }
    if let Some(paths) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&paths) {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return candidate
                    .canonicalize()
                    .map_err(|e| err("Ruta de Tesseract", e));
            }
        }
    }
    Err("No se encontró Tesseract; configure PLIEGO_TESSERACT o instale el runtime".into())
}

fn configure_runtime(command: &mut Command, program: &Path) -> Result<(), String> {
    // OCR runs in the background. Do not flash a console per page on Windows.
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let Some(runtime) = program.parent() else {
        return Ok(());
    };
    let data = std::env::var_os("PLIEGO_TESSDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| runtime.join("tessdata"));
    if data.is_dir() {
        command.arg("--tessdata-dir").arg(data);
    }
    #[cfg(target_os = "linux")]
    if runtime.join("lib/libtesseract.so.5.5").is_file() {
        let mut dirs = vec![runtime.join("lib")];
        if let Some(old) = std::env::var_os("LD_LIBRARY_PATH") {
            dirs.extend(std::env::split_paths(&old).filter(|p| !p.as_os_str().is_empty()));
        }
        command.env(
            "LD_LIBRARY_PATH",
            std::env::join_paths(dirs).map_err(|e| err("Ruta de bibliotecas OCR", e))?,
        );
    }
    Ok(())
}

pub fn available_languages() -> Result<Vec<String>, String> {
    let program = executable()?;
    let mut cmd = Command::new(&program);
    configure_runtime(&mut cmd, &program)?;
    let output = cmd
        .arg("--list-langs")
        .output()
        .map_err(|e| err("No se pudo ejecutar Tesseract", e))?;
    if !output.status.success() {
        return Err(err(
            "No se pudieron verificar los idiomas OCR",
            String::from_utf8_lossy(&output.stderr),
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::trim)
        .filter(|l| matches!(*l, "spa" | "eng"))
        .map(str::to_owned)
        .collect())
}

// Find a page-tree inheritable attribute, rejecting broken/cyclic trees.
fn inherited(doc: &Document, page: ObjectId, key: &[u8]) -> Result<Option<Object>, String> {
    let mut current = page;
    let mut seen = std::collections::HashSet::new();
    loop {
        if !seen.insert(current) {
            return Err("Árbol de páginas cíclico".into());
        }
        let dict = doc
            .get_dictionary(current)
            .map_err(|e| err("Árbol de páginas", e))?;
        if let Ok(value) = dict.get(key) {
            return Ok(Some(value.clone()));
        }
        match dict.get(b"Parent") {
            Ok(p) => current = p.as_reference().map_err(|e| err("Parent inválido", e))?,
            Err(_) => return Ok(None),
        }
    }
}

fn resolve<'a>(doc: &'a Document, obj: &'a Object) -> Result<&'a Object, String> {
    doc.dereference(obj)
        .map(|(_, o)| o)
        .map_err(|e| err("Referencia PDF inválida", e))
}

fn page_box(doc: &Document, page: ObjectId, key: &[u8]) -> Result<Option<[f64; 4]>, String> {
    let Some(obj) = inherited(doc, page, key)? else {
        return Ok(None);
    };
    let arr = resolve(doc, &obj)?
        .as_array()
        .map_err(|e| err("Caja de página inválida", e))?;
    if arr.len() != 4 {
        return Err("Caja de página inválida".into());
    }
    let mut v = [0.0; 4];
    for (i, n) in arr.iter().enumerate() {
        v[i] = resolve(doc, n)?
            .as_float_f64()
            .map_err(|e| err("Caja de página inválida", e))?;
        if !v[i].is_finite() {
            return Err("Caja de página no finita".into());
        }
    }
    Ok(Some(v))
}

fn geometry(doc: &Document, page: ObjectId) -> Result<(f64, f64), String> {
    let media = page_box(doc, page, b"MediaBox")?.ok_or("Falta MediaBox")?;
    if let Some(crop) = page_box(doc, page, b"CropBox")?
        && crop != media
    {
        return Err("OCR no admite páginas recortadas".into());
    }
    if let Some(rotation) = inherited(doc, page, b"Rotate")?
        && resolve(doc, &rotation)?
            .as_i64()
            .map_err(|e| err("Rotación inválida", e))?
            .rem_euclid(360)
            != 0
    {
        return Err("OCR no admite páginas giradas".into());
    }
    // PDFium's effective user unit or nonzero box origin would need a transform.
    if let Ok(unit) = doc
        .get_dictionary(page)
        .map_err(|e| err("Página", e))?
        .get(b"UserUnit")
        && (resolve(doc, unit)?
            .as_float_f64()
            .map_err(|e| err("UserUnit inválido", e))?
            - 1.0)
            .abs()
            > 0.00001
    {
        return Err("OCR no admite UserUnit distinto de 1".into());
    }
    let (w, h) = (media[2] - media[0], media[3] - media[1]);
    if media[0] != 0.0
        || media[1] != 0.0
        || w <= 0.0
        || h <= 0.0
        || w * h * (DPI / 72.0).powi(2) > MAX_PIXELS
    {
        return Err("Tamaño u origen de página no admitido para OCR".into());
    }
    Ok((w, h))
}

fn dict_value(doc: &Document, obj: &Object) -> Result<Dictionary, String> {
    Ok(resolve(doc, obj)?
        .as_dict()
        .map_err(|e| err("Recursos PDF inválidos", e))?
        .clone())
}

fn add_overlay(
    doc: &mut Document,
    page: ObjectId,
    mut overlay: Document,
    w: f64,
    h: f64,
) -> Result<(), String> {
    let start = doc.max_id.checked_add(1).ok_or("Demasiados objetos PDF")?;
    overlay.renumber_objects_with(start);
    let overlay_page = *overlay
        .get_pages()
        .values()
        .next()
        .ok_or("Tesseract devolvió un PDF vacío")?;
    if overlay.get_pages().len() != 1 {
        return Err("Tesseract devolvió más de una página".into());
    }
    let obox = page_box(&overlay, overlay_page, b"MediaBox")?.ok_or("Falta MediaBox de OCR")?;
    let ow = obox[2] - obox[0];
    let oh = obox[3] - obox[1];
    if obox[0] != 0.0 || obox[1] != 0.0 || ow <= 0.0 || oh <= 0.0 {
        return Err("Geometría OCR inválida".into());
    }
    let resources = inherited(&overlay, overlay_page, b"Resources")?
        .unwrap_or(Object::Dictionary(Dictionary::new()));
    let content = overlay
        .get_page_content_with_limit(overlay_page, 64 * 1024 * 1024)
        .map_err(|e| err("Capa OCR ilegible", e))?;
    let mut form = Dictionary::new();
    form.set("Type", Object::Name(b"XObject".to_vec()));
    form.set("Subtype", Object::Name(b"Form".to_vec()));
    form.set("FormType", 1);
    form.set(
        "BBox",
        vec![0.into(), 0.into(), Object::Real(ow), Object::Real(oh)],
    );
    form.set("Resources", resources);
    for (id, obj) in overlay.objects {
        doc.objects.insert(id, obj);
    }
    doc.max_id = doc.objects.keys().map(|id| id.0).max().unwrap_or(0);
    let form_id = doc.add_object(Stream::new(form, content));
    let mut res = match inherited(doc, page, b"Resources")? {
        Some(obj) => dict_value(doc, &obj)?,
        None => Dictionary::new(),
    };
    let mut xobjects = match res.get(b"XObject") {
        Ok(obj) => dict_value(doc, obj)?,
        Err(_) => Dictionary::new(),
    };
    let mut n = 0usize;
    let name = loop {
        let candidate = format!("PliegoOCR{n}");
        if xobjects.get(candidate.as_bytes()).is_err() {
            break candidate;
        }
        n += 1;
    };
    xobjects.set(name.as_str(), Object::Reference(form_id));
    res.set("XObject", Object::Dictionary(xobjects));
    // Isolate existing page graphics state so its CTM/clip does not affect OCR.
    let prefix = doc.add_object(Stream::new(Dictionary::new(), b"q\n".to_vec()));
    let suffix = doc.add_object(Stream::new(
        Dictionary::new(),
        format!(
            "\nQ\nq\n{:.9} 0 0 {:.9} 0 0 cm\n/{} Do\nQ\n",
            w / ow,
            h / oh,
            name
        )
        .into_bytes(),
    ));
    let old = doc
        .get_dictionary(page)
        .map_err(|e| err("Página", e))?
        .get(b"Contents")
        .ok()
        .cloned();
    let old_contents = match old {
        Some(o) => match resolve(doc, &o)? {
            Object::Array(a) => a.clone(),
            Object::Stream(_) => vec![o],
            _ => return Err("Contents de página inválido".into()),
        },
        None => Vec::new(),
    };
    let page_dict = doc.get_dictionary_mut(page).map_err(|e| err("Página", e))?;
    let mut contents = vec![Object::Reference(prefix)];
    contents.extend(old_contents);
    contents.push(Object::Reference(suffix));
    page_dict.set("Resources", Object::Dictionary(res));
    page_dict.set("Contents", Object::Array(contents));
    Ok(())
}

struct OcrSession {
    _temp: tempfile::TempDir,
    image_path: PathBuf,
    layer_path: PathBuf,
    command: Command,
}

impl OcrSession {
    fn new(language: &str) -> Result<Self, String> {
        let temp = tempfile::tempdir().map_err(|e| err("Directorio temporal OCR", e))?;
        let image_path = temp.path().join("page.png");
        let base = temp.path().join("layer");
        let layer_path = base.with_extension("pdf");
        let program = executable()?;
        let mut command = Command::new(&program);
        command.arg(&image_path).arg(&base).args([
            "-l",
            language,
            "--dpi",
            "200",
            "-c",
            "textonly_pdf=1",
            "-c",
            "tessedit_create_pdf=1",
        ]);
        configure_runtime(&mut command, &program)?;
        Ok(Self {
            _temp: temp,
            image_path,
            layer_path,
            command,
        })
    }

    fn recognize(&mut self, image: &image::DynamicImage, page: usize) -> Result<Document, String> {
        // This PNG is temporary. Use a fixed filter to avoid searching for the best
        // filter on every row, without changing the pixels Tesseract sees.
        let save_image = || -> image::ImageResult<()> {
            let mut writer = BufWriter::new(fs::File::create(&self.image_path)?);
            PngEncoder::new_with_quality(&mut writer, CompressionType::Fast, FilterType::Sub)
                .write_image(
                    image.as_bytes(),
                    image.width(),
                    image.height(),
                    image.color().into(),
                )?;
            writer.flush()?;
            Ok(())
        };
        save_image().map_err(|e| err("Guardar imagen OCR", e))?;
        let output = self
            .command
            .output()
            .map_err(|e| err("No se pudo ejecutar Tesseract", e))?;
        if !output.status.success() {
            return Err(format!(
                "Tesseract falló en página {page}: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }
        let layer = Document::load(&self.layer_path).map_err(|e| err("PDF de Tesseract", e))?;
        fs::remove_file(&self.layer_path).map_err(|e| err("Retirar capa OCR temporal", e))?;
        Ok(layer)
    }
}

#[derive(Debug)]
pub struct Report {
    pub processed: usize,
    pub total: usize,
    /// 1-based pages where existing text was detected and OCR was skipped.
    pub omitted: Vec<usize>,
}

/// Add an invisible searchable text layer and report processed and total pages.
/// Existing text pages, including pages mixing text and images, are skipped.
#[cfg(test)]
pub fn run(input: &Path, out: &Path, language: &str) -> Result<Report, String> {
    run_with_progress(input, out, language, |_, _| {})
}

/// Announce each page before inspecting it: (1-based page index, total pages).
pub fn run_with_progress(
    input: &Path,
    out: &Path,
    language: &str,
    mut progress: impl FnMut(usize, usize),
) -> Result<Report, String> {
    if !matches!(language, "spa" | "eng" | "spa+eng") {
        return Err("Idioma OCR no admitido".into());
    }
    let input_path = input
        .canonicalize()
        .map_err(|e| err("Archivo de entrada", e))?;
    if let Ok(output_path) = out.canonicalize() {
        if output_path == input_path {
            return Err("La salida no puede ser el archivo original".into());
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let a = std::fs::metadata(&input_path).map_err(|e| err("Entrada", e))?;
            let b = std::fs::metadata(&output_path).map_err(|e| err("Salida", e))?;
            if a.dev() == b.dev() && a.ino() == b.ino() {
                return Err("La salida no puede ser el archivo original".into());
            }
        }
    }
    let mut doc = Document::load(&input_path).map_err(|e| err("No se pudo abrir el PDF", e))?;
    // A PDF opened with an empty password can already have lost /Encrypt.
    if doc.was_encrypted() || doc.trailer.has(b"Encrypt") {
        return Err("OCR no admite PDF cifrados".into());
    }
    // Reject signature dictionaries and signature fields, including empty fields.
    for obj in doc.objects.values() {
        if let Ok(d) = obj.as_dict()
            && (d.get(b"ByteRange").is_ok()
                || d.get(b"Type").ok().and_then(|v| v.as_name().ok()) == Some(b"Sig")
                || d.get(b"FT").ok().and_then(|v| v.as_name().ok()) == Some(b"Sig"))
        {
            return Err("OCR no admite PDF firmados o con campos de firma".into());
        }
    }
    let pdfium = crate::engine::pdfium()?;
    let pdf = pdfium
        .load_pdf_from_file(&input_path, None)
        .map_err(|e| err("PDFium no pudo abrir el PDF", e))?;
    if !pdf.signatures().is_empty() {
        return Err("OCR no admite PDF firmados".into());
    }
    let pages = doc.get_pages();
    if pages.len() != pdf.pages().len() as usize {
        return Err("Cantidad de páginas inconsistente".into());
    }
    let mut count = 0;
    let mut omitted = Vec::new();
    let total = pages.len();
    let mut session = None;
    for (i, &page_id) in pages.values().enumerate() {
        progress(i + 1, total);
        let page = pdf
            .pages()
            .get(i.try_into().map_err(|_| "Demasiadas páginas")?)
            .map_err(|e| err("Página PDF", e))?;
        let text = page
            .text()
            .map_err(|e| err("No se pudo comprobar el texto existente", e))?
            .all();
        if text.chars().any(|c| !c.is_whitespace() && !c.is_control()) {
            omitted.push(i + 1);
            continue;
        }
        let (w, h) = geometry(&doc, page_id).map_err(|e| format!("Página {}: {e}", i + 1))?;
        let width = (w * DPI / 72.0).round() as i32;
        let height = (h * DPI / 72.0).round() as i32;
        if width < 1 || height < 1 {
            return Err(format!("Página {} demasiado pequeña", i + 1));
        }
        let image = page
            .render_with_config(&PdfRenderConfig::new().set_target_size(width, height))
            .map_err(|e| err("Render OCR", e))?
            .as_image()
            .map_err(|e| err("Imagen OCR", e))?;
        let session = match &mut session {
            Some(existing) => existing,
            None => session.insert(OcrSession::new(language)?),
        };
        let layer = session.recognize(&image, i + 1)?;
        add_overlay(&mut doc, page_id, layer, w, h)?;
        count += 1;
    }
    if count == 0 {
        std::fs::copy(&input_path, out)
            .map_err(|e| err("No se pudo copiar el PDF sin cambios", e))?;
    } else {
        doc.save(out)
            .map_err(|e| err("No se pudo guardar el PDF OCR", e))?;
    }
    Ok(Report {
        processed: count,
        total,
        omitted,
    })
}

/// Search the saved PDF's local searchable text. Results are 1-based.
pub fn search_saved(path: &Path, query: &str) -> Result<Vec<usize>, String> {
    let needle = query.trim().to_lowercase();
    if needle.is_empty() {
        return Ok(Vec::new());
    }
    let pdfium = crate::engine::pdfium()?;
    let pdf = pdfium
        .load_pdf_from_file(path, None)
        .map_err(|e| err("PDFium no pudo abrir el PDF guardado", e))?;
    let mut matches = Vec::new();
    for (index, page) in pdf.pages().iter().enumerate() {
        let text = page
            .text()
            .map_err(|e| err("No se pudo leer el texto del PDF guardado", e))?
            .all();
        if text.to_lowercase().contains(&needle) {
            matches.push(index + 1);
        }
    }
    Ok(matches)
}

#[cfg(test)]
mod tests {
    use super::*;
    use lopdf::dictionary;

    fn page() -> (Document, ObjectId) {
        let mut doc = Document::with_version("1.7");
        let parent = doc.add_object(
            dictionary! { "MediaBox" => vec![0.into(), 0.into(), 432.into(), 612.into()] },
        );
        let page = doc.add_object(dictionary! { "Parent" => parent });
        (doc, page)
    }

    #[test]
    fn geometry_rejects_rotation_and_crop() {
        let (mut doc, page) = page();
        assert_eq!(geometry(&doc, page).unwrap(), (432.0, 612.0));
        doc.get_dictionary_mut(page).unwrap().set("Rotate", 90);
        assert!(geometry(&doc, page).unwrap_err().contains("giradas"));
        doc.get_dictionary_mut(page).unwrap().set("Rotate", 0);
        doc.get_dictionary_mut(page)
            .unwrap()
            .set("CropBox", vec![0.into(), 0.into(), 400.into(), 612.into()]);
        assert!(geometry(&doc, page).unwrap_err().contains("recortadas"));
    }

    #[test]
    fn empty_search_does_not_open_a_pdf() {
        assert_eq!(search_saved(Path::new("missing.pdf"), " \t\n").unwrap(), []);
    }

    #[test]
    #[ignore = "requires PDFium; run with the bundled runtime"]
    fn local_search_is_case_insensitive_and_returns_one_based_pages() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("search.pdf");
        let mut doc = Document::with_version("1.5");
        let tree = doc.new_object_id();
        let font = doc.add_object(lopdf::dictionary! {
            "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica"
        });
        let mut kids = Vec::new();
        for label in ["Primera", "Texto Local"] {
            let content = doc.add_object(Stream::new(
                Dictionary::new(),
                format!("BT /F1 18 Tf 20 40 Td ({label}) Tj ET").into_bytes(),
            ));
            let page = doc.add_object(lopdf::dictionary! {
                "Type" => "Page", "Parent" => tree,
                "MediaBox" => vec![0.into(), 0.into(), 320.into(), 160.into()],
                "Resources" => lopdf::dictionary! {"Font" => lopdf::dictionary! {"F1" => font}},
                "Contents" => content,
            });
            kids.push(Object::Reference(page));
        }
        doc.objects.insert(
            tree,
            Object::Dictionary(lopdf::dictionary! {
                "Type" => "Pages", "Count" => kids.len() as i64, "Kids" => kids
            }),
        );
        let catalog = doc.add_object(lopdf::dictionary! {"Type" => "Catalog", "Pages" => tree});
        doc.trailer.set("Root", catalog);
        doc.save(&path).unwrap();

        assert_eq!(search_saved(&path, "tEXtO lOcAl").unwrap(), [2]);
        assert_eq!(search_saved(&path, "primera").unwrap(), [1]);
    }

    #[test]
    #[ignore = "requires PDFium and Tesseract; run with the bundled runtime"]
    fn progress_and_omissions_cover_existing_and_mixed_text_pages() {
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("ocr-mixto.pdf");
        let output = dir.path().join("ocr-buscable.pdf");
        fs::write(&input, include_bytes!("../tests/fixtures/ocr-mixto.pdf")).unwrap();
        let mut progress = Vec::new();
        let report = run_with_progress(&input, &output, "spa", |page, total| {
            progress.push((page, total));
        })
        .unwrap();
        assert_eq!((report.processed, report.total), (1, 3));
        assert_eq!(report.omitted, [1, 3]);
        assert_eq!(progress, [(1, 3), (2, 3), (3, 3)]);
        assert_eq!(search_saved(&output, "4729").unwrap(), [2]);
        assert_eq!(search_saved(&output, "NO EXISTE").unwrap(), []);
    }

    #[test]
    #[ignore = "requires PDFium; run with the bundled runtime"]
    fn progress_announces_the_page_before_its_geometry_can_fail() {
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("ocr-rotado.pdf");
        let output = dir.path().join("copia.pdf");
        let mut doc =
            Document::load_mem(include_bytes!("../tests/fixtures/ocr-mixto.pdf")).unwrap();
        let second = doc.get_pages()[&2];
        doc.get_dictionary_mut(second).unwrap().set("Rotate", 90);
        doc.save(&input).unwrap();
        let mut progress = Vec::new();
        let err = run_with_progress(&input, &output, "spa", |page, total| {
            progress.push((page, total));
        })
        .unwrap_err();
        assert!(err.contains("Página 2") && err.contains("giradas"), "{err}");
        assert_eq!(progress, [(1, 3), (2, 3)]);
        assert!(!output.exists());
    }

    #[test]
    fn invalid_language_is_rejected_before_io() {
        assert!(
            run(Path::new("missing"), Path::new("out"), "spa+foo")
                .unwrap_err()
                .contains("Idioma")
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn ocr_child_prefers_packaged_libraries() {
        let temp = tempfile::tempdir().unwrap();
        let folder = temp.path().join("runtime");
        std::fs::create_dir_all(folder.join("lib")).unwrap();
        std::fs::write(folder.join("lib/libtesseract.so.5.5"), []).unwrap();
        let program = folder.join("tesseract");
        let mut child = Command::new(&program);
        configure_runtime(&mut child, &program).unwrap();
        let loading = child
            .get_envs()
            .find(|(key, _)| *key == "LD_LIBRARY_PATH")
            .and_then(|(_, path)| path)
            .unwrap();
        assert_eq!(
            std::env::split_paths(loading).next(),
            Some(folder.join("lib"))
        );
    }
}
