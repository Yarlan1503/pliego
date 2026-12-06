//! The preview describes the source entry; it never changes the order by looking.
use super::{App, Event, PAPEL, TINTA, Tool, art, engine};
use eframe::egui::{self, Color32, Rect, TextureHandle, Vec2};
use std::path::PathBuf;

pub(super) struct SourceDetail {
    row: usize,
    page: usize,
    count: usize,
    pub image: Option<Result<TextureHandle, String>>,
    zoomed: bool,
}

type Review = Result<(usize, Result<engine::Thumb, String>), String>;

impl App {
    pub(super) fn read_merge_covers(&mut self, ctx: &egui::Context, paths: Vec<PathBuf>) {
        // Keep coverage of page counts cheap even in very large batches; rich detail is on demand.
        let removed = self.draft.removed.as_ref().map(|(_, p)| p);
        self.draft
            .merge_covers
            .retain(|p, _| self.draft.files.contains(p) || removed == Some(p));
        let existing = self
            .draft
            .merge_covers
            .values()
            .flatten()
            .filter(|c| c.thumbnail.is_ok())
            .count();
        let budget = 64_usize.saturating_sub(existing);
        self.spawn(ctx, "Leyendo cantidad de páginas…", move || {
            Event::MergeCovers(
                paths
                    .into_iter()
                    .enumerate()
                    .map(|(i, path)| {
                        let result: Review = if i < budget {
                            engine::inspect_cover(&path)
                        } else {
                            (|| {
                                let p = engine::pdfium()?;
                                let doc = p
                                    .load_pdf_from_file(&path, None)
                                    .map_err(|e| format!("No se pudo abrir el PDF: {e}"))?;
                                let count = doc.pages().len() as usize;
                                if count == 0 {
                                    return Err("El PDF no contiene páginas.".into());
                                }
                                Ok((count, Err("Disponible en la vista ampliada".into())))
                            })()
                        };
                        (path, result)
                    })
                    .collect(),
            )
        });
    }

    pub(super) fn merge_ready(&self) -> bool {
        self.draft
            .files
            .iter()
            .all(|p| self.draft.merge_covers.get(p).is_some_and(Result::is_ok))
    }

    pub(super) fn open_source_detail(&mut self, ctx: &egui::Context, row: usize, page: usize) {
        if self.draft.receiver.is_some() {
            return;
        }
        let Some(path) = self.draft.files.get(row).cloned() else {
            return;
        };
        let photo = self.tool == Some(Tool::Photos);
        let count = if photo {
            1
        } else {
            let Some(Ok(cover)) = self.draft.merge_covers.get(&path) else {
                return;
            };
            cover.count
        };
        if page >= count {
            return;
        }
        let zoomed = self
            .source_detail
            .as_ref()
            .is_some_and(|detail| detail.zoomed);
        self.source_detail = Some(SourceDetail {
            row,
            page,
            count,
            image: None,
            zoomed,
        });
        self.start_job(
            ctx,
            "Cargando vista ampliada…",
            move || {
                Event::SourceDetail(if photo {
                    engine::photo_preview(&path, 1600)
                } else {
                    engine::page_detail(&path, page)
                })
            },
            |e| Event::SourceDetail(Err(e)),
        );
    }

