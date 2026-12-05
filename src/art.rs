//! Native vector artwork for Primera luz. Coordinates are in a 24 point grid.
use super::{AGUA, CENOTE, PAPEL, TINTA, Tool};
use eframe::egui::{self, Color32, Painter, Pos2, Rect, Shape, Stroke, Vec2};

const EDGE: Color32 = Color32::from_rgb(198, 207, 194);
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

pub(super) fn card(ui: &mut egui::Ui, tool: Tool, width: f32) -> egui::Response {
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
        let inset = 14.0;
        let x = rect.left() + inset;
        let center = egui::pos2(x + 18.0, rect.top() + inset + 18.0);
        p.rect_filled(
            Rect::from_center_size(center, Vec2::splat(36.0)),
            8,
            blend(Color32::from_rgb(234, 242, 235), AGUA, t),
        );
        symbol(&p, Rect::from_center_size(center, Vec2::splat(24.0)), tool);
        let text_width = rect.width() - 2.0 * inset;
        let title = p.layout(
            tool.title().into(),
            egui::FontId::proportional(16.0),
            TINTA,
            text_width,
        );
        let description = p.layout(
            tool.description().into(),
            egui::FontId::proportional(13.0),
            QUIET,
            text_width,
        );
        let y = rect.center().y + 2.0;
        let description_y = y + title.size().y + 4.0;
        p.galley(egui::pos2(x, y), title, TINTA);
        p.galley(egui::pos2(x, description_y), description, QUIET);
        let cx = rect.right() - inset - 6.0;
        let y = center.y;
        p.add(Shape::line(
            vec![
                egui::pos2(cx - 2.0, y - 4.0),
                egui::pos2(cx + 2.0, y),
                egui::pos2(cx - 2.0, y + 4.0),
            ],
            Stroke::new(1.35_f32, CENOTE),
        ));
    }
    response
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
