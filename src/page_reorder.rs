//! Insertion boundaries are computed from stable grid slots, not paper sizes.
use super::{App, CENOTE, PAPEL, TINTA, art, motion, workbench::preview_extent};
use eframe::egui::{self, Pos2, Rect, Vec2};

pub(super) struct PageGrid {
    origin: Pos2,
    cols: usize,
    len: usize,
    cell: Vec2,
    gap: f32,
}

pub(super) struct Insertion {
    pub boundary: usize,
    pub line: [Pos2; 2],
}

impl PageGrid {
    pub fn new(origin: Pos2, cols: usize, len: usize, cell: Vec2, gap: f32) -> Self {
        Self {
            origin,
            cols,
            len,
            cell,
            gap,
        }
    }

    pub fn slot(&self, index: usize) -> Rect {
        let step = self.cell + Vec2::splat(self.gap);
        Rect::from_min_size(
            self.origin
                + Vec2::new(
                    (index % self.cols) as f32 * step.x,
                    (index / self.cols) as f32 * step.y,
                ),
            self.cell,
        )
    }

    pub fn insertion(&self, point: Pos2, viewport: Rect) -> Option<Insertion> {
        if self.len == 0 || !viewport.contains(point) {
            return None;
        }
        let rows = self.len.div_ceil(self.cols);
        let end = self.slot(rows * self.cols - 1).max;
        let bounds = Rect::from_min_max(self.origin, end).expand(self.gap / 2.0);
        if !bounds.contains(point) {
            return None;
        }
        let pos = point - bounds.min;
        let step = self.cell + Vec2::splat(self.gap);
        let col = ((pos.x / step.x) as usize).min(self.cols - 1);
        let row = ((pos.y / step.y) as usize).min(rows - 1);
        let hit = row * self.cols + col;
        let anchor = hit.min(self.len - 1);
        let rect = self.slot(anchor);
        let after = hit >= self.len || point.x >= rect.center().x;
        let x = if after {
            rect.right() + self.gap / 2.0
        } else {
            rect.left() - self.gap / 2.0
        };
        let height = rect.height().min(112.0);
        Some(Insertion {
            boundary: anchor + usize::from(after),
            line: [
                Pos2::new(x, rect.center().y - height / 2.0),
                Pos2::new(x, rect.center().y + height / 2.0),
            ],
        })
    }
}

impl Insertion {
    pub fn destination(&self, source: usize) -> usize {
        self.boundary - usize::from(source < self.boundary)
    }
}

fn drag_input(ui: &egui::Ui) -> Option<(Option<Pos2>, bool, f32)> {
    let ctx = ui.ctx();
    let (pointer, released, down, cancel, dt) = ctx.input(|i| {
        (
            i.pointer.interact_pos(),
            i.pointer.button_released(egui::PointerButton::Primary),
            i.pointer.primary_down(),
            !i.focused || i.key_pressed(egui::Key::Escape),
            i.stable_dt,
        )
    });
    if cancel || !ui.is_enabled() || (!down && !released) {
        ctx.stop_dragging();
        None
    } else {
        Some((
            pointer.filter(|&p| ui.clip_rect().contains(p)),
            released,
            dt,
        ))
    }
}

fn scroll_at_edge(ui: &egui::Ui, p: Pos2, shelf: Rect, dt: f32) {
    if p.x < shelf.left() || p.x > shelf.right() {
        return;
    }
    let viewport = ui.clip_rect();
    let top = p.y - viewport.top();
    let bottom = viewport.bottom() - p.y;
    let edge = 43.0;
    let speed = if top < edge && shelf.top() < viewport.top() {
        (edge - top) / edge
    } else if bottom < edge && shelf.bottom() > viewport.bottom() {
        -(edge - bottom) / edge
    } else {
        0.0
    };
    if speed != 0.0 {
        ui.scroll_with_delta_animation(
            Vec2::new(0.0, speed * 640.0 * dt.min(0.05)),
            egui::style::ScrollAnimation::none(),
        );
        ui.ctx().request_repaint();
    }
}

impl App {
    pub(super) fn page_drag_grid(
        &mut self,
        ui: &egui::Ui,
        ctx: &egui::Context,
        grid: &PageGrid,
        shelf: Rect,
    ) {
        let Some(index) = self.page_drag else { return };
        let Some((pointer, released, dt)) = drag_input(ui) else {
            self.page_drag = None;
            return;
        };
        let Some(from) = self.draft.pages.iter().position(|page| page.index == index) else {
            self.page_drag = None;
            return;
        };
        let viewport = ui.clip_rect();
        let insertion = pointer.and_then(|p| grid.insertion(p, viewport));
        if released {
            self.page_drag = None;
            if let Some(to) = insertion
                .map(|hit| hit.destination(from))
                .filter(|&to| to != from)
            {
                self.snapshot();
                self.draft.page_swap =
                    Some(motion::Swap::insert(ctx, &mut self.draft.pages, from, to));
                self.draft.focus = Some(index);
                self.draft.current = None;
            }
            return;
        }
        let Some(p) = pointer else { return };
        ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
        scroll_at_edge(ui, p, shelf, dt);
        let label = if let Some(hit) = insertion {
            ui.painter()
                .line_segment(hit.line, egui::Stroke::new(4.0_f32, CENOTE));
            format!("Posición {}", hit.destination(from) + 1)
        } else {
            format!("Pág. {}", index + 1)
        };
        self.paint_dragged_page(ui, p, from, viewport, &label);
    }