    pub(super) fn source_detail_modal(&mut self, ctx: &egui::Context) {
        let Some(detail) = &mut self.source_detail else {
            return;
        };
        let Some(path) = self.draft.files.get(detail.row) else {
            self.source_detail = None;
            return;
        };
        let photo = self.tool == Some(Tool::Photos);
        let width = (ctx.content_rect().width() - 56.0).clamp(240.0, 980.0);
        let height = (ctx.content_rect().height() - 160.0).max(160.0);
        let ready = self.draft.receiver.is_none();
        let mut turn = 0;
        let mut navigate: Option<(usize, usize)> = None;
        let response = egui::Modal::new(egui::Id::new("source-detail-modal")).show(ctx, |ui| {
            ui.set_width(width);
            ui.set_max_height(height + 82.0);
            ui.heading(if photo {
                format!("Hoja {} · Carta", detail.row + 1)
            } else {
                format!("Página {} de {}", detail.page + 1, detail.count)
            });
            ui.add(
                egui::Label::new(
                    path.file_name()
                        .unwrap_or(path.as_os_str())
                        .to_string_lossy(),
                )
                .truncate(),
            );
            ui.horizontal_wrapped(|ui| {
                if photo {
                    if ui
                        .add_enabled(
                            ready && detail.row > 0,
                            art::IconAction(art::Icon::ArrowLeft, "Anterior"),
                        )
                        .clicked()
                    {
                        navigate = Some((detail.row - 1, 0));
                    }
                    if ui
                        .add_enabled(
                            ready && detail.row + 1 < self.draft.files.len(),
                            art::IconAction(art::Icon::ArrowRight, "Siguiente"),
                        )
                        .clicked()
                    {
                        navigate = Some((detail.row + 1, 0));
                    }
                    if ui
                        .add_enabled(
                            ready,
                            art::IconAction(art::Icon::RotateLeft, "Girar a la izquierda"),
                        )
                        .clicked()
                    {
                        turn = -1;
                    }
                    if ui
                        .add_enabled(
                            ready,
                            art::IconAction(art::Icon::RotateRight, "Girar a la derecha"),
                        )
                        .clicked()
                    {
                        turn = 1;
                    }
                } else {
                    if ui
                        .add_enabled(
                            ready && detail.page > 0,
                            art::IconAction(art::Icon::ArrowLeft, "Anterior"),
                        )
                        .clicked()
                    {
                        navigate = Some((detail.row, detail.page - 1));
                    }
                    if ui
                        .add_enabled(
                            ready && detail.page + 1 < detail.count,
                            art::IconAction(art::Icon::ArrowRight, "Siguiente"),
                        )
                        .clicked()
                    {
                        navigate = Some((detail.row, detail.page + 1));
                    }
                }
                if ui
                    .add(art::IconAction(
                        if detail.zoomed {
                            art::Icon::ZoomOut
                        } else {
                            art::Icon::ZoomIn
                        },
                        if detail.zoomed {
                            "Ajustar a la ventana"
                        } else {
                            "Ampliar al doble"
                        },
                    ))
                    .clicked()
                {
                    detail.zoomed = !detail.zoomed;
                }
                if ui
                    .add(art::IconAction(art::Icon::Close, "Cerrar"))
                    .clicked()
                {
                    ui.close();
                }
            });
            ui.separator();
            match &detail.image {
                Some(Ok(texture)) => {
                    let size = if photo {
                        Vec2::new(612.0, 792.0)
                    } else {
                        texture.size_vec2()
                    };
                    let fit = ((width - 16.0) / size.x).min((height - 16.0) / size.y);
                    let fitted = size * fit * if detail.zoomed { 2.0 } else { 1.0 };
                    egui::ScrollArea::both()
                        .max_height(height)
                        .max_width(width)
                        .id_salt(("source-sheet", detail.row, detail.page, detail.zoomed))
                        .show(ui, |ui| {
                            let (canvas, _) = ui.allocate_exact_size(
                                Vec2::new((width - 14.0).max(fitted.x), fitted.y),
                                egui::Sense::hover(),
                            );
                            let sheet = Rect::from_center_size(canvas.center(), fitted);
                            if photo {
                                let turns =
                                    self.draft.photo_turns.get(detail.row).copied().unwrap_or(0);
                                draw_photo_sheet(ui.painter(), sheet, texture, turns);
                            } else {
                                art::image_at_angle(ui.painter(), sheet, texture, 0.0);
                            }
                        });
                }
                Some(Err(error)) => {
                    ui.label(error);
                }
                None => {
                    ui.spinner();
                    ui.label("Cargando vista nítida…");
                }
            }
        });
        if response.should_close() {
            self.source_detail = None;
        } else if let Some((row, page)) = navigate {
            self.open_source_detail(ctx, row, page);
        } else if turn != 0 {
            self.draft.photo_turns.resize(self.draft.files.len(), 0);
            let previous = self.draft.photo_turns[detail.row];
            self.draft.photo_turns[detail.row] = (previous + turn).rem_euclid(4);
            self.draft.current = None;
        }
    }
}

pub(super) fn draw_photo_sheet(
    painter: &egui::Painter,
    area: Rect,
    texture: &TextureHandle,
    turns: i32,
) {
    let turns = turns.rem_euclid(4);
    let scale = (area.width() / 612.0).min(area.height() / 792.0);
    let paper = Rect::from_center_size(area.center(), Vec2::new(612.0, 792.0) * scale);
    painter.rect_filled(paper, 0, Color32::WHITE);
    let size = texture.size_vec2();
    let [x, y, w, h] = if turns % 2 == 0 {
        engine::photo_layout(size.x, size.y)
    } else {
        engine::photo_layout(size.y, size.x)
    };
    let rect = Rect::from_min_size(
        paper.left_top() + Vec2::new(x, 792.0 - y - h) * scale,
        Vec2::new(w, h) * scale,
    );
    art::image_at_angle(
        painter,
        rect,
        texture,
        turns as f32 * std::f32::consts::FRAC_PI_2,
    );
    painter.rect_stroke(
        paper,
        0,
        egui::Stroke::new(0.6_f32, art::blend(PAPEL, TINTA, 0.32)),
        egui::StrokeKind::Inside,
    );
}

/// Each known prefix produces an exact displayed range. An unknown count makes later starts unknown.
pub(super) fn merge_ranges(
    counts: impl IntoIterator<Item = Option<usize>>,
) -> Vec<Option<(usize, usize)>> {
    let mut position = Some(0_usize);
    counts
        .into_iter()
        .map(|count| {
            let start = position;
            position = start
                .zip(count)
                .and_then(|(start, count)| start.checked_add(count));
            start
                .zip(position)
                .and_then(|(start, end)| (end > start).then(|| (start + 1, end)))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::merge_ranges;
    #[test]
    fn merge_ranges_follow_order_and_do_not_guess_unknown_prefix() {
        assert_eq!(
            merge_ranges([Some(3), Some(2)]),
            [Some((1, 3)), Some((4, 5))]
        );
        assert_eq!(
            merge_ranges([Some(2), Some(3)]),
            [Some((1, 2)), Some((3, 5))]
        );
        assert_eq!(
            merge_ranges([Some(2), None, Some(3)]),
            [Some((1, 2)), None, None]
        );
    }
}
