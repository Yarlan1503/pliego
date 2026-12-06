use eframe::egui::{Context, Rect, Vec2};
use std::time::Duration;

pub(super) const SAVED_SECONDS: f64 = 0.28;
pub(super) const TURN_SECONDS: f32 = 0.18;
const SWAP_SECONDS: f64 = 0.27;
const EMPHASIS_SECONDS: f64 = 0.7;

fn progress(elapsed: f64, seconds: f64) -> f32 {
    let x = (elapsed / seconds).clamp(0.0, 1.0) as f32;
    1.0 - (1.0 - x).powi(3)
}

pub(super) fn one_shot(ctx: &Context, started: f64, seconds: f64) -> f32 {
    let elapsed = ctx.input(|i| i.time) - started;
    if elapsed < seconds {
        ctx.request_repaint_after(Duration::from_millis(16));
    }
    progress(elapsed, seconds)
}

/// The real order changes once at the click. Each visual slot borrows the
/// previous position of its occupant and slides it into the committed slot.
#[derive(Clone, Copy, Debug)]
pub(super) struct Swap {
    pub from: usize,
    pub to: usize,
    started: f64,
    inserted: bool,
}

impl Swap {
    pub fn apply<T>(ctx: &Context, entries: &mut [T], from: usize, to: usize) -> Self {
        entries.swap(from, to);
        ctx.request_repaint();
        Self {
            from,
            to,
            started: ctx.input(|i| i.time),
            inserted: false,
        }
    }

    pub fn insert<T>(ctx: &Context, entries: &mut [T], from: usize, to: usize) -> Self {
        move_entry(entries, from, to);
        ctx.request_repaint();
        Self {
            from,
            to,
            started: ctx.input(|i| i.time),
            inserted: true,
        }
    }

    pub fn moving(self, ctx: &Context) -> bool {
        ctx.input(|i| i.time) - self.started < SWAP_SECONDS
    }

    pub fn view(self, ctx: &Context) -> SwapView {
        SwapView {
            swap: self,
            t: one_shot(ctx, self.started, SWAP_SECONDS),
            emphasis: 1.0 - one_shot(ctx, self.started + SWAP_SECONDS, EMPHASIS_SECONDS),
        }
    }
}

pub(super) fn move_entry<T>(entries: &mut [T], from: usize, to: usize) {
    if from < to {
        entries[from..=to].rotate_left(1);
    } else if to < from {
        entries[to..=from].rotate_right(1);
    }
}

#[derive(Clone, Copy)]
pub(super) struct SwapView {
    swap: Swap,
    t: f32,
    pub emphasis: f32,
}

impl SwapView {
    pub fn moving(self) -> bool {
        self.t < 1.0
    }
    pub fn current(self) -> usize {
        self.swap.to
    }

    pub fn rect(self, new_index: usize, slot: impl Fn(usize) -> Rect) -> Rect {
        let placed = slot(new_index);
        if !self.moving() {
            return placed;
        }
        let old_index = if new_index == self.swap.to {
            self.swap.from
        } else if self.swap.inserted {
            match self.swap.from.cmp(&self.swap.to) {
                std::cmp::Ordering::Less if (self.swap.from..self.swap.to).contains(&new_index) => {
                    new_index + 1
                }
                std::cmp::Ordering::Greater
                    if (self.swap.to + 1..=self.swap.from).contains(&new_index) =>
                {
                    new_index - 1
                }
                _ => return placed,
            }
        } else if new_index == self.swap.from {
            self.swap.to
        } else {
            return placed;
        };
        let old = slot(old_index);
        let dy = 5.0 * (std::f32::consts::PI * self.t).sin();
        let lift = if new_index == self.swap.to { -dy } else { dy };
        placed.translate((old.min - placed.min) * (1.0 - self.t) + Vec2::new(0.0, lift))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn swap_interpolates_both_rows_and_stops_at_the_destination() {
        let swap = Swap {
            from: 1,
            to: 0,
            started: 0.0,
            inserted: false,
        };
        let slot = |n| {
            Rect::from_min_size(
                eframe::egui::pos2(0.0, 55.0 * n as f32),
                Vec2::new(200.0, 45.0),
            )
        };
        let view = |seconds| SwapView {
            swap,
            t: progress(seconds, SWAP_SECONDS),
            emphasis: 0.0,
        };
        assert_eq!(view(0.0).rect(0, slot), slot(1));
        assert_eq!(view(0.0).rect(1, slot), slot(0));
        assert!(view(0.07).rect(0, slot).min.y < 55.0 && view(0.07).rect(0, slot).min.y > 0.0);
        assert_eq!(view(1.0).rect(0, slot), slot(0));
        assert_eq!(view(1.0).rect(1, slot), slot(1));
        assert_eq!(view(0.07).rect(2, slot), slot(2));
    }
}