    pub(super) fn file_drag_list(&mut self, ui: &egui::Ui, shelf: Rect, pitch: f32) {
        let Some(from) = self.file_drag else { return };
        let count = self.draft.files.len();
        let Some((pointer, released, dt)) = drag_input(ui).filter(|_| from < count) else {
            self.file_drag = None;
            return;
        };
        let boundary = pointer
            .filter(|&p| shelf.expand2(Vec2::new(0.0, 2.0)).contains(p))
            .map(|p| (((p.y - shelf.top()) / pitch + 0.5).floor() as usize).min(count));
        if released {
            self.file_drag = None;
            if let Some(to) = boundary
                .map(|at| at - usize::from(at > from))
                .filter(|&to| to != from)
            {
                self.insert_file(ui.ctx(), from, to);
                self.draft.file_move_undo = Some((from, to));
            }
            return;
        }
        if let Some(p) = pointer {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            scroll_at_edge(ui, p, shelf, dt);
            if let Some(at) = boundary {
                let y = shelf.top() + at as f32 * pitch - 2.5;
                let x = shelf.left() + 9.0;
                ui.painter().line_segment(
                    [Pos2::new(x, y), Pos2::new(shelf.right() - 9.0, y)],
                    egui::Stroke::new(3.0_f32, CENOTE),
                );
                let label = format!("Posición {}", at + 1 - usize::from(at > from));
                let pos = Pos2::new(
                    (p.x + 15.0).min(shelf.right() - 102.0),
                    (p.y + 9.0).min(ui.clip_rect().bottom() - 25.0),
                );
                let tag = Rect::from_min_size(pos, Vec2::new(91.0, 21.0));
                ui.painter().rect_filled(tag, 5, CENOTE);
                ui.painter().text(
                    tag.center(),
                    egui::Align2::CENTER_CENTER,
                    label,
                    egui::FontId::proportional(12.0),
                    egui::Color32::WHITE,
                );
            }
        }
    }

    pub(super) fn insert_file(&mut self, ctx: &egui::Context, from: usize, to: usize) {
        if self.tool == Some(super::Tool::Photos) {
            self.draft.photo_turns.resize(self.draft.files.len(), 0);
            motion::move_entry(&mut self.draft.photo_turns, from, to);
        }
        self.draft.file_swap = Some(motion::Swap::insert(ctx, &mut self.draft.files, from, to));
        self.draft.current = None;
    }

    fn paint_dragged_page(&self, ui: &egui::Ui, p: Pos2, from: usize, viewport: Rect, label: &str) {
        let page = &self.draft.pages[from];
        let index = page.index;
        let texture = self.draft.textures.get(index).and_then(Option::as_ref);
        let size = self
            .draft
            .page_sizes
            .get(index)
            .map(|&[w, h]| Vec2::new(w, h))
            .unwrap_or(Vec2::new(1.0, 1.4));
        let angle = page.turns as f32 * std::f32::consts::FRAC_PI_2;
        let extent = preview_extent(size, Vec2::splat(76.0), angle);
        let mut ghost =
            Rect::from_min_size(p + Vec2::new(10.0, 12.0), Vec2::new(92.0, extent.y + 24.0));
        if ghost.right() > viewport.right() {
            ghost = ghost.translate(Vec2::new(-ghost.width() - 20.0, 0.0));
        }
        if ghost.bottom() > viewport.bottom() {
            ghost = ghost.translate(Vec2::new(0.0, -ghost.height() - 24.0));
        }
        let paint = ui.painter();
        paint.rect(
            ghost,
            6,
            PAPEL,
            egui::Stroke::new(1.5_f32, CENOTE),
            egui::StrokeKind::Inside,
        );
        let image = Rect::from_center_size(
            Pos2::new(ghost.center().x, ghost.top() + 4.0 + extent.y / 2.0),
            extent,
        );
        if let Some(texture) = texture {
            art::image_at_angle(paint, image, texture, angle);
        } else {
            paint.text(
                image.center(),
                egui::Align2::CENTER_CENTER,
                (index + 1).to_string(),
                egui::FontId::proportional(18.0),
                TINTA,
            );
        }
        paint.text(
            ghost.center_bottom() - Vec2::new(0.0, 5.0),
            egui::Align2::CENTER_BOTTOM,
            label,
            egui::FontId::proportional(11.0),
            CENOTE,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insertion_sides_wrap_rows_and_allow_the_empty_tail() {
        let grid = PageGrid::new(Pos2::new(20.0, 30.0), 2, 5, Vec2::new(180.0, 208.0), 10.0);
        let viewport = Rect::from_min_max(Pos2::ZERO, Pos2::new(420.0, 720.0));
        let left = |i| grid.slot(i).left_center() + Vec2::new(20.0, 0.0);
        let right = |i| grid.slot(i).right_center() - Vec2::new(20.0, 0.0);
        let hit = |p| grid.insertion(p, viewport).unwrap();
        assert_eq!(hit(left(0)).destination(4), 0);
        assert_eq!(hit(right(1)).boundary, hit(left(2)).boundary);
        assert_eq!(hit(left(2)).destination(0), 1);
        assert_eq!(hit(right(2)).destination(0), 2);
        assert_eq!(hit(left(5)).destination(0), 4);
        assert_eq!(hit(right(2)).destination(2), 2);
        assert!(grid.insertion(Pos2::new(1.0, 170.0), viewport).is_none());
        let clipped = Rect::from_min_max(Pos2::new(0.0, 250.0), viewport.max);
        assert!(grid.insertion(left(0), clipped).is_none());
    }
}
