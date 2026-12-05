use crate::engine::{self, PageSpec, Thumb};
use eframe::egui::{self, Color32, RichText, TextureHandle, Vec2};
use std::{
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver},
    thread,
};
#[path = "art.rs"]
mod art;
#[path = "motion.rs"]
mod motion;
#[path = "workbench.rs"]
mod workbench;

const CALIZA: Color32 = Color32::from_rgb(246, 240, 228);
const PAPEL: Color32 = Color32::from_rgb(255, 252, 245);
const TINTA: Color32 = Color32::from_rgb(25, 45, 42);
const CENOTE: Color32 = Color32::from_rgb(9, 88, 79);
const AGUA: Color32 = Color32::from_rgb(206, 234, 224);
const SOL: Color32 = Color32::from_rgb(239, 184, 90);

#[derive(Clone, Copy, PartialEq, Eq)]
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
}
struct App {
    tool: Option<Tool>,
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
    intro: Option<f64>,
    logo: Option<TextureHandle>,
}
impl Default for App {
    fn default() -> Self {
        Self {
            tool: None,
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
            intro: None,
            logo: None,
        }
    }
}
impl App {
    fn reset(&mut self, tool: Option<Tool>) {
        *self = Self {
            tool,
            intro: self.intro,
            logo: self.logo.take(),
            ..Default::default()
        };
    }
    fn spawn(
        &mut self,
        ctx: &egui::Context,
        label: &str,
        job: impl FnOnce() -> Event + Send + 'static,
    ) {
        let (tx, rx) = mpsc::channel();
        self.receiver = Some(rx);
        self.busy = label.into();
        self.status = None;
        self.saved = None;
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
        let event = self.receiver.as_ref().and_then(|r| match r.try_recv() {
            Ok(e) => Some(e),
            Err(mpsc::TryRecvError::Disconnected) => Some(Event::Done(Err(
                "El proceso terminó inesperadamente.".into(),
            ))),
            Err(mpsc::TryRecvError::Empty) => None,
        });
        if let Some(event) = event {
            self.receiver = None;
            self.busy.clear();
            match event {
                Event::Preview(Ok((count, thumbs))) => {
                    self.textures = thumbs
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
                    let all = self.tool == Some(Tool::Images);
                    self.pages = (0..count)
                        .map(|index| Page {
                            index,
                            turns: 0,
                            selected: all,
                        })
                        .collect();
                    self.focus = if count > 0 { Some(0) } else { None };
                    self.status = Some((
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
                    self.files.clear();
                    self.status = Some((false, format!("No se pudo abrir el PDF: {e}")));
                }
                Event::Done(result) => match result {
                    Ok(copy) => self.saved = Some((copy, ctx.input(|i| i.time))),
                    Err(e) => {
                        self.status =
                            Some((false, format!("No se pudo completar la operación: {e}")))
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
                self.files.extend(paths);
                self.file_swap = None;
                self.status = None;
                self.saved = None;
            }
        } else if let Some(path) = dialog.pick_file() {
            self.folder_name = format!(
                "{}-imagenes",
                path.file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("documento")
            );
            self.files = vec![path.clone()];
            self.pages.clear();
            self.page_swap = None;
            self.textures.clear();
            self.history.clear();
            self.focus = None;
            self.status = None;
            self.saved = None;
            if tool.previews() {
                self.spawn(ctx, "Preparando páginas y miniaturas…", move || {
                    Event::Preview(engine::inspect(&path))
                });
            }
        }
    }
    fn snapshot(&mut self) {
        self.history.push((self.pages.clone(), self.focus));
    }
    fn suggested_name(&self, tool: Tool) -> String {
        let stem = self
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
        if self.files.is_empty() {
            return;
        }
        let files = self.files.clone();
        let first = files[0].clone();
        let specs: Vec<PageSpec> = self
            .pages
            .iter()
            .filter(|p| tool == Tool::Organize || p.selected)
            .map(|p| PageSpec {
                index: p.index,
                turns: p.turns,
            })
            .collect();
        if tool.previews() && specs.is_empty() {
            self.status = Some((false, "Selecciona al menos una página.".into()));
            return;
        }
        let dir = first.parent().unwrap_or(Path::new("."));
        let format = self.format.to_string();
        let dpi = self.dpi;
        let lang = self.lang.to_string();
        let target = if tool == Tool::Images {
            let name = self.folder_name.trim();
            if name.is_empty() || name == "." || name == ".." || name.contains(['/', '\\']) {
                self.status = Some((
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
        self.spawn(ctx,"Trabajando… Puedes esperar aquí; tus originales permanecen intactos.",move || {
            let result: Result<String,String>=(|| {
                let display=target.display().to_string();
                match tool {
                    Tool::Merge => { crate::save::pdf_copy(&files,&target, |p| engine::merge(&files,p))?; Ok(format!("PDF unido guardado en: {display}")) },
                    Tool::Photos => { crate::save::pdf_copy(&files,&target, |p| engine::photos(&files,p))?; Ok(format!("PDF creado en: {display}")) },
                    Tool::Organize | Tool::Extract => { crate::save::pdf_copy(&files,&target, |p| engine::arrange(&first,&specs,p))?; Ok(format!("PDF guardado en: {display}")) },
                    Tool::Compress => { let (before,after)=crate::save::pdf_copy(&files,&target, |p| engine::compress(&first,p))?; let warning=if after>=before {" No se redujo el tamaño; se guardó una copia sin cambios."} else {""}; Ok(format!("PDF guardado en: {display}\nPeso: {} → {}.{warning}",workbench::readable_size(before),workbench::readable_size(after))) },
                    Tool::Images => { let indexes:Vec<usize>=specs.iter().map(|p|p.index).collect(); let paths=crate::save::folder(&target, |p| engine::export_images(&first,&indexes,p,&format,dpi))?; Ok(format!("Se exportaron {} imágenes en: {display}",paths.len())) },
                    Tool::Ocr => {
                        let crate::ocr::Report { processed, total } =
                            crate::save::pdf_copy(&files, &target, |p| crate::ocr::run(&first, p, &lang))?;
                        let note = if processed < total { "; las otras ya tenían texto" } else { "" };
                        Ok(format!("PDF guardado en: {display}. Se procesaron {processed} de {total} páginas{note}."))
                    },
                }
            })(); Event::Done(result.map(|details| SavedCopy { path: target, details }))
        });
    }
    fn home(&mut self, ui: &mut egui::Ui) {
        let now = ui.input(|i| i.time);
        let started = *self.intro.get_or_insert(now);
        let reveal = motion::one_shot(ui.ctx(), started, motion::INTRO_SECONDS);
        let width = ui.available_width();
        let (hero, _) = ui.allocate_exact_size(Vec2::new(width, 174.0), egui::Sense::hover());
        let painter = ui.painter_at(hero);
        painter.rect(
            hero,
            12,
            Color32::from_rgb(241, 233, 218),
            egui::Stroke::new(1.0_f32, Color32::from_rgb(225, 214, 194)),
            egui::StrokeKind::Inside,
        );
        let inside = hero.shrink(8.0);
        let artwork = egui::Rect::from_min_max(
            egui::pos2(
                hero.left() + width * if width < 650.0 { 0.59 } else { 0.54 },
                inside.top(),
            ),
            inside.max,
        );
        art::landscape(&painter.with_clip_rect(artwork), artwork, reveal);
        let x = hero.left() + 22.0;
        let point = |y: f32| egui::pos2(x, hero.top() + y);
        painter.text(
            point(24.0),
            egui::Align2::LEFT_TOP,
            "HERRAMIENTAS PARA PDF",
            egui::FontId::monospace(11.0),
            CENOTE,
        );
        let (title, caption, bottom) = if width < 650.0 {
            (
                "¿Qué necesitas\nhacer?",
                "Tu archivo original queda intacto.",
                123.0,
            )
        } else {
            (
                "¿Qué necesitas hacer?",
                "Elige una tarea. Tu archivo original queda intacto.",
                115.0,
            )
        };
        painter.text(
            point(48.0),
            egui::Align2::LEFT_TOP,
            title,
            egui::FontId::proportional(if width < 650.0 { 26.0 } else { 34.0 }),
            TINTA,
        );
        painter.text(
            point(bottom),
            egui::Align2::LEFT_TOP,
            caption,
            egui::FontId::proportional(13.0),
            art::QUIET,
        );
        ui.add_space(18.0);
        let columns = if width >= 600.0 { 2 } else { 1 };
        let gap = ui.spacing().item_spacing.x;
        let card_width = (width - gap * (columns - 1) as f32) / columns as f32;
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
                ui.add_space(4.0);
            }
            ui.add_space(13.0);
        }
    }
    fn saved_card(&mut self, ui: &mut egui::Ui) {
        let Some((copy, started)) = &self.saved else {
            return;
        };
        let t = motion::one_shot(ui.ctx(), *started, motion::SAVED_SECONDS);
        let is_folder = self.tool == Some(Tool::Images);
        let mut open = false;
        ui.add_space(10.0);
        egui::Frame::new()
            .fill(art::blend(PAPEL, AGUA, t))
            .corner_radius(9)
            .inner_margin(12)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(22.0), egui::Sense::hover());
                    art::tick(
                        ui.painter(),
                        rect.translate(Vec2::new(0.0, 3.0 * (1.0 - t))),
                        CENOTE,
                    );
                    ui.label(
                        RichText::new(if is_folder {
                            "Imágenes guardadas"
                        } else {
                            "Copia guardada"
                        })
                        .strong()
                        .color(TINTA),
                    );
                });
                ui.label(RichText::new(&copy.details).color(art::QUIET));
                open = ui
                    .button(if is_folder {
                        "Abrir carpeta"
                    } else {
                        "Abrir resultado"
                    })
                    .clicked();
            });
        if open && let Err(e) = open_result(&copy.path) {
            self.status = Some((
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
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.set_max_width(ui.available_width().min(980.0));
                    let busy = self.receiver.is_some();
                    ui.add_enabled_ui(!busy, |ui| {
                        if self.tool.is_none() {
                            self.home(ui)
                        } else {
                            self.work(ui, ctx)
                        }
                    });
                    if busy {
                        ui.add_space(10.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.spinner();
                            ui.label(&self.busy);
                        });
                    }
                    self.saved_card(ui);
                    if let Some((ok, message)) = &self.status {
                        ui.add_space(10.0);
                        egui::Frame::new()
                            .fill(if *ok {
                                AGUA
                            } else {
                                Color32::from_rgb(255, 226, 211)
                            })
                            .corner_radius(8)
                            .inner_margin(12)
                            .show(ui, |ui| {
                                ui.label(RichText::new(message).color(TINTA));
                            });
                    }
                });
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

#[cfg(test)]
mod tests {
    use super::*;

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
            focus: Some(0),
            ..App::default()
        };
        app.files.push(PathBuf::from("muestra.pdf"));
        app.pages.push(Page {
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
        app.textures.push(texture);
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
        assert_eq!(app.pages[0].turns, 1);
        assert_eq!(app.history.len(), 1);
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
                app.files.push(PathBuf::from("ejemplo.pdf"));
                if tool.is_some_and(Tool::previews) {
                    app.pages = (0..3)
                        .map(|index| Page {
                            index,
                            turns: 0,
                            selected: true,
                        })
                        .collect();
                    app.focus = Some(0);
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
