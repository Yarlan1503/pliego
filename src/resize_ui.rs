//! Draft and page-by-page review for the sheet-size tool.
use super::{App, Event, TINTA, art, page_texture};
use crate::{engine, resize};
use eframe::egui::{self, Color32, Rect, Stroke, TextureHandle, Vec2};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum Preset {
    #[default]
    A4,
    A3,
    A5,
    Letter,
    Legal,
    Custom,
}

impl Preset {
    const ALL: [Self; 6] = [
        Self::A4,
        Self::A3,
        Self::A5,
        Self::Letter,
        Self::Legal,
        Self::Custom,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::A4 => "A4",
            Self::A3 => "A3",
            Self::A5 => "A5",
            Self::Letter => "Carta",
            Self::Legal => "Legal",
            Self::Custom => "Personalizado",
        }
    }

    fn size(self) -> Option<[u32; 2]> {
        Some(match self {
            Self::A4 => [210_000, 297_000],
            Self::A3 => [297_000, 420_000],
            Self::A5 => [148_000, 210_000],
            Self::Letter => [215_900, 279_400],
            Self::Legal => [215_900, 355_600],
            Self::Custom => return None,
        })
    }
}

fn orientation_label(value: resize::Orientation) -> &'static str {
    match value {
        resize::Orientation::Preserve => "Conservar por hoja",
        resize::Orientation::Portrait => "Vertical",
        resize::Orientation::Landscape => "Horizontal",
        resize::Orientation::Exact => "Medidas exactas",
    }
}

pub(super) struct ResizeSource {
    pub path: PathBuf,
    pub inspection: Arc<resize::Inspection>,
    pub thumb: engine::Thumb,
}

pub(super) struct ResizeDraft {
    preset: Preset,
    orientation: resize::Orientation,
    width: String,
    height: String,
    pub inspection: Option<Arc<resize::Inspection>>,
    index: usize,
    image: Option<Result<TextureHandle, String>>,
}

impl Default for ResizeDraft {
    fn default() -> Self {
        Self {
            preset: Preset::default(),
            orientation: resize::Orientation::Preserve,
            width: "210".into(),
            height: "297".into(),
            inspection: None,
            index: 0,
            image: None,
        }
    }
}

impl ResizeDraft {
    pub fn request(&self) -> Result<resize::Request, String> {
        let (size, orientation) = if let Some([w, h]) = self.preset.size() {
            (resize::Size::from_micrometers(w, h)?, self.orientation)
        } else {
            (
                resize::Size::from_mm_text(&self.width, &self.height)?,
                resize::Orientation::Exact,
            )
        };
        Ok(resize::Request { size, orientation })
    }

    pub fn ready(&self) -> bool {
        self.request().is_ok()
            && self.inspection.is_some()
            && self.image.as_ref().is_some_and(Result::is_ok)
    }

    pub fn summary(&self) -> String {
        let Some(source) = self.inspection.as_ref() else {
            return "Tamaño de hoja de todo el PDF".into();
        };
        let Ok(request) = self.request() else {
            return "Medidas de salida inválidas".into();
        };
        let count = source.len();
        let pages = if count == 1 {
            "1 hoja".to_owned()
        } else {
            format!("{count} hojas")
        };
        let [w, h] = request.size.micrometers().map(|um| f64::from(um) / 1000.0);
        if self.preset == Preset::Custom {
            format!("{pages} · {}", dimensions_mm([w, h]))
        } else {
            format!(
                "{pages} · {} · {}",
                self.preset.label(),
                orientation_label(request.orientation)
            )
        }
    }

    fn set_image(&mut self, ctx: &egui::Context, image: Result<engine::Thumb, String>) {
        self.image = Some(image.and_then(|thumb| {
            page_texture(ctx, format!("resize-{}", self.index), thumb)
                .ok_or_else(|| "No se pudo mostrar la hoja.".into())
        }));
    }
}

fn decimal_mm(value: f64) -> String {
    let formatted = format!("{value:.3}");
    formatted
        .trim_end_matches('0')
        .trim_end_matches('.')
        .replace('.', ",")
}

fn dimensions_mm([w, h]: [f64; 2]) -> String {
    format!("{} × {} mm", decimal_mm(w), decimal_mm(h))
}

