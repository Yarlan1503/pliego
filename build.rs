//! SVG files are the source of truth. Render at build time for the window and GPU.
use resvg::{tiny_skia, usvg};
use std::{env, fs, path::Path};

fn rasterize(input: &Path, output: &Path, side: u32, straight_alpha: bool) {
    let svg = fs::read(input).unwrap_or_else(|e| panic!("{}: {e}", input.display()));
    let tree = usvg::Tree::from_data(&svg, &usvg::Options::default())
        .unwrap_or_else(|e| panic!("{}: {e}", input.display()));
    let mut pixels = tiny_skia::Pixmap::new(side, side).expect("valid icon dimensions");
    let transform = tiny_skia::Transform::from_scale(
        side as f32 / tree.size().width(),
        side as f32 / tree.size().height(),
    );
    resvg::render(&tree, transform, &mut pixels.as_mut());
    assert!(
        pixels.pixels().iter().any(|px| px.alpha() != 0),
        "empty SVG: {}",
        input.display()
    );
    if straight_alpha {
        // The native viewport API takes straight RGBA; tiny-skia paints premultiplied RGBA.
        let rgba: Vec<_> = pixels
            .pixels()
            .iter()
            .flat_map(|px| {
                let c = px.demultiply();
                [c.red(), c.green(), c.blue(), c.alpha()]
            })
            .collect();
        fs::write(output, rgba).expect("write logo pixels");
    } else {
        // The SVGs are white masks. Keep one byte per pixel so the UI can tint
        // the same artwork for normal, disabled and primary actions.
        let alpha: Vec<_> = pixels.pixels().iter().map(|px| px.alpha()).collect();
        fs::write(output, alpha).expect("write icon opacity mask");
    }
}

fn main() {
    println!("cargo:rerun-if-changed=assets/pliego.svg");
    println!("cargo:rerun-if-changed=assets/icons");
    let dest =
        std::path::PathBuf::from(env::var_os("OUT_DIR").expect("Cargo sets OUT_DIR")).join("svg");
    fs::create_dir_all(&dest).expect("create generated icon directory");
    rasterize(
        Path::new("assets/pliego.svg"),
        &dest.join("pliego.rgba"),
        128,
        true,
    );
    for entry in fs::read_dir("assets/icons").expect("find SVG artwork") {
        let source = entry.expect("read artwork entry").path();
        if source.extension().is_some_and(|ext| ext == "svg") {
            let name = source.file_stem().expect("icon filename without extension");
            rasterize(&source, &dest.join(name).with_extension("alpha"), 96, false);
        }
    }
}
