use crate::engine::{self, PageSpec, Thumb};
use eframe::egui::{self, Color32, RichText, TextureHandle, Vec2};
use std::{
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver},
    thread,
};
#[path = "art.rs"]
mod art;
#[path = "edition.rs"]
mod edition;
#[path = "motion.rs"]
mod motion;
#[path = "photo_thumbs.rs"]
mod photo_thumbs;
#[path = "workbench.rs"]
mod workbench;
use edition::Edition;
use std::{collections::HashMap, sync::Arc};

const CALIZA: Color32 = Color32::from_rgb(246, 240, 228);
const PAPEL: Color32 = Color32::from_rgb(255, 252, 245);
const TINTA: Color32 = Color32::from_rgb(25, 45, 42);
const CENOTE: Color32 = Color32::from_rgb(9, 88, 79);
const AGUA: Color32 = Color32::from_rgb(206, 234, 224);

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Tool {
    Merge,
    Compress,
    Organize,
    Extract,
    Photos,
    Images,
    Ocr,
}
impl Tool {
    fn title(self) -> &'static str {
        match self {
            Self::Merge => "Unir PDFs",
            Self::Compress => "Comprimir PDF",
            Self::Organize => "Organizar páginas",
            Self::Extract => "Extraer páginas",
            Self::Photos => "Fotos a PDF",
            Self::Images => "PDF a imágenes",
            Self::Ocr => "Reconocer texto",
        }
    }
    fn description(self) -> &'static str {
        match self {
            Self::Merge => "Varios archivos en uno",
            Self::Compress => "Reducir el peso del archivo",
            Self::Organize => "Girar, ordenar o quitar",
            Self::Extract => "Guardar solo las que necesitas",
            Self::Photos => "Convertir fotos en un documento",
            Self::Images => "Guardar una imagen por página",
            Self::Ocr => "Buscar y copiar texto de un escaneo",
        }
    }
    fn action(self) -> &'static str {
        match self {
            Self::Merge | Self::Compress | Self::Organize | Self::Extract | Self::Ocr => {
                "Guardar una copia…"
            }
            Self::Photos => "Crear PDF con fotos",
            Self::Images => "Exportar a una carpeta nueva…",
        }
    }
    fn multi(self) -> bool {
        matches!(self, Self::Merge | Self::Photos)
    }
    fn previews(self) -> bool {
        matches!(self, Self::Organize | Self::Extract | Self::Images)
    }
}

