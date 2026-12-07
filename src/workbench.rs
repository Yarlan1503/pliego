//! Document workspace: the original and the new output are deliberately separate.
use super::{AGUA, App, CALIZA, CENOTE, PAPEL, TINTA, Tool, art, motion};
use eframe::egui::{self, Color32, RichText, Vec2};
use std::path::Path;

const BORDER: Color32 = Color32::from_rgb(201, 207, 193);

fn box_style(fill: Color32, padding: i8) -> egui::Frame {
    egui::Frame::new()
        .fill(fill)
        .corner_radius(12)
        .inner_margin(padding)
        .stroke(egui::Stroke::new(1.0_f32, BORDER))
}

fn eyebrow(ui: &mut egui::Ui, label: &str) {
    ui.label(
        RichText::new(label)
            .size(11.0)
            .monospace()
            .strong()
            .color(CENOTE),
    );
}

fn quiet(ui: &mut egui::Ui, label: impl Into<String>) {
    ui.label(RichText::new(label.into()).size(13.0).color(art::QUIET));
}

fn small_action(label: &'static str) -> art::IconAction {
    use art::Icon::*;
    let icon = match label {
        "Todas las herramientas" => Home,
        "Añadir PDFs" | "Añadir fotos" | "Añadir otro PDF" | "Elegir PDF" => Add,
        "Cambiar PDF" => Open,
        "Recuperar archivo" | "Deshacer movimiento" | "Deshacer" => Undo,
        "Ampliar" | "Ampliar al doble" => ZoomIn,
        "Ajustar a la ventana" => ZoomOut,
        "Subir" | "Mover antes" => MoveUp,
        "Bajar" | "Mover después" => MoveDown,
        "Quitar" | "Quitar de la selección" => Remove,
        "Girar a la izquierda" => RotateLeft,
        "Girar a la derecha" => RotateRight,
        "Incluir en la selección" | "Marcar todas" => SelectAll,
        "Desmarcar todas" => SelectNone,
        "Ir" => Go,
        "Anterior" => ArrowLeft,
        "Siguiente" => ArrowRight,
        "Cerrar" => Close,
        "Probar búsqueda" | "Buscar" => Search,
        "Volver a comprobar" => Refresh,
        _ => Document,
    };
    art::IconAction(icon, label)
}

fn name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

pub(super) fn readable_size(bytes: u64) -> String {
    if bytes < 1024 {
        return format!("{bytes} bytes");
    }
    let kib = bytes as f64 / 1024.0;
    let (amount, unit) = if kib < 1024.0 {
        (kib, "KiB")
    } else if kib < 1024.0 * 1024.0 {
        (kib / 1024.0, "MiB")
    } else {
        (kib / (1024.0 * 1024.0), "GiB")
    };
    format!("{} {unit}", format!("{amount:.1}").replace('.', ","))
}

impl Tool {
    fn intro(self) -> &'static str {
        match self {
            Self::Merge => {
                "Acomoda los PDFs en el orden en que deben aparecer en el documento nuevo."
            }
            Self::Combine => {
                "Copia páginas seleccionadas entre dos PDFs y acomódalas en el receptor."
            }
            Self::Compress => {
                "Compara cuánto pesaría la copia con distintos niveles de compresión."
            }
            Self::Organize => {
                "Ordena, gira o quita páginas. La miniatura muestra cómo quedarán en la copia."
            }
            Self::Extract => {
                "Extrae páginas marcadas, un rango o divide el PDF cada cierto número de páginas."
            }
            Self::Resize => {
                "Cambia el tamaño físico de todas las hojas, sin deformarlas ni recortarlas."
            }
            Self::Photos => "Ordena tus fotos. Cada una ocupará su propia hoja, sin recortes.",
            Self::Images => "Marca las páginas que quieres exportar como imágenes.",
            Self::Ocr => {
                "Añade texto que puedes buscar y copiar, sin cambiar cómo se ve el escaneo."
            }
        }
    }
    fn choose(self, already: bool) -> &'static str {
        match self {
            Self::Merge => "Añadir PDFs",
            Self::Photos => "Añadir fotos",
            _ if already => "Cambiar PDF",
            _ => "Elegir PDF",
        }
    }
    fn output_label(self) -> &'static str {
        match self {
            Self::Merge => "Un solo PDF",
            Self::Combine => "Una copia del PDF receptor con las hojas insertadas",
            Self::Compress => "Copia optimizada",
            Self::Organize => "Copia organizada",
            Self::Extract => "Un PDF de la selección o una carpeta con las partes",
            Self::Resize => "PDF con el tamaño de hoja ajustado",
            Self::Photos => "PDF de fotos",
            Self::Images => "Carpeta de imágenes",
            Self::Ocr => "PDF con texto buscable",
        }
    }
}

enum PageAction {
    Earlier,
    Later,
    Rotate(i32),
    Remove,
    Undo,
}

enum DetailAction {
    Navigate(usize),
    Rotate(i32),
    ToggleSelection,
}

pub(super) fn preview_extent(size: Vec2, limit: Vec2, angle: f32) -> Vec2 {
    let size = size / size.x.max(size.y);
    let (sin, cos) = angle.sin_cos();
    let (sin, cos) = (sin.abs(), cos.abs());
    let bounds = Vec2::new(size.x * cos + size.y * sin, size.x * sin + size.y * cos);
    bounds * (limit.x / bounds.x).min(limit.y / bounds.y)
}

