//! A composition is an ordered list of references, never edits to either source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Row {
    id: u64,
    slot: usize,
    page: usize,
}

enum Undo {
    Copied { at: usize, count: usize },
    Moved { from: usize, to: usize },
    Removed { at: usize, row: Row },
}
#[derive(Default)]
struct Composition {
    rows: Vec<Row>,
    next: u64,
    history: Vec<Undo>,
}
impl Composition {
    fn new(count: usize) -> Self {
        Self {
            rows: (0..count)
                .map(|page| Row {
                    id: page as u64,
                    slot: 0,
                    page,
                })
                .collect(),
            next: count as u64,
            history: vec![],
        }
    }
    fn order(&self) -> Vec<(usize, usize)> {
        self.rows.iter().map(|r| (r.slot, r.page)).collect()
    }
    fn index(&self, id: u64) -> Option<usize> {
        self.rows.iter().position(|r| r.id == id)
    }
    fn copy(&mut self, pages: &[usize], at: usize) -> bool {
        if pages.is_empty() || at > self.rows.len() {
            return false;
        }
        let rows = pages.iter().map(|&page| {
            let id = self.next;
            self.next += 1;
            Row { id, slot: 1, page }
        });
        self.rows.splice(at..at, rows);
        self.history.push(Undo::Copied {
            at,
            count: pages.len(),
        });
        true
    }
    fn move_to(&mut self, id: u64, gap: usize) -> bool {
        let Some(from) = self.index(id) else {
            return false;
        };
        if gap > self.rows.len() {
            return false;
        }
        let to = gap - usize::from(from < gap);
        if from == to {
            return false;
        }
        let row = self.rows.remove(from);
        self.rows.insert(to, row);
        self.history.push(Undo::Moved { from, to });
        true
    }
    fn remove(&mut self, id: u64) -> bool {
        let Some(at) = self.index(id) else {
            return false;
        };
        if self.rows[at].slot == 0 {
            return false;
        }
        let row = self.rows.remove(at);
        self.history.push(Undo::Removed { at, row });
        true
    }
    fn undo(&mut self) -> bool {
        match self.history.pop() {
            None => return false,
            Some(Undo::Copied { at, count }) => {
                self.rows.drain(at..at + count);
            }
            Some(Undo::Moved { from, to }) => {
                let row = self.rows.remove(to);
                self.rows.insert(from, row);
            }
            Some(Undo::Removed { at, row }) => self.rows.insert(at, row),
        }
        true
    }
}
use super::{
    AGUA, App, CENOTE, PAPEL, TINTA,
    art::{self, Icon},
    page_texture,
};
use crate::engine::PagePreview;
use eframe::egui::{self, Align2, Color32, FontId, Rect, Stroke, TextureHandle, Vec2};
use std::{collections::BTreeSet, path::PathBuf};

