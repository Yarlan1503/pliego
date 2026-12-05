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

fn small_action(label: &str) -> egui::Button<'_> {
    egui::Button::new(label).min_size(Vec2::new(28.0, 29.0))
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
            Self::Compress => {
                "Intenta reducir el peso del archivo sin bajar la calidad de las imágenes."
            }
            Self::Organize => {
                "Ordena, gira o quita páginas. La miniatura muestra cómo quedarán en la copia."
            }
            Self::Extract => "Marca las páginas que quieres conservar en un PDF aparte.",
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
            Self::Compress => "Copia optimizada",
            Self::Organize => "Copia organizada",
            Self::Extract => "PDF de páginas seleccionadas",
            Self::Photos => "PDF de fotos",
            Self::Images => "Carpeta de imágenes",
            Self::Ocr => "PDF con texto buscable",
        }
    }
}

enum PageAction {
    Earlier,
    Later,
    Rotate,
    Remove,
    Undo,
}

impl App {
    pub(super) fn work(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let Some(tool) = self.tool else { return };
        let busy = self.draft.receiver.is_some();
        ui.horizontal_wrapped(|ui| {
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
            let mut strip: f32 = if self.draft.files.is_empty() {
                73.0
            } else {
                119.0
            };
            if self.draft.saved.is_some() {
                strip += 94.0;
            }
            if self.draft.status.is_some() || busy {
                strip += 36.0;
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
                    if ui.button("Conservar edición").clicked() {
                        self.replacement = None;
                    }
                    if ui.button("Cambiar PDF").clicked()
                        && let Some(path) = self.replacement.take()
                    {
                        self.replace_source(ctx, tool, path);
                    }
                });
            });
        }
    }

    fn source_card(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, tool: Tool) {
        box_style(PAPEL, 15).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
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
                    .button("Recuperar archivo")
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
            self.options(ui, tool);
            if tool.previews() && !self.draft.pages.is_empty() {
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
                    .add(
                        egui::Button::new(
                            RichText::new(tool.choose(false))
                                .color(Color32::WHITE)
                                .strong(),
                        )
                        .fill(CENOTE)
                        .min_size(Vec2::new(145.0, 35.0)),
                    )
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
                "Este será el orden de las fotos en el PDF."
            } else {
                "Este será el orden de los PDFs en la copia."
            },
        );
        ui.add_space(4.0);
        let count = self.draft.files.len();
        let view = self.draft.file_swap.map(|swap| swap.view(ui.ctx()));
        let moving = view.is_some_and(motion::SwapView::moving);
        let front = view.filter(|s| s.moving()).map(motion::SwapView::current);
        let width = ui.available_width();
        let height = if tool == Tool::Photos { 58.0 } else { 45.0 };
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
        for i in (0..count).filter(|i| Some(*i) != front).chain(front) {
            let path = &self.draft.files[i];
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
                    if tool == Tool::Photos {
                        let (rect, r) =
                            ui.allocate_exact_size(Vec2::new(48.0, 40.0), egui::Sense::hover());
                        ui.painter().rect_filled(rect, 3, PAPEL);
                        if let Some(tex) = self.draft.photos.get(ui.ctx(), path) {
                            art::image_at_angle(ui.painter(), rect, tex, 0.0);
                        } else {
                            art::symbol(ui.painter(), rect.shrink(9.0), tool);
                        }
                        if i == 0 {
                            let badge = egui::Rect::from_min_size(
                                rect.left_bottom() - egui::vec2(0.0, 13.0),
                                egui::vec2(48.0, 13.0),
                            );
                            ui.painter().rect_filled(badge, 2, AGUA);
                            ui.painter().text(
                                badge.center(),
                                egui::Align2::CENTER_CENTER,
                                "1ª hoja",
                                egui::FontId::proportional(10.0),
                                CENOTE,
                            );
                        }
                        r.on_hover_text(name(path));
                    }
                    let filename = egui::Label::new(RichText::new(name(path)).strong()).truncate();
                    ui.add_sized([(ui.available_width() - 152.0).max(10.0), 25.0], filename)
                        .on_hover_text(path.display().to_string());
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
        if let Some((i, action)) = action {
            match action {
                PageAction::Earlier => {
                    self.draft.file_swap = Some(motion::Swap::apply(
                        ui.ctx(),
                        &mut self.draft.files,
                        i,
                        i - 1,
                    ))
                }
                PageAction::Later => {
                    self.draft.file_swap = Some(motion::Swap::apply(
                        ui.ctx(),
                        &mut self.draft.files,
                        i,
                        i + 1,
                    ))
                }
                PageAction::Remove => {
                    self.draft.removed = Some((i, self.draft.files.remove(i)));
                    self.draft.file_swap = None;
                }
                _ => (),
            }
            self.draft.current = None;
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
    }

    fn undo_remove(&mut self) {
        if let Some((index, path)) = self.draft.removed.take() {
            self.draft
                .files
                .insert(index.min(self.draft.files.len()), path);
            self.draft.current = None;
            self.draft.file_swap = None;
        }
    }
    fn pages_card(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, tool: Tool) {
        let organizing = tool == Tool::Organize;
        let count = self.draft.pages.len();
        let selection = self.edition(tool).count;
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(if organizing {
                    format!("Páginas · {count}")
                } else {
                    format!("Páginas · {selection} de {count}")
                })
                .strong()
                .color(TINTA),
            );
            if !organizing {
                if ui.add(small_action("Todas")).clicked() {
                    self.draft.current = None;
                    self.draft.pages.iter_mut().for_each(|p| p.selected = true);
                }
                if ui.add(small_action("Ninguna")).clicked() {
                    self.draft.current = None;
                    self.draft.pages.iter_mut().for_each(|p| p.selected = false);
                }
            }
        });
        if organizing {
            self.page_toolbar(ui);
        }
        ui.add_space(5.0);
        let view = self.draft.page_swap.map(|swap| swap.view(ctx));
        let moving = view.is_some_and(motion::SwapView::moving);
        let front = view.filter(|s| s.moving()).map(motion::SwapView::current);
        box_style(CALIZA, 9).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            egui::ScrollArea::vertical()
                .id_salt("previews")
                .max_height(330.0)
                .show(ui, |ui| {
                    let card = Vec2::new(99.0, 136.0);
                    let step = card + Vec2::splat(7.0);
                    let cols = (((ui.available_width() + 7.0) / step.x).floor() as usize).max(1);
                    let len = self.draft.pages.len();
                    let (shelf, _) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), step.y * len.div_ceil(cols) as f32),
                        egui::Sense::hover(),
                    );
                    let slot = |i: usize| {
                        egui::Rect::from_min_size(
                            shelf.min
                                + Vec2::new((i % cols) as f32 * step.x, (i / cols) as f32 * step.y),
                            card,
                        )
                    };
                    for i in (0..len).filter(|i| Some(*i) != front).chain(front) {
                        let page = &mut self.draft.pages[i];
                        let area = view.map_or_else(|| slot(i), |s| s.rect(i, slot));
                        if !ui.is_rect_visible(area) {
                            continue;
                        }
                        let selected = if organizing {
                            self.draft.focus == Some(page.index)
                        } else {
                            page.selected
                        };
                        let page_id = ui.make_persistent_id((
                            "page-preview",
                            self.draft.files.first(),
                            page.index,
                        ));
                        let tint =
                            ctx.animate_bool_with_time(page_id.with("selection"), selected, 0.12);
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
                        let (rect, thumb) =
                            at.allocate_exact_size(Vec2::new(82.0, 100.0), egui::Sense::click());
                        at.painter().rect_filled(rect, 3, PAPEL);
                        if let Some(texture) = self.draft.textures.get(page.index) {
                            let angle = ctx.animate_value_with_time(
                                page_id.with("rotation"),
                                page.turns as f32 * std::f32::consts::FRAC_PI_2,
                                motion::TURN_SECONDS,
                            );
                            art::image_at_angle(at.painter(), rect.shrink(3.0), texture, angle);
                        } else {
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
                        let degrees = page.turns.rem_euclid(4) * 90;
                        let text = if degrees == 0 {
                            format!("Pág. {}", page.index + 1)
                        } else {
                            format!("Pág. {} · {degrees}°", page.index + 1)
                        };
                        let button = at.add(egui::Button::new(text).selected(selected));
                        if thumb.clicked() || button.clicked() {
                            if organizing {
                                self.draft.focus = Some(page.index);
                            } else {
                                page.selected = !selected;
                                self.draft.current = None;
                            }
                        }
                    }
                });
        });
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
                (position.is_some(), "Girar 90°", PageAction::Rotate),
                (
                    position.is_some() && self.draft.pages.len() > 1,
                    "Quitar",
                    PageAction::Remove,
                ),
                (!self.draft.history.is_empty(), "Deshacer", PageAction::Undo),
            ] {
                if ui
                    .add_enabled(
                        enabled && !self.draft.page_swap.is_some_and(|s| s.moving(ui.ctx())),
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
                PageAction::Rotate => {
                    self.draft.pages[i].turns = self.draft.pages[i].turns.saturating_add(1)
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
        if tool == Tool::Images {
            let mut changed = false;
            ui.horizontal_wrapped(|ui| {
                ui.label("Formato");
                changed |= ui
                    .selectable_value(&mut self.draft.format, "jpg", "JPG")
                    .changed();
                changed |= ui
                    .selectable_value(&mut self.draft.format, "png", "PNG")
                    .changed();
            });
            ui.horizontal_wrapped(|ui| {
                changed |= ui
                    .selectable_value(&mut self.draft.dpi, 150, "150 ppp · Para compartir")
                    .changed();
                changed |= ui
                    .selectable_value(&mut self.draft.dpi, 300, "300 ppp · Más detalle")
                    .changed();
            });
            ui.label("Nombre de la carpeta nueva");
            changed |= ui
                .text_edit_singleline(&mut self.draft.folder_name)
                .changed();
            if changed {
                self.draft.current = None;
            }
        } else if tool == Tool::Ocr {
            let before = self.draft.lang;
            egui::ComboBox::from_label("Idioma del documento")
                .selected_text(match before {
                    "eng" => "Inglés",
                    "spa+eng" => "Español e inglés",
                    _ => "Español",
                })
                .show_ui(ui, |ui| {
                    for (val, label) in [
                        ("spa", "Español"),
                        ("eng", "Inglés"),
                        ("spa+eng", "Español e inglés"),
                    ] {
                        ui.selectable_value(&mut self.draft.lang, val, label);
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
            if !self.draft.files.is_empty() || self.draft.saved.is_some() {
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
            if !self.draft.files.is_empty() {
                let another = tool == Tool::Merge && self.draft.files.len() == 1;
                let ready = !tool.previews() || current.count > 0;
                let go = egui::Button::new(
                    RichText::new(if another {
                        "Añadir otro PDF"
                    } else {
                        tool.action()
                    })
                    .color(Color32::WHITE)
                    .strong(),
                )
                .fill(CENOTE)
                .min_size(Vec2::new(ui.available_width(), 32.0));
                if ui
                    .add_enabled(ready && self.draft.receiver.is_none(), go)
                    .clicked()
                {
                    if another {
                        self.pick(ctx);
                    } else {
                        self.run(ctx);
                    }
                }
            }
            if self.draft.receiver.is_some() {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(&self.draft.busy);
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
            let down = rect(&before, "Bajar", false).center();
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
            let up = rect(&down_done, "Subir", true).center();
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
        // 560 px puts the fifth thumbnail in the next row in the working panel.
        let mut app = App {
            tool: Some(Tool::Organize),
            draft: super::super::Draft {
                files: vec![PathBuf::from("original.pdf")],
                focus: Some(3),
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
        let top = find(&start, "Pág. 4");
        let next = find(&start, "Pág. 5");
        assert!(next.y > top.y + 100.0 && next.x < top.x);
        let move_page = find(&start, "Mover después");
        let click = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let _ = render(
            0.20,
            vec![egui::Event::PointerMoved(move_page), click(move_page, true)],
        );
        let _ = render(0.22, vec![click(move_page, false)]);
        let moving = find(&render(0.29, vec![]), "Pág. 4");
        assert!(moving.y > top.y && moving.y < next.y && moving.x > next.x && moving.x < top.x);
        let finished = render(0.70, vec![]);
        assert!(find(&finished, "Pág. 4").distance(next) < 1.0);
        let undo = find(&finished, "Deshacer");
        let _ = render(
            0.80,
            vec![egui::Event::PointerMoved(undo), click(undo, true)],
        );
        let _ = render(0.82, vec![click(undo, false)]);
        let back = find(&render(0.89, vec![]), "Pág. 4");
        assert!(back.y > top.y && back.y < next.y);
        assert!(find(&render(1.6, vec![]), "Pág. 4").distance(top) < 1.0);
        assert_eq!(
            app.draft.pages.iter().map(|p| p.index).collect::<Vec<_>>(),
            [0, 1, 2, 3, 4]
        );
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
            for label in [
                "Guardar una copia…",
                "Cambios sin guardar",
                "Última copia",
                "Abrir copia",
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
    fn seven_tools_show_copy_protection_without_horizontal_overflow() {
        for width in [560.0_f32, 1000.0] {
            for tool in [
                Tool::Merge,
                Tool::Compress,
                Tool::Organize,
                Tool::Extract,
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
                    for label in [
                        tool.title(),
                        "El original no se modifica.",
                        if filled {
                            tool.action()
                        } else {
                            tool.choose(false)
                        },
                    ] {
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