impl App {
    pub(super) fn work(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let Some(tool) = self.tool else { return };
        let busy = self.draft.receiver.is_some();
        art::aligned_row(ui, art::ACTION_SIDE, |ui| {
            if ui
                .add_enabled(!busy, small_action("Todas las herramientas"))
                .clicked()
            {
                self.reset(None);
            }
            let (icon, _) = ui.allocate_exact_size(Vec2::splat(25.0), egui::Sense::hover());
            art::symbol(ui.painter(), icon, tool);
            ui.heading(RichText::new(tool.title()).color(TINTA));
        });
        if self.tool.is_none() {
            return;
        }
        ui.add_space(5.0);
        let wide = ui.available_width() >= 770.0;
        if wide {
            egui::SidePanel::right("salida")
                .exact_width((ui.available_width() * 0.34).clamp(275.0, 340.0))
                .resizable(false)
                .frame(egui::Frame::NONE)
                .show_inside(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("output-scroll")
                        .show(ui, |ui| self.output_card(ui, ctx, tool));
                });
        } else {
            // Reserve real layout space; a long document only scrolls above this strip.
            let mut strip: f32 = if self.draft.files.is_empty() && !self.draft.combine.has_data() {
                73.0
            } else if tool == Tool::Combine {
                106.0
            } else {
                119.0
            };
            if self.draft.saved.is_some() {
                strip += 94.0;
            }
            if self.draft.status.is_some() || busy {
                strip += 36.0;
            }
            if tool == Tool::Combine {
                // Keep room for the two independently scrolling lists even
                // after a save. The output strip can scroll to its history.
                strip = strip.min(122.0);
            }
            egui::TopBottomPanel::bottom("salida-compacta")
                .exact_height(strip.min(ui.available_height() * 0.68))
                .frame(egui::Frame::NONE)
                .show_inside(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("strip-feedback")
                        .auto_shrink([false, true])
                        .show(ui, |ui| self.output_card(ui, ctx, tool));
                });
        }
        if tool == Tool::Combine {
            ui.add_enabled_ui(!busy, |ui| self.combine_workspace(ui, ctx));
            self.combine_replace_modal(ctx);
            return;
        }
        egui::ScrollArea::vertical()
            .id_salt(("source-scroll", tool))
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.add_enabled_ui(!busy, |ui| {
                    self.source_card(ui, ctx, tool);
                });
            });
        if self.replacement.is_some() {
            egui::Modal::new(egui::Id::new("replace-source")).show(ctx, |ui| {
                ui.heading("¿Cambiar el PDF?");
                ui.label("Se descartará la edición actual. La última copia seguirá disponible.");
                ui.horizontal(|ui| {
                    if ui.add(small_action("Conservar edición")).clicked() {
                        self.replacement = None;
                    }
                    if ui.add(small_action("Cambiar PDF")).clicked()
                        && let Some(path) = self.replacement.take()
                    {
                        self.replace_source(ctx, tool, path);
                    }
                });
            });
        }
        self.detail_modal(ctx);
    }

    fn source_card(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, tool: Tool) {
        box_style(PAPEL, 15).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            let height = if self.draft.files.is_empty() {
                ui.spacing().interact_size.y
            } else {
                art::ACTION_SIDE
            };
            art::aligned_row(ui, height, |ui| {
                eyebrow(
                    ui,
                    if tool.multi() {
                        "01  /  ARCHIVOS DE ORIGEN"
                    } else {
                        "01  /  ARCHIVO DE ORIGEN"
                    },
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if !self.draft.files.is_empty()
                        && !(tool == Tool::Merge && self.draft.files.len() == 1)
                        && ui.add(small_action(tool.choose(true))).clicked()
                    {
                        self.pick(ctx);
                    }
                });
            });
            ui.add_space(8.0);
            if let Some((_, path)) = &self.draft.removed
                && ui
                    .add(small_action("Recuperar archivo"))
                    .on_hover_text(name(path))
                    .clicked()
            {
                self.undo_remove();
            }
            if self.draft.files.is_empty() {
                self.empty_source(ui, ctx, tool);
                return;
            }
            if tool.multi() {
                self.source_list(ui, tool);
            } else if let Some(path) = self.draft.files.first() {
                box_style(CALIZA, 10).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("PDF").color(CENOTE).monospace().strong());
                        ui.add(
                            egui::Label::new(RichText::new(name(path)).strong().color(TINTA))
                                .truncate(),
                        )
                        .on_hover_text(path.display().to_string());
                        if let Ok(stat) = std::fs::metadata(path) {
                            quiet(ui, readable_size(stat.len()));
                        }
                    });
                });
            }
            if tool == Tool::Resize {
                self.resize_options(ui, ctx);
            } else {
                self.options(ui, tool);
            }
            if tool.previews()
                && !self.draft.pages.is_empty()
                && (tool != Tool::Extract || self.draft.split.mode == super::split_ui::Mode::Marked)
            {
                ui.add_space(13.0);
                self.pages_card(ui, ctx, tool);
            }
        });
    }

    fn empty_source(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, tool: Tool) {
        box_style(CALIZA, 16).show(ui, |ui| {
            ui.set_min_width(ui.available_width());

            ui.vertical_centered(|ui| {
                ui.add_space(5.0);
                let (badge, _) = ui.allocate_exact_size(Vec2::splat(43.0), egui::Sense::hover());
                ui.painter().rect_filled(badge, 9, AGUA);
                art::symbol(ui.painter(), badge.shrink(9.0), tool);
                ui.add_space(3.0);
                ui.label(
                    RichText::new(match tool {
                        Tool::Photos => "Empieza con tus fotos",
                        Tool::Merge => "Empieza con tus PDFs",
                        _ => "Empieza con un PDF",
                    })
                    .strong()
                    .color(TINTA),
                );
                quiet(
                    ui,
                    if tool == Tool::Photos {
                        "Admite archivos JPG y PNG."
                    } else {
                        tool.intro()
                    },
                );
                ui.add_space(6.0);
                if ui
                    .add(art::IconAction(art::Icon::Open, tool.choose(false)))
                    .clicked()
                {
                    self.pick(ctx);
                }
            });
        });
    }

    fn source_list(&mut self, ui: &mut egui::Ui, tool: Tool) {
        quiet(
            ui,
            if tool == Tool::Photos {
                "Arrastra las miniaturas para ordenar las fotos del PDF."
            } else {
                "Arrastra las miniaturas para ordenar los PDFs de la copia."
            },
        );
        ui.add_space(4.0);
        let count = self.draft.files.len();
        let photo = tool == Tool::Photos;
        let ranges = super::source_review::merge_ranges(self.draft.files.iter().map(|path| {
            self.draft
                .merge_covers
                .get(path)
                .and_then(|value| value.as_ref().ok())
                .map(|cover| cover.count)
        }));
        let view = self.draft.file_swap.map(|swap| swap.view(ui.ctx()));
        let moving = view.is_some_and(motion::SwapView::moving);
        let front = view.filter(|s| s.moving()).map(motion::SwapView::current);
        let width = ui.available_width();
        let height = 72.0;
        let pitch = height + 5.0;
        let (shelf, _) =
            ui.allocate_exact_size(Vec2::new(width, pitch * count as f32), egui::Sense::hover());
        let slot = |i| {
            egui::Rect::from_min_size(
                shelf.min + Vec2::new(0.0, i as f32 * pitch),
                Vec2::new(width, height),
            )
        };
        let mut action = None;
        let mut inspect = None;
        for i in (0..count).filter(|i| Some(*i) != front).chain(front) {
            let path = &self.draft.files[i];
            let cover = self.draft.merge_covers.get(path);
            let area = view.map_or_else(|| slot(i), |s| s.rect(i, slot));
            if !ui.is_rect_visible(area) {
                continue;
            }
            let tint = view
                .filter(|s| s.current() == i)
                .map_or(0.0, |s| s.emphasis);
            let mut at = ui.new_child(
                egui::UiBuilder::new()
                    .id_salt(("source-row", i))
                    .max_rect(area),
            );
            at.set_clip_rect(ui.clip_rect().intersect(shelf.expand(5.0)));
            let paint = at.painter();
            paint.rect(
                area,
                9,
                art::blend(CALIZA, AGUA, tint),
                egui::Stroke::new(1.0_f32, art::blend(BORDER, CENOTE, tint)),
                egui::StrokeKind::Inside,
            );
            if moving {
                at.disable();
            }
            let content = area.shrink2(Vec2::new(9.0, 6.0));
            at.scope_builder(
                egui::UiBuilder::new()
                    .max_rect(content)
                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
                |ui| {
                    ui.set_min_height(content.height());
                    ui.add_sized(
                        [25.0, 24.0],
                        egui::Label::new(
                            RichText::new(format!("{:02}", i + 1))
                                .monospace()
                                .color(CENOTE),
                        ),
                    );
                    let (rect, response) = ui.allocate_exact_size(
                        Vec2::new(52.0, 58.0),
                        if count > 1 {
                            egui::Sense::drag()
                        } else {
                            egui::Sense::hover()
                        },
                    );
                    if count > 1 {
                        if response.hovered() && self.file_drag.is_none() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                        }
                        if response.drag_started_by(egui::PointerButton::Primary) {
                            self.file_drag = Some(i);
                        }
                    }
                    if photo {
                        if let Some(tex) = self.draft.photos.get(ui.ctx(), path) {
                            let turns = self.draft.photo_turns.get(i).copied().unwrap_or(0);
                            super::source_review::draw_photo_sheet(ui.painter(), rect, tex, turns);
                        } else {
                            art::symbol(ui.painter(), rect.shrink(10.0), tool);
                        }
                    } else if let Some(Ok(cover)) = cover {
                        match &cover.thumbnail {
                            Ok(tex) => art::image_at_angle(ui.painter(), rect, tex, 0.0),
                            Err(_) => art::symbol(ui.painter(), rect.shrink(10.0), tool),
                        }
                    } else {
                        art::symbol(ui.painter(), rect.shrink(10.0), tool);
                    }
                    let tip = match cover {
                        Some(Err(e)) => e.clone(),
                        Some(Ok(cover)) => cover
                            .thumbnail
                            .as_ref()
                            .err()
                            .cloned()
                            .unwrap_or_else(|| name(path)),
                        _ => name(path),
                    };
                    response.on_hover_text(tip);
                    let text_width = (ui.available_width() - 232.0).max(50.0);
                    let label = ui.vertical(|ui| {
                        ui.set_width(text_width);
                        ui.add(egui::Label::new(RichText::new(name(path)).strong()).truncate())
                            .on_hover_text(path.display().to_string());
                        let subtitle = if photo {
                            if i == 0 {
                                "Primera hoja · Carta".to_owned()
                            } else {
                                format!("Hoja {} · Carta", i + 1)
                            }
                        } else {
                            match cover {
                                Some(Ok(c)) => match ranges[i] {
                                    Some((start, end)) if start == end => {
                                        format!("Pág. {start} de la copia")
                                    }
                                    Some((start, end)) => {
                                        format!("Págs. {start}–{end} de la copia")
                                    }
                                    None => format!("{} páginas · rango pendiente", c.count),
                                },
                                Some(Err(_)) => "No se pudo abrir el PDF".to_owned(),
                                None => "Calculando páginas…".to_owned(),
                            }
                        };
                        ui.add(egui::Label::new(RichText::new(&subtitle).size(12.0)).truncate())
                            .on_hover_text(subtitle);
                    });
                    if count > 1 {
                        let grab = ui.interact(
                            label.response.rect,
                            ui.id().with("drag-source-name"),
                            egui::Sense::drag(),
                        );
                        if grab.hovered() && self.file_drag.is_none() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                        }
                        if grab.drag_started_by(egui::PointerButton::Primary) {
                            self.file_drag = Some(i);
                        }
                    }
                    if ui
                        .add_enabled(
                            photo || matches!(cover, Some(Ok(_))),
                            small_action("Ampliar"),
                        )
                        .clicked()
                    {
                        inspect = Some(i);
                    }
                    if ui
                        .add_enabled(i > 0, small_action("Subir"))
                        .on_hover_text("Mover antes")
                        .clicked()
                    {
                        action = Some((i, PageAction::Earlier));
                    }
                    if ui
                        .add_enabled(i + 1 < count, small_action("Bajar"))
                        .on_hover_text("Mover después")
                        .clicked()
                    {
                        action = Some((i, PageAction::Later));
                    }
                    if ui
                        .add(small_action("Quitar"))
                        .on_hover_text("Quitar de la lista, sin borrar el archivo")
                        .clicked()
                    {
                        action = Some((i, PageAction::Remove));
                    }
                },
            );
        }
        if self.file_drag.is_some() {
            self.file_drag_list(ui, shelf, pitch);
        } else if let Some((i, action)) = action {
            if photo {
                self.draft.photo_turns.resize(count, 0);
            }
            match action {
                PageAction::Earlier | PageAction::Later => {
                    let target = if matches!(action, PageAction::Earlier) {
                        i - 1
                    } else {
                        i + 1
                    };
                    if photo {
                        self.draft.photo_turns.swap(i, target);
                    }
                    self.draft.file_swap = Some(motion::Swap::apply(
                        ui.ctx(),
                        &mut self.draft.files,
                        i,
                        target,
                    ));
                    self.draft.file_move_undo = Some((i, target));
                }
                PageAction::Remove => {
                    if photo {
                        self.draft.removed_photo_turn = self.draft.photo_turns.remove(i);
                    }
                    self.draft.removed = Some((i, self.draft.files.remove(i)));
                    self.draft.file_swap = None;
                    self.draft.file_move_undo = None;
                }
                _ => (),
            }
            self.draft.current = None;
        }
        if let Some(i) = inspect
            && self.file_drag.is_none()
        {
            self.open_source_detail(ui.ctx(), i, 0);
        }
        if let Some(swap) = self.draft.file_swap {
            quiet(
                ui,
                format!(
                    "Movido de la posición {} a la {}.",
                    swap.from + 1,
                    swap.to + 1
                ),
            );
        }
        if let Some((from, to)) = self.draft.file_move_undo
            && ui
                .add_enabled(
                    !moving && self.file_drag.is_none(),
                    small_action("Deshacer movimiento"),
                )
                .clicked()
        {
            self.insert_file(ui.ctx(), to, from);
            self.draft.file_move_undo = None;
        }
    }

    fn undo_remove(&mut self) {
        if let Some((index, path)) = self.draft.removed.take() {
            let pos = index.min(self.draft.files.len());
            if self.tool == Some(Tool::Photos) {
                self.draft.photo_turns.resize(self.draft.files.len(), 0);
                self.draft
                    .photo_turns
                    .insert(pos, self.draft.removed_photo_turn);
            }
            self.draft.files.insert(pos, path);
            self.draft.current = None;
            self.draft.file_swap = None;
            self.draft.file_move_undo = None;
        }
    }
    fn pages_card(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, tool: Tool) {
        if std::mem::take(&mut self.reveal_pages) && ui.clip_rect().height() < 300.0 {
            // In a short window the source header would otherwise hide the sheets.
            ui.scroll_to_cursor(Some(egui::Align::Min));
        }
        let organizing = tool == Tool::Organize;
        let count = self.draft.pages.len();
        let edition = self.edition(tool);
        let selection = edition.count;

        let heading_height = if organizing {
            ui.spacing().interact_size.y
        } else {
            art::ACTION_SIDE
        };
        art::aligned_row(ui, heading_height, |ui| {
            ui.label(
                RichText::new(if organizing {
                    format!("Páginas · {count}")
                } else {
                    format!("Páginas · {selection} de {count}")
                })
                .strong()
                .color(TINTA),
            );
            if organizing && count > 1 {
                quiet(ui, "Arrastra una hoja para moverla.");
            }
            if !organizing {
                if ui.add(small_action("Marcar todas")).clicked() {
                    self.draft.current = None;
                    self.draft.pages.iter_mut().for_each(|p| p.selected = true);
                }
                if ui.add(small_action("Desmarcar todas")).clicked() {
                    self.draft.current = None;
                    self.draft.pages.iter_mut().for_each(|p| p.selected = false);
                }
            }
        });
        art::aligned_row(ui, art::ACTION_SIDE, |ui| {
            if !organizing {
                for (filtered, label) in [(false, "Ver todas"), (true, "Solo marcadas")] {
                    if art::option(ui, self.draft.only_marked == filtered, label, label) {
                        self.draft.only_marked = filtered;
                    }
                }
            }
            ui.label(if organizing {
                "Ir a posición"
            } else {
                "Ir a página"
            });
            let response = ui.add_sized(
                [60.0, 28.0],
                egui::TextEdit::singleline(&mut self.draft.jump_page)
                    .char_limit(8)
                    .hint_text("número"),
            );
            let jump =
                response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
            let page = self
                .draft
                .jump_page
                .trim()
                .parse::<usize>()
                .ok()
                .and_then(|n| n.checked_sub(1))
                .and_then(|i| {
                    if organizing {
                        self.draft.pages.get(i)
                    } else {
                        self.draft.pages.iter().find(|p| p.index == i)
                    }
                });
            if (ui.add_enabled(page.is_some(), small_action("Ir")).clicked() || jump)
                && let Some(page) = page
            {
                if !organizing && !page.selected {
                    self.draft.only_marked = false;
                }
                self.draft.reveal_page = Some(page.index);
            }
        });
        if organizing {
            self.page_toolbar(ui);
        }
        ui.add_space(5.0);
        let view = self.draft.page_swap.map(|swap| swap.view(ctx));
        let moving = view.is_some_and(motion::SwapView::moving);
        let mut expand = None;
        box_style(CALIZA, 9).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            const GAP: f32 = 9.0;
            const PAD: f32 = 5.0;
            const FOOT: f32 = 30.0;
            let width = ui.available_width();
            let cols = (((width + GAP) / (172.0 + GAP)).floor() as usize).max(1);
            let side = (((width + GAP) / cols as f32) - GAP).min(214.0);
            let cell = Vec2::new(side, side + FOOT);
            let step = cell + Vec2::splat(GAP);
            let filtered: Vec<usize> = if !organizing && self.draft.only_marked {
                let edition = self.edition(tool);
                let visible: std::collections::HashSet<_> = edition.visible_ids().collect();
                self.draft
                    .pages
                    .iter()
                    .enumerate()
                    .filter_map(|(i, p)| visible.contains(&p.index).then_some(i))
                    .collect()
            } else {
                (0..self.draft.pages.len()).collect()
            };
            let len = filtered.len();
            if len == 0 {
                quiet(ui, "No hay páginas marcadas para mostrar.");
                return;
            }
            let (shelf, _) = ui.allocate_exact_size(
                Vec2::new(width, (step.y * len.div_ceil(cols) as f32 - GAP).max(0.0)),
                egui::Sense::hover(),
            );
            let grid = super::page_reorder::PageGrid::new(shelf.min, cols, len, cell, GAP);
            let slot = |i| grid.slot(i);
            let requested = self.draft.reveal_page;
            if let Some(index) = requested
                && let Some(slot_index) = filtered
                    .iter()
                    .position(|&i| self.draft.pages[i].index == index)
            {
                ui.scroll_to_rect(slot(slot_index), Some(egui::Align::Center));
                self.draft.reveal_page = None;
            }
            for (slot_index, i) in filtered.iter().copied().enumerate() {
                let page = &mut self.draft.pages[i];
                let cell = view.map_or_else(|| slot(slot_index), |s| s.rect(i, slot));
                if !ui.is_rect_visible(cell) {
                    continue;
                }
                let selected = if organizing {
                    self.draft.focus == Some(page.index)
                } else {
                    page.selected
                };
                let page_id =
                    ui.make_persistent_id(("page-preview", self.draft.files.first(), page.index));
                let tint = ctx.animate_bool_with_time(page_id.with("selection"), selected, 0.12);
                let angle = ctx.animate_value_with_time(
                    page_id.with("rotation"),
                    page.turns as f32 * std::f32::consts::FRAC_PI_2,
                    motion::TURN_SECONDS,
                );
                let texture = self.draft.textures.get(page.index).and_then(Option::as_ref);
                let size = self
                    .draft
                    .page_sizes
                    .get(page.index)
                    .map(|&[w, h]| Vec2::new(w, h))
                    .or_else(|| texture.map(egui::TextureHandle::size_vec2))
                    .unwrap_or(Vec2::new(1.0, 1.4));
                // Keep the cell stable when the paper and its frame turn.
                let extent = preview_extent(size, Vec2::splat(side - 2.0 * PAD), angle);
                let rect = egui::Rect::from_center_size(
                    egui::pos2(cell.center().x, cell.top() + side / 2.0),
                    extent,
                );
                let area = egui::Rect::from_center_size(
                    rect.center() + Vec2::new(0.0, FOOT / 2.0),
                    Vec2::new(
                        (extent.x + 2.0 * PAD).max(140.0_f32.min(side)),
                        extent.y + 2.0 * PAD + FOOT,
                    ),
                );
                let mut at = ui.new_child(
                    egui::UiBuilder::new()
                        .id_salt(page.index)
                        .max_rect(area.shrink(5.0))
                        .layout(egui::Layout::top_down(egui::Align::Center)),
                );
                at.set_clip_rect(ui.clip_rect().intersect(shelf.expand(5.0)));
                at.painter().rect(
                    area,
                    8,
                    art::blend(PAPEL, AGUA, tint),
                    egui::Stroke::new(1.0_f32, if selected { CENOTE } else { BORDER }),
                    egui::StrokeKind::Inside,
                );
                if moving {
                    at.disable();
                }
                let can_reorder = organizing && count > 1;
                let thumb = at.interact(
                    rect,
                    page_id.with("sheet"),
                    if can_reorder {
                        egui::Sense::click_and_drag()
                    } else {
                        egui::Sense::click()
                    },
                );
                if can_reorder {
                    if thumb.hovered() && self.page_drag.is_none() {
                        ctx.set_cursor_icon(egui::CursorIcon::Grab);
                    }
                    if thumb.drag_started_by(egui::PointerButton::Primary) {
                        self.page_drag = Some(page.index);
                    }
                }
                if let Some(texture) = texture {
                    art::image_at_angle(at.painter(), rect, texture, angle);
                } else {
                    at.painter().rect_filled(rect, 2, Color32::WHITE);
                    at.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        (page.index + 1).to_string(),
                        egui::FontId::proportional(20.0),
                        CENOTE,
                    );
                }
                if selected && !organizing {
                    let tick = egui::Rect::from_min_size(
                        rect.left_top() + Vec2::splat(3.0),
                        Vec2::splat(17.0),
                    );
                    at.painter().rect_filled(tick, 3, AGUA);
                    art::tick(at.painter(), tick, CENOTE);
                }
                if selected && organizing {
                    at.painter().text(
                        rect.left_top() + Vec2::splat(4.0),
                        egui::Align2::LEFT_TOP,
                        "Activa",
                        egui::FontId::proportional(11.0),
                        CENOTE,
                    );
                }
                if organizing && i != page.index {
                    let badge = egui::Rect::from_min_size(
                        area.right_top() + Vec2::new(-54.0, 3.0),
                        Vec2::new(51.0, 17.0),
                    );
                    at.painter().rect_filled(badge, 4, PAPEL);
                    at.painter().text(
                        badge.center(),
                        egui::Align2::CENTER_CENTER,
                        format!("Copia {}", i + 1),
                        egui::FontId::proportional(10.5),
                        CENOTE,
                    );
                }
                let footer = egui::Rect::from_min_max(
                    egui::pos2(area.left() + PAD, rect.bottom() + 4.0),
                    area.right_bottom() - Vec2::splat(PAD),
                );
                let split = footer.right() - 58.0;
                at.put(
                    egui::Rect::from_min_max(footer.min, egui::pos2(split - 4.0, footer.bottom())),
                    egui::Label::new(format!("Pág. {}", page.index + 1)),
                );
                if at
                    .put(
                        egui::Rect::from_min_max(egui::pos2(split, footer.top()), footer.max),
                        small_action("Ampliar"),
                    )
                    .on_hover_text(format!("Ampliar página {}", page.index + 1))
                    .clicked()
                {
                    expand = Some(page.index);
                }
                if thumb.clicked() {
                    if organizing {
                        self.draft.focus = Some(page.index);
                    } else {
                        page.selected = !selected;
                        self.draft.current = None;
                    }
                }
            }
            if organizing && self.page_drag.is_some() {
                self.page_drag_grid(ui, ctx, &grid, shelf);
            }
        });
        if let Some(index) = expand {
            self.open_detail(ctx, index);
        }
        ui.add_space(5.0);
        quiet(
            ui,
            if organizing {
                "Los cambios solo se aplican al archivo nuevo."
            } else {
                "Marca o desmarca las páginas con un clic."
            },
        );
    }

    fn detail_modal(&mut self, ctx: &egui::Context) {
        let Some(index) = self.detail.as_ref().map(|d| d.index) else {
            return;
        };
        let Some(page) = self.draft.pages.iter().find(|p| p.index == index) else {
            self.detail = None;
            return;
        };
        let (turns, selected) = (page.turns, page.selected);
        let organizing = self.tool == Some(Tool::Organize);
        let filtered = !organizing && self.draft.only_marked;
        let navigation: Vec<usize> = if filtered && let Some(tool) = self.tool {
            self.edition(tool).visible_ids().collect()
        } else {
            self.draft.pages.iter().map(|p| p.index).collect()
        };
        let position = navigation.iter().position(|&i| i == index);
        let previous = position
            .and_then(|i| i.checked_sub(1))
            .map(|i| navigation[i]);
        let next = position.and_then(|i| navigation.get(i + 1)).copied();
        let dimensions = if self.tool == Some(Tool::Images) {
            self.draft
                .page_sizes
                .get(index)
                .and_then(|&[w, h]| super::engine::raster_dimensions(w, h, self.draft.dpi).ok())
        } else {
            None
        };
        let detail = self.detail.as_mut().expect("visible detail");
        let area = ctx.content_rect();
        let width = (area.width() - 64.0).clamp(220.0, 980.0);
        let height = (area.height() - if organizing { 205.0 } else { 171.0 }).max(120.0);
        let angle = ctx.animate_value_with_time(
            egui::Id::new(("detail-angle", self.draft.files.first(), index)),
            turns as f32 * std::f32::consts::FRAC_PI_2,
            motion::TURN_SECONDS,
        );
        let thumb = self.draft.textures.get(index).and_then(Option::as_ref);
        let image = detail.image.as_ref().and_then(|v| v.as_ref().ok());
        let ready = self.draft.receiver.is_none();
        let mut close = false;
        let mut action = None;
        let mut jump_focused = false;
        let modal = egui::Modal::new(egui::Id::new("page-detail")).show(ctx, |ui| {
            ui.set_width(width);
            ui.set_max_height(height + 96.0);
            if let Some(pos) = position.filter(|_| organizing) {
                ui.heading(format!(
                    "Posición {} de {} en la copia",
                    pos + 1,
                    navigation.len()
                ));
                if pos != index {
                    quiet(ui, format!("Original: pág. {}", index + 1));
                }
            } else {
                ui.heading(format!("Página {}", index + 1));
            }
            if let Some((w, h)) = dimensions {
                quiet(
                    ui,
                    format!(
                        "Salida prevista: {w} × {h} píxeles · {}",
                        self.draft.format.to_uppercase()
                    ),
                );
            }
            ui.horizontal_wrapped(|ui| {
                for (label, target) in [("Anterior", previous), ("Siguiente", next)] {
                    if ui
                        .add_enabled(ready && target.is_some(), small_action(label))
                        .clicked()
                    {
                        action = target.map(DetailAction::Navigate);
                    }
                }
                if organizing {
                    for (label, step) in [("Girar a la izquierda", -1), ("Girar a la derecha", 1)] {
                        if ui.add_enabled(ready, small_action(label)).clicked() {
                            action = Some(DetailAction::Rotate(step));
                        }
                    }
                } else if ui
                    .add_enabled(
                        ready,
                        small_action(if selected {
                            "Quitar de la selección"
                        } else {
                            "Incluir en la selección"
                        }),
                    )
                    .clicked()
                {
                    action = Some(DetailAction::ToggleSelection);
                }
                if ui
                    .add_enabled(
                        image.is_some(),
                        small_action(if detail.zoomed {
                            "Ajustar a la ventana"
                        } else {
                            "Ampliar al doble"
                        }),
                    )
                    .clicked()
                {
                    detail.zoomed = !detail.zoomed;
                }
                close = ui.add(small_action("Cerrar")).clicked();
            });
            if organizing {
                ui.horizontal(|ui| {
                    ui.label("Ir a posición");
                    let field = ui.add_sized(
                        [62.0, 28.0],
                        egui::TextEdit::singleline(&mut detail.jump)
                            .id(egui::Id::new("detail-jump"))
                            .char_limit(8)
                            .hint_text("número"),
                    );
                    jump_focused = field.has_focus();
                    let enter =
                        field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
                    let target = detail
                        .jump
                        .trim()
                        .parse::<usize>()
                        .ok()
                        .and_then(|n| n.checked_sub(1))
                        .and_then(|i| navigation.get(i))
                        .copied();
                    if (ui
                        .add_enabled(ready && target.is_some(), small_action("Ir"))
                        .clicked()
                        || ready && enter)
                        && let Some(target) = target
                    {
                        if target == index {
                            detail.jump.clear();
                        } else {
                            action = Some(DetailAction::Navigate(target));
                        }
                    }
                });
            }
            ui.separator();
            match &detail.image {
                None => quiet(ui, "Cargando vista nítida…"),
                Some(Err(error)) => quiet(ui, error.clone()),
                _ => (),
            }
            if let Some(texture) = image.or(thumb) {
                let limit = Vec2::new(width - 16.0, height - 16.0);
                let size = preview_extent(texture.size_vec2(), limit, angle);
                egui::ScrollArea::both()
                    .id_salt(("detail-scroll", index, detail.zoomed))
                    .max_width(width)
                    .max_height(height)
                    .show(ui, |ui| {
                        let rect = if detail.zoomed {
                            ui.allocate_exact_size(size * 2.0, egui::Sense::hover()).0
                        } else {
                            let (canvas, _) = ui.allocate_exact_size(
                                Vec2::new(width - 8.0, size.y),
                                egui::Sense::hover(),
                            );
                            egui::Rect::from_center_size(canvas.center(), size)
                        };
                        art::image_at_angle(ui.painter(), rect, texture, angle);
                    });
            }
        });
        if close || modal.should_close() {
            self.detail = None;
            self.draft.reveal_page = Some(index);
            return;
        }
        if action.is_none() && ready && !jump_focused {
            ctx.input(|input| {
                if input.key_pressed(egui::Key::ArrowLeft) {
                    action = previous.map(DetailAction::Navigate);
                } else if input.key_pressed(egui::Key::ArrowRight) {
                    action = next.map(DetailAction::Navigate);
                }
            });
        }
        match action {
            Some(DetailAction::Navigate(target)) => self.open_detail(ctx, target),
            Some(DetailAction::Rotate(step)) => {
                self.snapshot();
                if let Some(page) = self.draft.pages.iter_mut().find(|p| p.index == index) {
                    page.turns = page.turns.saturating_add(step);
                    self.draft.focus = Some(index);
                }
                self.draft.current = None;
            }
            Some(DetailAction::ToggleSelection) => {
                if let Some(page) = self.draft.pages.iter_mut().find(|p| p.index == index) {
                    page.selected = !page.selected;
                }
                self.draft.current = None;
                if filtered && selected {
                    if let Some(target) = next.or(previous) {
                        self.open_detail(ctx, target);
                    } else {
                        self.detail = None;
                    }
                }
            }
            None => (),
        }
    }

    fn page_toolbar(&mut self, ui: &mut egui::Ui) {
        let position = self
            .draft
            .focus
            .and_then(|key| self.draft.pages.iter().position(|p| p.index == key));
        let mut action = None;
        ui.horizontal_wrapped(|ui| {
            for (enabled, label, choice) in [
                (
                    position.is_some_and(|i| i > 0),
                    "Mover antes",
                    PageAction::Earlier,
                ),
                (
                    position.is_some_and(|i| i + 1 < self.draft.pages.len()),
                    "Mover después",
                    PageAction::Later,
                ),
                (
                    position.is_some(),
                    "Girar a la izquierda",
                    PageAction::Rotate(-1),
                ),
                (
                    position.is_some(),
                    "Girar a la derecha",
                    PageAction::Rotate(1),
                ),
                (
                    position.is_some() && self.draft.pages.len() > 1,
                    "Quitar",
                    PageAction::Remove,
                ),
                (!self.draft.history.is_empty(), "Deshacer", PageAction::Undo),
            ] {
                if ui
                    .add_enabled(
                        enabled
                            && self.page_drag.is_none()
                            && !self.draft.page_swap.is_some_and(|s| s.moving(ui.ctx())),
                        small_action(label),
                    )
                    .clicked()
                {
                    action = Some(choice);
                }
            }
        });
        if matches!(action, Some(PageAction::Undo)) {
            if let Some((pages, focus)) = self.draft.history.pop() {
                self.draft.page_swap = None;
                if self.draft.pages.len() == pages.len()
                    && let Some(from) = self
                        .draft
                        .focus
                        .and_then(|key| self.draft.pages.iter().position(|p| p.index == key))
                    && let Some(to) =
                        focus.and_then(|key| pages.iter().position(|p| p.index == key))
                    && from != to
                    && self.draft.pages[from].index == pages[to].index
                    && self.draft.pages[to].index == pages[from].index
                {
                    self.draft.page_swap = Some(motion::Swap::apply(
                        ui.ctx(),
                        &mut self.draft.pages,
                        from,
                        to,
                    ));
                }
                self.draft.pages = pages;
                self.draft.focus = focus;
                self.draft.current = None;
            }
        } else if let (Some(i), Some(choice)) = (position, action) {
            self.snapshot();
            match choice {
                PageAction::Earlier => {
                    self.draft.page_swap = Some(motion::Swap::apply(
                        ui.ctx(),
                        &mut self.draft.pages,
                        i,
                        i - 1,
                    ))
                }
                PageAction::Later => {
                    self.draft.page_swap = Some(motion::Swap::apply(
                        ui.ctx(),
                        &mut self.draft.pages,
                        i,
                        i + 1,
                    ))
                }
                PageAction::Rotate(step) => {
                    self.draft.pages[i].turns = self.draft.pages[i].turns.saturating_add(step)
                }
                PageAction::Remove => {
                    self.draft.pages.remove(i);
                    self.draft.page_swap = None;
                    self.draft.focus = self
                        .draft
                        .pages
                        .get(i.min(self.draft.pages.len() - 1))
                        .map(|p| p.index);
                }
                PageAction::Undo => (),
            }
            self.draft.current = None;
        }
    }

    fn options(&mut self, ui: &mut egui::Ui, tool: Tool) {
        if tool == Tool::Extract {
            self.split_options(ui);
        } else if tool == Tool::Images {
            self.image_options(ui);
        } else if tool == Tool::Compress {
            self.compression_options(ui);
        } else if tool == Tool::Ocr {
            let before = self.draft.lang;
            ui.label("Idioma del documento");
            ui.horizontal_wrapped(|ui| {
                for (val, label) in [
                    ("spa", "Español"),
                    ("eng", "Inglés"),
                    ("spa+eng", "Español e inglés"),
                ] {
                    if art::option(ui, self.draft.lang == val, label, label) {
                        self.draft.lang = val;
                    }
                }
            });
            if before != self.draft.lang {
                self.draft.current = None;
            }
        }
    }
    fn output_card(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, tool: Tool) {
        let current = self.edition(tool);
        box_style(PAPEL, 8).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            eyebrow(ui, "COPIA DE SALIDA");
            if !self.draft.files.is_empty()
                || self.draft.combine.has_data()
                || self.draft.saved.is_some()
            {
                let dirty = self
                    .draft
                    .saved
                    .as_ref()
                    .is_some_and(|(copy, _)| !std::sync::Arc::ptr_eq(&copy.edition, &current));
                ui.horizontal_wrapped(|ui| {
                    ui.strong(if dirty {
                        "Cambios sin guardar"
                    } else {
                        "Edición actual"
                    });
                    quiet(ui, &current.summary);
                });
            } else {
                quiet(ui, tool.output_label());
            }
            ui.small("El original no se modifica.")
                .on_hover_text("Pliego no reemplaza archivos existentes.");
            if !self.draft.files.is_empty() || self.draft.combine.has_data() {
                let another = tool == Tool::Merge && self.draft.files.len() == 1;
                let ready = (!tool.previews() || current.count > 0)
                    && (tool != Tool::Merge || another || self.merge_ready())
                    && (tool != Tool::Resize || self.draft.resize.ready())
                    && (tool != Tool::Extract || current.split_valid())
                    && (tool != Tool::Combine || current.combine_plan().is_some());
                let action_label = if another {
                    "Añadir otro PDF"
                } else if tool == Tool::Extract && current.split_batch().is_some() {
                    "Guardar las partes…"
                } else if tool == Tool::Compress {
                    self.compression_action()
                } else {
                    tool.action()
                };
                let enabled = ready
                    && self.draft.receiver.is_none()
                    && self.page_drag.is_none()
                    && self.file_drag.is_none();
                let glyph = if another {
                    art::Icon::Add
                } else {
                    art::Icon::Save
                };
                if ui
                    .add_enabled_ui(enabled, |ui| {
                        art::primary_icon_button(ui, glyph, action_label)
                    })
                    .inner
                    .clicked()
                {
                    if another {
                        self.pick(ctx);
                    } else {
                        self.run(ctx);
                    }
                }
                if !another
                    && matches!(
                        tool,
                        Tool::Merge | Tool::Combine | Tool::Organize | Tool::Extract | Tool::Resize
                    )
                {
                    quiet(
                        ui,
                        "Revisa la copia: pueden cambiar formularios, enlaces, anotaciones y marcadores.",
                    );
                }
            }
            if self.draft.receiver.is_some() {
                ui.horizontal(|ui| {
                    ui.spinner();
                    let progress = self.draft.progress.as_ref().and_then(|p| *p.lock().ok()?);
                    if let Some((page, total)) = progress {
                        ui.label(format!("Revisando página {page} de {total}…"));
                    } else {
                        ui.label(&self.draft.busy);
                    }
                });
            }
            if let Some((ok, msg)) = &self.draft.status {
                if !*ok {
                    ui.add(
                        egui::Label::new(RichText::new(msg).color(Color32::from_rgb(146, 46, 26)))
                            .wrap(),
                    )
                    .on_hover_text(msg);
                } else if self.draft.saved.is_none() {
                    quiet(ui, msg);
                }
            }
            self.saved_card(ui);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::super::Page;
    use super::*;
    use std::path::PathBuf;

    fn texts(shape: &egui::Shape, out: &mut Vec<(String, egui::Rect)>) {
        match shape {
            egui::Shape::Text(t) => out.push((t.galley.text().into(), t.visual_bounding_rect())),
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| texts(s, out)),
            _ => (),
        }
    }

    #[test]
    fn subir_y_bajar_desplazan_las_dos_filas_y_conservan_el_orden() {
        fn rect(frame: &egui::FullOutput, label: &str, last: bool) -> egui::Rect {
            let mut found = Vec::new();
            for shape in &frame.shapes {
                texts(&shape.shape, &mut found);
            }
            let matches: Vec<_> = found
                .iter()
                .filter(|(s, _)| s == label)
                .map(|(_, r)| *r)
                .collect();
            if last {
                *matches
                    .last()
                    .unwrap_or_else(|| panic!("No se encontró {label}"))
            } else {
                *matches
                    .first()
                    .unwrap_or_else(|| panic!("No se encontró {label}"))
            }
        }
        fn click(pos: egui::Pos2, pressed: bool) -> egui::Event {
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            }
        }
        for tool in [Tool::Merge, Tool::Photos] {
            let ctx = egui::Context::default();
            let mut app = App {
                tool: Some(tool),
                draft: super::super::Draft {
                    files: ["Acta.pdf", "Anexo.pdf"].map(PathBuf::from).to_vec(),
                    ..Default::default()
                },
                ..App::default()
            };
            let mut render = |time, events| {
                ctx.run(
                    egui::RawInput {
                        time: Some(time),
                        events,
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            Vec2::new(1000.0, 760.0),
                        )),
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| app.work(ui, ctx));
                    },
                )
            };
            let _ = render(0.0, vec![]);
            let before = render(0.1, vec![]);
            let top = rect(&before, "Acta.pdf", false).center().y;
            let bottom = rect(&before, "Anexo.pdf", false).center().y;
            assert!(bottom > top + 30.0);
            let down = art::icon_button_rect(&ctx, "Bajar").unwrap().center();
            let _ = render(
                0.2,
                vec![egui::Event::PointerMoved(down), click(down, true)],
            );
            let _ = render(0.22, vec![click(down, false)]);
            let middle = render(0.30, vec![]);
            let y_moved = rect(&middle, "Acta.pdf", false).center().y;
            let y_other = rect(&middle, "Anexo.pdf", false).center().y;
            assert!(
                y_moved > top + 2.0
                    && y_moved < bottom - 2.0
                    && y_other > top + 2.0
                    && y_other < bottom - 2.0,
                "ambas filas deben pasar por posiciones intermedias: {y_moved} / {y_other}"
            );
            let down_done = render(0.70, vec![]);
            assert!((rect(&down_done, "Acta.pdf", false).center().y - bottom).abs() < 1.0);
            assert!((rect(&down_done, "Anexo.pdf", false).center().y - top).abs() < 1.0);
            let up = art::icon_button_rect(&ctx, "Subir").unwrap().center();
            let _ = render(0.80, vec![egui::Event::PointerMoved(up), click(up, true)]);
            let _ = render(0.82, vec![click(up, false)]);
            let middle = render(0.90, vec![]);
            let y = rect(&middle, "Acta.pdf", false).center().y;
            assert!(
                y > top + 2.0 && y < bottom - 2.0,
                "Subir no debe saltar al destino: {y}"
            );
            let up_done = render(1.6, vec![]);
            assert!((rect(&up_done, "Acta.pdf", false).center().y - top).abs() < 1.0);
            rect(&up_done, "Movido de la posición 2 a la 1.", false);
            assert_eq!(
                app.draft.files,
                [PathBuf::from("Acta.pdf"), PathBuf::from("Anexo.pdf")]
            );
        }
    }

    #[test]
    fn source_drag_moves_photo_turns_by_occurrence_and_undoes() {
        fn center(frame: &egui::FullOutput, label: &str, n: usize) -> egui::Pos2 {
            let mut labels = Vec::new();
            for shape in &frame.shapes {
                texts(&shape.shape, &mut labels);
            }
            labels
                .iter()
                .filter(|(s, _)| s == label)
                .nth(n)
                .unwrap_or_else(|| panic!("Falta {label}"))
                .1
                .center()
        }
        for tool in [Tool::Merge, Tool::Photos] {
            let ctx = egui::Context::default();
            let a = PathBuf::from("entrada-a");
            let b = PathBuf::from("entrada-b");
            let mut app = App {
                tool: Some(tool),
                draft: super::super::Draft {
                    files: vec![a.clone(), a.clone(), b.clone()],
                    photo_turns: vec![1, 3, 0],
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut time = 0.0;
            let mut render = |app: &mut App, events| {
                time += 0.08;
                ctx.run(
                    egui::RawInput {
                        time: Some(time),
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            Vec2::new(920.0, 720.0),
                        )),
                        events,
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| app.work(ui, ctx));
                    },
                )
            };
            let button = |pos, pressed| egui::Event::PointerButton {
                pos,
                pressed,
                button: egui::PointerButton::Primary,
                modifiers: egui::Modifiers::NONE,
            };
            let _ = render(&mut app, vec![]);
            let frame = render(&mut app, vec![]);
            let first = center(&frame, "entrada-a", 0);
            let third = center(&frame, "entrada-b", 0) + Vec2::new(0.0, 27.0);
            let _ = render(&mut app, vec![egui::Event::PointerMoved(first)]);
            let _ = render(&mut app, vec![button(first, true)]);
            let frame = render(&mut app, vec![egui::Event::PointerMoved(third)]);
            center(&frame, "Posición 3", 0);
            assert_eq!(app.draft.files, [a.clone(), a.clone(), b.clone()]);
            assert_eq!(app.file_drag, Some(0));
            let _ = render(&mut app, vec![button(third, false)]);
            assert_eq!(app.draft.files, [a.clone(), b.clone(), a.clone()]);
            if tool == Tool::Photos {
                assert_eq!(app.draft.photo_turns, [3, 0, 1]);
            }
            for _ in 0..5 {
                let _ = render(&mut app, vec![]);
            }
            let _ = render(&mut app, vec![]);
            let undo = art::icon_button_rect(&ctx, "Deshacer movimiento")
                .unwrap()
                .center();
            let _ = render(&mut app, vec![egui::Event::PointerMoved(undo)]);
            let _ = render(&mut app, vec![button(undo, true)]);
            let _ = render(&mut app, vec![button(undo, false)]);
            assert_eq!(app.draft.files, [a.clone(), a, b]);
            assert_eq!(app.draft.photo_turns, [1, 3, 0]);
        }
    }

    #[test]
    fn page_move_across_rows_animates_to_the_new_slot_and_undoes() {
        fn find(frame: &egui::FullOutput, label: &str) -> egui::Pos2 {
            let mut drawn = Vec::new();
            for shape in &frame.shapes {
                texts(&shape.shape, &mut drawn);
            }
            drawn
                .iter()
                .find(|(s, _)| s == label)
                .unwrap_or_else(|| panic!("No se encontró {label}"))
                .1
                .center()
        }
        let ctx = egui::Context::default();
        // The large tiles put the third thumbnail in the next row at 560 px.
        let mut app = App {
            tool: Some(Tool::Organize),
            draft: super::super::Draft {
                files: vec![PathBuf::from("original.pdf")],
                focus: Some(1),
                ..Default::default()
            },
            ..App::default()
        };
        app.draft.pages = (0..5)
            .map(|index| Page {
                index,
                turns: 0,
                selected: false,
            })
            .collect();
        let mut render = |time, events| {
            ctx.run(
                egui::RawInput {
                    time: Some(time),
                    events,
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        Vec2::new(560.0, 1000.0),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| app.work(ui, ctx));
                },
            )
        };
        let _ = render(0.0, vec![]);
        let start = render(0.1, vec![]);
        let top = find(&start, "Pág. 2");
        let next = find(&start, "Pág. 3");
        assert!(next.y > top.y + 100.0 && next.x < top.x);
        let move_page = art::icon_button_rect(&ctx, "Mover después")
            .unwrap()
            .center();
        let click = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let _ = render(0.17, vec![egui::Event::PointerMoved(move_page)]);
        let _ = render(0.20, vec![click(move_page, true)]);
        let _ = render(0.22, vec![click(move_page, false)]);
        let moving = find(&render(0.29, vec![]), "Pág. 2");
        assert!(moving.y > top.y && moving.y < next.y && moving.x > next.x && moving.x < top.x);
        let finished = render(0.70, vec![]);
        assert!(find(&finished, "Pág. 2").distance(next) < 1.0);
        let undo = art::icon_button_rect(&ctx, "Deshacer").unwrap().center();
        let _ = render(0.77, vec![egui::Event::PointerMoved(undo)]);
        let _ = render(0.80, vec![click(undo, true)]);
        let _ = render(0.82, vec![click(undo, false)]);
        let back = find(&render(0.89, vec![]), "Pág. 2");
        assert!(back.y > top.y && back.y < next.y);
        let restored = find(&render(1.6, vec![]), "Pág. 2");
        assert!(restored.distance(top) < 1.0, "{restored:?} vs {top:?}");
        assert_eq!(
            app.draft.pages.iter().map(|p| p.index).collect::<Vec<_>>(),
            [0, 1, 2, 3, 4]
        );
    }

    #[test]
    fn dragging_a_sheet_inserts_across_rows_and_undo_restores_the_draft() {
        fn center(frame: &egui::FullOutput, label: &str) -> egui::Pos2 {
            let mut labels = Vec::new();
            for shape in &frame.shapes {
                texts(&shape.shape, &mut labels);
            }
            labels
                .iter()
                .find(|(s, _)| s == label)
                .unwrap_or_else(|| panic!("Falta {label}"))
                .1
                .center()
        }
        fn order(app: &App) -> Vec<usize> {
            app.draft.pages.iter().map(|p| p.index).collect()
        }
        let ctx = egui::Context::default();
        let mut app = App {
            tool: Some(Tool::Organize),
            draft: super::super::Draft {
                files: vec![PathBuf::from("original.pdf")],
                focus: Some(1),
                ..Default::default()
            },
            ..Default::default()
        };
        app.draft.pages = (0..5)
            .map(|index| Page {
                index,
                turns: if index == 0 { 1 } else { 0 },
                selected: false,
            })
            .collect();
        let mut time = 0.0;
        let mut render = |app: &mut App, events| {
            time += 0.08;
            ctx.run(
                egui::RawInput {
                    time: Some(time),
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        Vec2::new(560.0, 1040.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| app.work(ui, ctx));
                },
            )
        };
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            pressed,
            button: egui::PointerButton::Primary,
            modifiers: egui::Modifiers::NONE,
        };
        let _ = render(&mut app, vec![]);
        let frame = render(&mut app, vec![]);
        let first = center(&frame, "1");
        let fourth = center(&frame, "4") + Vec2::new(35.0, 0.0);
        assert!(fourth.y > first.y + 100.0);
        for cancel in [true, false] {
            let _ = render(&mut app, vec![egui::Event::PointerMoved(first)]);
            let _ = render(&mut app, vec![button(first, true)]);
            let hovering = render(&mut app, vec![egui::Event::PointerMoved(fourth)]);
            center(&hovering, "Posición 4");
            assert_eq!(app.page_drag, Some(0));
            assert_eq!(order(&app), [0, 1, 2, 3, 4]);
            assert!(app.draft.history.is_empty());
            if cancel {
                let _ = render(
                    &mut app,
                    vec![egui::Event::Key {
                        key: egui::Key::Escape,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: egui::Modifiers::NONE,
                    }],
                );
            }
            let _ = render(&mut app, vec![button(fourth, false)]);
            assert!(app.page_drag.is_none());
            if cancel {
                assert_eq!(order(&app), [0, 1, 2, 3, 4]);
                assert_eq!(app.draft.focus, Some(1));
            }
        }
        assert_eq!(order(&app), [1, 2, 3, 0, 4]);
        assert_eq!(app.draft.pages[3].turns, 1);
        assert_eq!(app.draft.focus, Some(0));
        assert_eq!(app.draft.history.len(), 1);
        for _ in 0..5 {
            let _ = render(&mut app, vec![]);
        }
        let _ = render(&mut app, vec![]);
        let undo = art::icon_button_rect(&ctx, "Deshacer").unwrap().center();
        let _ = render(&mut app, vec![egui::Event::PointerMoved(undo)]);
        let _ = render(&mut app, vec![button(undo, true)]);
        let _ = render(&mut app, vec![button(undo, false)]);
        assert_eq!(order(&app), [0, 1, 2, 3, 4]);
        assert_eq!(app.draft.focus, Some(1));
        assert!(app.draft.history.is_empty());
    }

    #[test]
    fn photo_textures_follow_paths_after_reorder_remove_and_restore() {
        let ctx = egui::Context::default();
        let dir = tempfile::tempdir().unwrap();
        let mut app = App {
            tool: Some(Tool::Photos),
            ..Default::default()
        };
        for (name, color) in [
            ("primera.png", [221, 11, 11]),
            ("segunda.png", [11, 11, 221]),
        ] {
            let path = dir.path().join(name);
            image::RgbImage::from_pixel(24, 12, image::Rgb(color))
                .save(&path)
                .unwrap();
            app.draft.files.push(path);
        }
        fn ids(app: &mut App, ctx: &egui::Context) -> Vec<egui::TextureId> {
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(4);
            app.draft
                .files
                .iter()
                .map(|path| {
                    loop {
                        if let Some(texture) = app.draft.photos.get(ctx, path) {
                            break texture.id();
                        }
                        assert!(std::time::Instant::now() < deadline);
                        std::thread::yield_now();
                    }
                })
                .collect()
        }
        let initial = ids(&mut app, &ctx);
        assert_ne!(initial[0], initial[1]);
        app.draft.file_swap = Some(motion::Swap::apply(&ctx, &mut app.draft.files, 0, 1));
        assert_eq!(ids(&mut app, &ctx), [initial[1], initial[0]]);
        app.draft.removed = Some((0, app.draft.files.remove(0)));
        assert_eq!(ids(&mut app, &ctx), [initial[0]]);
        app.undo_remove();
        assert_eq!(ids(&mut app, &ctx), [initial[1], initial[0]]);
    }
    #[test]
    fn compact_long_document_keeps_save_error_and_last_copy_visible() {
        let ctx = egui::Context::default();
        let mut app = App {
            tool: Some(Tool::Extract),
            ..Default::default()
        };
        app.draft.files.push("original.pdf".into());
        app.draft.pages = (0..4000)
            .map(|index| Page {
                index,
                turns: 0,
                selected: index == 1 || index == 3,
            })
            .collect();
        let edition = app.edition(Tool::Extract);
        app.draft.saved = Some((
            super::super::SavedCopy {
                path: "copia.pdf".into(),
                details: String::new(),
                edition,
            },
            0.0,
        ));
        app.draft.pages[2].selected = true;
        app.draft.current = None;
        let dir = tempfile::tempdir().unwrap();
        let occupied = dir.path().join("copia.pdf");
        std::fs::write(&occupied, b"existing").unwrap();
        let collision = crate::save::file(&occupied, |_| -> Result<(), String> {
            panic!("un nombre ocupado no debe llegar al escritor")
        })
        .unwrap_err();
        app.draft.status = Some((false, collision.clone()));
        for size in [
            Vec2::new(560.0, 480.0),
            Vec2::new(1000.0, 480.0),
            Vec2::new(1000.0, 760.0),
        ] {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                ..Default::default()
            };
            let frame = ctx.run(input, |ctx| {
                egui::TopBottomPanel::top("header")
                    .exact_height(65.0)
                    .show(ctx, |_| {});
                egui::CentralPanel::default()
                    .frame(egui::Frame::new().inner_margin(20))
                    .show(ctx, |ui| app.work(ui, ctx));
            });
            let mut visible = Vec::new();
            for clipped in frame.shapes {
                let mut items = Vec::new();
                texts(&clipped.shape, &mut items);
                visible.extend(
                    items
                        .into_iter()
                        .filter(|(_, r)| clipped.clip_rect.expand(1.0).contains_rect(*r)),
                );
            }
            for action in ["Guardar una copia…", "Abrir copia"] {
                let rect = art::icon_button_rect(&ctx, action)
                    .unwrap_or_else(|| panic!("{size:?}: control no visible: {action}"));
                assert!(egui::Rect::from_min_size(egui::Pos2::ZERO, size).contains_rect(rect));
            }
            for label in [
                "Cambios sin guardar",
                "Última copia",
                "2 páginas (2 y 4)",
                "3 páginas (2–4)",
                &collision,
            ] {
                assert!(
                    visible.iter().any(|(s, _)| s == label),
                    "{size:?}: missing {label}; {visible:?}"
                );
            }
        }
    }

    #[test]
    fn filtro_de_imagenes_muestra_solo_las_paginas_marcadas() {
        let ctx = egui::Context::default();
        let mut app = App {
            tool: Some(Tool::Images),
            ..Default::default()
        };
        app.draft.only_marked = true;
        app.draft.pages = (0..4)
            .map(|index| Page {
                index,
                turns: 0,
                selected: index == 1 || index == 3,
            })
            .collect();
        let frame = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    Vec2::new(560.0, 760.0),
                )),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| app.pages_card(ui, ctx, Tool::Images));
            },
        );
        let mut labels = Vec::new();
        for shape in &frame.shapes {
            texts(&shape.shape, &mut labels);
        }
        assert!(labels.iter().any(|(label, _)| label == "Pág. 2"));
        assert!(labels.iter().any(|(label, _)| label == "Pág. 4"));
        assert!(!labels.iter().any(|(label, _)| label == "Pág. 1"));
        assert!(!labels.iter().any(|(label, _)| label == "Pág. 3"));
    }

    #[test]
    fn visor_navega_con_flechas_sin_mover_el_foco_de_edicion() {
        let ctx = egui::Context::default();
        let mut app = App {
            tool: Some(Tool::Organize),
            detail: Some(super::super::Detail {
                index: 0,
                image: Some(Err("sin preview de prueba".into())),
                zoomed: false,
                jump: String::new(),
            }),
            ..Default::default()
        };
        app.draft.files.push(PathBuf::from("original.pdf"));
        app.draft.pages = (0..3)
            .map(|index| Page {
                index,
                turns: 0,
                selected: true,
            })
            .collect();
        app.draft.focus = Some(0);
        let frame = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                Vec2::new(720.0, 640.0),
            )),
            events: vec![egui::Event::Key {
                key: egui::Key::ArrowRight,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            ..Default::default()
        };
        let _ = ctx.run(frame, |ctx| app.detail_modal(ctx));
        assert_eq!(app.detail.as_ref().map(|d| d.index), Some(1));
        assert_eq!(
            app.draft.focus,
            Some(0),
            "la navegación no debe cambiar el foco"
        );
    }

    #[test]
    fn visor_salta_a_una_posicion_reordenada_sin_editar_y_vuelve_a_la_hoja() {
        let ctx = egui::Context::default();
        let mut app = App {
            tool: Some(Tool::Organize),
            detail: Some(super::super::Detail {
                index: 0,
                image: Some(Err("sin preview de prueba".into())),
                zoomed: true,
                jump: "90".into(),
            }),
            ..Default::default()
        };
        app.draft.files.push(PathBuf::from("original.pdf"));
        app.draft.pages = (0..100)
            .map(|index| Page {
                index,
                turns: 0,
                selected: false,
            })
            .collect();
        app.draft.pages.swap(2, 89);
        app.draft.focus = Some(5);
        let input = |events| egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                Vec2::new(560.0, 480.0),
            )),
            events,
            ..Default::default()
        };
        let key = |key| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let _ = ctx.run(input(vec![]), |ctx| app.detail_modal(ctx));
        ctx.memory_mut(|mem| mem.request_focus(egui::Id::new("detail-jump")));
        let _ = ctx.run(input(vec![key(egui::Key::ArrowRight)]), |ctx| {
            app.detail_modal(ctx)
        });
        assert_eq!(app.detail.as_ref().unwrap().index, 0);
        let _ = ctx.run(input(vec![key(egui::Key::Enter)]), |ctx| {
            app.detail_modal(ctx)
        });
        let detail = app.detail.as_ref().unwrap();
        assert_eq!(detail.index, 2);
        assert!(detail.zoomed);
        assert_eq!(app.draft.focus, Some(5));
        assert!(app.draft.history.is_empty());
        let _ = ctx.run(input(vec![key(egui::Key::Escape)]), |ctx| {
            app.detail_modal(ctx)
        });
        assert!(app.detail.is_none());
        assert_eq!(app.draft.reveal_page, Some(2));
    }

    #[test]
    fn cerrar_visor_pide_revelar_la_misma_hoja_al_volver() {
        let ctx = egui::Context::default();
        let mut app = App {
            tool: Some(Tool::Extract),
            detail: Some(super::super::Detail {
                index: 2,
                image: Some(Err("sin preview de prueba".into())),
                zoomed: false,
                jump: String::new(),
            }),
            ..Default::default()
        };
        app.draft.pages = (0..4)
            .map(|index| Page {
                index,
                turns: 0,
                selected: true,
            })
            .collect();
        // Register the modal layer before delivering the user's next key.
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    Vec2::new(640.0, 520.0),
                )),
                ..Default::default()
            },
            |ctx| app.detail_modal(ctx),
        );
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    Vec2::new(640.0, 520.0),
                )),
                events: vec![egui::Event::Key {
                    key: egui::Key::Escape,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }],
                ..Default::default()
            },
            |ctx| app.detail_modal(ctx),
        );
        assert!(app.detail.is_none());
        assert_eq!(app.draft.reveal_page, Some(2));
    }

    #[test]
    fn eight_tools_show_copy_protection_without_horizontal_overflow() {
        for width in [560.0_f32, 1000.0] {
            for tool in [
                Tool::Merge,
                Tool::Compress,
                Tool::Organize,
                Tool::Extract,
                Tool::Resize,
                Tool::Photos,
                Tool::Images,
                Tool::Ocr,
            ] {
                for filled in [false, true] {
                    let mut app = App {
                        tool: Some(tool),
                        ..App::default()
                    };
                    if filled {
                        app.draft
                            .files
                            .push(PathBuf::from("comprobante-original.pdf"));
                        if tool.multi() {
                            app.draft.files.push(PathBuf::from("un-nombre-especialmente-largo-que-no-debe-correr-la-interfaz-a-derecha.pdf"));
                        }
                        if tool.previews() {
                            app.draft.focus = Some(0);
                            app.draft.pages.push(Page {
                                index: 0,
                                turns: 0,
                                selected: true,
                            });
                        }
                    }
                    let ctx = egui::Context::default();
                    let frame = ctx.run(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(
                                egui::Pos2::ZERO,
                                Vec2::new(width, 900.0),
                            )),
                            ..Default::default()
                        },
                        |ctx| {
                            egui::CentralPanel::default().show(ctx, |ui| app.work(ui, ctx));
                        },
                    );
                    let mut labels = Vec::new();
                    for shape in frame.shapes {
                        texts(&shape.shape, &mut labels);
                    }
                    let action = if filled {
                        if tool == Tool::Compress {
                            app.compression_action()
                        } else {
                            tool.action()
                        }
                    } else {
                        tool.choose(false)
                    };
                    let icon = art::icon_button_rect(&ctx, action).unwrap_or_else(|| {
                        panic!("{action}: {} at {width}, filled={filled}", tool.title())
                    });
                    assert!(icon.left() >= 0.0 && icon.right() <= width);
                    assert!(!labels.iter().any(|(text, _)| text == action));
                    for label in [tool.title(), "El original no se modifica."] {
                        let (_, r) = labels.iter().find(|(s, _)| s == label).unwrap_or_else(|| {
                            panic!("{label}: {} at {width}, filled={filled}", tool.title())
                        });
                        assert!(
                            r.left() >= 0.0 && r.right() <= width,
                            "recorte: {label} {r:?} at {width}"
                        );
                    }
                }
            }
        }
    }
}
