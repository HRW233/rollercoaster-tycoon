//! Procedural art generator.
//!
//! Every pixel the game ships is produced by this binary: the isometric tile
//! sheet, the object sheet, the guest/staff sheet, the app icons, the favicon,
//! the SVG mark and the 1200x630 social card. Nothing is copied from anywhere.
//!
//! The three in-game sheets live in `game_art` and are drawn with hard pixel
//! edges; the marketing images below stay smooth, because they are not sprites.
//!
//! Run with `cargo run -p gen_art`. Output lands in `crates/game/assets/art`
//! and `crates/game/static`; both are committed so a plain `cargo run` or a
//! Trunk build works without regenerating art first.

mod game_art;
mod pixel;

use std::fs;
use std::path::{Path, PathBuf};

use shared::*;
use tiny_skia::{
    Color, FillRule, LineCap, LineJoin, Paint, Path as SkPath, PathBuilder, Pixmap, Rect, Stroke,
    Transform,
};

const OUT_ART: &str = "crates/game/assets/art";
const OUT_STATIC: &str = "crates/game/static";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let art = root.join(OUT_ART);
    let stat = root.join(OUT_STATIC);
    fs::create_dir_all(&art)?;
    fs::create_dir_all(&stat)?;

    write_png(&game_art::ground_sheet(), &art.join("ground.png"))?;
    write_png(&game_art::object_sheet(), &art.join("objects.png"))?;
    write_png(&game_art::people_sheet(), &art.join("people.png"))?;

    for size in [32u32, 180, 192, 512] {
        write_png(&icon(size, false), &stat.join(format!("icon-{size}.png")))?;
    }
    write_png(&icon(512, true), &stat.join("maskable-512.png"))?;
    write_png(&og_image(), &stat.join("og.png"))?;
    write_ico(&icon(48, false), &stat.join("favicon.ico"))?;
    fs::write(stat.join("icon.svg"), ICON_SVG)?;

    println!(
        "gen_art: wrote 3 sprite sheets to {} and the icon set to {}",
        art.display(),
        stat.display()
    );
    Ok(())
}

// ------------------------------------------------------- smooth icon helpers

fn pixmap(w: u32, h: u32) -> Pixmap {
    Pixmap::new(w, h).expect("nonzero pixmap")
}

fn rgb(c: Rgb8) -> Color {
    Color::from_rgba8(c.r, c.g, c.b, 255)
}

fn rgba(c: Rgb8, a: u8) -> Color {
    Color::from_rgba8(c.r, c.g, c.b, a)
}

fn fill(pix: &mut Pixmap, path: &SkPath, color: Color) {
    let mut paint = Paint::default();
    paint.set_color(color);
    paint.anti_alias = true;
    pix.fill_path(path, &paint, FillRule::Winding, Transform::identity(), None);
}

fn stroke(pix: &mut Pixmap, path: &SkPath, color: Color, width: f32) {
    let mut paint = Paint::default();
    paint.set_color(color);
    paint.anti_alias = true;
    let stroke = Stroke {
        width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Default::default()
    };
    pix.stroke_path(path, &paint, &stroke, Transform::identity(), None);
}

fn line(points: &[(f32, f32)]) -> SkPath {
    let mut pb = PathBuilder::new();
    if let Some((x, y)) = points.first() {
        pb.move_to(*x, *y);
    }
    for (x, y) in points.iter().skip(1) {
        pb.line_to(*x, *y);
    }
    pb.finish().expect("line path")
}

fn oval(pix: &mut Pixmap, cx: f32, cy: f32, rx: f32, ry: f32, color: Color) {
    let Some(rect) = Rect::from_xywh(cx - rx, cy - ry, rx * 2.0, ry * 2.0) else {
        return;
    };
    let mut pb = PathBuilder::new();
    pb.push_oval(rect);
    if let Some(path) = pb.finish() {
        fill(pix, &path, color);
    }
}

