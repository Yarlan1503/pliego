//! SVG artwork, icon controls and tool cards for Primera luz.
use super::{AGUA, CENOTE, PAPEL, Tool};
use eframe::egui::{self, Color32, Painter, Pos2, Rect, Stroke, Vec2};

const EDGE: Color32 = Color32::from_rgb(198, 207, 194);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Icon {
    ArrowLeft,
    ArrowRight,
    Close,
    Home,
    Open,
    Add,
    Insert,
    Save,
    Search,
    ZoomIn,
    ZoomOut,
    RotateLeft,
    RotateRight,
    MoveUp,
    MoveDown,
    Remove,
    Undo,
    Redo,
    Refresh,
    Go,
    SelectAll,
    SelectNone,
    Document,
}

/// Apply the same deliberate delay to all action hints.
pub(super) fn configure_tooltips(ctx: &egui::Context) {
    if ctx.style().interaction.tooltip_delay != 0.5
        || ctx.style().interaction.tooltip_grace_time != 0.0
        || !ctx.style().interaction.show_tooltips_only_when_still
    {
        ctx.style_mut(|style| {
            style.interaction.tooltip_delay = 0.5;
            style.interaction.tooltip_grace_time = 0.0;
            style.interaction.show_tooltips_only_when_still = true;
        });
    }
}

pub(super) fn action_hint(
    response: egui::Response,
    label: impl Into<egui::WidgetText>,
) -> egui::Response {
    let label = label.into();
    let focused = response.has_focus();
    let key = egui::Id::new("pliego-keyboard-tooltip");
    let previous = response.ctx.data(|data| data.get_temp::<egui::Id>(key));
    if focused
        && response
            .ctx
            .input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F1))
    {
        response
            .ctx
            .data_mut(|data| data.insert_temp(key, response.id));
    } else if previous == Some(response.id)
        && (!focused
            || response
                .ctx
                .input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)))
    {
        response.ctx.data_mut(|data| data.remove::<egui::Id>(key));
    }
    if focused && response.ctx.data(|data| data.get_temp::<egui::Id>(key)) == Some(response.id) {
        egui::Tooltip::for_widget(&response).show(|ui| {
            ui.label(label);
        });
        response
    } else if response.enabled() {
        response.on_hover_text(label)
    } else {
        response.on_disabled_hover_text(label)
    }
}

pub(super) fn icon_button(
    ui: &mut egui::Ui,
    icon: Icon,
    label: impl Into<egui::WidgetText>,
) -> egui::Response {
    button(ui, icon, label.into(), false)
}

pub(super) fn primary_icon_button(ui: &mut egui::Ui, icon: Icon, label: &str) -> egui::Response {
    button(ui, icon, label.into(), true)
}

fn button(ui: &mut egui::Ui, icon: Icon, label: egui::WidgetText, primary: bool) -> egui::Response {
    configure_tooltips(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(ACTION_SIDE), egui::Sense::click());
    #[cfg(test)]
    if ui.clip_rect().expand(1.0).contains_rect(rect) {
        let pass = ui.ctx().cumulative_pass_nr();
        let key = egui::Id::new(("icon-button-rect", label.text()));
        let enabled = response.enabled();
        ui.ctx().data_mut(|data| {
            if data
                .get_temp::<(u64, bool, Rect)>(key)
                .is_none_or(|(previous, was_enabled, _)| {
                    previous != pass || !was_enabled && enabled
                })
            {
                data.insert_temp(key, (pass, enabled, rect));
            }
        });
    }
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, response.enabled(), label.text())
    });
    if ui.is_rect_visible(rect) {
        let visuals = &ui.visuals().widgets;
        let enabled = response.enabled();
        let fill = if !enabled {
            visuals.noninteractive.bg_fill
        } else if primary {
            if response.hovered() {
                Color32::from_rgb(7, 69, 62)
            } else {
                CENOTE
            }
        } else if response.is_pointer_button_down_on() {
            visuals.active.bg_fill
        } else if response.hovered() {
            visuals.hovered.bg_fill
        } else {
            visuals.inactive.bg_fill
        };
        let stroke = if response.has_focus() {
            Stroke::new(2.0_f32, if primary { AGUA } else { CENOTE })
        } else {
            visuals.inactive.bg_stroke
        };
        ui.painter()
            .rect(rect, 6, fill, stroke, egui::StrokeKind::Inside);
        let ink = if !enabled {
            QUIET
        } else if primary {
            Color32::WHITE
        } else {
            CENOTE
        };
        paint_icon(ui.painter(), rect.shrink(7.0), icon, ink);
    }
    action_hint(response, label)
}

