//! Immutable output recipe. Built on edits, never from every page on each frame.
use super::{Draft, Tool};
use std::path::PathBuf;

#[derive(PartialEq, Eq)]
pub(super) struct Edition {
    files: Vec<PathBuf>,
    pages: Vec<(usize, i32)>,
    images: Option<(&'static str, u32, String)>,
    language: Option<&'static str>,
    pub count: usize,
    pub summary: String,
}
impl Edition {
    pub fn new(tool: Tool, d: &Draft) -> Self {
        let pages: Vec<_> = d
            .pages
            .iter()
            .filter(|p| tool == Tool::Organize || p.selected)
            .map(|p| (p.index + 1, p.turns.rem_euclid(4)))
            .collect();
        let count = pages.len();
        let summary = match tool {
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
            Tool::Merge => format!("{} PDFs en la lista", d.files.len()),
            Tool::Photos => format!("{} fotos · una por hoja", d.files.len()),
            Tool::Ocr => format!(
                "Idioma: {}",
                match d.lang {
                    "eng" => "Inglés",
                    "spa+eng" => "Español e inglés",
                    _ => "Español",
                }
            ),
            Tool::Compress => "Compresión sin pérdida".into(),
        };
        Self {
            files: d.files.clone(),
            pages,
            images: (tool == Tool::Images)
                .then(|| (d.format, d.dpi, d.folder_name.trim().to_owned())),
            language: (tool == Tool::Ocr).then_some(d.lang),
            count,
            summary,
        }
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