struct Source {
    path: PathBuf,
    previews: Vec<Option<TextureHandle>>,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct CombinePlan {
    pub(super) files: [PathBuf; 2],
    pub(super) counts: [usize; 2],
    pub(super) order: Vec<(usize, usize)>,
}
enum Drag {
    Donor(Vec<usize>),
    Receiver(u64),
}
#[derive(Default)]
pub(super) struct CombineDraft {
    sources: [Option<Source>; 2],
    composition: Composition,
    selected: BTreeSet<usize>,
    anchor: Option<u64>,
    drag: Option<Drag>,
}
impl CombineDraft {
    pub fn loaded(&self, slot: usize) -> bool {
        self.sources.get(slot).is_some_and(Option::is_some)
    }
    pub fn has_data(&self) -> bool {
        self.sources.iter().any(Option::is_some)
    }
    pub fn start(
        &mut self,
        slot: usize,
        path: PathBuf,
        previews: Vec<PagePreview>,
        ctx: &egui::Context,
    ) {
        if slot > 1 || previews.is_empty() {
            return;
        }
        let previews = previews
            .into_iter()
            .enumerate()
            .map(|(n, p)| {
                p.thumb
                    .and_then(|thumb| page_texture(ctx, format!("combine-{slot}-{n}"), thumb))
            })
            .collect();
        self.sources[slot] = Some(Source { path, previews });
        self.composition =
            Composition::new(self.sources[0].as_ref().map_or(0, |s| s.previews.len()));
        self.selected.clear();
        self.anchor = None;
        self.drag = None;
    }
    pub fn plan(&self) -> Option<CombinePlan> {
        let [Some(a), Some(b)] = &self.sources else {
            return None;
        };
        self.composition
            .rows
            .iter()
            .any(|r| r.slot == 1)
            .then(|| CombinePlan {
                files: [a.path.clone(), b.path.clone()],
                counts: [a.previews.len(), b.previews.len()],
                order: self.composition.order(),
            })
    }
    fn copy_selected(&mut self, gap: usize) -> bool {
        let pages: Vec<_> = self.selected.iter().copied().collect();
        self.composition.copy(&pages, gap)
    }
    fn toolbar(&mut self, ui: &mut egui::Ui) -> bool {
        let selected = self.anchor.and_then(|id| self.composition.index(id));
        let n = self.composition.rows.len();
        let copy = self.loaded(0) && !self.selected.is_empty();
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            let before = selected.unwrap_or(0);
            let after = selected.map_or(n, |i| i + 1);
            if icon(
                ui,
                copy,
                Icon::ArrowLeft,
                if selected.is_some() {
                    "Copiar antes de la página activa"
                } else {
                    "Copiar al principio del receptor"
                },
            ) {
                changed |= self.copy_selected(before);
            }
            if icon(
                ui,
                copy,
                Icon::Insert,
                if selected.is_some() {
                    "Copiar después de la página activa"
                } else {
                    "Copiar al final del receptor"
                },
            ) {
                changed |= self.copy_selected(after);
            }
            ui.separator();
            if icon(
                ui,
                selected.is_some_and(|p| p > 0),
                Icon::MoveUp,
                "Mover la página activa hacia arriba",
            ) && let (Some(id), Some(i)) = (self.anchor, selected)
            {
                changed |= self.composition.move_to(id, i - 1);
            }
            if icon(
                ui,
                selected.is_some_and(|p| p + 1 < n),
                Icon::MoveDown,
                "Mover la página activa hacia abajo",
            ) && let (Some(id), Some(i)) = (self.anchor, selected)
            {
                changed |= self.composition.move_to(id, i + 2);
            }
            if icon(
                ui,
                selected.is_some_and(|p| self.composition.rows[p].slot == 1),
                Icon::Remove,
                "Quitar la copia activa del receptor",
            ) && let Some(id) = self.anchor
            {
                changed |= self.composition.remove(id);
            }
            if icon(
                ui,
                !self.composition.history.is_empty(),
                Icon::Undo,
                "Deshacer el último cambio de la combinación",
            ) {
                changed |= self.composition.undo();
            }
        });
        if self
            .anchor
            .is_some_and(|id| self.composition.index(id).is_none())
        {
            self.anchor = None;
        }
        changed
    }
}
fn icon(ui: &mut egui::Ui, enabled: bool, glyph: Icon, label: &str) -> bool {
    let r = ui
        .add_enabled_ui(enabled, |ui| art::icon_button(ui, glyph, label))
        .inner;
    #[cfg(test)]
    ui.ctx()
        .data_mut(|data| data.insert_temp(egui::Id::new(("combine-action-test", label)), r.id));
    r.clicked()
}