#[derive(Clone)]
struct Page {
    index: usize,
    turns: i32,
    selected: bool,
}
enum Event {
    Preview(Result<(usize, Vec<Thumb>), String>),
    Done(Result<SavedCopy, String>),
}
struct SavedCopy {
    path: PathBuf,
    details: String,
    edition: Arc<Edition>,
}
struct Draft {
    current: Option<Arc<Edition>>,
    removed: Option<(usize, PathBuf)>,
    photos: photo_thumbs::Cache,
    files: Vec<PathBuf>,
    pages: Vec<Page>,
    textures: Vec<TextureHandle>,
    focus: Option<usize>,
    history: Vec<(Vec<Page>, Option<usize>)>,
    format: &'static str,
    dpi: u32,
    lang: &'static str,
    folder_name: String,
    receiver: Option<Receiver<Event>>,
    busy: String,
    status: Option<(bool, String)>,
    saved: Option<(SavedCopy, f64)>,
    file_swap: Option<motion::Swap>,
    page_swap: Option<motion::Swap>,
}
#[derive(Default)]
struct App {
    draft: Draft,
    parked: HashMap<Tool, Draft>,
    recent: Option<Tool>,
    tool: Option<Tool>,
    replacement: Option<PathBuf>,
    logo: Option<TextureHandle>,
}
impl Default for Draft {
    fn default() -> Self {
        Self {
            current: None,
            removed: None,
            photos: Default::default(),
            files: vec![],
            pages: vec![],
            textures: vec![],
            focus: None,
            history: vec![],
            format: "jpg",
            dpi: 150,
            lang: "spa",
            folder_name: String::new(),
            receiver: None,
            busy: String::new(),
            status: None,
            saved: None,
            file_swap: None,
            page_swap: None,
        }
    }
}
impl App {
    fn reset(&mut self, tool: Option<Tool>) {
        if self.draft.receiver.is_some() {
            return;
        }
        if let Some(previous) = self.tool.take() {
            let draft = std::mem::take(&mut self.draft);
            if !draft.files.is_empty() || draft.saved.is_some() || draft.removed.is_some() {
                self.parked.insert(previous, draft);
                self.recent = Some(previous);
            }
        }
        self.tool = tool;
        if let Some(tool) = tool {
            self.draft = self.parked.remove(&tool).unwrap_or_default();
        }
    }
    fn edition(&mut self, tool: Tool) -> Arc<Edition> {
        if let Some(current) = &self.draft.current {
            return current.clone();
        }
        let value = Edition::new(tool, &self.draft);
        let current = match &self.draft.saved {
            Some((saved, _)) if *saved.edition == value => saved.edition.clone(),
            _ => Arc::new(value),
        };
        self.draft.current = Some(current.clone());
        current
    }
    fn spawn(
        &mut self,
        ctx: &egui::Context,
        label: &str,
        job: impl FnOnce() -> Event + Send + 'static,
    ) {
        let (tx, rx) = mpsc::channel();
        self.draft.receiver = Some(rx);
        self.draft.busy = label.into();
        self.draft.status = None;

        let ctx = ctx.clone();
        thread::spawn(move || {
            let event =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(job)).unwrap_or_else(|_| {
                    Event::Done(Err("La operación se interrumpió inesperadamente.".into()))
                });
            let _ = tx.send(event);
            ctx.request_repaint();
        });
    }
    fn poll(&mut self, ctx: &egui::Context) {
        let event = self
            .draft
            .receiver
            .as_ref()
            .and_then(|r| match r.try_recv() {
                Ok(e) => Some(e),
                Err(mpsc::TryRecvError::Disconnected) => Some(Event::Done(Err(
                    "El proceso terminó inesperadamente.".into(),
                ))),
                Err(mpsc::TryRecvError::Empty) => None,
            });
        if let Some(event) = event {
            self.draft.receiver = None;
            self.draft.busy.clear();
            match event {
                Event::Preview(Ok((count, thumbs))) => {
                    self.draft.textures = thumbs
                        .into_iter()
                        .enumerate()
                        .filter_map(|(i, t)| {
                            if t.width == 0
                                || t.height == 0
                                || t.rgba.len() != t.width.checked_mul(t.height)?.checked_mul(4)?
                            {
                                return None;
                            }
                            Some(ctx.load_texture(
                                format!("page-{i}"),
                                egui::ColorImage::from_rgba_unmultiplied(
                                    [t.width, t.height],
                                    &t.rgba,
                                ),
                                Default::default(),
                            ))
                        })
                        .collect();
                    self.draft.current = None;
                    let all = self.tool == Some(Tool::Images);
                    self.draft.pages = (0..count)
                        .map(|index| Page {
                            index,
                            turns: 0,
                            selected: all,
                        })
                        .collect();
                    self.draft.focus = if count > 0 { Some(0) } else { None };
                    self.draft.status = Some((
                        true,
                        format!(
                            "{count} páginas cargadas.{}",
                            if count > 96 {
                                " Las primeras 96 tienen miniatura; todas se pueden seleccionar."
                            } else {
                                ""
                            }
                        ),
                    ));
                }
                Event::Preview(Err(e)) => {
                    self.draft.files.clear();
                    self.draft.current = None;
                    self.draft.status = Some((false, format!("No se pudo abrir el PDF: {e}")));
                }
                Event::Done(result) => match result {
                    Ok(copy) => self.draft.saved = Some((copy, ctx.input(|i| i.time))),
                    Err(e) => {
                        self.draft.status = Some((false, e));
                    }
                },
            }
        }
    }
    fn pick(&mut self, ctx: &egui::Context) {
        let Some(tool) = self.tool else {
            return;
        };
        let dialog = rfd::FileDialog::new();
        let dialog = if tool == Tool::Photos {
            dialog.add_filter("Imágenes", &["jpg", "jpeg", "png"])
        } else {
            dialog.add_filter("PDF", &["pdf"])
        };
        if tool.multi() {
            if let Some(paths) = dialog.pick_files() {
                if tool == Tool::Photos {
                    self.draft.photos.invalidate(&paths);
                }
                self.draft.files.extend(paths);
                self.draft.file_swap = None;
                self.draft.status = None;
                self.draft.current = None;
            }
        } else if let Some(path) = dialog.pick_file() {
            if !self.draft.files.is_empty() {
                self.replacement = Some(path);
            } else {
                self.replace_source(ctx, tool, path);
            }
        }
    }
    fn replace_source(&mut self, ctx: &egui::Context, tool: Tool, path: PathBuf) {
        self.draft.folder_name = format!(
            "{}-imagenes",
            path.file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("documento")
        );
        self.draft.files = vec![path.clone()];
        self.draft.pages.clear();
        self.draft.page_swap = None;
        self.draft.textures.clear();
        self.draft.history.clear();
        self.draft.focus = None;
        self.draft.status = None;
        self.draft.current = None;
        if tool.previews() {
            self.spawn(ctx, "Preparando páginas y miniaturas…", move || {
                Event::Preview(engine::inspect(&path))
            });
        }
    }
    fn snapshot(&mut self) {
        self.draft
            .history
            .push((self.draft.pages.clone(), self.draft.focus));
    }
    fn suggested_name(&self, tool: Tool) -> String {
        let stem = self
            .draft
            .files
            .first()
            .and_then(|p| p.file_stem())
            .and_then(|s| s.to_str())
            .unwrap_or("documento");
        let suffix = match tool {
            Tool::Merge => "unido",
            Tool::Compress => "comprimido",
            Tool::Organize => "organizado",
            Tool::Extract => "paginas",
            Tool::Photos => "fotos",
            Tool::Ocr => "con-texto",
            Tool::Images => "copia",
        };
        format!("{stem}-{suffix}.pdf")
    }
    fn run(&mut self, ctx: &egui::Context) {
        let Some(tool) = self.tool else { return };
        if self.draft.files.is_empty()
            || (tool == Tool::Merge && self.draft.files.len() < 2)
            || self.draft.receiver.is_some()
        {
            return;
        }
        let files = self.draft.files.clone();
        let first = files[0].clone();
        let specs: Vec<PageSpec> = self
            .draft
            .pages
            .iter()
            .filter(|p| tool == Tool::Organize || p.selected)
            .map(|p| PageSpec {
                index: p.index,
                turns: p.turns,
            })
            .collect();
        if tool.previews() && specs.is_empty() {
            self.draft.status = Some((false, "Selecciona al menos una página.".into()));
            return;
        }
        let dir = first.parent().unwrap_or(Path::new("."));
        let format = self.draft.format.to_string();
        let dpi = self.draft.dpi;
        let lang = self.draft.lang.to_string();
        let target = if tool == Tool::Images {
            let name = self.draft.folder_name.trim();
            if name.is_empty() || name == "." || name == ".." || name.contains(['/', '\\']) {
                self.draft.status = Some((
                    false,
                    "Escribe un nombre de carpeta válido, sin barras.".into(),
                ));
                return;
            }
            let Some(parent) = rfd::FileDialog::new()
                .set_directory(dir)
                .set_title("Elige la carpeta donde crear la carpeta de imágenes")
                .pick_folder()
            else {
                return;
            };
            // The destination is a new child; save::folder refuses existing targets.
            parent.join(name)
        } else {
            let Some(path) = rfd::FileDialog::new()
                .set_directory(dir)
                .set_title("Guardar como archivo nuevo")
                .set_file_name(self.suggested_name(tool))
                .add_filter("PDF", &["pdf"])
                .save_file()
            else {
                return;
            };
            path
        };
        let edition = self.edition(tool);
        self.spawn(
            ctx,
            if tool == Tool::Ocr {
                "Reconociendo texto…"
            } else {
                "Guardando copia…"
            },
            move || {
                let result: Result<String, String> = (|| match tool {
                    Tool::Merge => {
                        crate::save::pdf_copy(&files, &target, |p| engine::merge(&files, p))?;
                        Ok(String::new())
                    }
                    Tool::Photos => {
                        crate::save::pdf_copy(&files, &target, |p| engine::photos(&files, p))?;
                        Ok(String::new())
                    }
                    Tool::Organize | Tool::Extract => {
                        crate::save::pdf_copy(&files, &target, |p| {
                            engine::arrange(&first, &specs, p)
                        })?;
                        Ok(String::new())
                    }
                    Tool::Compress => {
                        let (before, after) = crate::save::pdf_copy(&files, &target, |p| {
                            engine::compress(&first, p)
                        })?;
                        let warning = if after >= before {
                            " No se redujo el tamaño; se guardó una copia sin cambios."
                        } else {
                            ""
                        };
                        Ok(format!(
                            "Antes: {} · Después: {}.{warning}",
                            workbench::readable_size(before),
                            workbench::readable_size(after)
                        ))
                    }
                    Tool::Images => {
                        let indexes: Vec<usize> = specs.iter().map(|p| p.index).collect();
                        let paths = crate::save::folder(&target, |p| {
                            engine::export_images(&first, &indexes, p, &format, dpi)
                        })?;
                        Ok(format!("Se exportaron {} imágenes.", paths.len()))
                    }
                    Tool::Ocr => {
                        let crate::ocr::Report { processed, total } =
                            crate::save::pdf_copy(&files, &target, |p| {
                                crate::ocr::run(&first, p, &lang)
                            })?;
                        let note = if processed < total {
                            "; las otras ya tenían texto"
                        } else {
                            ""
                        };
                        Ok(format!(
                            "Se procesaron {processed} de {total} páginas{note}."
                        ))
                    }
                })();
                Event::Done(result.map(|details| SavedCopy {
                    path: target,
                    details,
                    edition,
                }))
            },
        );
    }
    fn home(&mut self, ui: &mut egui::Ui) {
        const GAP: f32 = 12.0;
        const MIN_TILE: f32 = 180.0;
        let available = ui.available_width();
        let columns = if available >= 4.0 * MIN_TILE + 3.0 * GAP {
            4
        } else if available >= 2.0 * MIN_TILE + GAP {
            2
        } else {
            1
        };
        let gutters = GAP * (columns - 1) as f32;
        // Keep the next group discoverable at the minimum window height.
        let max_tile = if columns == 4 { 236.0 } else { 216.0 };
        let tile = ((available - gutters) / columns as f32).min(max_tile);
        let width = columns as f32 * tile + gutters;
        ui.vertical_centered(|ui| {
            ui.allocate_ui_with_layout(
                Vec2::new(width, 0.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_width(width);
                    ui.spacing_mut().item_spacing.x = GAP;
                    self.home_tools(ui, columns, tile);
                },
            );
        });
    }
    fn home_tools(&mut self, ui: &mut egui::Ui, columns: usize, card_width: f32) {
        if let Some(tool) = self.recent
            && let Some(draft) = self.parked.get(&tool)
        {
            let file = draft
                .files
                .first()
                .or_else(|| draft.removed.as_ref().map(|r| &r.1))
                .or_else(|| draft.saved.as_ref().map(|s| &s.0.path));
            if let Some(file) = file {
                if ui
                    .add(
                        egui::Button::new(format!(
                            "Continuar con {}",
                            file.file_name().unwrap_or_default().to_string_lossy()
                        ))
                        .truncate(),
                    )
                    .on_hover_text(tool.title())
                    .clicked()
                {
                    self.reset(Some(tool));
                    return;
                }
                ui.add_space(12.0);
            }
        }
        let groups: [(&str, &[Tool]); 2] = [
            (
                "Trabajar con PDFs",
                &[Tool::Merge, Tool::Compress, Tool::Organize, Tool::Extract],
            ),
            (
                "Convertir y reconocer texto",
                &[Tool::Photos, Tool::Images, Tool::Ocr],
            ),
        ];
        for (title, tools) in groups {
            ui.label(RichText::new(title).size(17.0).strong().color(TINTA));
            ui.add_space(4.0);
            for row in tools.chunks(columns) {
                let mut selected = None;
                ui.horizontal(|ui| {
                    for &tool in row {
                        if art::card(ui, tool, card_width).clicked() {
                            selected = Some(tool);
                        }
                    }
                });
                if selected.is_some() {
                    self.reset(selected);
                    return;
                }
                ui.add_space(8.0);
            }
            ui.add_space(13.0);
        }
    }
    fn saved_card(&mut self, ui: &mut egui::Ui) {
        let Some(tool) = self.tool else { return };
        let current = self.edition(tool);
        let Some((copy, started)) = &self.draft.saved else {
            return;
        };
        let t = motion::one_shot(ui.ctx(), *started, motion::SAVED_SECONDS);
        let unchanged = Arc::ptr_eq(&current, &copy.edition)
            && self.draft.receiver.is_none()
            && !matches!(self.draft.status, Some((false, _)));
        let mut open = false;
        egui::Frame::new()
            .fill(art::blend(PAPEL, AGUA, t))
            .corner_radius(7)
            .inner_margin(6)
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.strong(if unchanged {
                        "Copia guardada"
                    } else {
                        "Última copia"
                    });
                    open = ui
                        .button(if tool == Tool::Images {
                            "Abrir carpeta"
                        } else {
                            "Abrir copia"
                        })
                        .clicked();
                });
                ui.label(&copy.edition.summary);
                ui.add(
                    egui::Label::new(copy.path.file_name().unwrap_or_default().to_string_lossy())
                        .truncate(),
                )
                .on_hover_text(copy.path.display().to_string());
                if !copy.details.is_empty() {
                    ui.label(&copy.details);
                }
            });
        if open && let Err(e) = open_result(&copy.path) {
            self.draft.status = Some((
                false,
                format!("La copia está guardada, pero no se pudo abrir: {e}"),
            ));
        }
    }
}

