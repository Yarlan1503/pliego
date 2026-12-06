use std::fs;
use std::path::{Path, PathBuf};

fn parent(path: &Path) -> &Path {
    path.parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}

/// Build next to the destination, then publish without replacing another file.
pub fn file<T>(out: &Path, build: impl FnOnce(&Path) -> Result<T, String>) -> Result<T, String> {
    if out.symlink_metadata().is_ok() {
        return Err("Ese archivo ya existe. Elige otro nombre; no se sobrescribirá.".into());
    }
    let staged = tempfile::Builder::new()
        .prefix(".pliego-")
        .suffix(".tmp")
        .tempfile_in(parent(out))
        .map_err(|e| format!("No se pudo preparar la copia: {e}"))?;
    let temp_path = staged.into_temp_path();
    let result = build(&temp_path)?;
    let file =
        fs::File::open(&temp_path).map_err(|e| format!("No se pudo verificar la copia: {e}"))?;
    if file.metadata().map_err(|e| e.to_string())?.len() == 0 {
        return Err("La herramienta no produjo un archivo válido.".into());
    }
    drop(file);
    temp_path
        .persist_noclobber(out)
        .map_err(|e| format!("No se pudo guardar sin sobrescribir: {e}"))?;
    Ok(result)
}

/// Never hand a PDF writer the original, the user-visible destination, or an alias of either.
pub fn pdf_copy<T>(
    sources: &[PathBuf],
    out: &Path,
    build: impl FnOnce(&Path) -> Result<T, String>,
) -> Result<T, String> {
    for source in sources {
        if source == out
            || source
                .canonicalize()
                .ok()
                .zip(out.canonicalize().ok())
                .is_some_and(|(a, b)| a == b)
        {
            return Err("Ese es un archivo de origen. Elige otro nombre para la copia.".into());
        }
    }
    file(out, |stage| {
        let result = build(stage)?;
        use std::io::Read;
        let mut header = Vec::new();
        fs::File::open(stage)
            .and_then(|f| f.take(1024).read_to_end(&mut header))
            .map_err(|e| format!("No se pudo comprobar el PDF nuevo: {e}"))?;
        if !header.windows(5).any(|mark| mark == b"%PDF-") {
            return Err("No se creó un PDF válido; no se guardó ningún archivo.".into());
        }
        Ok(result)
    })
}

/// Finish rendering into a private staging folder before publishing. A directory
/// name is reserved exclusively and each file is also published without clobbering.
pub fn folder<T>(out: &Path, build: impl FnOnce(&Path) -> Result<T, String>) -> Result<T, String> {
    if out.symlink_metadata().is_ok() {
        return Err("Ya existe una carpeta o archivo con ese nombre. Elige otro destino.".into());
    }
    let staged = tempfile::Builder::new()
        .prefix(".pliego-")
        .tempdir_in(parent(out))
        .map_err(|e| format!("No se pudo preparar la carpeta: {e}"))?;
    let result = build(staged.path())?;
    let entries = fs::read_dir(staged.path())
        .map_err(|e| e.to_string())?
        .collect::<std::io::Result<Vec<_>>>()
        .map_err(|e| e.to_string())?;
    if entries.is_empty()
        || entries
            .iter()
            .any(|e| !e.file_type().is_ok_and(|t| t.is_file()))
    {
        return Err("No se generaron archivos válidos para la carpeta de salida.".into());
    }
    fs::create_dir(out).map_err(|e| format!("No se pudo crear la carpeta de salida: {e}"))?;
    let mut created = Vec::new();
    for entry in entries {
        let destination = out.join(entry.file_name());
        if let Err(e) = fs::hard_link(entry.path(), &destination) {
            // A same-filesystem hard link is cheap, but not all filesystems support it.
            if let Err(copy_err) = file(&destination, |temporary| {
                fs::copy(entry.path(), temporary)
                    .map_err(|e| format!("No se pudo copiar el archivo: {e}"))?;
                Ok(())
            }) {
                for path in created {
                    let _ = fs::remove_file(path);
                }
                let _ = fs::remove_dir(out);
                return Err(format!("No se pudo exportar la carpeta: {e}; {copy_err}"));
            }
        }
        created.push(destination);
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn output_never_replaces_original_or_racing_destination() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("prueba.pdf");
        assert!(
            file(&p, |tmp| {
                fs::write(tmp, b"copia").unwrap();
                fs::write(&p, b"archivo existente").unwrap();
                Ok(())
            })
            .is_err()
        );
        assert_eq!(fs::read(&p).unwrap(), b"archivo existente");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }
    #[test]
    fn failure_never_publishes_file_or_folder() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("salida");
        assert!(
            file::<()>(&p, |tmp| {
                fs::write(tmp, b"incompleto").unwrap();
                Err("fallo".into())
            })
            .is_err()
        );
        assert!(
            folder::<()>(&p, |temp| {
                fs::write(temp.join("pagina.png"), b"x").unwrap();
                Err("fallo".into())
            })
            .is_err()
        );
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    }
    #[test]
    fn publishes_successful_folder() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("imágenes");
        folder(&p, |staged| {
            fs::write(staged.join("pagina-001.png"), b"imagen").unwrap();
            Ok(())
        })
        .unwrap();
        assert_eq!(fs::read(p.join("pagina-001.png")).unwrap(), b"imagen");
    }

    #[test]
    fn pdf_never_hands_the_source_or_an_existing_destination_to_its_writer() {
        let dir = tempfile::tempdir().unwrap();
        let original = dir.path().join("original.pdf");
        let other = dir.path().join("otro.pdf");
        fs::write(&original, b"%PDF-1.5 original").unwrap();
        fs::write(&other, b"%PDF-1.5 otro").unwrap();
        for out in [&original, &other] {
            assert!(
                pdf_copy::<()>(std::slice::from_ref(&original), out, |_| panic!(
                    "no debe llegar al motor"
                ))
                .is_err()
            );
        }
        assert_eq!(fs::read(&original).unwrap(), b"%PDF-1.5 original");
        assert_eq!(fs::read(other).unwrap(), b"%PDF-1.5 otro");
        let copy = dir.path().join("copia.pdf");
        assert!(
            pdf_copy(std::slice::from_ref(&original), &copy, |stage| {
                assert_ne!(stage, original);
                assert_ne!(stage, copy);
                fs::write(stage, b"contenido incompleto").unwrap();
                Ok(())
            })
            .is_err()
        );
        assert!(!copy.exists());
    }

    #[cfg(unix)]
    #[test]
    fn pdf_destination_symlinks_and_hardlinks_do_not_bypass_copy_protection() {
        let dir = tempfile::tempdir().unwrap();
        let original = dir.path().join("original.pdf");
        fs::write(&original, b"%PDF-1.5 protegido").unwrap();
        let sym = dir.path().join("simbolico.pdf");
        let hard = dir.path().join("duro.pdf");
        let broken = dir.path().join("sin-destino.pdf");
        std::os::unix::fs::symlink(&original, &sym).unwrap();
        std::os::unix::fs::symlink(dir.path().join("faltante.pdf"), &broken).unwrap();
        fs::hard_link(&original, &hard).unwrap();
        for out in [sym, hard, broken] {
            assert!(
                pdf_copy::<()>(std::slice::from_ref(&original), &out, |_| panic!(
                    "no debe llegar al motor"
                ))
                .is_err()
            );
        }
        assert_eq!(fs::read(original).unwrap(), b"%PDF-1.5 protegido");
    }
}
