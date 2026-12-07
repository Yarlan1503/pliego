use super::{
    PagePreview, check_editable_doc, distinct, inspect_document, open_pdf, pdfium, write_pdf,
};
use pdfium_render::prelude::{PdfDocument, Pdfium};
use sha2::{Digest, Sha256};
use std::{
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
};

pub type PageDigest = [u8; 32];

fn reviewed_bytes(
    path: &Path,
    expected: Option<PageDigest>,
) -> Result<(Vec<u8>, PageDigest), String> {
    let bytes = fs::read(path).map_err(|e| format!("No se pudo leer {}: {e}", path.display()))?;
    let digest = Sha256::digest(&bytes).into();
    if expected.is_some_and(|before| before != digest) {
        return Err(format!(
            "Cambió el contenido de «{}». Vuelve a abrirlo para revisar sus páginas.",
            path.display()
        ));
    }
    let parsed = lopdf::Document::load_mem(&bytes)
        .map_err(|e| format!("No se pudo analizar {}: {e}", path.display()))?;
    check_editable_doc(&parsed)?;
    Ok((bytes, digest))
}

pub fn inspect_transfer(path: &Path) -> Result<(Vec<PagePreview>, PageDigest), String> {
    let (bytes, digest) = reviewed_bytes(path, None)?;
    let p = pdfium()?;
    let doc = p
        .load_pdf_from_byte_vec(bytes, None)
        .map_err(|e| format!("No se pudo abrir {}: {e}", path.display()))?;
    let pages = inspect_document(&doc)?;
    if pages.is_empty() {
        return Err("El PDF no contiene páginas.".into());
    }
    Ok((pages, digest))
}

pub fn transfer_page_detail(
    path: &Path,
    digest: PageDigest,
    index: usize,
) -> Result<super::Thumb, String> {
    let (bytes, _) = reviewed_bytes(path, Some(digest))?;
    super::page_detail_from_bytes(&bytes, index)
}

// Analyze and import the same bytes that were reviewed, even if a path changes.
fn checked_source<'a>(
    p: &'a Pdfium,
    path: &Path,
    expected: usize,
    digest: Option<PageDigest>,
) -> Result<PdfDocument<'a>, String> {
    let (bytes, _) = reviewed_bytes(path, digest)?;
    let doc = p
        .load_pdf_from_byte_vec(bytes, None)
        .map_err(|e| format!("No se pudo abrir {}: {e}", path.display()))?;
    let count = doc.pages().len() as usize;
    if count == 0 || count != expected {
        return Err(format!(
            "Cambió el número de páginas de «{}»: se esperaban {expected} y se encontraron {count}. Vuelve a cargar el PDF.",
            path.display()
        ));
    }
    Ok(doc)
}

fn save_verified(
    p: &Pdfium,
    doc: &PdfDocument<'_>,
    stage: &Path,
    expected: usize,
) -> Result<(), String> {
    write_pdf(doc, stage).map_err(|e| format!("No se pudo guardar el PDF: {e}"))?;
    let reopened = open_pdf(p, stage)?;
    if reopened.pages().len() as usize != expected {
        return Err("No se pudo verificar el número de páginas de la copia.".into());
    }
    Ok(())
}

/// Writes only to the caller's private `save::pdf_copy` staging path.
pub fn combine_pages(
    inputs: &[PathBuf; 2],
    expected_counts: [usize; 2],
    digests: [Option<PageDigest>; 2],
    recipe: &[(usize, usize)],
    out: &Path,
) -> Result<(), String> {
    if recipe.is_empty() || recipe.len() > i32::MAX as usize {
        return Err("La cantidad de páginas de salida no es válida.".into());
    }
    for path in inputs {
        distinct(path, out)?;
    }
    let p = pdfium()?;
    let sources = [
        checked_source(&p, &inputs[0], expected_counts[0], digests[0])?,
        checked_source(&p, &inputs[1], expected_counts[1], digests[1])?,
    ];
    if recipe.iter().any(|&(slot, index)| {
        !expected_counts
            .get(slot)
            .is_some_and(|&count| index < count)
    }) {
        return Err("La selección contiene una fuente o página que no existe.".into());
    }
    let mut result = p
        .create_new_pdf()
        .map_err(|e| format!("No se pudo crear el PDF: {e}"))?;
    for run in recipe.chunk_by(|a, b| a.0 == b.0) {
        let mut selection = String::new();
        for &(_, index) in run {
            if !selection.is_empty() {
                selection.push(',');
            }
            write!(selection, "{}", index + 1).expect("writing to String cannot fail");
        }
        let end = result.pages().len();
        result
            .pages_mut()
            .copy_pages_from_document(&sources[run[0].0], &selection, end)
            .map_err(|e| format!("No se pudieron copiar las páginas: {e}"))?;
    }
    save_verified(&p, &result, out, recipe.len())
}