#[cfg(test)]
pub(super) fn icon_button_rect(ctx: &egui::Context, name: &str) -> Option<Rect> {
    let pass = ctx.cumulative_pass_nr();
    ctx.data(|data| data.get_temp::<(u64, bool, Rect)>(egui::Id::new(("icon-button-rect", name))))
        .filter(|(recorded, _, _)| pass.saturating_sub(*recorded) <= 1)
        .map(|(_, _, rect)| rect)
}

pub(super) const ACTION_SIDE: f32 = 34.0;
pub(super) const OPTION_SIDE: f32 = 27.0;

/// Seed a wrapping row with its tallest control before placing the first label.
pub(super) fn aligned_row<R>(
    ui: &mut egui::Ui,
    height: f32,
    contents: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    ui.scope(|ui| {
        let spacing = ui.spacing_mut();
        spacing.interact_size.y = spacing.interact_size.y.max(height);
        ui.horizontal_wrapped(contents).inner
    })
    .inner
}

/// Draw the option value as adjacent text, not as part of the button.
pub(super) fn option(ui: &mut egui::Ui, selected: bool, label: &str, hint: &str) -> bool {
    const SIDE: f32 = OPTION_SIDE;
    const GAP: f32 = 5.0;
    configure_tooltips(ui.ctx());
    let font = egui::TextStyle::Body.resolve(ui.style());
    let ink = ui.visuals().text_color();
    let text = ui.painter().layout_no_wrap(label.into(), font, ink);
    // Let the wrapping row place the complete option at its final height.
    // An auto-sized nested horizontal row grows only after it is placed,
    // so the first and subsequent options can inherit different baselines.
    let (id, rect) = ui.allocate_space(Vec2::new(
        SIDE + GAP + text.size().x,
        SIDE.max(text.size().y),
    ));
    let radio = Rect::from_center_size(
        Pos2::new(rect.left() + SIDE / 2.0, rect.center().y),
        Vec2::splat(SIDE),
    );
    let mut control = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(id)
            .max_rect(radio)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    let response = control.add_sized(radio.size(), egui::RadioButton::new(selected, ""));
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::RadioButton,
            response.enabled(),
            selected,
            label,
        )
    });
    if ui.is_rect_visible(rect) {
        ui.painter().galley(
            Pos2::new(radio.right() + GAP, rect.center().y - text.size().y / 2.0),
            text,
            ink,
        );
    }
    action_hint(response, hint).clicked() && !selected
}

