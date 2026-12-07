//! Prepare once; never re-run compression when publishing or retrying a copy.
use crate::{engine, save};
use std::fs::{self, File, Metadata};
use std::io::{self, Read, Seek};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

#[path = "compress_images.rs"]
mod compress_images;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Level {
    #[default]
    Lossless,
    Balanced,
    Maximum,
}

impl Level {
    pub const ALL: [Self; 3] = [Self::Lossless, Self::Balanced, Self::Maximum];

    pub fn label(self) -> &'static str {
        match self {
            Self::Lossless => "Sin pérdida",
            Self::Balanced => "Equilibrada",
            Self::Maximum => "Máxima",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Lossless => "Optimiza el PDF sin reducir la calidad de las imágenes.",
            Self::Balanced => "Las imágenes compatibles pueden perder algo de detalle.",
            Self::Maximum => {
                "Busca el menor peso; las imágenes compatibles pueden perder más detalle."
            }
        }
    }

    fn image_settings(self) -> Option<(u32, u8)> {
        match self {
            Self::Lossless => None,
            Self::Balanced => Some((1800, 82)),
            Self::Maximum => Some((1100, 60)),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Reduced,
    Unchanged,
    Protected,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Measurement {
    pub after: u64,
    pub outcome: Outcome,
    pub images: usize,
    stored: Option<usize>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum PublishError {
    SourceChanged,
    Destination(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Stamp {
    len: u64,
    modified: SystemTime,
    #[cfg(unix)]
    identity: (u64, u64, i64, i64),
}

impl Stamp {
    fn get(meta: Metadata) -> Result<Self, String> {
        if !meta.is_file() {
            return Err("El origen no es un archivo normal.".into());
        }
        Ok(Self {
            len: meta.len(),
            modified: meta.modified().map_err(io_error)?,
            #[cfg(unix)]
            identity: {
                use std::os::unix::fs::MetadataExt;
                (meta.dev(), meta.ino(), meta.ctime(), meta.ctime_nsec())
            },
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SourceVersion {
    resolved: PathBuf,
    stamp: Stamp,
}

// Anonymous files cannot be replaced via a stale temporary pathname. Hold the
// cursor lock only while reading them, including across concurrent publications.
#[derive(Debug)]
struct Copies {
    original: File,
    reduced: [Option<File>; 3],
}

#[derive(Debug)]
pub struct Prepared {
    pub before: u64,
    measurements: [Measurement; 3],
    path: PathBuf,
    source_version: SourceVersion,
    copies: Mutex<Copies>,
}

fn io_error(e: io::Error) -> String {
    format!("No se pudo preparar o verificar la copia: {e}")
}
pub const CHANGED: &str = "El PDF de origen cambió o ya no está disponible. Vuelve a comprobarlo.";

fn verify_bytes(a: &mut File, b: &mut File, size: u64) -> Result<bool, String> {
    a.rewind().map_err(io_error)?;
    b.rewind().map_err(io_error)?;
    let mut x = [0u8; 16384];
    let mut y = [0u8; 16384];
    let mut left = size;
    while left != 0 {
        let n = left.min(x.len() as u64) as usize;
        a.read_exact(&mut x[..n]).map_err(io_error)?;
        b.read_exact(&mut y[..n]).map_err(io_error)?;
        if x[..n] != y[..n] {
            return Ok(false);
        }
        left -= n as u64;
    }
    Ok(a.read(&mut x[..1]).map_err(io_error)? == 0 && b.read(&mut y[..1]).map_err(io_error)? == 0)
}

impl Prepared {
    pub(crate) fn source_version(&self) -> &SourceVersion {
        &self.source_version
    }

    pub fn measurement(&self, level: Level) -> Measurement {
        self.measurements[level as usize]
    }

    fn verify_path(&self) -> Result<(), String> {
        if self.path.canonicalize().map_err(io_error)? != self.source_version.resolved
            || Stamp::get(fs::metadata(&self.path).map_err(io_error)?)? != self.source_version.stamp
        {
            return Err(CHANGED.into());
        }
        Ok(())
    }

    fn verify_source(&self, original: &mut File) -> Result<(), String> {
        self.verify_path()?;
        let mut current = File::open(&self.path).map_err(io_error)?;
        let stamp = &self.source_version.stamp;
        if Stamp::get(current.metadata().map_err(io_error)?)? != *stamp
            || !verify_bytes(&mut current, original, stamp.len)?
        {
            return Err(CHANGED.into());
        }
        self.verify_path()
    }

    pub fn matches_source_path(&self) -> bool {
        self.verify_path().is_ok()
    }

    pub fn publish(&self, level: Level, out: &Path) -> Result<(), PublishError> {
        if !self.matches_source_path() {
            return Err(PublishError::SourceChanged);
        }
        let mut stale = false;
        let mut check = |original: &mut File| {
            let result = self.verify_source(original);
            stale |= result.is_err();
            result
        };
        let result = save::pdf_copy(std::slice::from_ref(&self.path), out, |stage| {
            let mut copies = self
                .copies
                .lock()
                .map_err(|_| "No se pudo acceder al candidato.")?;
            check(&mut copies.original)?;
            let Copies { original, reduced } = &mut *copies;
            let measurement = self.measurement(level);
            let candidate = if let Some(storage) = measurement.stored {
                reduced[storage]
                    .as_mut()
                    .ok_or("Falta el candidato medido.")?
            } else {
                original
            };
            candidate.rewind().map_err(io_error)?;
            let mut target = File::options()
                .write(true)
                .read(true)
                .truncate(true)
                .open(stage)
                .map_err(io_error)?;
            if io::copy(candidate, &mut target).map_err(io_error)? != measurement.after
                || !verify_bytes(candidate, &mut target, measurement.after)?
            {
                return Err("La copia no coincide con el candidato medido.".into());
            }
            check(&mut copies.original)
        });
        result.map_err(|error| {
            if stale || !self.matches_source_path() {
                PublishError::SourceChanged
            } else {
                PublishError::Destination(error)
            }
        })
    }
}

pub fn prepare(input: &Path) -> Result<Prepared, String> {
    // Keep both paths: canonicalizing just once would miss a retargeted symlink.
    let path = std::path::absolute(input).map_err(io_error)?;
    let resolved = path.canonicalize().map_err(io_error)?;
    let stamp = Stamp::get(fs::metadata(&path).map_err(io_error)?)?;
    let mut source = File::open(&path).map_err(io_error)?;
    let mut original = tempfile::tempfile().map_err(io_error)?;
    if Stamp::get(source.metadata().map_err(io_error)?)? != stamp
        || io::copy(&mut source, &mut original).map_err(io_error)? != stamp.len
    {
        return Err(CHANGED.into());
    }
    original.rewind().map_err(io_error)?;
    let doc = lopdf::Document::load_from(&mut original)
        .map_err(|e| format!("No se pudo analizar el PDF: {e}"))?;
    let before = stamp.len;
    let (measurements, reduced) = measure_levels(&doc, before)?;
    let prepared = Prepared {
        before,
        measurements,
        path,
        source_version: SourceVersion { resolved, stamp },
        copies: Mutex::new(Copies { original, reduced }),
    };
    prepared.verify_source(
        &mut prepared
            .copies
            .lock()
            .map_err(|_| "No se pudo verificar el candidato.")?
            .original,
    )?;
    Ok(prepared)
}

type Measures = ([Measurement; 3], [Option<File>; 3]);

fn measure_levels(doc: &lopdf::Document, before: u64) -> Result<Measures, String> {
    let protected = engine::check_editable_doc(doc).is_err();
    let mut best = Measurement {
        after: before,
        outcome: if protected {
            Outcome::Protected
        } else {
            Outcome::Unchanged
        },
        images: 0,
        stored: None,
    };
    let mut measurements = [best; 3];
    let mut files = [None, None, None];
    if !protected {
        let has_dct_images = compress_images::has_dct_images(doc);
        for (i, level) in Level::ALL.into_iter().enumerate() {
            let settings = level.image_settings();
            if settings.is_some() && !has_dct_images {
                measurements[i] = best;
                continue;
            }
            let mut version = doc.clone();
            let images = match settings {
                None => 0,
                Some((max_edge, quality)) => {
                    let count = compress_images::optimize(&mut version, max_edge, quality);
                    if count == 0 {
                        measurements[i] = best;
                        continue;
                    }
                    count
                }
            };
            version.compress();
            let mut candidate = tempfile::tempfile().map_err(io_error)?;
            version.save_to(&mut candidate).map_err(io_error)?;
            let after = candidate.metadata().map_err(io_error)?.len();
            if after < best.after {
                best = Measurement {
                    after,
                    outcome: Outcome::Reduced,
                    images,
                    stored: Some(i),
                };
                files[i] = Some(candidate);
            }
            measurements[i] = best;
        }
    }
    Ok((measurements, files))
}

/// Convert decimal MB to a positive, integral byte count without rounding.
pub fn parse_limit_mb(text: &str) -> Result<Option<u64>, String> {
    const INVALID: &str =
        "Escribe un límite positivo en MB que corresponda a un número entero de bytes.";
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let (whole, frac) = match text.split_once(['.', ',']) {
        Some((_, "")) => return Err(INVALID.into()),
        Some(pair) => pair,
        None => (text, ""),
    };
    let frac = frac.trim_end_matches('0');
    if !whole
        .bytes()
        .chain(frac.bytes())
        .all(|c| c.is_ascii_digit())
        || frac.len() > 6
    {
        return Err(INVALID.into());
    }
    let mut bytes = 0u64;
    for digit in whole
        .bytes()
        .chain(frac.bytes())
        .chain(std::iter::repeat_n(b'0', 6 - frac.len()))
    {
        bytes = bytes
            .checked_mul(10)
            .and_then(|n| n.checked_add((digit - b'0') as u64))
            .ok_or(INVALID)?;
    }
    if bytes == 0 {
        Err(INVALID.into())
    } else {
        Ok(Some(bytes))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lopdf::{Document, Stream, dictionary};

    fn fixture(path: &Path, large: bool, form: bool) {
        let mut doc = Document::with_version("1.5");
        let pages = doc.new_object_id();
        let content = doc.add_object(Stream::new(
            dictionary! {},
            if large { vec![b' '; 20_000] } else { vec![] },
        ));
        let page = doc.add_object(dictionary! {"Type" => "Page", "Parent" => pages, "Contents" => content, "MediaBox" => vec![0.into(),0.into(),612.into(),792.into()]});
        doc.objects.insert(
            pages,
            dictionary! {"Type" => "Pages", "Count" => 1, "Kids" => vec![page.into()]}.into(),
        );
        let mut catalog = dictionary! {"Type" => "Catalog", "Pages" => pages};
        if form {
            let field = doc.add_object(dictionary! {"FT" => "Tx", "T" => lopdf::Object::string_literal("nombre"), "V" => lopdf::Object::string_literal("Nolan")});
            catalog.set(
                "AcroForm",
                dictionary! {"Fields" => vec![lopdf::Object::Reference(field)]},
            );
        }
        let root = doc.add_object(catalog);
        doc.trailer.set("Root", root);
        doc.save(path).unwrap();
    }

    #[test]
    fn publish_reuses_candidate_and_protects_existing_files() {
        for (large, form, expected) in [
            (true, false, Outcome::Reduced),
            (false, false, Outcome::Unchanged),
            (true, true, Outcome::Reduced),
        ] {
            let dir = tempfile::tempdir().unwrap();
            let source = dir.path().join("origen.pdf");
            fixture(&source, large, form);
            let original = fs::read(&source).unwrap();
            let prepared = prepare(&source).unwrap();
            assert_eq!(prepared.measurement(Level::Lossless).outcome, expected);
            assert_eq!(prepared.before, original.len() as u64);
            assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
            let a = dir.path().join("primero.pdf");
            let b = dir.path().join("segundo.pdf");
            assert!(prepared.publish(Level::Lossless, &source).is_err());
            prepared.publish(Level::Lossless, &a).unwrap();
            assert!(matches!(
                prepared.publish(Level::Lossless, &a),
                Err(PublishError::Destination(_))
            ));
            prepared.publish(Level::Lossless, &b).unwrap();
            let candidate = fs::read(&a).unwrap();
            assert_eq!(candidate, fs::read(&b).unwrap());
            assert_eq!(
                prepared.measurement(Level::Lossless).after,
                candidate.len() as u64
            );
            if expected == Outcome::Reduced {
                assert!(prepared.measurement(Level::Lossless).after < prepared.before);
                let saved = Document::load(&b).unwrap();
                assert_eq!(saved.get_pages().len(), 1);
                if form {
                    let original = Document::load(&source).unwrap();
                    let form = saved.catalog().unwrap().get(b"AcroForm").unwrap();
                    assert_eq!(form, original.catalog().unwrap().get(b"AcroForm").unwrap());
                    let fields = form
                        .as_dict()
                        .unwrap()
                        .get(b"Fields")
                        .unwrap()
                        .as_array()
                        .unwrap();
                    let field = fields[0].as_reference().unwrap();
                    assert_eq!(
                        saved.get_object(field).unwrap(),
                        original.get_object(field).unwrap()
                    );
                }
            } else {
                assert_eq!(candidate, original);
            }
            assert_eq!(fs::read(source).unwrap(), original);
        }
    }

    #[test]
    fn encryption_survives_even_when_lopdf_can_open_with_empty_password() {
        use lopdf::{EncryptionState, EncryptionVersion, Object, Permissions};
        for user_password in ["", "prueba"] {
            let dir = tempfile::tempdir().unwrap();
            let source = dir.path().join("protegido.pdf");
            fixture(&source, true, false);
            let mut doc = Document::load(&source).unwrap();
            let id = Object::string_literal("fixture-id");
            doc.trailer.set("ID", vec![id.clone(), id]);
            let state = EncryptionState::try_from(EncryptionVersion::V1 {
                document: &doc,
                owner_password: "propietario",
                user_password,
                permissions: Permissions::PRINTABLE,
            })
            .unwrap();
            doc.encrypt(&state).unwrap();
            doc.save(&source).unwrap();
            let prepared = prepare(&source).unwrap();
            assert_eq!(
                prepared.measurement(Level::Lossless).outcome,
                Outcome::Protected
            );
            let out = dir.path().join("copia.pdf");
            prepared.publish(Level::Lossless, &out).unwrap();
            assert_eq!(fs::read(source).unwrap(), fs::read(out).unwrap());
        }
    }

    #[test]
    fn same_size_edit_blocks_publication_without_leaving_stage() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("origen.pdf");
        fixture(&source, true, false);
        let p = prepare(&source).unwrap();
        let mut changed = fs::read(&source).unwrap();
        changed[0] ^= 1;
        fs::write(&source, &changed).unwrap();
        assert_eq!(
            p.publish(Level::Lossless, &dir.path().join("copia.pdf")),
            Err(PublishError::SourceChanged)
        );
        assert_eq!(fs::read(source).unwrap(), changed);
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn retargeted_source_symlink_is_not_silently_followed() {
        use std::os::unix::fs::symlink;
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("origen.pdf");
        let other = dir.path().join("otro.pdf");
        let link = dir.path().join("enlace.pdf");
        fixture(&source, false, false);
        fs::copy(&source, &other).unwrap();
        symlink(&source, &link).unwrap();
        let p = prepare(&link).unwrap();
        assert!(p.publish(Level::Lossless, &source).is_err());
        fs::remove_file(&link).unwrap();
        symlink(&other, &link).unwrap();
        assert!(
            p.publish(Level::Lossless, &dir.path().join("copia.pdf"))
                .is_err()
        );
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 3);
    }

    #[test]
    fn parses_exact_decimal_mb_with_both_separators_and_no_overflow() {
        assert_eq!(parse_limit_mb("   ").unwrap(), None);
        for (text, n) in [
            ("1", 1_000_000),
            (" 0,000001 ", 1),
            (".5", 500_000),
            ("0.000001000", 1),
            ("18446744073709.551615", u64::MAX),
        ] {
            assert_eq!(parse_limit_mb(text).unwrap(), Some(n));
        }
        for bad in [
            "0",
            "0.0",
            "−1",
            "-2",
            "1e1",
            "NaN",
            "1,2.3",
            "1 000",
            "0.0000001",
            "18446744073709.551616",
            ".",
            ",",
            "1,",
        ] {
            assert!(parse_limit_mb(bad).is_err(), "{bad}");
        }
    }
}