pub fn extract_pages(
    input: &Path,
    count: usize,
    digest: PageDigest,
    indexes: &[usize],
    out: &Path,
) -> Result<(), String> {
    distinct(input, out)?;
    if indexes.is_empty() || indexes.iter().any(|&index| index >= count) {
        return Err("La selección de páginas no es válida.".into());
    }
    let p = pdfium()?;
    let source = checked_source(&p, input, count, Some(digest))?;
    let mut result = p
        .create_new_pdf()
        .map_err(|e| format!("No se pudo crear la copia: {e}"))?;
    let selection = indexes
        .iter()
        .map(|i| (i + 1).to_string())
        .collect::<Vec<_>>()
        .join(",");
    result
        .pages_mut()
        .copy_pages_from_document(&source, &selection, 0)
        .map_err(|e| format!("No se pudieron copiar las páginas: {e}"))?;
    save_verified(&p, &result, out, indexes.len())
}

/// Writes parts into the private directory prepared by `save::folder`.
pub fn split_every(
    input: &Path,
    expected_count: usize,
    digest: Option<PageDigest>,
    chunk: usize,
    out_dir: &Path,
) -> Result<usize, String> {
    if chunk == 0 {
        return Err("El bloque debe contener al menos una página.".into());
    }
    if !out_dir.is_dir() {
        return Err("La carpeta temporal de destino no existe.".into());
    }
    let p = pdfium()?;
    let source = checked_source(&p, input, expected_count, digest)?;
    let parts = expected_count.div_ceil(chunk);
    let width = parts.to_string().len().max(3);
    let inputs = [input.to_path_buf()];
    for (i, start) in (0..expected_count).step_by(chunk).enumerate() {
        let end = expected_count.min(start.saturating_add(chunk));
        let out = out_dir.join(format!("parte-{:0width$}.pdf", i + 1));
        crate::save::pdf_copy(&inputs, &out, |stage| {
            let mut part = p
                .create_new_pdf()
                .map_err(|e| format!("No se pudo crear la parte: {e}"))?;
            part.pages_mut()
                .copy_page_range_from_document(&source, start as i32..=(end - 1) as i32, 0)
                .map_err(|e| format!("No se pudo copiar el bloque: {e}"))?;
            save_verified(&p, &part, stage, end - start)
        })?;
    }
    Ok(parts)
}

#[cfg(test)]
mod tests {
    use crate::engine::{combine_pages, open_pdf, pdfium, rotation_value, split_every};
    use lopdf::{Document, Object, Stream, dictionary};
    use pdfium_render::prelude::PdfRect;
    use std::hash::{DefaultHasher, Hash, Hasher};
    use std::{fs, path::Path};

    #[test]
    #[ignore = "requires the bundled PDFium runtime"]
    fn interactive_pdf_can_be_reviewed_and_processed_as_a_copy() {
        use crate::engine::{PageSpec, arrange, extract_pages, inspect_transfer, merge};
        let dir = tempfile::tempdir().unwrap();
        let inputs = [
            dir.path().join("interactive.pdf"),
            dir.path().join("other.pdf"),
        ];
        fixture(&inputs[0], "A", 2);
        fixture(&inputs[1], "B", 2);
        let mut pdf = Document::load(&inputs[0]).unwrap();
        let page = pdf.get_pages()[&1];
        let link = pdf.add_object(dictionary! {
            "Type" => "Annot", "Subtype" => "Link",
            "Rect" => vec![10.into(), 20.into(), 80.into(), 40.into()],
            "A" => dictionary! {"S" => "URI", "URI" => Object::string_literal("https://example.invalid/")},
        });
        let widget = pdf.add_object(dictionary! {
            "Type" => "Annot", "Subtype" => "Widget", "FT" => "Tx",
            "T" => Object::string_literal("Campo de prueba"), "P" => page,
            "Rect" => vec![20.into(), 45.into(), 90.into(), 60.into()],
        });
        pdf.get_dictionary_mut(page).unwrap().set(
            "Annots",
            vec![Object::Reference(link), Object::Reference(widget)],
        );
        pdf.catalog_mut().unwrap().set(
            "AcroForm",
            dictionary! {"Fields" => vec![Object::Reference(widget)]},
        );
        pdf.save(&inputs[0]).unwrap();
        let original = fs::read(&inputs[0]).unwrap();
        let (pages, digest) = inspect_transfer(&inputs[0])
            .expect("un enlace y un formulario no deben bloquear la apertura");
        assert_eq!(pages.len(), 2);
        let out = dir.path().join("extracted.pdf");
        extract_pages(&inputs[0], 2, digest, &[0], &out).unwrap();
        assert_pages(&out, &[("A", 0)]);
        let out = dir.path().join("combined.pdf");
        combine_pages(
            &inputs,
            [2, 2],
            [Some(digest), None],
            &[(1, 0), (0, 0)],
            &out,
        )
        .unwrap();
        assert_pages(&out, &[("B", 0), ("A", 0)]);
        let out = dir.path().join("merged.pdf");
        merge(&inputs, &[2, 2], &out).unwrap();
        assert_pages(&out, &[("A", 0), ("A", 1), ("B", 0), ("B", 1)]);
        let out = dir.path().join("arranged.pdf");
        arrange(
            &inputs[0],
            &[
                PageSpec { index: 1, turns: 0 },
                PageSpec { index: 0, turns: 0 },
            ],
            &out,
        )
        .unwrap();
        assert_pages(&out, &[("A", 1), ("A", 0)]);
        let out = dir.path().join("parts");
        assert_eq!(
            crate::save::folder(&out, |stage| split_every(
                &inputs[0],
                2,
                Some(digest),
                1,
                stage
            ))
            .unwrap(),
            2
        );
        assert_pages(&out.join("parte-001.pdf"), &[("A", 0)]);
        assert_pages(&out.join("parte-002.pdf"), &[("A", 1)]);
        assert_eq!(fs::read(&inputs[0]).unwrap(), original);
    }

