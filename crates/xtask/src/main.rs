//! Build tasks for AliveID OS.
//!
//!   cargo xtask branding   render branding/*.svg into the PNGs the OS ships
//!                          (app icon, Plymouth boot logo, wordmark, boot-screen preview)

use anyhow::{Context, Result, bail};
use resvg::{tiny_skia, usvg};
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn render(svg: &Path, out: &Path, width: u32) -> Result<()> {
    let mut opt = usvg::Options {
        resources_dir: svg.parent().map(Path::to_path_buf),
        ..Default::default()
    };
    opt.fontdb_mut().load_system_fonts();
    let data = std::fs::read(svg).with_context(|| format!("{} 읽기 실패", svg.display()))?;
    let tree = usvg::Tree::from_data(&data, &opt)?;
    let size = tree.size();
    let scale = width as f32 / size.width();
    let height = (size.height() * scale).round() as u32;
    let mut pixmap = tiny_skia::Pixmap::new(width, height).context("이미지 크기 오류")?;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir)?;
    }
    pixmap.save_png(out)?;
    println!(
        "{} ({width}x{height})",
        out.strip_prefix(root()).unwrap_or(out).display()
    );
    Ok(())
}

fn branding() -> Result<()> {
    let b = root().join("branding");
    let out = b.join("build");
    render(&b.join("logo.svg"), &out.join("aliveid-512.png"), 512)?;
    render(
        &b.join("logo.svg"),
        &out.join("icons/hicolor/256x256/apps/org.aliveid.Settings.png"),
        256,
    )?;
    render(
        &b.join("logo.svg"),
        &out.join("icons/hicolor/64x64/apps/org.aliveid.Settings.png"),
        64,
    )?;
    render(&b.join("wordmark.svg"), &out.join("wordmark.png"), 1200)?;
    // Plymouth: the theme scales nothing itself, so ship the size it draws at
    render(
        &b.join("logo.svg"),
        &b.join("plymouth/aliveid/logo.png"),
        220,
    )?;
    render(
        &b.join("plymouth/aliveid/progress-track.svg"),
        &b.join("plymouth/aliveid/progress-track.png"),
        4,
    )?;
    render(
        &b.join("plymouth/aliveid/progress-fill.svg"),
        &b.join("plymouth/aliveid/progress-fill.png"),
        4,
    )?;
    render(
        &b.join("boot-preview.svg"),
        &out.join("boot-preview.png"),
        1280,
    )?;
    Ok(())
}

fn main() -> Result<()> {
    match std::env::args().nth(1).as_deref() {
        Some("branding") => branding(),
        _ => bail!("사용법: cargo xtask branding"),
    }
}
