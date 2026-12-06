//! Immutable output recipe. Built on edits, never from every page on each frame.
use super::{Draft, Tool, combine_ui::CombinePlan, split_ui::Settings};
use crate::{compression::SourceVersion, engine::PageSpec, resize};
use std::{path::PathBuf, sync::Arc};

#[derive(PartialEq, Eq)]
pub(super) struct Edition {
    files: Vec<PathBuf>,
    merge_counts: Option<Vec<usize>>,
    pages: Vec<(usize, i32)>,
    split: Option<Settings>,
    combine: Option<CombinePlan>,
    combine_review: [Option<crate::engine::PageDigest>; 2],
    split_review: Option<(usize, crate::engine::PageDigest)>,
    photo_turns: Vec<i32>,
    images: Option<(&'static str, u32, String)>,
    language: Option<&'static str>,
    compression_source: Option<SourceVersion>,
    resize: Option<(Arc<resize::Inspection>, resize::Request)>,
    pub count: usize,
    pub summary: String,
}
impl Edition {
    pub fn new(tool: Tool, d: &Draft) -> Self {
        let combine = (tool == Tool::Combine).then(|| d.combine.plan()).flatten();
        let split = (tool == Tool::Extract)
            .then(|| d.split.settings(d.pages.len()).ok())
            .flatten();
        let mut pages: Vec<_> = d
            .pages
            .iter()
            .filter(|p| tool == Tool::Organize || p.selected)
            .map(|p| (p.index + 1, p.turns.rem_euclid(4)))
            .collect();
        if let Some(Settings::Range { start, end }) = split {
            pages = (start..=end).map(|index| (index, 0)).collect();
        } else if tool == Tool::Extract && !matches!(split, Some(Settings::Marked)) {
            pages.clear();
        }
        let count = if let Some(Settings::Every { count, .. }) = split {
            count
        } else if tool == Tool::Resize {
            d.resize
                .inspection
                .as_ref()
                .map_or(0, |source| source.len())
        } else {
            pages.len()
        };
        let merge_counts = if tool == Tool::Merge {
            d.files
                .iter()
                .map(|path| d.merge_covers.get(path)?.as_ref().ok().map(|c| c.count))
                .collect::<Option<Vec<_>>>()
        } else {
            None
        };
        let summary = match tool {
            Tool::Extract if split.is_none() => "Ajustes de división inválidos".into(),
            Tool::Extract
                if let Some(Settings::Every {
                    chunk,
                    count,
                    ref folder,
                }) = split =>
            {
                let parts = count.div_ceil(chunk);
                format!("{count} páginas → {parts} PDF · {folder}")
            }
            Tool::Extract | Tool::Images if count == 0 => "Ninguna página marcada".into(),
            Tool::Extract | Tool::Images => {
                let selection = format!(
                    "{} {} ({})",
                    count,
                    if count == 1 { "página" } else { "páginas" },
                    ranges(&pages)
                );
                if tool == Tool::Images {
                    format!("{selection} · {} · {} ppp", d.format.to_uppercase(), d.dpi)
                } else {
                    selection
                }
            }
            Tool::Organize => format!(
                "{count} páginas · {} giradas",
                pages.iter().filter(|p| p.1 != 0).count()
            ),
            Tool::Combine => combine.as_ref().map_or_else(
                || "Inserta páginas en el PDF receptor".into(),
                |plan| {
                    let incoming = plan.order.iter().filter(|(slot, _)| *slot == 1).count();
                    format!("{} páginas · {incoming} insertadas", plan.order.len())
                },
            ),
            Tool::Merge => match merge_counts.as_ref().and_then(|counts| {
                counts
                    .iter()
                    .try_fold(0_usize, |total, &n| total.checked_add(n))
            }) {
                Some(total) if total > 0 => format!("{} PDFs · {total} páginas", d.files.len()),
                _ => format!("{} PDFs en la lista", d.files.len()),
            },
            Tool::Photos => format!("{} fotos · una por hoja", d.files.len()),
            Tool::Ocr => format!(
                "Idioma: {}",
                match d.lang {
                    "eng" => "Inglés",
                    "spa+eng" => "Español e inglés",
                    _ => "Español",
                }
            ),
            Tool::Compress => format!("Compresión: {}", d.compression_level.label()),
            Tool::Resize => d.resize.summary(),
        };
        Self {
            files: combine
                .as_ref()
                .map_or_else(|| d.files.clone(), |plan| plan.files.to_vec()),
            merge_counts,
            pages,
            split,
            combine,
            combine_review: d.combine_digests,
            split_review: d.split_digest.map(|digest| (d.pages.len(), digest)),
            photo_turns: if tool == Tool::Photos {
                (0..d.files.len())
                    .map(|i| d.photo_turns.get(i).copied().unwrap_or(0).rem_euclid(4))
                    .collect()
            } else {
                vec![]
            },
            images: (tool == Tool::Images)
                .then(|| (d.format, d.dpi, d.folder_name.trim().to_owned())),
            language: (tool == Tool::Ocr).then_some(d.lang),
            compression_source: d.prepared.as_ref().map(|p| p.source_version().clone()),
            resize: if tool == Tool::Resize {
                d.resize
                    .inspection
                    .as_ref()
                    .cloned()
                    .zip(d.resize.request().ok())
            } else {
                None
            },
            count,
            summary,
        }
    }