fn circle(pix: &mut Pixmap, cx: f32, cy: f32, r: f32, color: Color) {
    oval(pix, cx, cy, r, r, color);
}

fn rect(pix: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, color: Color) {
    let Some(rect) = Rect::from_xywh(x, y, w, h) else {
        return;
    };
    let mut pb = PathBuilder::new();
    pb.push_rect(rect);
    if let Some(path) = pb.finish() {
        fill(pix, &path, color);
    }
}

fn write_png(pix: &Pixmap, path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let bytes = pix.encode_png()?;
    fs::write(path, bytes)?;
    Ok(())
}

// --------------------------------------------------------------------- icons

fn icon(size: u32, maskable: bool) -> Pixmap {
    let mut pix = pixmap(size, size);
    let s = size as f32;
    let c = s / 2.0;
    let padding = if maskable { 0.28 } else { 0.1 };
    let r = s / 2.0;

    // Warm badge background, full bleed so maskable variants are safe.
    circle(&mut pix, c, c, r, rgb(Rgb8::hex(0xFFD9A0)));
    circle(
        &mut pix,
        c,
        c + s * 0.12,
        r * 0.95,
        rgba(Rgb8::hex(0x7FC6E8), 60),
    );
    // Rolling green hill.
    let mut pb = PathBuilder::new();
    pb.move_to(0.0, s);
    pb.line_to(0.0, c + s * 0.22);
    pb.quad_to(c, c + s * 0.02, s, c + s * 0.22);
    pb.line_to(s, s);
    pb.close();
    if let Some(path) = pb.finish() {
        fill(&mut pix, &path, rgb(GRASS));
    }

    // Ferris wheel glyph.
    let wheel_r = s * (0.5 - padding) * 0.72;
    let wy = c - s * 0.06;
    stroke(
        &mut pix,
        &line(&[
            (c - wheel_r * 0.5, s * 0.94),
            (c, wy),
            (c + wheel_r * 0.5, s * 0.94),
        ]),
        rgb(Rgb8::hex(0x6C7A89)),
        s * 0.035,
    );
    let rim = {
        let mut p = PathBuilder::new();
        for i in 0..=48 {
            let a = i as f32 / 48.0 * std::f32::consts::TAU;
            let (sin, cos) = a.sin_cos();
            let (x, y) = (c + cos * wheel_r, wy + sin * wheel_r);
            if i == 0 {
                p.move_to(x, y);
            } else {
                p.line_to(x, y);
            }
        }
        p.finish()
    };
    if let Some(path) = rim {
        stroke(&mut pix, &path, rgb(WHITE), s * 0.035);
    }
    for i in 0..8 {
        let a = i as f32 * std::f32::consts::TAU / 8.0;
        let (sin, cos) = a.sin_cos();
        let (x, y) = (c + cos * wheel_r, wy + sin * wheel_r);
        stroke(
            &mut pix,
            &line(&[(c, wy), (x, y)]),
            rgba(WHITE, 220),
            s * 0.016,
        );
        circle(&mut pix, x, y, s * 0.038, rgb(Rgb8::hex(0xE0574B)));
    }
    circle(&mut pix, c, wy, s * 0.05, rgb(Rgb8::hex(0x8E5AC8)));
    // Coaster hill in front.
    stroke(
        &mut pix,
        &line(&[
            (s * 0.04, s * 0.82),
            (s * 0.24, s * 0.66),
            (s * 0.42, s * 0.80),
            (s * 0.62, s * 0.62),
            (s * 0.96, s * 0.80),
        ]),
        rgb(Rgb8::hex(0x9B6B4A)),
        s * 0.026,
    );
    pix
}