    fn fixture(path: &Path, prefix: &str, n: usize) {
        let mut doc = Document::with_version("1.5");
        let tree = doc.new_object_id();
        let font = doc
            .add_object(dictionary! {"Type"=>"Font", "Subtype"=>"Type1", "BaseFont"=>"Helvetica"});
        let mut kids = Vec::new();
        for i in 0..n as i32 {
            let stream = doc.add_object(Stream::new(
                dictionary! {},
                format!("BT /F1 12 Tf 25 65 Td ({prefix}{i}) Tj ET").into_bytes(),
            ));
            let page = doc.add_object(dictionary! {
                "Type"=>"Page", "Parent"=>tree, "MediaBox"=>vec![0.into(),0.into(),(320+i).into(),180.into()],
                "CropBox"=>vec![5.into(),6.into(),(300+i).into(),150.into()],
                "Resources"=>dictionary!{"Font"=>dictionary!{"F1"=>font}}, "Contents"=>stream, "Rotate"=>(i%4)*90,
            });
            kids.push(Object::Reference(page));
        }
        doc.objects.insert(
            tree,
            dictionary! {"Type"=>"Pages", "Count"=>n as i64, "Kids"=>kids}.into(),
        );
        let root = doc.add_object(dictionary! {"Type"=>"Catalog", "Pages"=>tree});
        doc.trailer.set("Root", root);
        doc.save(path).unwrap();
    }

    fn assert_pages(path: &Path, expected: &[(&str, i32)]) {
        let p = pdfium().unwrap();
        let doc = open_pdf(&p, path).unwrap();
        assert_eq!(doc.pages().len() as usize, expected.len());
        for (page, &(prefix, i)) in doc.pages().iter().zip(expected) {
            assert_eq!(page.text().unwrap().all().trim(), format!("{prefix}{i}"));
            assert_eq!(rotation_value(page.rotation().unwrap()), i % 4);
            let media = page.boundaries().media().unwrap().bounds;
            let crop = page.boundaries().crop().unwrap().bounds;
            let coordinates = |r: PdfRect| {
                (
                    r.left().value,
                    r.bottom().value,
                    r.right().value,
                    r.top().value,
                )
            };
            assert_eq!(coordinates(media), (0., 0., (320 + i) as f32, 180.));
            assert_eq!(coordinates(crop), (5., 6., (300 + i) as f32, 150.));
        }
    }

    fn hash(path: &Path) -> u64 {
        let mut hash = DefaultHasher::new();
        fs::read(path).unwrap().hash(&mut hash);
        hash.finish()
    }

    #[test]
    #[ignore = "requiere PDFium real"]
    fn reviewed_transfer_rejects_an_edit_even_if_counts_match() {
        use crate::engine::{extract_pages, inspect_transfer, transfer_page_detail};
        let tmp = tempfile::tempdir().unwrap();
        let source = tmp.path().join("source.pdf");
        let other = tmp.path().join("donor.pdf");
        let output = tmp.path().join("output.pdf");
        fixture(&source, "UNO", 2);
        fixture(&other, "DOS", 2);
        let (_, source_digest) = inspect_transfer(&source).unwrap();
        let (_, donor_digest) = inspect_transfer(&other).unwrap();
        assert!(transfer_page_detail(&source, source_digest, 0).is_ok());
        let size = fs::metadata(&source).unwrap().len();
        fixture(&source, "NEW", 2);
        assert_eq!(fs::metadata(&source).unwrap().len(), size);
        assert!(
            matches!(transfer_page_detail(&source, source_digest, 0), Err(error) if error.contains("Cambió el contenido"))
        );
        assert!(
            extract_pages(&source, 2, source_digest, &[0], &output)
                .unwrap_err()
                .contains("Cambió el contenido")
        );
        assert!(
            combine_pages(
                &[source.clone(), other],
                [2, 2],
                [Some(source_digest), Some(donor_digest)],
                &[(0, 0), (1, 0)],
                &output
            )
            .unwrap_err()
            .contains("Cambió el contenido")
        );
        assert!(
            split_every(&source, 2, Some(source_digest), 1, tmp.path())
                .unwrap_err()
                .contains("Cambió el contenido")
        );
        assert!(!output.exists() && !tmp.path().join("parte-001.pdf").exists());
    }