fn open_result(path: &Path) -> std::io::Result<()> {
    let path = path.canonicalize()?;
    #[cfg(target_os = "windows")]
    let cmd = "explorer.exe";
    #[cfg(target_os = "macos")]
    let cmd = "open";
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let cmd = "xdg-open";
    let mut child = std::process::Command::new(cmd).arg(path).spawn()?;
    thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}
impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll(ctx);
        egui::TopBottomPanel::top("header")
            .frame(egui::Frame::new().fill(PAPEL).inner_margin(14))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if let Some(logo) = &self.logo {
                        ui.add(egui::Image::new((logo.id(), Vec2::splat(35.0))));
                    }
                    ui.label(RichText::new("Pliego").size(24.0).strong().color(TINTA));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new("Trabajo local").color(CENOTE).size(12.0));
                    });
                });
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(CALIZA).inner_margin(20))
            .show(ctx, |ui| {
                if self.tool.is_none() {
                    egui::ScrollArea::vertical().show(ui, |ui| self.home(ui));
                } else {
                    self.work(ui, ctx);
                }
            });
    }
}
pub fn launch() -> eframe::Result {
    let icon = art::badge();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Pliego")
            .with_app_id("local.anam.Pliego")
            .with_icon(icon.clone())
            .with_inner_size([1000.0, 760.0])
            .with_min_inner_size([560.0, 480.0]),
        #[cfg(windows)]
        renderer: eframe::Renderer::Wgpu,
        #[cfg(windows)]
        wgpu_options: windows_graphics(),
        ..Default::default()
    };
    eframe::run_native(
        "Pliego",
        options,
        Box::new(move |cc| {
            let mut visuals = egui::Visuals::light();
            visuals.override_text_color = Some(TINTA);
            visuals.widgets.active.bg_fill = AGUA;
            visuals.selection.bg_fill = AGUA;
            visuals.selection.stroke = egui::Stroke::new(1.0_f32, CENOTE);
            cc.egui_ctx.set_visuals(visuals);
            let logo = cc.egui_ctx.load_texture(
                "Pliegue de luz",
                egui::ColorImage::from_rgba_unmultiplied(
                    [icon.width as usize, icon.height as usize],
                    &icon.rgba,
                ),
                Default::default(),
            );
            Ok(Box::new(App {
                logo: Some(logo),
                ..App::default()
            }))
        }),
    )
}