fn og_image() -> Pixmap {
    let w = 1200u32;
    let h = 630u32;
    let mut pix = pixmap(w, h);
    // Sunset sky, banded for a screen-print look.
    let bands = 48;
    for i in 0..bands {
        let t = i as f32 / (bands - 1) as f32;
        let c = SKY_TOP.lerp(SKY_BOTTOM, t);
        let y = i as f32 * h as f32 / bands as f32;
        rect(
            &mut pix,
            0.0,
            y,
            w as f32,
            h as f32 / bands as f32 + 1.0,
            rgb(c),
        );
    }
    // Sun.
    circle(&mut pix, 880.0, 210.0, 96.0, rgba(WHITE, 190));
    circle(&mut pix, 880.0, 210.0, 64.0, rgb(Rgb8::hex(0xFFE9A8)));
    // Hills.
    let mut pb = PathBuilder::new();
    pb.move_to(0.0, 630.0);
    pb.line_to(0.0, 470.0);
    pb.quad_to(300.0, 380.0, 620.0, 470.0);
    pb.quad_to(940.0, 560.0, 1200.0, 450.0);
    pb.line_to(1200.0, 630.0);
    pb.close();
    if let Some(path) = pb.finish() {
        fill(&mut pix, &path, rgb(GRASS_DARK));
    }
    let mut pb = PathBuilder::new();
    pb.move_to(0.0, 630.0);
    pb.line_to(0.0, 540.0);
    pb.quad_to(380.0, 470.0, 700.0, 560.0);
    pb.quad_to(980.0, 630.0, 1200.0, 540.0);
    pb.line_to(1200.0, 630.0);
    pb.close();
    if let Some(path) = pb.finish() {
        fill(&mut pix, &path, rgb(GRASS));
    }
    // Ferris wheel.
    let (cx, cy, r) = (880.0f32, 300.0f32, 190.0f32);
    stroke(
        &mut pix,
        &line(&[(cx - 120.0, 600.0), (cx, cy), (cx + 120.0, 600.0)]),
        rgb(Rgb8::hex(0x55606E)),
        14.0,
    );
    let rim = {
        let mut p = PathBuilder::new();
        for i in 0..=64 {
            let a = i as f32 / 64.0 * std::f32::consts::TAU;
            let (sin, cos) = a.sin_cos();
            let (x, y) = (cx + cos * r, cy + sin * r);
            if i == 0 {
                p.move_to(x, y);
            } else {
                p.line_to(x, y);
            }
        }
        p.finish()
    };
    if let Some(path) = rim {
        stroke(&mut pix, &path, rgb(WHITE), 10.0);
    }
    for i in 0..12 {
        let a = i as f32 * std::f32::consts::TAU / 12.0;
        let (sin, cos) = a.sin_cos();
        let (x, y) = (cx + cos * r, cy + sin * r);
        stroke(&mut pix, &line(&[(cx, cy), (x, y)]), rgba(WHITE, 200), 4.0);
        rect(
            &mut pix,
            x - 14.0,
            y - 4.0,
            28.0,
            22.0,
            rgb([
                Rgb8::hex(0xE0574B),
                Rgb8::hex(0x3A7BD5),
                Rgb8::hex(0xF2B33D),
                Rgb8::hex(0x8E5AC8),
            ][i % 4]),
        );
    }
    circle(&mut pix, cx, cy, 16.0, rgb(Rgb8::hex(0x8E5AC8)));
    // Coaster track.
    stroke(
        &mut pix,
        &line(&[
            (30.0, 560.0),
            (170.0, 470.0),
            (300.0, 560.0),
            (440.0, 430.0),
            (600.0, 560.0),
            (720.0, 500.0),
        ]),
        rgb(Rgb8::hex(0x9B6B4A)),
        12.0,
    );
    stroke(
        &mut pix,
        &line(&[
            (30.0, 566.0),
            (170.0, 476.0),
            (300.0, 566.0),
            (440.0, 436.0),
            (600.0, 566.0),
            (720.0, 506.0),
        ]),
        rgb(Rgb8::hex(0xD8B65A)),
        5.0,
    );
    // Trees.
    for (tx, ty, s) in [
        (90.0, 580.0, 34.0),
        (250.0, 600.0, 26.0),
        (1080.0, 585.0, 30.0),
        (1160.0, 600.0, 22.0),
    ] {
        rect(
            &mut pix,
            tx - 5.0,
            ty - s,
            10.0,
            s,
            rgb(Rgb8::hex(0x7A5230)),
        );
        circle(
            &mut pix,
            tx,
            ty - s - 6.0,
            s * 0.9,
            rgb(Rgb8::hex(0x2F7D32)),
        );
    }
    // Brand badge (text-free, so it renders identically everywhere).
    rect(&mut pix, 56.0, 56.0, 12.0, 84.0, rgb(ACCENT));
    rect(&mut pix, 82.0, 56.0, 220.0, 12.0, rgba(WHITE, 235));
    rect(&mut pix, 82.0, 80.0, 160.0, 10.0, rgba(WHITE, 190));
    rect(&mut pix, 82.0, 102.0, 120.0, 10.0, rgba(WHITE, 140));
    pix
}