    pub fn visible_ids(&self) -> impl Iterator<Item = usize> + '_ {
        self.pages.iter().map(|&(index, _)| index - 1)
    }

    pub fn page_specs(&self) -> Vec<PageSpec> {
        self.pages
            .iter()
            .map(|&(index, turns)| PageSpec {
                index: index - 1,
                turns,
            })
            .collect()
    }

    pub fn resize_plan(&self) -> Option<(&resize::Inspection, resize::Request)> {
        self.resize
            .as_ref()
            .map(|(source, request)| (source.as_ref(), *request))
    }

    pub fn photo_turns(&self) -> &[i32] {
        &self.photo_turns
    }

    pub fn files(&self) -> &[PathBuf] {
        &self.files
    }

    pub fn merge_counts(&self) -> Option<&[usize]> {
        self.merge_counts.as_deref()
    }

    pub fn combine_digests(&self) -> Result<[Option<crate::engine::PageDigest>; 2], String> {
        if self.combine_review.iter().all(Option::is_some) {
            Ok(self.combine_review)
        } else {
            Err("Vuelve a abrir ambos PDF para revisar sus páginas.".into())
        }
    }

    pub fn split_review(&self) -> Result<(usize, crate::engine::PageDigest), String> {
        self.split_review
            .ok_or_else(|| "Vuelve a abrir el PDF para revisar sus páginas.".into())
    }

    pub fn combine_plan(&self) -> Option<&CombinePlan> {
        self.combine.as_ref()
    }

    pub fn split_valid(&self) -> bool {
        self.split.is_some()
    }

    pub fn split_batch(&self) -> Option<(usize, usize, &str)> {
        match &self.split {
            Some(Settings::Every {
                chunk,
                count,
                folder,
            }) => Some((*chunk, *count, folder)),
            _ => None,
        }
    }

    pub fn output_images(&self) -> Option<(&'static str, u32, &str)> {
        self.images
            .as_ref()
            .map(|(format, dpi, folder)| (*format, *dpi, folder.as_str()))
    }
}
fn ranges(pages: &[(usize, i32)]) -> String {
    let mut groups = Vec::new();
    let mut i = 0;
    while i < pages.len() {
        if groups.len() == 5 {
            groups.push("…".into());
            break;
        }
        let start = pages[i].0;
        let mut end = start;
        i += 1;
        while i < pages.len() && pages[i].0 == end + 1 {
            end += 1;
            i += 1;
        }
        groups.push(if start == end {
            start.to_string()
        } else {
            format!("{start}–{end}")
        });
    }
    match groups.pop() {
        Some(last) if !groups.is_empty() && last != "…" => {
            format!("{} y {last}", groups.join(", "))
        }
        Some(last) => {
            groups.push(last);
            groups.join(", ")
        }
        None => String::new(),
    }
}
