use crate::{
    compression,
    engine::{self, Thumb},
};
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
#[path = "job_review.rs"]
mod job_review;
#[path = "motion.rs"]
mod motion;
#[path = "page_reorder.rs"]
mod page_reorder;
#[path = "photo_thumbs.rs"]
mod photo_thumbs;
#[path = "resize_ui.rs"]
mod resize_ui;
#[path = "source_review.rs"]
mod source_review;
#[path = "workbench.rs"]
mod workbench;
use edition::Edition;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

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
    Resize,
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
            Self::Resize => "Tamaño de hoja",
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
            Self::Resize => "Cambiar el tamaño físico de todo el PDF",
            Self::Photos => "Convertir fotos en un documento",
            Self::Images => "Guardar una imagen por página",
            Self::Ocr => "Buscar y copiar texto de un escaneo",
        }
    }
    fn action(self) -> &'static str {
        match self {
            Self::Merge
            | Self::Compress
            | Self::Organize
            | Self::Extract
            | Self::Resize
            | Self::Ocr => "Guardar una copia…",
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
type CoverProbe = Result<(usize, Result<Thumb, String>), String>;
type OcrProgress = Arc<Mutex<Option<(usize, usize)>>>;

enum Event {
    Preview(Result<(PathBuf, Vec<engine::PagePreview>), String>),
    ResizeSource(Result<resize_ui::ResizeSource, String>),
    ResizePreview(Result<Thumb, String>),
    Detail(Result<Thumb, String>),
    MergeCovers(Vec<(PathBuf, CoverProbe)>),
    SourceDetail(Result<Thumb, String>),
    Compression(Result<compression::Prepared, String>),
    CompressionInvalidated,
    OcrSearch(Result<Vec<usize>, String>),
    Done(Result<SavedCopy, String>),
}
struct Detail {
    index: usize,
    image: Option<Result<TextureHandle, String>>,
    zoomed: bool,
    jump: String,
}

fn page_texture(ctx: &egui::Context, name: String, t: Thumb) -> Option<TextureHandle> {
    if t.width == 0
        || t.height == 0
        || t.rgba.len() != t.width.checked_mul(t.height)?.checked_mul(4)?
    {
        return None;
    }
    Some(ctx.load_texture(
        name,
        egui::ColorImage::from_rgba_unmultiplied([t.width, t.height], &t.rgba),
        Default::default(),
    ))
}

struct SavedCopy {
    path: PathBuf,
    details: String,
    edition: Arc<Edition>,
}
struct MergeCover {
    count: usize,
    thumbnail: Result<TextureHandle, String>,
}
struct Draft {
    current: Option<Arc<Edition>>,
    resize: resize_ui::ResizeDraft,
    removed: Option<(usize, PathBuf)>,
    photos: photo_thumbs::Cache,
    photo_turns: Vec<i32>,
    removed_photo_turn: i32,
    files: Vec<PathBuf>,
    merge_covers: HashMap<PathBuf, Result<MergeCover, String>>,
    pages: Vec<Page>,
    page_sizes: Vec<[f32; 2]>,
    textures: Vec<Option<TextureHandle>>,
    focus: Option<usize>,
    only_marked: bool,
    jump_page: String,
    reveal_page: Option<usize>,
    history: Vec<(Vec<Page>, Option<usize>)>,
    format: &'static str,
    dpi: u32,
    lang: &'static str,
    folder_name: String,
    custom_image_profile: bool,
    compression_limit: String,
    compression_level: compression::Level,
    prepared: Option<Arc<compression::Prepared>>,
    progress: Option<OcrProgress>,
    receiver: Option<Receiver<Event>>,
    busy: String,
    status: Option<(bool, String)>,
    saved: Option<(SavedCopy, f64)>,
    file_swap: Option<motion::Swap>,
    file_move_undo: Option<(usize, usize)>,
    page_swap: Option<motion::Swap>,
}
#[derive(Default)]
struct App {
    draft: Draft,
    parked: HashMap<Tool, Draft>,
    recent: Option<Tool>,
    tool: Option<Tool>,
    replacement: Option<PathBuf>,
    page_drag: Option<usize>,
    file_drag: Option<usize>,
    detail: Option<Detail>,
    source_detail: Option<source_review::SourceDetail>,
    ocr_review: Option<job_review::OcrReview>,
    reveal_pages: bool,
    logo: Option<TextureHandle>,
}
impl Default for Draft {
    fn default() -> Self {
        Self {
            current: None,
            resize: Default::default(),
            removed: None,
            photos: Default::default(),
            photo_turns: vec![],
            removed_photo_turn: 0,
            files: vec![],
            merge_covers: Default::default(),
            pages: vec![],
            page_sizes: vec![],
            textures: vec![],
            focus: None,
            only_marked: false,
            jump_page: String::new(),
            reveal_page: None,
            history: vec![],
            format: "jpg",
            dpi: 150,
            lang: "spa",
            folder_name: String::new(),
            custom_image_profile: false,
            compression_limit: String::new(),
            compression_level: compression::Level::default(),
            prepared: None,
            progress: None,
            receiver: None,
            busy: String::new(),
            status: None,
            saved: None,
            file_swap: None,
            file_move_undo: None,
            page_swap: None,
        }
    }
}
impl App {
    fn reset(&mut self, tool: Option<Tool>) {
        if self.draft.receiver.is_some() {
            return;
        }
        self.detail = None;
        self.source_detail = None;
        self.ocr_review = None;
        self.reveal_pages = false;
        self.page_drag = None;
        self.file_drag = None;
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
        self.draft.status = None;
        self.start_job(ctx, label, job, |e| Event::Done(Err(e)));
    }

    fn start_job(
        &mut self,
        ctx: &egui::Context,
        label: &str,
        job: impl FnOnce() -> Event + Send + 'static,
        error: impl FnOnce(String) -> Event + Send + 'static,
    ) {
        let (tx, rx) = mpsc::channel();
        self.draft.receiver = Some(rx);
        self.draft.busy = label.into();

        let ctx = ctx.clone();
        thread::spawn(move || {
            let event = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job))
                .unwrap_or_else(|_| error("La operación se interrumpió inesperadamente.".into()));
            let _ = tx.send(event);
            ctx.request_repaint();
        });
    }

    fn open_detail(&mut self, ctx: &egui::Context, index: usize) {
        if self.draft.receiver.is_some() || !self.draft.pages.iter().any(|p| p.index == index) {
            return;
        }
        let Some(path) = self.draft.files.first().cloned() else {
            return;
        };
        let zoomed = self.detail.as_ref().is_some_and(|detail| detail.zoomed);
        self.detail = Some(Detail {
            index,
            image: None,
            zoomed,
            jump: String::new(),
        });
        self.start_job(
            ctx,
            "Cargando vista ampliada…",
            move || Event::Detail(engine::page_detail(&path, index)),
            |e| Event::Detail(Err(e)),
        );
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
            self.draft.progress = None;
            match event {
                Event::Preview(Ok((path, previews))) => {
                    self.use_source(path);
                    let count = previews.len();
                    self.reveal_pages = count > 0;
                    (self.draft.page_sizes, self.draft.textures) = previews
                        .into_iter()
                        .enumerate()
                        .map(|(i, p)| {
                            (
                                p.size,
                                p.thumb
                                    .and_then(|t| page_texture(ctx, format!("page-{i}"), t)),
                            )
                        })
                        .unzip();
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
                            if count > engine::THUMB_LIMIT {
                                " Las primeras 96 tienen miniatura; todas se pueden ampliar."
                            } else {
                                ""
                            }
                        ),
                    ));
                }
                Event::Preview(Err(e)) => {
                    let preserved = if self.draft.files.is_empty() {
                        ""
                    } else {
                        " Tu borrador sigue disponible."
                    };
                    self.draft.status =
                        Some((false, format!("No se pudo abrir el PDF: {e}.{preserved}")));
                }
                Event::ResizeSource(result) => self.complete_resize_review(ctx, result),
                Event::ResizePreview(result) => self.complete_resize_preview(ctx, result),
                Event::Detail(result) => {
                    if let Some(detail) = &mut self.detail {
                        detail.image = Some(result.and_then(|t| {
                            page_texture(ctx, format!("detail-{}", detail.index), t)
                                .ok_or_else(|| "No se pudo mostrar la vista ampliada.".into())
                        }));
                    }
                }
                Event::MergeCovers(results) => {
                    for (path, result) in results {
                        let cover = result.map(|(count, thumb)| MergeCover {
                            count,
                            thumbnail: thumb.and_then(|t| {
                                page_texture(ctx, "cover".into(), t)
                                    .ok_or_else(|| "Miniatura no disponible".into())
                            }),
                        });
                        self.draft.merge_covers.insert(path, cover);
                    }
                    self.draft.current = None;
                }
                Event::SourceDetail(result) => {
                    if let Some(detail) = &mut self.source_detail {
                        detail.image = Some(result.and_then(|t| {
                            page_texture(ctx, "source-detail".into(), t)
                                .ok_or_else(|| "Vista ampliada no disponible".into())
                        }));
                    }
                }
                Event::Compression(result) => match result {
                    Ok(candidate) => {
                        self.draft.prepared = Some(Arc::new(candidate));
                        self.draft.current = None;
                    }
                    Err(error) => self.draft.status = Some((false, error)),
                },
                Event::CompressionInvalidated => self.invalidate_compression(),
                Event::OcrSearch(result) => {
                    if let Some(review) = &mut self.ocr_review {
                        review.result = Some(result);
                    }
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
                    self.draft
                        .photo_turns
                        .resize(self.draft.files.len() + paths.len(), 0);
                }
                let mut inspect = Vec::new();
                if tool == Tool::Merge {
                    for path in &paths {
                        if !inspect.contains(path) {
                            inspect.push(path.clone());
                            self.draft.merge_covers.remove(path);
                        }
                    }
                }
                self.draft.files.extend(paths);
                self.draft.file_swap = None;
                self.draft.file_move_undo = None;
                self.file_drag = None;
                self.draft.status = None;
                self.draft.current = None;
                if !inspect.is_empty() {
                    self.read_merge_covers(ctx, inspect);
                }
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
        if tool == Tool::Resize {
            self.begin_resize_review(ctx, path);
        } else if tool.previews() {
            self.spawn(ctx, "Preparando páginas y miniaturas…", move || {
                Event::Preview(engine::inspect(&path).map(|previews| (path, previews)))
            });
        } else {
            self.use_source(path);
        }
    }
    fn use_source(&mut self, path: PathBuf) {
        self.draft.folder_name = format!(
            "{}-imagenes",
            path.file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("documento")
        );
        self.draft.files = vec![path];
        self.draft.pages.clear();
        self.draft.page_swap = None;
        self.page_drag = None;
        self.detail = None;
        self.source_detail = None;
        self.ocr_review = None;
        self.reveal_pages = false;
        self.draft.page_sizes.clear();
        self.draft.textures.clear();
        self.draft.history.clear();
        self.draft.focus = None;
        self.draft.only_marked = false;
        self.draft.jump_page.clear();
        self.draft.reveal_page = None;
        self.draft.prepared = None;
        self.draft.status = None;
        self.draft.current = None;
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
            Tool::Resize => "ajustado",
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
            || (tool == Tool::Resize && !self.draft.resize.ready())
            || self.draft.receiver.is_some()
        {
            return;
        }
        if tool == Tool::Compress {
            self.run_compression(ctx);
            return;
        }
        if tool == Tool::Merge && !self.merge_ready() {
            return;
        }
        let edition = self.edition(tool);
        let files = edition.files().to_vec();
        let first = files[0].clone();
        let specs = edition.page_specs();
        if tool.previews() && specs.is_empty() {
            self.draft.status = Some((false, "Selecciona al menos una página.".into()));
            return;
        }
        let dir = first.parent().unwrap_or(Path::new("."));
        let lang = self.draft.lang.to_string();
        let target = if let Some((_, _, name)) = edition.output_images() {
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
        let progress = (tool == Tool::Ocr).then(|| Arc::new(Mutex::new(None)));
        self.draft.progress = progress.clone();
        let request_repaint = ctx.clone();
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
                        let counts = edition.merge_counts().ok_or("Falta comprobar los PDFs.")?;
                        crate::save::pdf_copy(&files, &target, |p| {
                            engine::merge(&files, counts, p)
                        })?;
                        Ok(String::new())
                    }
                    Tool::Photos => {
                        crate::save::pdf_copy(&files, &target, |p| {
                            engine::photos_with_turns(&files, edition.photo_turns(), p)
                        })?;
                        Ok(String::new())
                    }
                    Tool::Organize | Tool::Extract => {
                        crate::save::pdf_copy(&files, &target, |p| {
                            engine::arrange(&first, &specs, p)
                        })?;
                        Ok(String::new())
                    }
                    Tool::Resize => {
                        let (inspection, request) = edition
                            .resize_plan()
                            .ok_or("Falta revisar el tamaño de las hojas.")?;
                        crate::save::pdf_copy(&files, &target, |p| {
                            crate::resize::resize(&first, p, inspection, request)
                        })?;
                        Ok(String::new())
                    }
                    Tool::Compress => {
                        unreachable!("compresión tiene preparación y publicación separadas")
                    }
                    Tool::Images => {
                        let (format, dpi, _) = edition.output_images().expect("perfil de imagen");
                        let indexes: Vec<usize> = specs.iter().map(|p| p.index).collect();
                        let paths = crate::save::folder(&target, |p| {
                            engine::export_images(&first, &indexes, p, format, dpi)
                        })?;
                        Ok(format!("Se exportaron {} imágenes.", paths.len()))
                    }
                    Tool::Ocr => {
                        let report = crate::save::pdf_copy(&files, &target, |p| {
                            crate::ocr::run_with_progress(&first, p, &lang, |page, total| {
                                if let Some(progress) = &progress
                                    && let Ok(mut value) = progress.lock()
                                {
                                    *value = Some((page, total));
                                }
                                request_repaint.request_repaint();
                            })
                        })?;
                        Ok(job_review::ocr_summary(report))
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
        let available = ui.available_width();
        let columns = if available >= 700.0 {
            5
        } else if available >= 425.0 {
            3
        } else if available >= 255.0 {
            2
        } else {
            1
        };
        let gutters = GAP * (columns - 1) as f32;
        let max_tile = 132.0;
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
                if art::icon_button(
                    ui,
                    art::Icon::Redo,
                    format!(
                        "Continuar con {}",
                        file.file_name().unwrap_or_default().to_string_lossy()
                    ),
                )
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
                &[
                    Tool::Merge,
                    Tool::Compress,
                    Tool::Organize,
                    Tool::Extract,
                    Tool::Resize,
                ],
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
        let mut verify = false;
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
                    open = art::icon_button(
                        ui,
                        art::Icon::Open,
                        if tool == Tool::Images {
                            "Abrir carpeta"
                        } else {
                            "Abrir copia"
                        },
                    )
                    .clicked();
                    if tool == Tool::Ocr {
                        verify = ui
                            .add_enabled(
                                self.draft.receiver.is_none(),
                                art::IconAction(art::Icon::Search, "Probar búsqueda"),
                            )
                            .clicked();
                    }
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
        if verify {
            self.open_ocr_review(copy.path.clone());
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
        self.source_detail_modal(ctx);
        self.ocr_review_modal(ctx);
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
    fn invalid_replacement_keeps_the_page_draft() {
        let ctx = egui::Context::default();
        let dir = tempfile::tempdir().unwrap();
        let original = dir.path().join("origen.pdf");
        let invalid = dir.path().join("no-es-pdf.pdf");
        std::fs::write(&invalid, b"archivo inv\xc3\xa1lido").unwrap();
        for tool in [Tool::Organize, Tool::Extract, Tool::Images] {
            let mut app = App {
                tool: Some(tool),
                ..App::default()
            };
            app.draft.files.push(original.clone());
            app.draft.folder_name = "borrador".into();
            app.draft.pages.push(Page {
                index: 0,
                turns: 1,
                selected: true,
            });
            app.draft.focus = Some(0);
            app.snapshot();
            let before = app.edition(tool);
            app.replace_source(&ctx, tool, invalid.clone());
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
            while app.draft.receiver.is_some() {
                assert!(std::time::Instant::now() < deadline);
                app.poll(&ctx);
                std::thread::yield_now();
            }
            assert!(matches!(app.draft.status, Some((false, _))));
            assert_eq!(app.draft.files, std::slice::from_ref(&original));
            assert!(Arc::ptr_eq(&before, &app.edition(tool)));
            assert_eq!(app.draft.focus, Some(0));
            assert_eq!(app.draft.history.len(), 1);
            assert_eq!(app.draft.folder_name, "borrador");
        }
    }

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
    fn rotate_button_animates_the_preview_and_its_card() {
        fn image_bounds(shape: &egui::Shape, id: egui::TextureId) -> Option<Vec2> {
            match shape {
                egui::Shape::Mesh(mesh) if mesh.texture_id == id => {
                    Some(shape.visual_bounding_rect().size())
                }
                egui::Shape::Vec(items) => items.iter().find_map(|s| image_bounds(s, id)),
                _ => None,
            }
        }
        fn card_bounds(frame: &egui::FullOutput) -> Vec2 {
            frame
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Rect(r)
                        if r.stroke.color == CENOTE
                            && r.corner_radius == egui::CornerRadius::same(8) =>
                    {
                        Some(r.rect.size())
                    }
                    _ => None,
                })
                .expect("marco de la hoja activa")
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
        app.draft.textures.push(Some(texture));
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
        let rotate = art::icon_button_rect(&ctx, "Girar a la derecha")
            .unwrap()
            .center();
        let size = before
            .shapes
            .iter()
            .find_map(|s| image_bounds(&s.shape, id))
            .unwrap();
        assert!(size.x >= 160.0 && size.x > size.y);
        let start_card = card_bounds(&before);
        assert!(start_card.x > start_card.y);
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
        let middle = card_bounds(&frame(0.28, vec![]));
        assert!(middle.y > start_card.y);
        let after = frame(0.9, vec![]);
        let size = after
            .shapes
            .iter()
            .find_map(|s| image_bounds(&s.shape, id))
            .unwrap();
        assert!(size.y > size.x);
        let end_card = card_bounds(&after);
        assert!(end_card.y > end_card.x);
        assert_eq!(app.draft.pages[0].turns, 1);
        assert_eq!(app.draft.history.len(), 1);
    }

    #[test]
    fn home_tiles_keep_ratio_without_visible_labels_as_columns_change() {
        let tools = [
            Tool::Merge,
            Tool::Compress,
            Tool::Organize,
            Tool::Extract,
            Tool::Resize,
            Tool::Photos,
            Tool::Images,
            Tool::Ocr,
        ];
        // Cover the narrowest tiles at each breakpoint as well as real window widths.
        for (width, columns) in [
            (220.0, 1),
            (340.0, 2),
            (388.0, 2),
            (560.0, 3),
            (772.0, 5),
            (1000.0, 5),
        ] {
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
            assert!(
                tiles[0].top() < if columns == 1 { 72.0 } else { 50.0 },
                "no spacer above the tools at {width}"
            );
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
                fn contains(shape: &egui::Shape, labels: &[&str]) -> bool {
                    match shape {
                        egui::Shape::Text(t) => {
                            labels.iter().any(|label| t.galley.text() == *label)
                        }
                        egui::Shape::Vec(items) => items.iter().any(|item| contains(item, labels)),
                        _ => false,
                    }
                }
                assert!(
                    !output
                        .shapes
                        .iter()
                        .any(|s| contains(&s.shape, &[tool.title(), tool.description()])),
                    "home tile paints no title or description inside its button"
                );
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
            Some(Tool::Resize),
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