/// ICO container with a single PNG payload - the format every browser and
/// desktop shell accepts, written by hand so the generator needs no encoder.
fn write_ico(pix: &Pixmap, path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let png = pix.encode_png()?;
    let (w, h) = (pix.width() as u8, pix.height() as u8);
    let mut out = Vec::with_capacity(png.len() + 22);
    out.extend_from_slice(&[0, 0, 1, 0, 1, 0]); // reserved, type = icon, count = 1
    out.extend_from_slice(&[w, h, 0, 0]); // dimensions, palette, reserved
    out.extend_from_slice(&1u16.to_le_bytes()); // colour planes
    out.extend_from_slice(&32u16.to_le_bytes()); // bits per pixel
    out.extend_from_slice(&(png.len() as u32).to_le_bytes());
    out.extend_from_slice(&22u32.to_le_bytes()); // payload offset
    out.extend_from_slice(&png);
    fs::write(path, out)?;
    Ok(())
}

const ICON_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512" width="512" height="512">
  <title>Rollercoaster Tycoon</title>
  <circle cx="256" cy="256" r="256" fill="#FFD9A0"/>
  <circle cx="256" cy="318" r="243" fill="#7FC6E8" opacity="0.35"/>
  <path d="M0 512 L0 360 Q256 250 512 360 L512 512 Z" fill="#6DBE45"/>
  <path d="M118 480 L256 248 L394 480" fill="none" stroke="#6C7A89" stroke-width="18" stroke-linecap="round"/>
  <circle cx="256" cy="248" r="132" fill="none" stroke="#FFFFFF" stroke-width="18"/>
  <g stroke="#FFFFFF" stroke-width="8" opacity="0.9">
    <line x1="256" y1="248" x2="256" y2="116"/>
    <line x1="256" y1="248" x2="349" y2="155"/>
    <line x1="256" y1="248" x2="388" y2="248"/>
    <line x1="256" y1="248" x2="349" y2="341"/>
    <line x1="256" y1="248" x2="256" y2="380"/>
    <line x1="256" y1="248" x2="163" y2="341"/>
    <line x1="256" y1="248" x2="124" y2="248"/>
    <line x1="256" y1="248" x2="163" y2="155"/>
  </g>
  <g fill="#E0574B">
    <circle cx="256" cy="116" r="19"/><circle cx="349" cy="155" r="19"/>
    <circle cx="388" cy="248" r="19"/><circle cx="349" cy="341" r="19"/>
    <circle cx="256" cy="380" r="19"/><circle cx="163" cy="341" r="19"/>
    <circle cx="124" cy="248" r="19"/><circle cx="163" cy="155" r="19"/>
  </g>
  <circle cx="256" cy="248" r="26" fill="#8E5AC8"/>
  <path d="M20 420 L120 338 L210 410 L318 316 L470 410" fill="none" stroke="#9B6B4A" stroke-width="14" stroke-linecap="round"/>
</svg>
"##;
