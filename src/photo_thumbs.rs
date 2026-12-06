//! Only visible photos are requested. One bounded decode at a time; paths, not
//! list positions, own textures so an animated swap never swaps their identity.
use eframe::egui::{self, TextureHandle};
use std::{
    collections::VecDeque,
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver},
};
const SIDE: u32 = 96;
const CAPACITY: usize = 64;
fn decode(path: &Path) -> Option<egui::ColorImage> {
    let thumb = crate::engine::photo_preview(path, SIDE).ok()?;
    Some(egui::ColorImage::from_rgba_unmultiplied(
        [thumb.width, thumb.height],
        &thumb.rgba,
    ))
}
#[derive(Default)]
pub(super) struct Cache {
    entries: VecDeque<(PathBuf, Option<TextureHandle>)>,
    pending: Option<Pending>,
}
struct Pending {
    path: PathBuf,
    image: Receiver<Option<egui::ColorImage>>,
    discard: bool,
}
impl Cache {
    /// An explicit choice may refer to a replacement with the same filename.
    pub fn invalidate(&mut self, paths: &[PathBuf]) {
        self.entries.retain(|(path, _)| !paths.contains(path));
        if let Some(pending) = &mut self.pending
            && paths.contains(&pending.path)
        {
            // Let the old worker finish rather than decoding two large images at once.
            pending.discard = true;
        }
    }

    fn collect(&mut self, ctx: &egui::Context) {
        let Some(pending) = &self.pending else { return };
        let result = match pending.image.try_recv() {
            Ok(image) => image,
            Err(mpsc::TryRecvError::Disconnected) => None,
            Err(mpsc::TryRecvError::Empty) => return,
        };
        let pending = self.pending.take().unwrap();
        if !pending.discard {
            let texture = result.map(|image| ctx.load_texture("foto", image, Default::default()));
            self.entries.push_back((pending.path, texture));
            if self.entries.len() > CAPACITY {
                self.entries.pop_front();
            }
            ctx.request_repaint();
        }
    }

    pub fn get(&mut self, ctx: &egui::Context, path: &Path) -> Option<&TextureHandle> {
        self.collect(ctx);
        if let Some(i) = self.entries.iter().position(|(p, _)| p == path) {
            let entry = self.entries.remove(i).unwrap();
            self.entries.push_back(entry);
            return self.entries.back()?.1.as_ref();
        }
        if self.pending.is_none() {
            let key = path.to_path_buf();
            let (tx, rx) = mpsc::channel();
            self.pending = Some(Pending {
                path: key.clone(),
                image: rx,
                discard: false,
            });
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let result = std::panic::catch_unwind(|| decode(&key)).unwrap_or(None);
                let _ = tx.send(result);
                ctx.request_repaint();
            });
        }
        None
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn thumbnail_is_bounded_and_uses_real_pixels() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("red.png");
        image::RgbImage::from_pixel(240, 120, image::Rgb([245, 7, 13]))
            .save(&path)
            .unwrap();
        let thumb = decode(&path).unwrap();
        assert_eq!(thumb.size, [96, 48]);
        assert_eq!(thumb.pixels[0], egui::Color32::from_rgb(245, 7, 13));
        assert!(decode(&dir.path().join("missing")).is_none());
    }

    #[test]
    fn choosing_a_path_again_forgets_cached_and_in_flight_thumbnails() {
        let ctx = egui::Context::default();
        let path = PathBuf::from("foto.jpg");
        let (tx, image) = mpsc::channel();
        let mut cache = Cache {
            entries: [(path.clone(), None), ("otra.jpg".into(), None)].into(),
            pending: Some(Pending {
                path: path.clone(),
                image,
                discard: false,
            }),
        };
        cache.invalidate(&[path]);
        cache.collect(&ctx);
        assert!(cache.pending.is_some());
        tx.send(None).unwrap();
        cache.collect(&ctx);
        assert!(cache.pending.is_none());
        assert_eq!(cache.entries.len(), 1);
        assert_eq!(cache.entries[0].0, Path::new("otra.jpg"));
    }
}