    #[test]
    #[ignore = "requires PDFium"]
    fn real_page_transfers_preserve_content_geometry_and_originals() {
        let dir = tempfile::tempdir().unwrap();
        let inputs = [dir.path().join("base.pdf"), dir.path().join("donante.pdf")];
        fixture(&inputs[0], "A", 5);
        fixture(&inputs[1], "B", 3);
        let before = inputs.each_ref().map(|p| hash(p));
        let out = dir.path().join("combinado.pdf");
        crate::save::pdf_copy(&inputs, &out, |stage| {
            combine_pages(
                &inputs,
                [5, 3],
                [None; 2],
                &[(0, 0), (1, 2), (1, 0), (1, 0), (0, 1), (0, 2), (1, 2)],
                stage,
            )
        })
        .unwrap();
        assert_pages(
            &out,
            &[
                ("A", 0),
                ("B", 2),
                ("B", 0),
                ("B", 0),
                ("A", 1),
                ("A", 2),
                ("B", 2),
            ],
        );
        let folder = dir.path().join("partes");
        let parts =
            crate::save::folder(&folder, |stage| split_every(&inputs[0], 5, None, 2, stage))
                .unwrap();
        assert_eq!(parts, 3);
        assert_pages(&folder.join("parte-001.pdf"), &[("A", 0), ("A", 1)]);
        assert_pages(&folder.join("parte-002.pdf"), &[("A", 2), ("A", 3)]);
        assert_pages(&folder.join("parte-003.pdf"), &[("A", 4)]);
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 3);
        assert_eq!(before, inputs.each_ref().map(|p| hash(p)));
    }

    #[test]
    #[ignore = "requires PDFium"]
    fn real_page_transfers_reject_stale_counts_and_occupied_names() {
        let dir = tempfile::tempdir().unwrap();
        let inputs = [dir.path().join("a.pdf"), dir.path().join("b.pdf")];
        for p in &inputs {
            fixture(p, "X", 2);
        }
        let out = dir.path().join("new.pdf");
        for counts in [[1, 2], [2, 1]] {
            assert!(
                combine_pages(&inputs, counts, [None; 2], &[(0, 0)], &out)
                    .unwrap_err()
                    .contains("número de páginas")
            );
            assert!(!out.exists());
        }
        for recipe in [&[][..], &[(2, 0)][..], &[(0, 2)][..]] {
            assert!(combine_pages(&inputs, [2, 2], [None; 2], recipe, &out).is_err());
            assert!(!out.exists());
        }
        assert!(combine_pages(&inputs, [2, 2], [None; 2], &[(0, 0)], &inputs[1]).is_err());
        let folder = dir.path().join("parts");
        assert!(crate::save::folder(&folder, |s| split_every(&inputs[0], 1, None, 1, s)).is_err());
        assert!(crate::save::folder(&folder, |s| split_every(&inputs[0], 2, None, 0, s)).is_err());
        assert!(!folder.exists());
        let occupied = dir.path().join("parte-001.pdf");
        fs::write(&occupied, b"existing").unwrap();
        assert!(split_every(&inputs[0], 2, None, 1, dir.path()).is_err());
        assert_eq!(fs::read(occupied).unwrap(), b"existing");
        let mut pdf = Document::load(&inputs[1]).unwrap();
        let sig = pdf.add_object(
            dictionary! {"Type" => "Sig", "ByteRange" => vec![0.into(),1.into(),2.into(),3.into()]},
        );
        pdf.catalog_mut()
            .unwrap()
            .set("Perms", dictionary! {"DocMDP" => sig});
        pdf.save(&inputs[1]).unwrap();
        assert!(
            combine_pages(&inputs, [2, 2], [None; 2], &[(0, 0)], &out)
                .unwrap_err()
                .contains("firmas digitales")
        );
        assert!(!out.exists());
        assert!(
            crate::save::folder(&folder, |s| split_every(&inputs[1], 2, None, 1, s))
                .unwrap_err()
                .contains("firmas digitales")
        );
        assert!(!folder.exists());
    }
}
