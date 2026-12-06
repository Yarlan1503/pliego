//! Presentation of measured results; staged candidates are not saved copies.
use super::{App, Event, SavedCopy, Tool, workbench::readable_size};
use crate::{compression, ocr};
use eframe::egui;
use std::path::{Path, PathBuf};

pub(super) struct OcrReview {
    path: PathBuf,
    query: String,
    pub result: Option<Result<Vec<usize>, String>>,
}

fn pages_text(pages: &[usize]) -> String {
    let mut display = pages
        .iter()
        .take(12)
        .map(usize::to_string)
        .collect::<Vec<_>>()
        .join(", ");
    if pages.len() > 12 {
        display.push('…');
    }
    display
}

pub(super) fn ocr_summary(report: ocr::Report) -> String {
    let mut message = if report.processed == 0 {
        "No se añadió texto.".to_owned()
    } else {
        format!(
            "Se procesaron {} de {} páginas.",
            report.processed, report.total
        )
    };
    if !report.omitted.is_empty() {
        message.push_str(&format!(" Texto detectado; se omitieron {} páginas ({}). Las imágenes de esas hojas no se revisaron.",
            report.omitted.len(), pages_text(&report.omitted)));
    } else if report.processed > 0 {
        message.push_str(" Comprueba los datos importantes con Probar búsqueda.");
    }
    message
}

fn compression_summary(candidate: &compression::Prepared, level: compression::Level) -> String {
    let measure = candidate.measurement(level);
    let note = match measure.outcome {
        compression::Outcome::Reduced if measure.images == 0 => {
            "Se redujo el tamaño sin degradar las imágenes.".into()
        }
        compression::Outcome::Reduced if measure.images == 1 => {
            "Se volvió a comprimir una imagen con pérdida.".into()
        }
        compression::Outcome::Reduced => format!(
            "Se volvieron a comprimir {} imágenes con pérdida.",
            measure.images
        ),
        compression::Outcome::Unchanged => "No se redujo el tamaño.".into(),
        compression::Outcome::Protected => "No se optimizó para conservar el documento.".into(),
    };
    format!(
        "{note} Antes: {} · Después: {}.",
        readable_size(candidate.before),
        readable_size(measure.after)
    )
}