#[cfg(windows)]
fn windows_graphics() -> eframe::egui_wgpu::WgpuConfiguration {
    // Use Windows' built-in Direct3D 12 (including WARP on machines without
    // a compatible GPU) and the built-in shader compiler, with no extra DLLs.
    use eframe::egui_wgpu::{WgpuConfiguration, WgpuSetupCreateNew};
    use wgpu::{BackendOptions, Backends, Dx12BackendOptions, Dx12Compiler, InstanceDescriptor};
    let setup = WgpuSetupCreateNew {
        instance_descriptor: InstanceDescriptor {
            backends: Backends::DX12,
            backend_options: BackendOptions {
                dx12: Dx12BackendOptions {
                    shader_compiler: Dx12Compiler::Fxc,
                    ..Default::default()
                },
                ..Default::default()
            },
            ..Default::default()
        },
        ..Default::default()
    };
    WgpuConfiguration {
        wgpu_setup: setup.into(),
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_reverts_to_saved_recipe_after_collision_and_session_switch() {
        let ctx = egui::Context::default();
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("original.pdf");
        let target = dir.path().join("copia.pdf");
        std::fs::write(&source, b"original").unwrap();
        std::fs::write(&target, b"saved").unwrap();
        let mut app = App {
            tool: Some(Tool::Extract),
            ..Default::default()
        };
        app.draft.files.push(source.clone());
        app.draft.pages = (0..4)
            .map(|index| Page {
                index,
                turns: 0,
                selected: index == 1 || index == 3,
            })
            .collect();
        let saved = app.edition(Tool::Extract);
        assert_eq!(saved.summary, "2 páginas (2 y 4)");
        app.draft.saved = Some((
            SavedCopy {
                path: target.clone(),
                details: String::new(),
                edition: saved.clone(),
            },
            0.0,
        ));
        app.draft.pages[2].selected = true;
        app.draft.current = None;
        let dirty = app.edition(Tool::Extract);
        assert!(!Arc::ptr_eq(&dirty, &saved));
        assert!(Arc::ptr_eq(&dirty, &app.edition(Tool::Extract)));
        let out = target.clone();
        app.spawn(&ctx, "Guardando copia…", move || {
            let collision = crate::save::pdf_copy(&[source], &out, |_| -> Result<(), String> {
                panic!("must not write")
            })
            .unwrap_err();
            Event::Done(Err(collision))
        });
        assert!(app.draft.saved.is_some());
        app.reset(None);
        assert!(app.tool == Some(Tool::Extract));
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while app.draft.receiver.is_some() {
            assert!(std::time::Instant::now() < deadline);
            app.poll(&ctx);
            std::thread::yield_now();
        }
        assert!(matches!(app.draft.status, Some((false, _))));
        assert_eq!(std::fs::read(&target).unwrap(), b"saved");
        app.reset(None);
        app.reset(Some(Tool::Organize));
        app.reset(None);
        app.reset(Some(Tool::Extract));
        assert!(app.draft.pages[2].selected);
        assert_eq!(app.draft.saved.as_ref().unwrap().0.path, target);
        app.draft.pages[2].selected = false;
        app.draft.current = None;
        assert!(Arc::ptr_eq(&saved, &app.edition(Tool::Extract)));
    }
    #[test]
    fn portable_session_keeps_order_rotation_focus_and_export_options() {
        let mut app = App::default();
        app.reset(Some(Tool::Organize));
        app.draft.files.push("primero.pdf".into());
        app.draft.pages = vec![
            Page {
                index: 2,
                turns: 1,
                selected: false,
            },
            Page {
                index: 0,
                turns: 0,
                selected: false,
            },
        ];
        app.draft.focus = Some(2);
        app.reset(None);
        app.reset(Some(Tool::Images));
        app.draft.files.push("segundo.pdf".into());
        app.draft.format = "png";
        app.draft.dpi = 300;
        app.draft.folder_name = "láminas".into();
        app.reset(None);
        app.reset(Some(Tool::Organize));
        assert_eq!(app.draft.pages[0].index, 2);
        assert_eq!(app.draft.pages[0].turns, 1);
        assert_eq!(app.draft.focus, Some(2));
        app.reset(None);
        app.reset(Some(Tool::Images));
        assert_eq!(app.draft.format, "png");
        assert_eq!(app.draft.dpi, 300);
        assert_eq!(app.draft.folder_name, "láminas");
    }
    #[test]
    fn rotate_button_animates_the_actual_preview() {
        fn text_pos(shape: &egui::Shape, label: &str) -> Option<egui::Pos2> {
            match shape {
                egui::Shape::Text(t) if t.galley.text() == label => {
                    Some(t.visual_bounding_rect().center())
                }
                egui::Shape::Vec(items) => items.iter().find_map(|s| text_pos(s, label)),
                _ => None,
            }
        }
        fn image_bounds(shape: &egui::Shape, id: egui::TextureId) -> Option<Vec2> {
            match shape {
                egui::Shape::Mesh(mesh) if mesh.texture_id == id => {
                    Some(shape.visual_bounding_rect().size())
                }
                egui::Shape::Vec(items) => items.iter().find_map(|s| image_bounds(s, id)),
                _ => None,
            }
        }
        let ctx = egui::Context::default();
        let mut app = App {
            tool: Some(Tool::Organize),
            draft: Draft {
                focus: Some(0),
                ..Default::default()
            },
            ..App::default()
        };
        app.draft.files.push(PathBuf::from("muestra.pdf"));
        app.draft.pages.push(Page {
            index: 0,
            turns: 0,
            selected: true,
        });
        let texture = ctx.load_texture(
            "muestra",
            egui::ColorImage::filled([64, 32], Color32::WHITE),
            Default::default(),
        );
        let id = texture.id();
        app.draft.textures.push(texture);
        let mut frame = |time, events| {
            ctx.run(
                egui::RawInput {
                    time: Some(time),
                    events,
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        Vec2::new(960.0, 740.0),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| app.work(ui, ctx));
                },
            )
        };
        let _ = frame(0.0, vec![]);
        let before = frame(0.1, vec![]);
        let rotate = before
            .shapes
            .iter()
            .find_map(|s| text_pos(&s.shape, "Girar 90°"))
            .unwrap();
        let size = before
            .shapes
            .iter()
            .find_map(|s| image_bounds(&s.shape, id))
            .unwrap();
        assert!(size.x > size.y);
        let button_event = |pressed| egui::Event::PointerButton {
            pos: rotate,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let _ = frame(
            0.2,
            vec![egui::Event::PointerMoved(rotate), button_event(true)],
        );
        let after_click = frame(0.22, vec![button_event(false)]);
        let size = after_click
            .shapes
            .iter()
            .find_map(|s| image_bounds(&s.shape, id))
            .unwrap();
        assert!(size.x > size.y, "no debe saltar al ángulo final");
        let after = frame(0.9, vec![]);
        let size = after
            .shapes
            .iter()
            .find_map(|s| image_bounds(&s.shape, id))
            .unwrap();
        assert!(size.y > size.x);
        assert_eq!(app.draft.pages[0].turns, 1);
        assert_eq!(app.draft.history.len(), 1);
    }

    #[test]
    fn home_tiles_keep_their_ratio_and_text_as_columns_change() {
        let tools = [
            Tool::Merge,
            Tool::Compress,
            Tool::Organize,
            Tool::Extract,
            Tool::Photos,
            Tool::Images,
            Tool::Ocr,
        ];
        // Cover the narrowest tiles at each breakpoint as well as real window widths.
        for (width, columns) in [(340.0, 1), (388.0, 2), (560.0, 2), (772.0, 4), (1000.0, 4)] {
            let ctx = egui::Context::default();
            let mut app = App::default();
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        Vec2::new(width, 1300.0),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| app.home(ui));
                },
            );
            let tiles: Vec<_> = output
                .shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    egui::Shape::Rect(r) if r.fill == PAPEL => Some(r.rect.expand(0.8)),
                    _ => None,
                })
                .collect();
            assert_eq!(tiles.len(), tools.len(), "width {width}");
            assert!(tiles[0].top() < 50.0, "no spacer above the tools");
            assert_eq!(
                tiles
                    .iter()
                    .take_while(|r| r.top() == tiles[0].top())
                    .count(),
                columns,
            );
            let row_center = (tiles[0].left() + tiles[columns - 1].right()) * 0.5;
            assert!((row_center - width * 0.5).abs() < 1.0);
            for (tile, tool) in tiles.iter().zip(tools) {
                assert!((tile.width() / tile.height() - 1.5).abs() < 0.01);
                assert!(tile.left() >= 0.0 && tile.right() <= width);
                for label in [tool.title(), tool.description()] {
                    let bounds = output
                        .shapes
                        .iter()
                        .find_map(|s| match &s.shape {
                            egui::Shape::Text(t) if t.galley.text() == label => {
                                Some(t.visual_bounding_rect())
                            }
                            _ => None,
                        })
                        .unwrap();
                    assert!(tile.contains_rect(bounds), "{label} overflowed at {width}");
                }
            }
        }
    }

    #[test]
    fn home_and_all_tool_views_render_headlessly() {
        let ctx = egui::Context::default();
        let mut app = App::default();
        for tool in [
            None,
            Some(Tool::Merge),
            Some(Tool::Compress),
            Some(Tool::Organize),
            Some(Tool::Extract),
            Some(Tool::Photos),
            Some(Tool::Images),
            Some(Tool::Ocr),
        ] {
            app.reset(tool);
            if tool.is_some() {
                app.draft.files.push(PathBuf::from("ejemplo.pdf"));
                if tool.is_some_and(Tool::previews) {
                    app.draft.pages = (0..3)
                        .map(|index| Page {
                            index,
                            turns: 0,
                            selected: true,
                        })
                        .collect();
                    app.draft.focus = Some(0);
                }
            }
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    if tool.is_some() {
                        app.work(ui, ctx);
                    } else {
                        app.home(ui);
                    }
                });
            });
        }
    }
}
