//! Build tasks for AliveID OS.
//!
//!   cargo xtask branding   render branding/*.svg into the PNGs the OS ships:
//!                          app icons, Plymouth boot logo, GRUB theme (+ fonts), previews

use anyhow::{Context, Result, bail, ensure};
use resvg::{tiny_skia, usvg};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Korean-capable font converted for GRUB (OFL). Package: fonts-nanum.
const GRUB_FONT: &str = "/usr/share/fonts/truetype/nanum/NanumSquare_acR.ttf";
const GRUB_FONT_NAME: &str = "AliveID Sans";
/// ASCII, Latin-1, punctuation, arrows, Hangul jamo and all Hangul syllables
/// (GRUB's own Korean messages and the theme's hint line).
const GRUB_FONT_RANGES: &str =
    "0x20-0x7E,0xA0-0xFF,0x2010-0x2027,0x2190-0x2193,0x3131-0x318E,0xAC00-0xD7A3";
/// Selection highlight colour in the GRUB menu.
const GRUB_SELECT: &str = "#1C2436";
const SLICE: u32 = 14;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn show(out: &Path, w: u32, h: u32) {
    println!(
        "{} ({w}x{h})",
        out.strip_prefix(root()).unwrap_or(out).display()
    );
}

fn render_data(data: &[u8], resources: Option<&Path>, out: &Path, width: u32) -> Result<()> {
    let mut opt = usvg::Options {
        resources_dir: resources.map(Path::to_path_buf),
        ..Default::default()
    };
    opt.fontdb_mut().load_system_fonts();
    let tree = usvg::Tree::from_data(data, &opt)?;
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
    show(out, width, height);
    Ok(())
}

fn render(svg: &Path, out: &Path, width: u32) -> Result<()> {
    let data = std::fs::read(svg).with_context(|| format!("{} 읽기 실패", svg.display()))?;
    render_data(&data, svg.parent(), out, width)
}

/// GRUB 9-slice selection box with rounded corners: select_{nw,n,ne,w,c,e,sw,s,se}.png
fn grub_selection(dir: &Path) -> Result<()> {
    let s = SLICE;
    let corner = |rot: u32| {
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{s}" height="{s}"><g transform="rotate({rot} {h} {h})"><path d="M{s} 0 A{s} {s} 0 0 0 0 {s} L{s} {s} Z" fill="{GRUB_SELECT}"/></g></svg>"#,
            h = s as f32 / 2.0
        )
    };
    let fill = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{s}" height="{s}"><rect width="{s}" height="{s}" fill="{GRUB_SELECT}"/></svg>"#
    );
    for (name, svg) in [
        ("nw", corner(0)),
        ("ne", corner(90)),
        ("se", corner(180)),
        ("sw", corner(270)),
        ("n", fill.clone()),
        ("s", fill.clone()),
        ("w", fill.clone()),
        ("e", fill.clone()),
        ("c", fill.clone()),
    ] {
        render_data(
            svg.as_bytes(),
            None,
            &dir.join(format!("select_{name}.png")),
            s,
        )?;
    }
    Ok(())
}

fn grub_font(dir: &Path, size: u32) -> Result<()> {
    ensure!(
        Path::new(GRUB_FONT).exists(),
        "{GRUB_FONT}가 없어요: sudo apt install fonts-nanum"
    );
    let out = dir.join(format!("aliveid-sans-{size}.pf2"));
    let status = Command::new("grub-mkfont")
        .args([
            "-n",
            GRUB_FONT_NAME,
            "-s",
            &size.to_string(),
            "-r",
            GRUB_FONT_RANGES,
            "-o",
        ])
        .arg(&out)
        .arg(GRUB_FONT)
        .status()
        .context("grub-mkfont 실행 실패 (grub-common 패키지)")?;
    ensure!(status.success(), "grub-mkfont 실패");
    println!(
        "{} ({GRUB_FONT_NAME} {size}, {} KB)",
        out.strip_prefix(root()).unwrap_or(&out).display(),
        std::fs::metadata(&out)?.len() / 1024
    );
    Ok(())
}

fn grub(b: &Path, out: &Path) -> Result<()> {
    let src = b.join("grub");
    let theme = out.join("grub/aliveid");
    std::fs::create_dir_all(&theme)?;
    std::fs::copy(src.join("aliveid/theme.txt"), theme.join("theme.txt"))?;
    render(
        &src.join("background.svg"),
        &theme.join("background.png"),
        2560,
    )?;
    render(&b.join("logo.svg"), &theme.join("icons/aliveid.png"), 40)?;
    grub_selection(&theme)?;
    grub_font(&theme, 24)?;
    grub_font(&theme, 32)?;
    render(
        &src.join("preview.svg"),
        &out.join("grub-preview.png"),
        1280,
    )?;
    Ok(())
}

fn branding() -> Result<()> {
    let b = root().join("branding");
    let out = b.join("build");
    render(&b.join("logo.svg"), &out.join("aliveid-512.png"), 512)?;
    for size in [256, 64] {
        render(
            &b.join("logo.svg"),
            &out.join(format!(
                "icons/hicolor/{size}x{size}/apps/org.aliveid.Settings.png"
            )),
            size,
        )?;
    }
    render(&b.join("wordmark.svg"), &out.join("wordmark.png"), 1200)?;
    // Plymouth: the theme scales nothing itself, so ship the size it draws at
    let ply = b.join("plymouth/aliveid");
    render(&b.join("logo.svg"), &ply.join("logo.png"), 220)?;
    render(
        &ply.join("progress-track.svg"),
        &ply.join("progress-track.png"),
        4,
    )?;
    render(
        &ply.join("progress-fill.svg"),
        &ply.join("progress-fill.png"),
        4,
    )?;
    render(
        &b.join("boot-preview.svg"),
        &out.join("boot-preview.png"),
        1280,
    )?;
    grub(&b, &out)
}

fn main() -> Result<()> {
    match std::env::args().nth(1).as_deref() {
        Some("branding") => branding(),
        _ => bail!("사용법: cargo xtask branding"),
    }
}