impl App {
    pub(super) fn combine_workspace(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let d = &mut self.draft.combine;
        let mut choose = None;
        ui.label("Marca hojas del donante y arrástralas a un hueco del receptor.");
        let mut changed = d.toolbar(ui);
        let (point, release, cancel) = ctx.input(|i| {
            (
                i.pointer.interact_pos(),
                i.pointer.button_released(egui::PointerButton::Primary),
                !i.focused
                    || i.key_pressed(egui::Key::Escape)
                    || (!i.pointer.primary_down()
                        && !i.pointer.button_released(egui::PointerButton::Primary)),
            )
        });
        if cancel || !ui.is_enabled() {
            d.drag = None;
        }
        let mut target = None;
        ui.columns(2, |cols| {
            for (slot, ui) in cols.iter_mut().enumerate() {
                let title = if slot == 0 { "Receptor" } else { "Donante" };
                ui.horizontal(|ui| {
                    if art::icon_button(
                        ui,
                        Icon::Open,
                        format!("Elegir PDF {}", title.to_lowercase()),
                    )
                    .clicked()
                    {
                        choose = Some(slot);
                    }
                    ui.strong(title);
                });
                let Some(source) = &d.sources[slot] else {
                    ui.weak("Sin PDF");
                    continue;
                };
                let filename = source
                    .path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy();
                let count = if slot == 0 {
                    d.composition.rows.len()
                } else {
                    source.previews.len()
                };
                ui.horizontal(|ui| {
                    if slot == 0 {
                        ui.small(format!("{count} en la copia"));
                    } else {
                        ui.small(format!("{} de {count} marcadas", d.selected.len()));
                    }
                    ui.add(egui::Label::new(filename.as_ref()).truncate())
                        .on_hover_text(source.path.display().to_string());
                });
                // The parent reserves a real strip for the output. Never paint or
                // accept drop targets below the remaining workspace.
                let height = ui.available_height().clamp(1., 600.);
                let content =
                    Rect::from_min_size(ui.cursor().min, Vec2::new(ui.available_width(), height));
                ui.set_clip_rect(ui.clip_rect().intersect(content));
                egui::ScrollArea::vertical()
                    .id_salt(("combine-list", slot))
                    .max_height(height)
                    .min_scrolled_height(0.)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let viewport = ui.clip_rect().intersect(Rect::from_min_size(
                            ui.max_rect().min,
                            egui::vec2(ui.available_width(), f32::INFINITY),
                        ));
                        let mut gap = None;
                        let mut line = 0.;
                        for i in 0..count {
                            let row = if slot == 0 {
                                d.composition.rows[i]
                            } else {
                                Row {
                                    id: i as u64,
                                    slot,
                                    page: i,
                                }
                            };
                            let marked = if slot == 0 {
                                d.anchor == Some(row.id)
                            } else {
                                d.selected.contains(&i)
                            };
                            let role = if row.slot == 0 { "Receptor" } else { "Donante" };
                            let caption = if slot == 0 {
                                format!("{} · {role} {}", i + 1, row.page + 1)
                            } else {
                                format!("Página {}", i + 1)
                            };
                            let label = if slot == 0 {
                                format!(
                                    "Receptor, posición {}, página {} del {}",
                                    i + 1,
                                    row.page + 1,
                                    role.to_lowercase()
                                )
                            } else {
                                format!("Donante, página {}", i + 1)
                            };
                            let texture = d.sources[row.slot]
                                .as_ref()
                                .and_then(|s| s.previews[row.page].as_ref());
                            let r = card(ui, (slot, row.id), texture, &caption, &label, marked);
                            if r.clicked() {
                                if slot == 0 {
                                    d.anchor = Some(row.id);
                                } else if !d.selected.remove(&i) {
                                    d.selected.insert(i);
                                }
                            }
                            if r.drag_started_by(egui::PointerButton::Primary) && !cancel {
                                d.drag = Some(if slot == 0 {
                                    d.anchor = Some(row.id);
                                    Drag::Receiver(row.id)
                                } else if marked {
                                    Drag::Donor(d.selected.iter().copied().collect())
                                } else {
                                    Drag::Donor(vec![i])
                                });
                            }
                            if slot == 0
                                && d.drag.is_some()
                                && let Some(p) = point.filter(|p| viewport.contains(*p))
                            {
                                if gap.is_none() && p.y < r.rect.center().y {
                                    gap = Some(i);
                                    line = r.rect.top();
                                } else if gap.is_none() && i + 1 == count {
                                    gap = Some(count);
                                    line = r.rect.bottom();
                                }
                            }
                        }
                        if let Some(gap) = gap {
                            target = Some(gap);
                            ui.painter().hline(
                                viewport.x_range(),
                                line.clamp(
                                    viewport.top() + 1.,
                                    viewport.bottom().max(viewport.top() + 2.) - 1.,
                                ),
                                Stroke::new(3.0_f32, CENOTE),
                            );
                            if !release && let Some(p) = point {
                                let edge = 24.;
                                let diff = ((edge - (p.y - viewport.top())).max(0.)
                                    - (edge - (viewport.bottom() - p.y)).max(0.))
                                    / edge;
                                if diff != 0. {
                                    ui.scroll_with_delta_animation(
                                        Vec2::new(
                                            0.,
                                            diff * 560. * ui.input(|i| i.stable_dt.min(0.05)),
                                        ),
                                        egui::style::ScrollAnimation::none(),
                                    );
                                    ui.ctx().request_repaint();
                                }
                            }
                        }
                    });
            }
        });
        if release
            && let Some(drag) = d.drag.take()
            && let Some(gap) = target
        {
            changed |= match drag {
                Drag::Donor(pages) => d.composition.copy(&pages, gap),
                Drag::Receiver(id) => d.composition.move_to(id, gap),
            };
        }
        if let (Some(drag), Some(p)) = (&d.drag, point) {
            let label = match drag {
                Drag::Donor(pages) if pages.len() == 1 => "Copiar 1 página".to_owned(),
                Drag::Donor(pages) => format!("Copiar {} páginas", pages.len()),
                Drag::Receiver(_) => "Mover página".to_owned(),
            };
            // Paint only: the badge must not become a drop target itself.
            let painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Tooltip,
                egui::Id::new("combine-drag-badge"),
            ));
            let text = painter.layout_no_wrap(label, FontId::proportional(13.), Color32::WHITE);
            let origin = p + egui::vec2(14., 12.);
            painter.rect_filled(
                Rect::from_min_size(origin, text.size() + Vec2::splat(10.)),
                5,
                CENOTE,
            );
            painter.galley(origin + Vec2::splat(5.), text, Color32::WHITE);
            ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
        }
        if changed {
            self.draft.current = None;
            self.draft.status = None;
        }
        if let Some(slot) = choose {
            self.choose_combine_source(ctx, slot);
        }
    }
}
fn card(
    ui: &mut egui::Ui,
    key: (usize, u64),
    texture: Option<&TextureHandle>,
    caption: &str,
    label: &str,
    marked: bool,
) -> egui::Response {
    let (_, rect) = ui.allocate_space(Vec2::new(ui.available_width(), 52.));
    let response = ui.interact(
        rect,
        ui.make_persistent_id(("combine-page", key)),
        egui::Sense::click_and_drag(),
    );
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::SelectableLabel,
            response.enabled(),
            marked,
            label,
        )
    });
    if response.gained_focus() {
        response.scroll_to_me(None);
    }
    if ui.is_rect_visible(rect) {
        let p = ui.painter_at(rect);
        p.rect(
            rect,
            5,
            if marked { AGUA } else { PAPEL },
            Stroke::new(
                if response.has_focus() {
                    2.5_f32
                } else {
                    1.0_f32
                },
                if response.has_focus() || marked {
                    CENOTE
                } else {
                    Color32::LIGHT_GRAY
                },
            ),
            egui::StrokeKind::Inside,
        );
        let box_ = Rect::from_min_size(rect.min + Vec2::splat(5.), Vec2::new(35., 42.));
        if let Some(t) = texture {
            let size = t.size_vec2();
            let scale = (box_.width() / size.x).min(box_.height() / size.y);
            p.image(
                t.id(),
                Rect::from_center_size(box_.center(), size * scale),
                Rect::from_min_max(egui::pos2(0., 0.), egui::pos2(1., 1.)),
                Color32::WHITE,
            );
        } else {
            p.rect_filled(box_.shrink(3.), 1, Color32::WHITE);
            p.rect_stroke(
                box_.shrink(3.),
                1,
                Stroke::new(1.0_f32, Color32::GRAY),
                egui::StrokeKind::Inside,
            );
        }
        p.text(
            egui::pos2(box_.right() + 5., rect.center().y),
            Align2::LEFT_CENTER,
            caption,
            FontId::proportional(14.),
            TINTA,
        );
        if marked {
            p.rect_filled(
                Rect::from_min_size(rect.min, egui::vec2(3., rect.height())),
                1,
                CENOTE,
            );
        }
    }
    #[cfg(test)]
    ui.ctx().data_mut(|data| {
        data.insert_temp(
            egui::Id::new(("combine-card-test", key)),
            (response.id, rect),
        )
    });
    response.on_hover_text(label)
}

