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
    save::pdf_copy(&inputs, &union, |tmp| engine::merge(&inputs, tmp)).unwrap();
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
    let (before, after) = save::pdf_copy(std::slice::from_ref(&input), &output, |tmp| {
        engine::compress(&input, tmp)
    })
    .unwrap();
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
    let (count, thumbs) = engine::inspect(&pdf).unwrap();
    assert_eq!((count, thumbs.len()), (2, 2));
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
#[ignore = "requires PDFium and Tesseract; run with the bundled runtime"]
fn real_ocr_retains_native_text_and_makes_scan_searchable() {
    let _lock = native_ready();
    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("buscar.pdf");
    let given = dir.path().join("escaneo-mixto.pdf");
    let original = include_bytes!("../tests/fixtures/ocr-mixto.pdf");
    fs::write(&given, original).unwrap();
    let report = save::pdf_copy(std::slice::from_ref(&given), &output, |tmp| {
        ocr::run(&given, tmp, "spa")
    })
    .unwrap();
    assert_eq!((report.processed, report.total), (1, 3));
    let extracted = contents(&output);
    assert!(extracted[0].contains("1936"));
    assert!(extracted[1].contains("4729"), "{extracted:?}");
    assert!(extracted[2].contains("8830"));
    let (_, before) = engine::inspect(&given).unwrap();
    let (_, after) = engine::inspect(&output).unwrap();
    assert_eq!(before.len(), 3);
    assert!(
        before
            .iter()
            .zip(&after)
            .all(|(a, b)| (a.width, a.height, &a.rgba) == (b.width, b.height, &b.rgba)),
        "la capa OCR no debe cambiar los píxeles"
    );
    assert_eq!(fs::read(given).unwrap().as_slice(), original);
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
    engine::merge(&[fixture_path.clone(), fixture_path], &input).unwrap();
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
    engine::merge(&[source.clone(), source.clone()], &merged).unwrap();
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