pub(super) struct IconAction(pub(super) Icon, pub(super) &'static str);
impl egui::Widget for IconAction {
    fn ui(self, ui: &mut egui::Ui) -> egui::Response {
        icon_button(ui, self.0, self.1)
    }
}

// Keep the authored vector curves and render only once for each physical size.
// A fixed 96 px texture loses coverage when LINEAR minifies it to a 20 px icon.
type Svg = (&'static str, &'static [u8]);
macro_rules! svg {
    ($name:literal) => {
        (
            $name,
            include_bytes!(concat!("../assets/icons/", $name, ".svg")),
        )
    };
}

fn raster_svg(bytes: &[u8], [w, h]: [u32; 2]) -> resvg::tiny_skia::Pixmap {
    use resvg::{tiny_skia, usvg};
    let tree = usvg::Tree::from_data(bytes, &usvg::Options::default()).expect("valid bundled SVG");
    let scale = tiny_skia::Transform::from_scale(
        w as f32 / tree.size().width(),
        h as f32 / tree.size().height(),
    );
    let mut pixmap = tiny_skia::Pixmap::new(w, h).expect("positive bounded icon size");
    resvg::render(&tree, scale, &mut pixmap.as_mut());
    pixmap
}

fn pixel_box(rect: Rect, scale: f32) -> (Rect, [u32; 2]) {
    let w = (rect.width() * scale).round().clamp(1.0, 256.0);
    let h = (rect.height() * scale).round().clamp(1.0, 256.0);
    let min = egui::pos2(
        (rect.min.x * scale).round() / scale,
        (rect.min.y * scale).round() / scale,
    );
    (
        Rect::from_min_size(min, Vec2::new(w / scale, h / scale)),
        [w as u32, h as u32],
    )
}

fn paint_svg(p: &Painter, rect: Rect, (name, bytes): Svg, ink: Color32) {
    if !rect.is_positive() || !rect.intersects(p.clip_rect()) {
        return;
    }
    let ctx = p.ctx();
    let (rect, [w, h]) = pixel_box(rect, ctx.pixels_per_point());
    type Cache = std::collections::VecDeque<(egui::Id, egui::TextureHandle)>;
    let key = egui::Id::new((name, w, h));
    let cache_id = egui::Id::new("pliego-svg-textures");
    let cached = ctx.data_mut(|data| {
        let cache = data.get_temp_mut_or_default::<Cache>(cache_id);
        let index = cache.iter().position(|(id, _)| *id == key)?;
        let entry = cache.remove(index)?;
        let id = entry.1.id();
        cache.push_back(entry);
        Some(id)
    });
    let id = cached.unwrap_or_else(|| {
        let pixmap = raster_svg(bytes, [w, h]);
        let pixels = pixmap
            .pixels()
            .iter()
            .map(|px| Color32::from_white_alpha(px.alpha()))
            .collect();
        let texture = ctx.load_texture(
            name,
            egui::ColorImage::new([w as usize, h as usize], pixels),
            egui::TextureOptions::LINEAR,
        );
        let id = texture.id();
        ctx.data_mut(|data| {
            let cache = data.get_temp_mut_or_default::<Cache>(cache_id);
            if cache.len() >= 128 {
                cache.pop_front();
            }
            cache.push_back((key, texture));
        });
        id
    });
    p.image(
        id,
        rect,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        ink,
    );
}

fn paint_icon(p: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let mask: Svg = match icon {
        Icon::ArrowLeft => svg!("arrow-left"),
        Icon::ArrowRight => svg!("arrow-right"),
        Icon::Close => svg!("close"),
        Icon::Home => svg!("home"),
        Icon::Open | Icon::Document => svg!("open"),
        Icon::Add => svg!("add"),
        Icon::Insert => svg!("insert"),
        Icon::Save => svg!("save"),
        Icon::Search => svg!("search"),
        Icon::SelectAll => svg!("select-all"),
        Icon::SelectNone => svg!("select-none"),
        Icon::ZoomIn => svg!("zoom-in"),
        Icon::ZoomOut => svg!("zoom-out"),
        Icon::RotateLeft => svg!("rotate-left"),
        Icon::RotateRight => svg!("rotate-right"),
        Icon::MoveUp => svg!("move-up"),
        Icon::MoveDown => svg!("move-down"),
        Icon::Remove => svg!("remove"),
        Icon::Undo => svg!("undo"),
        Icon::Redo => svg!("redo"),
        Icon::Refresh => svg!("refresh"),
        Icon::Go => svg!("go"),
    };
    paint_svg(p, rect, mask, color);
}

pub(super) const QUIET: Color32 = Color32::from_rgb(72, 96, 88);

pub(super) fn badge() -> egui::IconData {
    let pixels = raster_svg(include_bytes!("../assets/pliego.svg"), [128, 128]);
    let rgba = pixels
        .pixels()
        .iter()
        .flat_map(|px| {
            let c = px.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        })
        .collect();
    egui::IconData {
        rgba,
        width: 128,
        height: 128,
    }
}

pub(super) fn tick(p: &Painter, rect: Rect, color: Color32) {
    paint_svg(p, rect, svg!("tick"), color);
}

pub(super) fn symbol(p: &Painter, rect: Rect, tool: Tool) {
    let mask: Svg = match tool {
        Tool::Merge => svg!("tool-merge"),
        Tool::Combine => svg!("tool-combine"),
        Tool::Compress => svg!("tool-compress"),
        Tool::Organize => svg!("tool-organize"),
        Tool::Extract => svg!("tool-extract"),
        Tool::Resize => svg!("resize"),
        Tool::Photos => svg!("tool-photos"),
        Tool::Images => svg!("tool-images"),
        Tool::Ocr => svg!("tool-ocr"),
    };
    paint_svg(p, rect, mask, CENOTE);
}

/// A clickable, labeled exception to the icon-only actions in the workbench.
pub(super) struct Card {
    pub tool: Tool,
    title: std::sync::Arc<egui::Galley>,
    description: std::sync::Arc<egui::Galley>,
}

impl Card {
    const PAD: f32 = 12.0;
    const BADGE: f32 = 33.0;
    const GAP: f32 = 7.0;
    const TEXT_GAP: f32 = 3.0;

    pub fn new(ui: &egui::Ui, tool: Tool, width: f32) -> Self {
        let text_width = (width - Self::PAD * 2.0).max(1.0);
        let title = ui.painter().layout(
            tool.title().into(),
            egui::FontId::proportional(15.5),
            super::TINTA,
            text_width,
        );
        let description = ui.painter().layout(
            tool.description().into(),
            egui::FontId::proportional(12.5),
            QUIET,
            text_width,
        );
        Self {
            tool,
            title,
            description,
        }
    }

    pub fn height(&self) -> f32 {
        Self::PAD * 2.0
            + Self::BADGE
            + Self::GAP
            + self.title.size().y
            + Self::TEXT_GAP
            + self.description.size().y
    }

    pub fn show(&self, ui: &mut egui::Ui, width: f32, height: f32) -> egui::Response {
        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::click());
        response.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::WidgetType::Button,
                response.enabled(),
                self.tool.title(),
            )
        });
        if ui.is_rect_visible(rect) {
            let p = ui.painter_at(rect);
            let active = response.hovered() || response.has_focus();
            let t = ui
                .ctx()
                .animate_bool_with_time(response.id.with("hover"), active, 0.12);
            p.rect(
                rect.shrink(0.8),
                9,
                blend(PAPEL, Color32::from_rgb(232, 244, 236), t),
                Stroke::new(
                    if response.has_focus() {
                        2.0_f32
                    } else {
                        1.0_f32
                    },
                    blend(EDGE, CENOTE, t),
                ),
                egui::StrokeKind::Inside,
            );
            let badge =
                Rect::from_min_size(rect.min + Vec2::splat(Self::PAD), Vec2::splat(Self::BADGE));
            p.rect_filled(badge, 8, blend(Color32::from_rgb(234, 242, 235), AGUA, t));
            symbol(&p, badge.shrink(5.0), self.tool);
            let title_pos = Pos2::new(badge.left(), badge.bottom() + Self::GAP);
            let desc_pos = title_pos + Vec2::new(0.0, self.title.size().y + Self::TEXT_GAP);
            p.galley(title_pos, self.title.clone(), super::TINTA);
            p.galley(desc_pos, self.description.clone(), QUIET);
        }
        response
    }
}