impl App {
    pub(super) fn image_options(&mut self, ui: &mut egui::Ui) {
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            for (name, format, dpi) in [("Para compartir", "jpg", 150), ("Más detalle", "png", 300)]
            {
                let selected = !self.draft.custom_image_profile
                    && self.draft.format == format
                    && self.draft.dpi == dpi;
                if super::art::option(ui, selected, name, name) {
                    self.draft.custom_image_profile = false;
                    self.draft.format = format;
                    self.draft.dpi = dpi;
                    changed = true;
                }
            }
            if super::art::option(
                ui,
                self.draft.custom_image_profile,
                "Personalizado",
                "Personalizar la exportación",
            ) {
                self.draft.custom_image_profile = true;
                changed = true;
            }
        });
        if self.draft.custom_image_profile {
            super::art::aligned_row(ui, super::art::OPTION_SIDE, |ui| {
                ui.label("Formato");
                for (value, label) in [("jpg", "JPG"), ("png", "PNG")] {
                    if super::art::option(ui, self.draft.format == value, label, label) {
                        self.draft.format = value;
                        changed = true;
                    }
                }
                ui.label("Resolución");
                for (value, label) in [(150, "150 ppp"), (300, "300 ppp")] {
                    if super::art::option(ui, self.draft.dpi == value, label, label) {
                        self.draft.dpi = value;
                        changed = true;
                    }
                }
            });
        }
        ui.label(format!(
            "{} · {} ppp por imagen",
            self.draft.format.to_uppercase(),
            self.draft.dpi
        ));
        ui.label("Nombre de la carpeta nueva");
        changed |= ui
            .text_edit_singleline(&mut self.draft.folder_name)
            .changed();
        if changed {
            self.draft.current = None;
        }
    }

    pub(super) fn compression_action(&self) -> &'static str {
        match self
            .draft
            .prepared
            .as_deref()
            .map(|p| p.measurement(self.draft.compression_level).outcome)
        {
            None => "Comprobar cuánto se reduce",
            Some(compression::Outcome::Reduced) => "Guardar una copia…",
            Some(_) => "Guardar copia de todos modos…",
        }
    }

    pub(super) fn run_compression(&mut self, ctx: &egui::Context) {
        let Some(source) = self.draft.files.first().cloned() else {
            return;
        };
        if self.draft.receiver.is_some() {
            return;
        }
        if let Err(error) = compression::parse_limit_mb(&self.draft.compression_limit) {
            self.draft.status = Some((false, error));
            return;
        }
        let Some(candidate) = self.draft.prepared.clone() else {
            self.draft.status = None;
            self.start_job(
                ctx,
                "Midiendo los tres niveles de compresión…",
                move || Event::Compression(compression::prepare(&source)),
                |e| Event::Compression(Err(e)),
            );
            return;
        };
        if !candidate.matches_source_path() {
            self.invalidate_compression();
            return;
        }
        let Some(target) = rfd::FileDialog::new()
            .set_directory(source.parent().unwrap_or(Path::new(".")))
            .set_title("Guardar como archivo nuevo")
            .set_file_name(self.suggested_name(Tool::Compress, &self.draft.files))
            .add_filter("PDF", &["pdf"])
            .save_file()
        else {
            return;
        };
        let edition = self.edition(Tool::Compress);
        let level = self.draft.compression_level;
        self.spawn(ctx, "Guardando copia…", move || {
            match candidate.publish(level, &target) {
                Ok(()) => Event::Done(Ok(SavedCopy {
                    path: target,
                    details: compression_summary(&candidate, level),
                    edition,
                })),
                Err(compression::PublishError::SourceChanged) => Event::CompressionInvalidated,
                Err(compression::PublishError::Destination(error)) => Event::Done(Err(error)),
            }
        });
    }

    fn clear_compression_candidate(&mut self) {
        self.draft.prepared = None;
        self.draft.current = None;
    }

    pub(super) fn invalidate_compression(&mut self) {
        self.clear_compression_candidate();
        self.draft.status = Some((false, compression::CHANGED.into()));
    }

    pub(super) fn compression_options(&mut self, ui: &mut egui::Ui) {
        super::art::aligned_row(ui, super::art::OPTION_SIDE, |ui| {
            ui.label("Límite del trámite (opcional)");
            if ui
                .add(
                    egui::TextEdit::singleline(&mut self.draft.compression_limit)
                        .hint_text("Ej. 2,5")
                        .desired_width(76.0),
                )
                .changed()
            {
                self.draft.status = None;
            }
            ui.label("MB");
        });
        let limit = compression::parse_limit_mb(&self.draft.compression_limit);
        if let Err(error) = &limit {
            ui.label(error);
        }
        ui.strong("Nivel de compresión");
        let prepared = self.draft.prepared.clone();
        for level in compression::Level::ALL {
            ui.horizontal_wrapped(|ui| {
                if super::art::option(
                    ui,
                    self.draft.compression_level == level,
                    level.label(),
                    level.description(),
                ) {
                    self.draft.compression_level = level;
                    self.draft.current = None;
                }
                if let Some(candidate) = &prepared {
                    let after = candidate.measurement(level).after;
                    ui.label(format!("Peso previsto: {}", readable_size(after)))
                        .on_hover_text(format!("{after} bytes de la copia preparada"));
                    if let Ok(Some(max)) = limit {
                        ui.strong(if after <= max {
                            "Cabe en el límite"
                        } else {
                            "Supera el límite"
                        });
                    }
                }
            });
        }
        let selected = self.draft.compression_level;
        ui.label(selected.description());
        if let Some(candidate) = &prepared {
            ui.label(compression_summary(candidate, selected));
            if ui
                .add(super::art::IconAction(
                    super::art::Icon::Refresh,
                    "Volver a comprobar",
                ))
                .clicked()
            {
                self.clear_compression_candidate();
                self.run_compression(ui.ctx());
            }
        }
    }

    pub(super) fn open_ocr_review(&mut self, path: PathBuf) {
        if self.draft.receiver.is_none() {
            self.ocr_review = Some(OcrReview {
                path,
                query: String::new(),
                result: None,
            });
        }
    }

    pub(super) fn ocr_review_modal(&mut self, ctx: &egui::Context) {
        let Some(review) = &mut self.ocr_review else {
            return;
        };
        let busy = self.draft.receiver.is_some();
        let mut search = false;
        let modal = egui::Modal::new(egui::Id::new("ocr-review")).show(ctx, |ui| {
            ui.set_width((ctx.content_rect().width() - 72.0).clamp(240.0, 490.0));
            ui.heading("Probar búsqueda en la copia");
            ui.add(
                egui::Label::new(
                    review
                        .path
                        .file_name()
                        .unwrap_or(review.path.as_os_str())
                        .to_string_lossy(),
                )
                .truncate(),
            );
            ui.label("Escribe un apellido, un folio o una palabra que puedas ver en la hoja.");
            let field = ui.add_enabled(
                !busy,
                egui::TextEdit::singleline(&mut review.query)
                    .char_limit(160)
                    .hint_text("Buscar en la copia"),
            );
            if field.changed() {
                review.result = None;
            }
            let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.horizontal(|ui| {
                let button = ui.add_enabled(
                    !busy && !review.query.trim().is_empty(),
                    super::art::IconAction(super::art::Icon::Search, "Buscar"),
                );
                search = button.clicked() || (enter && !busy && !review.query.trim().is_empty());
                if ui
                    .add(super::art::IconAction(super::art::Icon::Close, "Cerrar"))
                    .clicked()
                {
                    ui.close();
                }
            });
            if busy {
                ui.spinner();
            }
            if let Some(result) = &review.result {
                match result {
                    Ok(pages) if pages.is_empty() => {
                        ui.label("No se encontró. Verifica cómo está escrito o revisa el escaneo.");
                    }
                    Ok(pages) if pages.len() == 1 => {
                        ui.label(format!("Coincidencia en la página {}", pages[0]));
                    }
                    Ok(pages) => {
                        ui.label(format!(
                            "Coincidencias en {} páginas ({})",
                            pages.len(),
                            pages_text(pages)
                        ));
                    }
                    Err(error) => {
                        ui.label(error);
                    }
                }
            }
        });
        if modal.should_close() {
            self.ocr_review = None;
        } else if search {
            let path = review.path.clone();
            let query = review.query.trim().to_owned();
            review.result = None;
            self.start_job(
                ctx,
                "Buscando en la copia…",
                move || Event::OcrSearch(ocr::search_saved(&path, &query)),
                |e| Event::OcrSearch(Err(e)),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::Draft;
    use std::{fs, sync::Arc};

    #[test]
    fn compression_discards_an_invalid_candidate_and_keeps_the_last_copy() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("origen.pdf");
        let saved = dir.path().join("copia.pdf");
        let sample = include_bytes!("../tests/fixtures/ocr-mixto.pdf");
        fs::write(&source, sample).unwrap();
        let candidate = Arc::new(compression::prepare(&source).unwrap());
        candidate
            .publish(compression::Level::Lossless, &saved)
            .unwrap();
        let previous = fs::read(&saved).unwrap();
        let mut app = App {
            tool: Some(Tool::Compress),
            draft: Draft {
                files: vec![source.clone()],
                prepared: Some(candidate),
                ..Draft::default()
            },
            ..App::default()
        };
        let edition = app.edition(Tool::Compress);
        app.draft.saved = Some((
            SavedCopy {
                path: saved.clone(),
                details: "Última copia".into(),
                edition: edition.clone(),
            },
            0.0,
        ));
        // Make the change visible before requesting the destination, so no real chooser is opened.
        fs::write(&source, [sample.as_slice(), b"\n"].concat()).unwrap();
        app.run_compression(&egui::Context::default());
        assert!(app.draft.receiver.is_none());
        assert!(app.draft.prepared.is_none());
        assert_eq!(app.compression_action(), "Comprobar cuánto se reduce");
        assert_eq!(app.draft.saved.as_ref().unwrap().0.path, saved);
        let ctx = egui::Context::default();
        app.run_compression(&ctx);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while app.draft.receiver.is_some() {
            assert!(std::time::Instant::now() < deadline);
            app.poll(&ctx);
            std::thread::yield_now();
        }
        assert!(app.draft.prepared.is_some());
        assert!(!Arc::ptr_eq(&app.edition(Tool::Compress), &edition));
        assert_eq!(fs::read(saved).unwrap(), previous);
    }
}