#[cfg(test)]
mod model_tests {
    use super::*;

    fn previews(n: usize) -> Vec<PagePreview> {
        (0..n)
            .map(|_| PagePreview {
                size: [100., 200.],
                thumb: None,
            })
            .collect()
    }
    fn app(ctx: &egui::Context) -> App {
        let mut a = App::default();
        for (slot, name) in ["receptor.pdf", "donante.pdf"].into_iter().enumerate() {
            a.draft.combine.start(slot, name.into(), previews(3), ctx);
        }
        a
    }
    fn frame(a: &mut App, ctx: &egui::Context, events: Vec<egui::Event>) {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(560., 480.),
            )),
            events,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| a.combine_workspace(ui, ctx));
        });
    }
    fn card_info(ctx: &egui::Context, slot: usize, id: u64) -> (egui::Id, Rect) {
        ctx.data(|d| {
            d.get_temp(egui::Id::new(("combine-card-test", (slot, id))))
                .unwrap()
        })
    }
    fn key(a: &mut App, ctx: &egui::Context, id: egui::Id) {
        ctx.memory_mut(|m| m.request_focus(id));
        for pressed in [true, false] {
            frame(
                a,
                ctx,
                vec![egui::Event::Key {
                    key: egui::Key::Enter,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers: Default::default(),
                }],
            );
        }
    }
    fn pointer(p: egui::Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos: p,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        }
    }
    #[test]
    fn actual_drag_copies_marked_pages_into_gap_and_reorders() {
        let ctx = egui::Context::default();
        let mut a = app(&ctx);
        frame(&mut a, &ctx, vec![]);
        let drag = |a: &mut App, from, to| {
            frame(
                a,
                &ctx,
                vec![egui::Event::PointerMoved(from), pointer(from, true)],
            );
            frame(
                a,
                &ctx,
                vec![egui::Event::PointerMoved(from + egui::vec2(-12., 0.))],
            );
            frame(a, &ctx, vec![egui::Event::PointerMoved(to)]);
            frame(a, &ctx, vec![pointer(to, false)]);
        };
        for i in [0, 2] {
            let p = card_info(&ctx, 1, i).1.center();
            frame(
                &mut a,
                &ctx,
                vec![egui::Event::PointerMoved(p), pointer(p, true)],
            );
            frame(&mut a, &ctx, vec![pointer(p, false)]);
        }
        assert_eq!(a.draft.combine.selected, BTreeSet::from([0, 2]));
        let gap = card_info(&ctx, 0, 0).1.center_bottom() - egui::vec2(0., 3.);
        a.draft.status = Some((true, "anterior".into()));
        drag(&mut a, card_info(&ctx, 1, 0).1.center(), gap);
        assert_eq!(
            a.draft.combine.plan().unwrap().order,
            [(0, 0), (1, 0), (1, 2), (0, 1), (0, 2)]
        );
        assert!(a.draft.status.is_none());
        assert_eq!(a.draft.combine.selected, BTreeSet::from([0, 2]));
        frame(&mut a, &ctx, vec![]);
        let first_copy = a.draft.combine.composition.rows[1].id;
        drag(
            &mut a,
            card_info(&ctx, 0, first_copy).1.center(),
            card_info(&ctx, 0, 0).1.center_top() + egui::vec2(0., 3.),
        );
        assert_eq!(
            a.draft.combine.plan().unwrap().order,
            [(1, 0), (0, 0), (1, 2), (0, 1), (0, 2)]
        );
    }
    #[test]
    fn keyboard_focus_is_not_destination_and_invalid_replacement_is_non_destructive() {
        let ctx = egui::Context::default();
        let mut a = app(&ctx);
        frame(&mut a, &ctx, vec![]);
        let action = |label: &str| {
            ctx.data(|d| {
                d.get_temp(egui::Id::new(("combine-action-test", label)))
                    .unwrap()
            })
        };
        key(&mut a, &ctx, card_info(&ctx, 0, 1).0);
        key(&mut a, &ctx, card_info(&ctx, 1, 2).0);
        let other = card_info(&ctx, 0, 2).0;
        ctx.memory_mut(|m| m.request_focus(other));
        frame(&mut a, &ctx, vec![]);
        assert_eq!(a.draft.combine.anchor, Some(1));
        key(&mut a, &ctx, action("Copiar antes de la página activa"));
        let expected = [(0, 0), (1, 2), (0, 1), (0, 2)];
        assert_eq!(a.draft.combine.plan().unwrap().order, expected);
        key(&mut a, &ctx, action("Mover la página activa hacia arriba"));
        assert_eq!(
            a.draft.combine.plan().unwrap().order,
            [(0, 0), (0, 1), (1, 2), (0, 2)]
        );
        key(
            &mut a,
            &ctx,
            action("Deshacer el último cambio de la combinación"),
        );
        let plan = a.draft.combine.plan().unwrap();
        assert_eq!(plan.order, expected);
        a.draft.combine.start(1, "vacío.pdf".into(), vec![], &ctx);
        assert_eq!(a.draft.combine.plan(), Some(plan));
        a.draft
            .combine
            .start(1, "otro.pdf".into(), previews(2), &ctx);
        assert!(a.draft.combine.plan().is_none());
        assert!(a.draft.combine.selected.is_empty());
        assert_eq!(
            a.draft.combine.composition.order(),
            [(0, 0), (0, 1), (0, 2)]
        );
    }
    #[test]
    fn copies_are_ordered_distinct_and_reversible() {
        let mut m = Composition::new(3);
        let originals = m.rows.clone();
        let marked = [0, 2];
        assert!(m.copy(&marked, 1));
        assert_eq!(m.order(), [(0, 0), (1, 0), (1, 2), (0, 1), (0, 2)]);
        let first_copy = m.rows[1];
        assert!(m.copy(&marked, 0));
        assert_ne!(m.rows[0].id, first_copy.id);
        assert!(m.move_to(originals[2].id, 0));
        assert!(m.move_to(first_copy.id, 0));
        assert_eq!(m.rows[0], first_copy);
        assert!(!m.remove(originals[0].id));
        assert!(m.remove(first_copy.id));
        for _ in 0..5 {
            assert!(m.undo());
        }
        assert_eq!(m.rows, originals);
        assert!(!m.undo());
    }
    #[test]
    fn moving_across_own_edge_is_a_noop() {
        let mut m = Composition::new(3);
        let id = m.rows[1].id;
        assert!(!m.move_to(id, 1));
        assert!(!m.move_to(id, 2));
        assert!(!m.undo());
        assert!(m.move_to(id, 3));
        assert_eq!(m.order(), [(0, 0), (0, 2), (0, 1)]);
    }
}