fn dimensions_pt(points: [f64; 2]) -> String {
    dimensions_mm(points.map(|p| p * 25.4 / 72.0))
}

/// Position a graphic of a given shape inside its pane. The inner white sheet
/// and the content use the same scale so any new margins are visible.
fn fit_rect(pane: Rect, [w, h]: [f64; 2]) -> (Rect, f64) {
    let scale = (f64::from(pane.width()) / w).min(f64::from(pane.height()) / h);
    (
        Rect::from_center_size(
            pane.center(),
            Vec2::new((w * scale) as f32, (h * scale) as f32),
        ),
        scale,
    )
}

fn draw_page(
    ui: &mut egui::Ui,
    pane: Vec2,
    title: &str,
    shape: [f64; 2],
    content: [f64; 2],
    image: Option<&TextureHandle>,
) {
    ui.vertical(|ui| {
        ui.set_width(pane.x);
        ui.strong(title);
        ui.label(dimensions_pt(shape));
        let (outer, _) = ui.allocate_exact_size(pane, egui::Sense::hover());
        if !ui.is_rect_visible(outer) {
            return;
        }
        let painter = ui.painter_at(outer);
        painter.rect_filled(outer, 6, Color32::from_rgb(231, 237, 232));
        let (sheet, scale) = fit_rect(outer.shrink(8.0), shape);
        painter.rect_filled(sheet, 0, Color32::WHITE);
        if let Some(image) = image {
            let content = Vec2::new((content[0] * scale) as f32, (content[1] * scale) as f32);
            let tile = Rect::from_center_size(sheet.center(), content);
            painter.image(
                image.id(),
                tile,
                Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        }
        painter.rect_stroke(
            sheet,
            0,
            Stroke::new(1.0_f32, art::QUIET),
            egui::StrokeKind::Inside,
        );
    });
}

fn option(ui: &mut egui::Ui, group: &str, value: &str, selected: bool) -> bool {
    art::option(ui, selected, value, &format!("{group}: {value}"))
}

fn number(ui: &mut egui::Ui, label: &str, value: &mut String) -> bool {
    let label = ui.label(label);
    ui.add(
        egui::TextEdit::singleline(value)
            .desired_width(68.0)
            .char_limit(16),
    )
    .labelled_by(label.id)
    .changed()
}

fn reviewed_thumbnail(
    path: &Path,
    source: &resize::Inspection,
    index: usize,
) -> Result<engine::Thumb, String> {
    let bytes =
        fs::read(path).map_err(|e| format!("No se pudo leer el PDF para la vista previa: {e}"))?;
    if !source.matches_bytes(&bytes) {
        return Err("El PDF cambió desde que lo abriste. Vuelve a elegir el archivo.".into());
    }
    engine::page_detail_from_bytes(&bytes, index)
}

impl App {
    pub(super) fn begin_resize_review(&mut self, ctx: &egui::Context, path: PathBuf) {
        self.draft.status = None;
        self.start_job(
            ctx,
            "Comprobando tamaños de hoja…",
            move || {
                Event::ResizeSource((|| {
                    let inspection = Arc::new(resize::inspect(&path)?);
                    let thumb = reviewed_thumbnail(&path, &inspection, 0)?;
                    Ok(ResizeSource {
                        path,
                        inspection,
                        thumb,
                    })
                })())
            },
            |e| Event::ResizeSource(Err(e)),
        );
    }

    pub(super) fn complete_resize_review(
        &mut self,
        ctx: &egui::Context,
        result: Result<ResizeSource, String>,
    ) {
        match result {
            Ok(source) => {
                self.use_source(source.path);
                self.draft.resize.inspection = Some(source.inspection);
                self.draft.resize.index = 0;
                self.draft.resize.set_image(ctx, Ok(source.thumb));
            }
            Err(error) => {
                let kept = if self.draft.files.is_empty() {
                    ""
                } else {
                    " Tu borrador sigue disponible."
                };
                self.draft.status = Some((false, format!("{error}{kept}")));
            }
        }
    }

    pub(super) fn complete_resize_preview(
        &mut self,
        ctx: &egui::Context,
        result: Result<engine::Thumb, String>,
    ) {
        self.draft.resize.set_image(ctx, result);
    }

    fn show_resize_page(&mut self, ctx: &egui::Context, index: usize) {
        if self.draft.receiver.is_some() || self.draft.resize.index == index {
            return;
        }
        let (Some(path), Some(source)) = (
            self.draft.files.first().cloned(),
            self.draft.resize.inspection.clone(),
        ) else {
            return;
        };
        self.draft.resize.index = index;
        self.draft.resize.image = None;
        self.start_job(
            ctx,
            "Preparando la vista de la hoja…",
            move || Event::ResizePreview(reviewed_thumbnail(&path, &source, index)),
            |e| Event::ResizePreview(Err(e)),
        );
    }

    pub(super) fn resize_options(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let draft = &mut self.draft.resize;
        let Some(source) = draft.inspection.as_ref() else {
            return;
        };
        ui.add_space(10.0);
        let compact = ui.ctx().content_rect().height() <= 520.0;
        ui.horizontal_wrapped(|ui| {
            ui.strong("Formato de salida");
            if compact {
                ui.small("Desplázate para comparar las hojas.");
            }
        });
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            for preset in Preset::ALL {
                ui.push_id(preset.label(), |ui| {
                    if option(
                        ui,
                        "Formato de salida",
                        preset.label(),
                        draft.preset == preset,
                    ) {
                        draft.preset = preset;
                        changed = true;
                    }
                });
            }
        });
        if draft.preset == Preset::Custom {
            ui.horizontal_wrapped(|ui| {
                changed |= number(ui, "Ancho (mm)", &mut draft.width);
                changed |= number(ui, "Alto (mm)", &mut draft.height);
            });
        } else {
            ui.strong("Orientación");
            ui.horizontal_wrapped(|ui| {
                for value in [
                    resize::Orientation::Preserve,
                    resize::Orientation::Portrait,
                    resize::Orientation::Landscape,
                ] {
                    let label = orientation_label(value);
                    ui.push_id(label, |ui| {
                        if option(ui, "Orientación", label, draft.orientation == value) {
                            draft.orientation = value;
                            changed = true;
                        }
                    });
                }
            });
        }
        if changed {
            self.draft.current = None;
            self.draft.status = None;
        }
        ui.label("Se ajusta todo el PDF, sin deformar ni recortar su contenido visible.");
        let fit = match draft
            .request()
            .and_then(|request| source.fit(draft.index, request))
        {
            Ok(fit) => fit,
            Err(error) => {
                ui.colored_label(Color32::from_rgb(146, 46, 26), error);
                return;
            }
        };
        ui.add_space(8.0);
        let mut navigate = None;
        ui.horizontal_wrapped(|ui| {
            ui.strong(format!("Hoja {} de {}", draft.index + 1, source.len()));
            if ui
                .add_enabled_ui(draft.index > 0, |ui| {
                    art::icon_button(ui, art::Icon::ArrowLeft, "Hoja anterior")
                })
                .inner
                .clicked()
            {
                navigate = Some(draft.index - 1);
            }
            if ui
                .add_enabled_ui(draft.index + 1 < source.len(), |ui| {
                    art::icon_button(ui, art::Icon::ArrowRight, "Hoja siguiente")
                })
                .inner
                .clicked()
            {
                navigate = Some(draft.index + 1);
            }
        });
        let image = draft.image.as_ref().and_then(|value| value.as_ref().ok());
        match &draft.image {
            Some(Err(error)) => {
                ui.colored_label(TINTA, format!("Vista previa no disponible: {error}"));
            }
            None => {
                ui.spinner();
            }
            Some(Ok(_)) => {}
        }
        let width = ui.available_width();
        let height = if compact { 117.0 } else { 151.0 };
        if width >= 260.0 {
            let pane = Vec2::new((width - ui.spacing().item_spacing.x) / 2.0, height);
            ui.horizontal_top(|ui| {
                draw_page(ui, pane, "Antes", fit.source, fit.source, image);
                draw_page(ui, pane, "Después", fit.target, fit.content, image);
            });
        } else {
            let pane = Vec2::new(width, height);
            draw_page(ui, pane, "Antes", fit.source, fit.source, image);
            draw_page(ui, pane, "Después", fit.target, fit.content, image);
        }
        if let Some(index) = navigate {
            self.show_resize_page(ctx, index);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_and_custom_have_physical_sizes_and_explicit_orientation() {
        let mut draft = ResizeDraft::default();
        let request = draft.request().unwrap();
        assert_eq!(request.size.micrometers(), [210_000, 297_000]);
        assert_eq!(request.orientation, resize::Orientation::Preserve);
        draft.preset = Preset::Legal;
        draft.orientation = resize::Orientation::Landscape;
        let request = draft.request().unwrap();
        assert_eq!(request.size.micrometers(), [215_900, 355_600]);
        assert_eq!(request.orientation, resize::Orientation::Landscape);
        draft.preset = Preset::Custom;
        draft.width = "236,5".into();
        draft.height = "150.25".into();
        let request = draft.request().unwrap();
        assert_eq!(request.size.micrometers(), [236_500, 150_250]);
        assert_eq!(request.orientation, resize::Orientation::Exact);
        draft.height = "0".into();
        assert!(draft.request().is_err());
        assert!(!draft.ready());
    }

    #[test]
    fn sheet_and_content_share_the_same_coordinate_scale() {
        let pane = Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(120.0, 200.0));
        let (sheet, scale) = fit_rect(pane, [600.0, 400.0]);
        assert_eq!(sheet.size(), Vec2::new(120.0, 80.0));
        assert_eq!(sheet.center(), pane.center());
        assert_eq!(scale, 0.2);
        assert_eq!(dimensions_pt([612.0, 792.0]), "215,9 × 279,4 mm");
    }

    fn pdf_fixture(path: &Path) {
        use lopdf::{Document, dictionary};

        let mut pdf = Document::with_version("1.7");
        let tree = pdf.new_object_id();
        let page = pdf.add_object(dictionary! {
            "Type" => "Page", "Parent" => tree,
            "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
        });
        let kids = vec![page.into()];
        pdf.objects.insert(
            tree,
            dictionary! { "Type" => "Pages", "Kids" => kids, "Count" => 1 }.into(),
        );
        let root = pdf.add_object(dictionary! {"Type" => "Catalog", "Pages" => tree});
        pdf.trailer.set("Root", root);
        pdf.save(path).unwrap();
    }

    #[test]
    fn preview_rejects_an_edited_source_before_rendering() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("origen.pdf");
        pdf_fixture(&path);

        let inspection = resize::inspect(&path).unwrap();
        let mut bytes = fs::read(&path).unwrap();
        let width = bytes.windows(3).position(|word| word == b"612").unwrap();
        bytes[width + 2] = b'3';
        fs::write(&path, bytes).unwrap();
        let error = reviewed_thumbnail(&path, &inspection, 0).err().unwrap();
        assert!(error.contains("cambió"), "{error}");
    }

    #[test]
    fn a_new_size_does_not_relabel_the_saved_copy() {
        use super::super::{SavedCopy, Tool};

        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("origen.pdf");
        pdf_fixture(&path);
        let mut app = App::default();
        app.reset(Some(Tool::Resize));
        app.use_source(path.clone());
        app.draft.resize.inspection = Some(Arc::new(resize::inspect(&path).unwrap()));

        let a4 = app.edition(Tool::Resize);
        assert!(a4.summary.contains("A4"));
        app.draft.saved = Some((
            SavedCopy {
                path: temp.path().join("copia-a4.pdf"),
                details: String::new(),
                edition: a4.clone(),
            },
            0.0,
        ));

        app.draft.resize.preset = Preset::Custom;
        app.draft.resize.width = "188,25".into();
        app.draft.current = None;
        let edited = app.edition(Tool::Resize);
        assert!(!Arc::ptr_eq(&edited, &a4));
        assert!(edited.summary.contains("188,25"));
        let (_, saved_request) = app
            .draft
            .saved
            .as_ref()
            .unwrap()
            .0
            .edition
            .resize_plan()
            .unwrap();
        assert_eq!(saved_request.size.micrometers(), [210_000, 297_000]);

        app.draft.resize.preset = Preset::A4;
        app.draft.current = None;
        assert!(Arc::ptr_eq(&app.edition(Tool::Resize), &a4));
    }
}