pub(super) fn blend(a: Color32, b: Color32, t: f32) -> Color32 {
    let ch =
        |a: u8, b: u8| egui::lerp(f32::from(a)..=f32::from(b), t.clamp(0.0, 1.0)).round() as u8;
    Color32::from_rgb(ch(a.r(), b.r()), ch(a.g(), b.g()), ch(a.b(), b.b()))
}

pub(super) fn image_at_angle(p: &Painter, area: Rect, texture: &egui::TextureHandle, angle: f32) {
    let size = texture.size_vec2();
    let (sin, cos) = angle.sin_cos();
    let bounds = Vec2::new(
        size.x * cos.abs() + size.y * sin.abs(),
        size.x * sin.abs() + size.y * cos.abs(),
    );
    let scale = (area.width() / bounds.x).min(area.height() / bounds.y);
    let mut mesh = egui::Mesh::with_texture(texture.id());
    mesh.add_rect_with_uv(
        Rect::from_center_size(area.center(), size * scale),
        Rect::from_min_max(Pos2::ZERO, egui::pos2(1.0, 1.0)),
        Color32::WHITE,
    );
    mesh.rotate(egui::emath::Rot2::from_angle(angle), area.center());
    p.add(egui::Shape::mesh(mesh));
}

#[cfg(test)]
mod tests {
    #[test]
    fn label_and_action_share_a_center_even_if_the_label_comes_first() {
        use super::*;
        let ctx = egui::Context::default();
        let frame = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                aligned_row(ui, ACTION_SIDE, |ui| {
                    ui.strong("Hoja 1 de 2");
                    icon_button(ui, Icon::ArrowRight, "Siguiente");
                });
            });
        });
        let center = frame
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.text() == "Hoja 1 de 2" => {
                    Some(text.pos.y + text.galley.size().y / 2.0)
                }
                _ => None,
            })
            .unwrap();
        let button = icon_button_rect(&ctx, "Siguiente").unwrap();
        assert!(
            (center - button.center().y).abs() <= 0.75,
            "{center} != {}",
            button.center().y
        );
    }

    #[test]
    fn wrapped_radio_options_share_the_same_center_line() {
        use super::*;
        let labels = ["A4", "A3", "A5", "Carta", "Legal", "Personalizado"];
        for width in [760.0, 340.0] {
            let ctx = egui::Context::default();
            let frame = ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 240.0))),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            for label in labels {
                                super::option(ui, false, label, label);
                            }
                        });
                    });
                },
            );
            let mut boxes = Vec::new();
            let mut radios = Vec::new();
            for shape in frame.shapes {
                match shape.shape {
                    egui::Shape::Text(text) if labels.contains(&text.galley.text()) => {
                        boxes.push(Rect::from_min_size(text.pos, text.galley.size()));
                    }
                    egui::Shape::Circle(circle) => radios.push(circle.center),
                    _ => {}
                }
            }
            assert_eq!(boxes.len(), labels.len());
            assert_eq!(radios.len(), labels.len());
            for (text, radio) in boxes.iter().zip(&radios) {
                assert!(
                    (text.center().y - radio.y).abs() <= 0.75,
                    "{width}: label {text:?}, mark {radio:?}"
                );
                assert!(radio.x < text.left());
            }
            let mut new_row = 1;
            for pair in radios.windows(2) {
                if pair[1].x > pair[0].x {
                    assert!(
                        (pair[1].y - pair[0].y).abs() <= 0.75,
                        "{width}: uneven row {pair:?}"
                    );
                } else {
                    assert!(pair[1].y > pair[0].y + 20.0);
                    new_row += 1;
                }
            }
            assert_eq!(new_row, if width == 760.0 { 1 } else { 2 });
        }
    }
    #[test]
    fn svg_texture_uses_actual_pixel_dimensions_and_alignment() {
        use super::*;
        let src = Rect::from_min_size(Pos2::new(1.25, 5.75), Vec2::splat(23.0));
        for (scale, side) in [(1.0, 23), (1.25, 29), (2.0, 46)] {
            let (screen, target) = pixel_box(src, scale);
            assert_eq!(target, [side, side]);
            assert!((screen.min.x * scale).fract().abs() < 0.001);
            assert!((screen.min.y * scale).fract().abs() < 0.001);
            assert!((screen.width() * scale - side as f32).abs() < 0.001);
            let image = raster_svg(svg!("arrow-right").1, target);
            assert_eq!(image.width(), side);
            assert_eq!(image.height(), side);
            assert!(image.pixels().iter().any(|p| (1..255).contains(&p.alpha())));
        }
    }

    use super::*;

    fn tooltip_visible(output: &egui::FullOutput, text: &str) -> bool {
        fn has(shape: &egui::Shape, text: &str) -> bool {
            match shape {
                egui::Shape::Text(t) => t.galley.text().contains(text),
                egui::Shape::Vec(items) => items.iter().any(|item| has(item, text)),
                _ => false,
            }
        }
        output.shapes.iter().any(|s| has(&s.shape, text))
    }

    #[test]
    fn tooltip_is_delayed_restarted_on_move_and_hidden_on_exit() {
        let ctx = egui::Context::default();
        let render = |time, pos: Option<Pos2>| {
            ctx.run(
                egui::RawInput {
                    time: Some(time),
                    events: pos.map(egui::Event::PointerMoved).into_iter().collect(),
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(240.0, 90.0))),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        ui.horizontal(|ui| {
                            icon_button(ui, Icon::ArrowLeft, "Atrás");
                            icon_button(ui, Icon::ArrowRight, "Avanzar");
                        });
                    });
                },
            )
        };
        let _ = render(0.0, None);
        let first_pos = icon_button_rect(&ctx, "Atrás").unwrap().center();
        let second_pos = icon_button_rect(&ctx, "Avanzar").unwrap().center();
        let first = render(0.1, Some(first_pos));
        assert!(!tooltip_visible(&first, "Atrás"), "tooltip no es inmediato");
        let moved = render(0.25, Some(second_pos));
        assert!(
            !tooltip_visible(&moved, "Avanzar"),
            "cambiar de botón reinicia el retardo"
        );
        let _ = render(0.80, None);
        let waited = render(0.85, None);
        assert!(
            tooltip_visible(&waited, "Avanzar"),
            "se muestra tras la espera"
        );
        assert_eq!(ctx.style().interaction.tooltip_delay, 0.5);
        assert_eq!(ctx.style().interaction.tooltip_grace_time, 0.0);
        assert_eq!(ctx.input(|i| i.pointer.hover_pos()), Some(second_pos));
        let exited = render(1.40, Some(Pos2::new(220.0, 80.0)));
        assert!(
            !tooltip_visible(&exited, "Avanzar"),
            "se oculta al salir del botón"
        );
    }
}
