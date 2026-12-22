//! Renders the app's icon as the `.iconset` folder macOS's `iconutil` turns
//! into an `.icns`, for `scripts/macos-app.sh`. A Mac has no SVG renderer of
//! its own to call, and the app already links this one.
//!
//! Usage: app_icon DIR.iconset

use std::path::Path;

use anyhow::Context;
use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{Options, Tree};

/// The SVG's rounded square is 62 of its 64 units wide. macOS draws every
/// icon's square 824 px wide on a 1024 px canvas, so one that filled its
/// canvas would look too big in the Dock.
const SQUARE: f32 = 62.0;
const SHARE: f32 = 824.0 / 1024.0;

/// Points, each also drawn at 2x.
const SIZES: [u32; 5] = [16, 32, 128, 256, 512];

fn render(tree: &Tree, pixels: u32) -> anyhow::Result<Pixmap> {
    let mut pixmap = Pixmap::new(pixels, pixels).context("no pixmap")?;
    let canvas = pixels as f32;
    let scale = canvas * SHARE / SQUARE;
    let left = (canvas - tree.size().width() * scale) / 2.0;
    let top = (canvas - tree.size().height() * scale) / 2.0;
    let place = Transform::from_row(scale, 0.0, 0.0, scale, left, top);
    resvg::render(tree, place, &mut pixmap.as_mut());
    Ok(pixmap)
}

fn main() -> anyhow::Result<()> {
    let dir = std::env::args_os()
        .nth(1)
        .context("usage: app_icon DIR.iconset")?;
    let dir = Path::new(&dir);
    std::fs::create_dir(dir).with_context(|| format!("can't make {}", dir.display()))?;
    let svg = include_bytes!("../assets/wineo-gui.svg");
    let tree = Tree::from_data(svg, &Options::default())?;
    for points in SIZES {
        for (pixels, suffix) in [(points, ""), (points * 2, "@2x")] {
            let file = dir.join(format!("icon_{points}x{points}{suffix}.png"));
            let png = render(&tree, pixels)?.encode_png()?;
            std::fs::write(&file, png)
                .with_context(|| format!("can't write {}", file.display()))?;
        }
    }
    Ok(())
}
