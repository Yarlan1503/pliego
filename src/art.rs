//! Native vector artwork for Primera luz. Coordinates are in a 24 point grid.
use super::{AGUA, CENOTE, PAPEL, Tool};
use eframe::egui::{self, Color32, Painter, Pos2, Rect, Shape, Stroke, Vec2};

const EDGE: Color32 = Color32::from_rgb(198, 207, 194);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Icon {
    ArrowLeft,
    ArrowRight,
    Close,
    Home,
    Open,
    Add,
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
    Resize,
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
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(34.0), egui::Sense::click());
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

/// Draw the option value as adjacent text, not as part of the button.
pub(super) fn option(ui: &mut egui::Ui, selected: bool, label: &str, hint: &str) -> bool {
    ui.horizontal(|ui| {
        configure_tooltips(ui.ctx());
        let response = ui.add_sized([27.0, 27.0], egui::RadioButton::new(selected, ""));
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::WidgetType::RadioButton,
                response.enabled(),
                selected,
                label,
            )
        });
        let clicked = action_hint(response, hint).clicked();
        ui.label(label);
        clicked && !selected
    })
    .inner
}

pub(super) struct IconAction(pub(super) Icon, pub(super) &'static str);
impl egui::Widget for IconAction {
    fn ui(self, ui: &mut egui::Ui) -> egui::Response {
        icon_button(ui, self.0, self.1)
    }
}

fn paint_icon(p: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let lines: &[&[(f32, f32)]] = match icon {
        Icon::ArrowLeft => &[
            &[(17., 5.), (7., 12.), (17., 19.)],
            &[(7., 12.), (21., 12.)],
        ],
        Icon::ArrowRight => &[&[(7., 5.), (17., 12.), (7., 19.)], &[(3., 12.), (17., 12.)]],
        Icon::Close => &[&[(6., 6.), (18., 18.)], &[(18., 6.), (6., 18.)]],
        Icon::Home => &[
            &[(3., 11.), (12., 4.), (21., 11.)],
            &[(6., 10.), (6., 20.), (18., 20.), (18., 10.)],
        ],
        Icon::Open | Icon::Document => &[
            &[
                (6., 3.),
                (15., 3.),
                (19., 7.),
                (19., 21.),
                (5., 21.),
                (5., 3.),
            ],
            &[(14., 3.), (14., 8.), (19., 8.)],
        ],
        Icon::Add => &[&[(12., 4.), (12., 20.)], &[(4., 12.), (20., 12.)]],
        Icon::Save => &[
            &[(5., 3.), (19., 3.), (19., 21.), (5., 21.), (5., 3.)],
            &[(8., 3.), (8., 10.), (16., 10.), (16., 3.)],
            &[(8., 16.), (16., 16.)],
        ],
        Icon::Search => &[
            &[(14., 14.), (21., 21.)],
            &[
                (10., 3.),
                (14., 4.),
                (17., 7.),
                (18., 11.),
                (16., 15.),
                (12., 17.),
                (8., 16.),
                (5., 13.),
                (4., 9.),
                (6., 5.),
                (10., 3.),
            ],
        ],
        Icon::SelectAll => &[&[(4., 12.), (9., 17.), (20., 6.)]],
        Icon::SelectNone => &[&[(5., 5.), (19., 19.)], &[(19., 5.), (5., 19.)]],
        Icon::ZoomIn => &[
            &[(14., 14.), (21., 21.)],
            &[
                (10., 3.),
                (14., 4.),
                (17., 7.),
                (18., 11.),
                (16., 15.),
                (12., 17.),
                (8., 16.),
                (5., 13.),
                (4., 9.),
                (6., 5.),
                (10., 3.),
            ],
            &[(11., 6.), (11., 12.)],
            &[(8., 9.), (14., 9.)],
        ],
        Icon::ZoomOut => &[
            &[(14., 14.), (21., 21.)],
            &[
                (10., 3.),
                (14., 4.),
                (17., 7.),
                (18., 11.),
                (16., 15.),
                (12., 17.),
                (8., 16.),
                (5., 13.),
                (4., 9.),
                (6., 5.),
                (10., 3.),
            ],
            &[(8., 9.), (14., 9.)],
        ],
        Icon::RotateLeft => &[
            &[(8., 7.), (4., 11.), (8., 15.)],
            &[
                (5., 11.),
                (14., 6.),
                (19., 9.),
                (19., 15.),
                (15., 19.),
                (9., 19.),
            ],
        ],
        Icon::RotateRight => &[
            &[(16., 7.), (20., 11.), (16., 15.)],
            &[
                (19., 11.),
                (10., 6.),
                (5., 9.),
                (5., 15.),
                (9., 19.),
                (15., 19.),
            ],
        ],
        Icon::MoveUp => &[
            &[(12., 4.), (6., 10.)],
            &[(12., 4.), (18., 10.)],
            &[(12., 4.), (12., 20.)],
        ],
        Icon::MoveDown => &[
            &[(12., 20.), (6., 14.)],
            &[(12., 20.), (18., 14.)],
            &[(12., 4.), (12., 20.)],
        ],
        Icon::Remove => &[&[(4., 12.), (20., 12.)]],
        Icon::Undo => &[
            &[(8., 6.), (4., 10.), (8., 14.)],
            &[(5., 10.), (14., 7.), (20., 10.), (20., 16.), (16., 19.)],
        ],
        Icon::Redo => &[
            &[(16., 6.), (20., 10.), (16., 14.)],
            &[(19., 10.), (10., 7.), (4., 10.), (4., 16.), (8., 19.)],
        ],
        Icon::Refresh => &[
            &[(18., 8.), (18., 4.), (14., 8.)],
            &[
                (18., 7.),
                (13., 4.),
                (7., 6.),
                (4., 12.),
                (6., 18.),
                (12., 20.),
                (18., 17.),
            ],
        ],
        Icon::Go => &[
            &[(4., 12.), (20., 12.)],
            &[(14., 6.), (20., 12.), (14., 18.)],
        ],
        Icon::Resize => &[
            &[(8., 3.), (21., 3.), (21., 16.), (8., 16.), (8., 3.)],
            &[(3., 4.), (3., 15.)],
            &[(1.5, 6.), (3., 4.), (4.5, 6.)],
            &[(1.5, 13.), (3., 15.), (4.5, 13.)],
            &[(8., 21.), (21., 21.)],
            &[(10., 19.), (8., 21.), (10., 23.)],
            &[(19., 19.), (21., 21.), (19., 23.)],
        ],
    };
    glyph(p, rect, lines, color);
}
pub(super) const QUIET: Color32 = Color32::from_rgb(72, 96, 88);

pub(super) fn badge() -> egui::IconData {
    let bitmap = image::load_from_memory(include_bytes!("../assets/pliego.png"))
        .expect("validated bundled Pliego logo")
        .into_rgba8();
    let (width, height) = bitmap.dimensions();
    egui::IconData {
        rgba: bitmap.into_raw(),
        width,
        height,
    }
}

fn glyph(p: &Painter, rect: Rect, strokes: &[&[(f32, f32)]], color: Color32) {
    let unit = rect.width() / 24.0;
    let point = |(x, y): (f32, f32)| rect.min + Vec2::new(x * unit, y * unit);
    let pen = Stroke::new(1.7 * unit, color);
    for line in strokes {
        p.add(Shape::line(line.iter().copied().map(point).collect(), pen));
        if let Some(&first) = line.first() {
            p.circle_filled(point(first), pen.width / 2.0, color);
        }
        if let Some(&last) = line.last() {
            p.circle_filled(point(last), pen.width / 2.0, color);
        }
    }
}

pub(super) fn tick(p: &Painter, rect: Rect, color: Color32) {
    glyph(p, rect, &[&[(5., 12.), (10., 17.), (20., 7.)]], color);
}

pub(super) fn symbol(p: &Painter, rect: Rect, tool: Tool) {
    let lines: &[&[(f32, f32)]] = match tool {
        Tool::Resize => return icon_symbol(p, rect, Icon::Resize),
        Tool::Merge => &[
            &[(3., 3.), (10., 3.), (10., 10.), (3., 10.), (3., 3.)],
            &[(14., 3.), (21., 3.), (21., 10.), (14., 10.), (14., 3.)],
            &[(6.5, 10.), (6.5, 13.), (17.5, 13.), (17.5, 10.)],
            &[(12., 13.), (12., 21.)],
            &[(9., 18.), (12., 21.), (15., 18.)],
        ],
        Tool::Compress => &[
            &[(4., 9.), (4., 4.), (9., 4.)],
            &[(15., 4.), (20., 4.), (20., 9.)],
            &[(4., 15.), (4., 20.), (9., 20.)],
            &[(15., 20.), (20., 20.), (20., 15.)],
            &[(4.5, 4.5), (9., 9.)],
            &[(19.5, 4.5), (15., 9.)],
            &[(4.5, 19.5), (9., 15.)],
            &[(19.5, 19.5), (15., 15.)],
        ],
        Tool::Organize => &[
            &[(3., 4.), (10., 4.), (10., 11.), (3., 11.), (3., 4.)],
            &[(14., 4.), (21., 4.), (21., 11.), (14., 11.), (14., 4.)],
            &[(4., 18.), (20., 18.)],
            &[(7., 15.), (4., 18.), (7., 21.)],
            &[(17., 15.), (20., 18.), (17., 21.)],
        ],
        Tool::Extract => &[
            &[(13., 3.), (5., 3.), (5., 21.), (19., 21.), (19., 15.)],
            &[(10., 14.), (20., 4.)],
            &[(15., 4.), (20., 4.), (20., 9.)],
        ],
        Tool::Photos => &[
            &[(2., 6.), (9., 6.), (9., 16.), (2., 16.), (2., 6.)],
            &[(3.5, 14.), (6., 11.), (8., 13.5)],
            &[(10.5, 11.), (15., 11.)],
            &[(13., 9.), (15., 11.), (13., 13.)],
            &[
                (16., 6.),
                (19., 6.),
                (22., 9.),
                (22., 18.),
                (16., 18.),
                (16., 15.),
            ],
            &[(19., 6.), (19., 9.), (22., 9.)],
        ],
        Tool::Images => &[
            &[(2., 6.), (6., 6.), (9., 9.), (9., 18.), (2., 18.), (2., 6.)],
            &[(6., 6.), (6., 9.), (9., 9.)],
            &[(10.5, 11.), (15., 11.)],
            &[(13., 9.), (15., 11.), (13., 13.)],
            &[(16., 9.), (22., 9.), (22., 19.), (16., 19.), (16., 15.)],
            &[(17., 17.), (19., 14.), (21., 17.)],
        ],
        Tool::Ocr => &[
            &[(3., 8.), (3., 4.), (7., 4.)],
            &[(17., 4.), (21., 4.), (21., 8.)],
            &[(3., 16.), (3., 20.), (7., 20.)],
            &[(17., 20.), (21., 20.), (21., 16.)],
            &[(8., 10.5), (8., 9.), (16., 9.), (16., 10.5)],
            &[(12., 9.), (12., 16.)],
        ],
    };
    glyph(p, rect, lines, CENOTE);
}

pub(super) fn icon_symbol(p: &Painter, rect: Rect, icon: Icon) {
    paint_icon(p, rect, icon, CENOTE);
}

pub(super) fn card(ui: &mut egui::Ui, tool: Tool, width: f32) -> egui::Response {
    configure_tooltips(ui.ctx());
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(width, width * (2.0 / 3.0)), egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), tool.title())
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
        let center = rect.center();
        let badge = (rect.height() * 0.76).clamp(1.0, 54.0);
        p.rect_filled(
            Rect::from_center_size(center, Vec2::splat(badge)),
            8,
            blend(Color32::from_rgb(234, 242, 235), AGUA, t),
        );
        symbol(
            &p,
            Rect::from_center_size(center, Vec2::splat(badge * 0.66)),
            tool,
        );
    }
    action_hint(
        response,
        format!("{}\n{}", tool.title(), tool.description()),
    )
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
    p.add(Shape::mesh(mesh));
}

#[cfg(test)]
mod tests {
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
