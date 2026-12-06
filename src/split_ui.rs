//! Divide one reviewed source without changing its files or page selection.
use super::{App, art};
use eframe::egui;

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub(super) enum Mode {
    #[default]
    Marked,
    Range,
    Every,
}

impl Mode {
    fn title(self) -> &'static str {
        match self {
            Self::Marked => "Páginas marcadas",
            Self::Range => "Un rango",
            Self::Every => "Cada N páginas",
        }
    }
}

pub(super) struct SplitDraft {
    pub mode: Mode,
    start: String,
    end: String,
    every: String,
    folder: String,
}

impl Default for SplitDraft {
    fn default() -> Self {
        Self {
            mode: Mode::Marked,
            start: "1".into(),
            end: String::new(),
            every: "2".into(),
            folder: "partes-pdf".into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Settings {
    Marked,
    Range {
        start: usize,
        end: usize,
    },
    Every {
        chunk: usize,
        count: usize,
        folder: String,
    },
}

fn number(value: &str) -> Option<usize> {
    let value = value.trim();
    (!value.is_empty() && value.bytes().all(|c| c.is_ascii_digit()))
        .then(|| value.parse::<usize>().ok())
        .flatten()
}

fn valid_folder(value: &str) -> bool {
    // Use a single portable path component, not a path or a Windows device name.
    if value.is_empty()
        || value == "."
        || value == ".."
        || value.ends_with('.')
        || value
            .chars()
            .any(|c| c.is_control() || "/\\:*?\"<>|".contains(c))
    {
        return false;
    }
    let stem = value
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_uppercase();
    !matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) && !["COM", "LPT"].iter().any(|prefix| {
        stem.strip_prefix(prefix).is_some_and(|s| {
            matches!(
                s,
                "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
            )
        })
    })
}

impl SplitDraft {
    pub fn settings(&self, count: usize) -> Result<Settings, &'static str> {
        match self.mode {
            Mode::Marked => Ok(Settings::Marked),
            Mode::Range => {
                let (Some(start), Some(end)) = (number(&self.start), number(&self.end)) else {
                    return Err("Escribe la primera y la última página del rango.");
                };
                if start == 0 || end < start || end > count {
                    return Err(
                        "El rango debe estar dentro del PDF y comenzar antes de terminar o en la misma página.",
                    );
                }
                Ok(Settings::Range { start, end })
            }
            Mode::Every => {
                let Some(chunk) = number(&self.every).filter(|n| (1..=count).contains(n)) else {
                    return Err(
                        "Escribe cuántas páginas van por archivo, entre 1 y el total del PDF.",
                    );
                };
                let folder = self.folder.trim();
                if !valid_folder(folder) {
                    return Err("Escribe un nombre válido para la carpeta nueva, sin barras.");
                }
                Ok(Settings::Every {
                    chunk,
                    count,
                    folder: folder.to_owned(),
                })
            }
        }
    }

    pub fn new_source(&mut self, count: usize) {
        self.start = "1".into();
        self.end = count.to_string();
    }
}

fn field(ui: &mut egui::Ui, label: &str, text: &mut String, width: f32, limit: usize) -> bool {
    let label = ui.label(label);
    ui.add(
        egui::TextEdit::singleline(text)
            .desired_width(width)
            .char_limit(limit),
    )
    .labelled_by(label.id)
    .changed()
}

impl App {
    pub(super) fn split_options(&mut self, ui: &mut egui::Ui) {
        let count = self.draft.pages.len();
        if count == 0 {
            return;
        }
        let draft = &mut self.draft.split;
        ui.strong("Cómo dividir el PDF");
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            for mode in [Mode::Marked, Mode::Range, Mode::Every] {
                if art::option(ui, draft.mode == mode, mode.title(), mode.title()) {
                    draft.mode = mode;
                    if mode == Mode::Range && draft.end.is_empty() {
                        draft.end = count.to_string();
                    }
                    changed = true;
                }
            }
        });
        match draft.mode {
            Mode::Marked => {
                ui.label("Marca hojas en la cuadrícula para crear un solo PDF.");
            }
            Mode::Range => {
                art::aligned_row(ui, art::OPTION_SIDE, |ui| {
                    changed |= field(ui, "Desde", &mut draft.start, 45.0, 10);
                    changed |= field(ui, "Hasta", &mut draft.end, 45.0, 10);
                    ui.small(format!("{count} páginas en el original"));
                });
            }
            Mode::Every => {
                art::aligned_row(ui, art::OPTION_SIDE, |ui| {
                    changed |= field(ui, "Páginas por archivo", &mut draft.every, 45.0, 10);
                    changed |= field(ui, "Carpeta nueva", &mut draft.folder, 126.0, 72);
                });
                ui.label(
                    "La última parte puede tener menos páginas. Pliego crea una carpeta nueva.",
                );
            }
        }
        if let Err(message) = draft.settings(count) {
            ui.colored_label(egui::Color32::from_rgb(146, 46, 26), message);
        }
        if changed {
            self.draft.current = None;
            self.draft.status = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inclusive_ranges_and_blocks_do_not_reuse_a_marked_selection() {
        let mut draft = SplitDraft {
            mode: Mode::Range,
            start: "2".into(),
            end: "4".into(),
            ..Default::default()
        };
        assert_eq!(draft.settings(5), Ok(Settings::Range { start: 2, end: 4 }));
        assert!(draft.settings(3).is_err());
        draft.start = "0".into();
        assert!(draft.settings(5).is_err());
        draft.mode = Mode::Every;
        assert_eq!(
            draft.settings(5),
            Ok(Settings::Every {
                chunk: 2,
                count: 5,
                folder: "partes-pdf".into()
            })
        );
        draft.folder = "../otro".into();
        assert!(draft.settings(5).is_err());
    }

    #[test]
    fn an_edition_freezes_the_actual_range_or_batch() {
        use super::super::{Draft, Page, Tool, edition::Edition};
        let mut draft = Draft {
            files: vec!["fuente.pdf".into()],
            pages: (0..5)
                .map(|index| Page {
                    index,
                    turns: 0,
                    selected: index == 0 || index == 4,
                })
                .collect(),
            ..Default::default()
        };
        let marked = Edition::new(Tool::Extract, &draft);
        assert_eq!(marked.visible_ids().collect::<Vec<_>>(), [0, 4]);
        draft.split.mode = Mode::Range;
        draft.split.start = "2".into();
        draft.split.end = "4".into();
        let range = Edition::new(Tool::Extract, &draft);
        assert_eq!(range.visible_ids().collect::<Vec<_>>(), [1, 2, 3]);
        draft.split.mode = Mode::Every;
        let batch = Edition::new(Tool::Extract, &draft);
        assert_eq!(batch.split_batch(), Some((2, 5, "partes-pdf")));
        assert!(batch.page_specs().is_empty());
        assert!(batch.summary.contains("3 PDF"));
        assert_eq!(range.visible_ids().collect::<Vec<_>>(), [1, 2, 3]);
        assert_eq!(marked.visible_ids().collect::<Vec<_>>(), [0, 4]);
    }
}
