//! Document workspace: the original and the new output are deliberately separate.
use super::{AGUA, App, CALIZA, CENOTE, PAPEL, TINTA, Tool, art, motion};
use eframe::egui::{self, Color32, RichText, Vec2};
use std::path::Path;

const BORDER: Color32 = Color32::from_rgb(201, 207, 193);
const PALE: Color32 = Color32::from_rgb(237, 245, 236);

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
        if ui.add(small_action("Todas las herramientas")).clicked() {
            self.reset(None);
            return;
        }
        ui.add_space(11.0);
        box_style(PAPEL, 15).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal_top(|ui| {
                let (badge, _) = ui.allocate_exact_size(Vec2::splat(47.0), egui::Sense::hover());
                ui.painter().rect_filled(badge, 10, AGUA);
                art::symbol(ui.painter(), badge.shrink(11.0), tool);
                ui.add_space(4.0);
                ui.vertical(|ui| {
                    eyebrow(
                        ui,
                        if matches!(tool, Tool::Photos | Tool::Images | Tool::Ocr) {
                            "CONVERSIÓN Y TEXTO"
                        } else {
                            "TRABAJAR CON PDF"
                        },
                    );
                    ui.heading(RichText::new(tool.title()).color(TINTA).size(28.0));
                    quiet(ui, tool.intro());
                });
            });
        });
        ui.add_space(13.0);
        let width = ui.available_width();
        if width >= 770.0 {
            let gap = 14.0;
            let side = (width * 0.34).clamp(270.0, 340.0);
            let left = width - side - gap;
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                ui.vertical(|ui| {
                    ui.set_width(left);
                    self.source_card(ui, ctx, tool);
                });
                ui.vertical(|ui| {
                    ui.set_width(side);
                    self.output_card(ui, ctx, tool);
                });
            });
        } else {
            self.source_card(ui, ctx, tool);
            ui.add_space(12.0);
            self.output_card(ui, ctx, tool);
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
                    if !self.files.is_empty() && ui.add(small_action(tool.choose(true))).clicked() {
                        self.pick(ctx);
                    }
                });
            });
            ui.add_space(8.0);
            if self.files.is_empty() {
                self.empty_source(ui, ctx, tool);
                return;
            }
            if tool.multi() {
                self.source_list(ui, tool);
            } else if let Some(path) = self.files.first() {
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
            if tool.previews() && !self.pages.is_empty() {
                ui.add_space(13.0);
                self.pages_card(ui, ctx, tool);
            }
        });
    }

    fn empty_source(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, tool: Tool) {
        box_style(CALIZA, 16).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.set_min_height(145.0);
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
                        "Elige desde tu equipo. No se sube nada."
                    },
                );
                ui.add_space(6.0);
                if ui
                    .add(
                        egui::Button::new(RichText::new(tool.choose(false)).color(CENOTE).strong())
                            .fill(AGUA)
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
        let count = self.files.len();
        let view = self.file_swap.map(|swap| swap.view(ui.ctx()));
        let moving = view.is_some_and(motion::SwapView::moving);
        let front = view.filter(|s| s.moving()).map(motion::SwapView::current);
        let width = ui.available_width();
        let height = 45.0;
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
            let path = &self.files[i];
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
                    self.file_swap = Some(motion::Swap::apply(ui.ctx(), &mut self.files, i, i - 1))
                }
                PageAction::Later => {
                    self.file_swap = Some(motion::Swap::apply(ui.ctx(), &mut self.files, i, i + 1))
                }
                PageAction::Remove => {
                    self.files.remove(i);
                    self.file_swap = None;
                }
                _ => (),
            }
            self.saved = None;
        }
        if let Some(swap) = self.file_swap {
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

    fn pages_card(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, tool: Tool) {
        let organizing = tool == Tool::Organize;
        let count = self.pages.len();
        let selection = self.pages.iter().filter(|p| p.selected).count();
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
                    self.pages.iter_mut().for_each(|p| p.selected = true);
                }
                if ui.add(small_action("Ninguna")).clicked() {
                    self.pages.iter_mut().for_each(|p| p.selected = false);
                }
            }
        });
        if organizing {
            self.page_toolbar(ui);
        }
        ui.add_space(5.0);
        let view = self.page_swap.map(|swap| swap.view(ctx));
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
                    let len = self.pages.len();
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
                        let page = &mut self.pages[i];
                        let area = view.map_or_else(|| slot(i), |s| s.rect(i, slot));
                        if !ui.is_rect_visible(area) {
                            continue;
                        }
                        let selected = if organizing {
                            self.focus == Some(page.index)
                        } else {
                            page.selected
                        };
                        let page_id =
                            ui.make_persistent_id(("page-preview", self.files.first(), page.index));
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
                        if let Some(texture) = self.textures.get(page.index) {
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
                        if selected {
                            let tick = egui::Rect::from_min_size(
                                rect.left_top() + Vec2::splat(3.0),
                                Vec2::splat(17.0),
                            );
                            at.painter().rect_filled(tick, 3, AGUA);
                            art::tick(at.painter(), tick, CENOTE);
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
                                self.focus = Some(page.index);
                            } else {
                                page.selected = !selected;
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
            .focus
            .and_then(|key| self.pages.iter().position(|p| p.index == key));
        let mut action = None;
        ui.horizontal_wrapped(|ui| {
            for (enabled, label, choice) in [
                (
                    position.is_some_and(|i| i > 0),
                    "Mover antes",
                    PageAction::Earlier,
                ),
                (
                    position.is_some_and(|i| i + 1 < self.pages.len()),
                    "Mover después",
                    PageAction::Later,
                ),
                (position.is_some(), "Girar 90°", PageAction::Rotate),
                (
                    position.is_some() && self.pages.len() > 1,
                    "Quitar",
                    PageAction::Remove,
                ),
                (!self.history.is_empty(), "Deshacer", PageAction::Undo),
            ] {
                if ui
                    .add_enabled(
                        enabled && !self.page_swap.is_some_and(|s| s.moving(ui.ctx())),
                        small_action(label),
                    )
                    .clicked()
                {
                    action = Some(choice);
                }
            }
        });
        if matches!(action, Some(PageAction::Undo)) {
            if let Some((pages, focus)) = self.history.pop() {
                self.page_swap = None;
                if self.pages.len() == pages.len()
                    && let Some(from) = self
                        .focus
                        .and_then(|key| self.pages.iter().position(|p| p.index == key))
                    && let Some(to) =
                        focus.and_then(|key| pages.iter().position(|p| p.index == key))
                    && from != to
                    && self.pages[from].index == pages[to].index
                    && self.pages[to].index == pages[from].index
                {
                    self.page_swap = Some(motion::Swap::apply(ui.ctx(), &mut self.pages, from, to));
                }
                self.pages = pages;
                self.focus = focus;
                self.saved = None;
            }
        } else if let (Some(i), Some(choice)) = (position, action) {
            self.snapshot();
            match choice {
                PageAction::Earlier => {
                    self.page_swap = Some(motion::Swap::apply(ui.ctx(), &mut self.pages, i, i - 1))
                }
                PageAction::Later => {
                    self.page_swap = Some(motion::Swap::apply(ui.ctx(), &mut self.pages, i, i + 1))
                }
                PageAction::Rotate => self.pages[i].turns = self.pages[i].turns.saturating_add(1),
                PageAction::Remove => {
                    self.pages.remove(i);
                    self.page_swap = None;
                    self.focus = self.pages.get(i.min(self.pages.len() - 1)).map(|p| p.index);
                }
                PageAction::Undo => (),
            }
            self.saved = None;
        }
    }

    fn output_card(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, tool: Tool) {
        box_style(PAPEL, 15).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            eyebrow(ui,"02  /  COPIA DE SALIDA");
            ui.label(RichText::new(tool.output_label()).size(20.0).strong().color(TINTA));
            ui.add_space(5.0);
            let active_count = self.pages.iter().filter(|p|p.selected).count();
            match tool {
                Tool::Merge => quiet(ui,"Los archivos aparecerán en el orden de la lista."),
                Tool::Compress => {
                    quiet(ui,"Sin pérdida de calidad. Si el archivo no se puede reducir, se guardará una copia sin cambios.");
                }
                Tool::Organize => {
                    if self.pages.is_empty() { quiet(ui,"Aquí se guardará la copia con el orden y los giros que elijas."); }
                    else { quiet(ui,format!("{} páginas en la copia.",self.pages.len())); }
                }
                Tool::Extract => {
                    if self.pages.is_empty() { quiet(ui,"La copia contendrá solo las páginas que marques."); }
                    else { quiet(ui,format!("{active_count} páginas seleccionadas. Quedarán en el orden original.")); }
                }
                Tool::Photos => quiet(ui,"Una foto por hoja Carta, ajustada sin recortar."),
                Tool::Images => {
                    quiet(ui,format!("Una imagen por página marcada · {active_count} seleccionadas"));
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Formato");
                        ui.selectable_value(&mut self.format,"jpg","JPG");
                        ui.selectable_value(&mut self.format,"png","PNG");
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Resolución");
                        ui.selectable_value(&mut self.dpi,150,"150 ppp");
                        ui.selectable_value(&mut self.dpi,300,"300 ppp");
                    });
                    ui.label("Nombre de la carpeta nueva");
                    ui.add(egui::TextEdit::singleline(&mut self.folder_name).hint_text("documento-imagenes").desired_width(ui.available_width()));
                }
                Tool::Ocr => {
                    quiet(ui,"El texto reconocido se puede buscar y copiar. Se omiten las páginas que ya contienen texto.");
                    ui.add_space(6.0);
                    ui.label("Idioma del documento");
                    egui::ComboBox::from_id_salt("output-language").selected_text(match self.lang { "eng"=>"Inglés", "spa+eng"=>"Español e inglés", _=>"Español" }).show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.lang,"spa","Español");
                        ui.selectable_value(&mut self.lang,"eng","Inglés");
                        ui.selectable_value(&mut self.lang,"spa+eng","Español e inglés");
                    });
                }
            }
            if tool != Tool::Images && !self.files.is_empty() {
                ui.add_space(6.0);
                ui.small(RichText::new("Nombre sugerido").color(art::QUIET));
                let proposed=self.suggested_name(tool);
                ui.add(egui::Label::new(RichText::new(&proposed).monospace().color(CENOTE)).truncate()).on_hover_text(proposed);
            }
            ui.add_space(10.0);
            egui::Frame::new().fill(PALE).corner_radius(8).inner_margin(9).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal_top(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(17.0),egui::Sense::hover());
                    art::tick(ui.painter(), rect, CENOTE);
                    ui.label(RichText::new("El original no se modifica.").color(CENOTE).strong());
                });
                quiet(ui,"Pliego no reemplaza archivos existentes.");
            });
            ui.add_space(10.0);
            let ready = !self.files.is_empty() && match tool {
                Tool::Organize => !self.pages.is_empty(),
                Tool::Extract | Tool::Images => active_count > 0,
                _ => true,
            };
            let go = egui::Button::new(RichText::new(tool.action()).color(Color32::WHITE).strong())
                .fill(CENOTE).min_size(Vec2::new(ui.available_width(), 39.0));
            if ui.add_enabled(ready, go).clicked() { self.run(ctx); }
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
                files: ["Acta.pdf", "Anexo.pdf"].map(PathBuf::from).to_vec(),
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
                app.files,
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
            files: vec![PathBuf::from("original.pdf")],
            focus: Some(3),
            ..App::default()
        };
        app.pages = (0..5)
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
            app.pages.iter().map(|p| p.index).collect::<Vec<_>>(),
            [0, 1, 2, 3, 4]
        );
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
                        app.files.push(PathBuf::from("comprobante-original.pdf"));
                        if tool.multi() {
                            app.files.push(PathBuf::from("un-nombre-especialmente-largo-que-no-debe-correr-la-interfaz-a-derecha.pdf"));
                        }
                        if tool.previews() {
                            app.focus = Some(0);
                            app.pages.push(Page {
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
                    for label in [tool.title(), "El original no se modifica.", tool.action()] {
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
