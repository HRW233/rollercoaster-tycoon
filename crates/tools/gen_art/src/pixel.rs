//! Hard-edged drawing primitives for the game sprite sheets.
//!
//! The marketing images are allowed to be smooth; every sprite the game shows
//! is snapped to whole pixels and drawn without anti-aliasing, the way a 1999
//! pre-render was cut down to a sprite. The helpers here are the only place the
//! generator talks to the rasteriser, so "no anti-aliasing" is a property of the
//! toolkit rather than a promise at each call site.

use shared::Rgb8;
use tiny_skia::{
    Color, FillRule, LineCap, LineJoin, Paint, Path as SkPath, PathBuilder, Pixmap,
    PremultipliedColorU8, Rect, Stroke, Transform,
};

/// Opaque colour.
pub fn color(c: Rgb8) -> Color {
    Color::from_rgba8(c.r, c.g, c.b, 255)
}

/// Colour with alpha, for glows and foam.
pub fn alpha(c: Rgb8, a: u8) -> Color {
    Color::from_rgba8(c.r, c.g, c.b, a)
}

fn fill_paint(c: Color) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color(c);
    paint.anti_alias = false;
    paint
}

pub fn fill(pix: &mut Pixmap, path: &SkPath, c: Color) {
    pix.fill_path(
        path,
        &fill_paint(c),
        FillRule::Winding,
        Transform::identity(),
        None,
    );
}

pub fn stroke(pix: &mut Pixmap, path: &SkPath, c: Color, width: f32) {
    let stroke = Stroke {
        width,
        line_cap: LineCap::Butt,
        line_join: LineJoin::Miter,
        ..Default::default()
    };
    pix.stroke_path(path, &fill_paint(c), &stroke, Transform::identity(), None);
}

pub fn rect(pix: &mut Pixmap, x: i32, y: i32, w: i32, h: i32, c: Color) {
    if w <= 0 || h <= 0 {
        return;
    }
    let Some(rect) = Rect::from_xywh(x as f32, y as f32, w as f32, h as f32) else {
        return;
    };
    let mut pb = PathBuilder::new();
    pb.push_rect(rect);
    if let Some(path) = pb.finish() {
        fill(pix, &path, c);
    }
}

pub fn poly(pix: &mut Pixmap, points: &[(f32, f32)], c: Color) {
    let mut pb = PathBuilder::new();
    if let Some((x, y)) = points.first() {
        pb.move_to(*x, *y);
    }
    for (x, y) in points.iter().skip(1) {
        pb.line_to(*x, *y);
    }
    pb.close();
    if let Some(path) = pb.finish() {
        fill(pix, &path, c);
    }
}

pub fn oval(pix: &mut Pixmap, cx: f32, cy: f32, rx: f32, ry: f32, c: Color) {
    if rx <= 0.0 || ry <= 0.0 {
        return;
    }
    let Some(rect) = Rect::from_xywh(cx - rx, cy - ry, rx * 2.0, ry * 2.0) else {
        return;
    };
    let mut pb = PathBuilder::new();
    pb.push_oval(rect);
    if let Some(path) = pb.finish() {
        fill(pix, &path, c);
    }
}

pub fn circle(pix: &mut Pixmap, cx: f32, cy: f32, r: f32, c: Color) {
    oval(pix, cx, cy, r, r, c);
}

pub fn line(pix: &mut Pixmap, points: &[(f32, f32)], c: Color, width: f32) {
    let mut pb = PathBuilder::new();
    if let Some((x, y)) = points.first() {
        pb.move_to(*x, *y);
    }
    for (x, y) in points.iter().skip(1) {
        pb.line_to(*x, *y);
    }
    if let Some(path) = pb.finish() {
        stroke(pix, &path, c, width);
    }
}

// ------------------------------------------------------------- direct pixels

fn premul(c: Color) -> Option<PremultipliedColorU8> {
    let c = c.to_color_u8();
    let a = c.alpha() as u32;
    let f = |v: u8| ((v as u32 * a + 127) / 255) as u8;
    PremultipliedColorU8::from_rgba(f(c.red()), f(c.green()), f(c.blue()), a as u8)
}

fn index(pix: &Pixmap, x: i32, y: i32) -> Option<usize> {
    if x < 0 || y < 0 || x >= pix.width() as i32 || y >= pix.height() as i32 {
        return None;
    }
    Some(y as usize * pix.width() as usize + x as usize)
}

/// Set one pixel, replacing whatever is there.
pub fn put(pix: &mut Pixmap, x: i32, y: i32, c: Color) {
    let Some(i) = index(pix, x, y) else {
        return;
    };
    if let Some(px) = premul(c) {
        pix.pixels_mut()[i] = px;
    }
}

/// Composite an opaque-ish colour over one pixel, the way a pixel artist would
/// dab texture onto a base colour.
pub fn blend(pix: &mut Pixmap, x: i32, y: i32, c: Rgb8, a: u8) {
    let Some(i) = index(pix, x, y) else {
        return;
    };
    let dst = pix.pixels()[i];
    let src = a as u32;
    let keep = 255 - src;
    let f = |v: u8, d: u8| ((v as u32 * src + d as u32 * keep) / 255) as u8;
    let out = PremultipliedColorU8::from_rgba(
        f(c.r, dst.red()),
        f(c.g, dst.green()),
        f(c.b, dst.blue()),
        ((src * 255 + dst.alpha() as u32 * keep) / 255) as u8,
    );
    if let Some(px) = out {
        pix.pixels_mut()[i] = px;
    }
}

/// Dabs texture onto an existing solid pixel and leaves the transparent space
/// alone, so a sprite keeps its hard silhouette while gaining an ordered dither.
pub fn tint_at(pix: &mut Pixmap, x: i32, y: i32, c: Rgb8, a: u8) {
    let Some(i) = index(pix, x, y) else {
        return;
    };
    if pix.pixels()[i].alpha() >= 128 {
        blend(pix, x, y, c, a);
    }
}

pub fn hline(pix: &mut Pixmap, x0: i32, x1: i32, y: i32, c: Color) {
    for x in x0.min(x1)..=x0.max(x1) {
        put(pix, x, y, c);
    }
}

pub fn vline(pix: &mut Pixmap, x: i32, y0: i32, y1: i32, c: Color) {
    for y in y0.min(y1)..=y0.max(y1) {
        put(pix, x, y, c);
    }
}

/// The classic ordered-dither matrix, so textures break up into a visible
/// pattern instead of smooth gradients.
pub fn bayer(x: i32, y: i32) -> u8 {
    const MATRIX: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
    MATRIX[(y.rem_euclid(4)) as usize][(x.rem_euclid(4)) as usize]
}

// --------------------------------------------------------------- tile masks

/// Clears everything outside the 2:1 diamond of one ground cell.
///
/// Sampling at pixel centres makes neighbouring tiles agree exactly, so the
/// lawn has no transparent seams where two diamonds meet.
pub fn mask_diamond(pix: &mut Pixmap, ox: i32, oy: i32, hw: f32, hh: f32) {
    let clear = PremultipliedColorU8::from_rgba(0, 0, 0, 0).expect("transparent");
    let w = hw * 2.0;
    let h = hh * 2.0;
    for row in 0..h as i32 {
        let dy = (row as f32 + 0.5 - hh).abs();
        let span = hw * (1.0 - dy / hh);
        for col in 0..w as i32 {
            let dx = (col as f32 + 0.5 - hw).abs();
            if dx > span {
                if let Some(i) = index(pix, ox + col, oy + row) {
                    pix.pixels_mut()[i] = clear;
                }
            }
        }
    }
}

/// Paints the lit top edges and the shaded bottom edges of a masked tile.
pub fn tile_rim(
    pix: &mut Pixmap,
    ox: i32,
    oy: i32,
    hw: f32,
    hh: f32,
    upper: Color,
    lower: Color,
    thickness: i32,
) {
    let width = (hw * 2.0) as i32;
    let height = (hh * 2.0) as i32;
    for row in 0..height {
        let mut lo = None;
        let mut hi = None;
        for col in 0..width {
            if let Some(i) = index(pix, ox + col, oy + row) {
                if pix.pixels()[i].alpha() > 0 {
                    if lo.is_none() {
                        lo = Some(col);
                    }
                    hi = Some(col);
                }
            }
        }
        let (Some(lo), Some(hi)) = (lo, hi) else {
            continue;
        };
        let c = if row < height / 2 { upper } else { lower };
        for k in 0..thickness {
            let l = lo + k;
            let r = hi - k;
            if l <= r {
                put(pix, ox + l, oy + row, c);
                if r != l {
                    put(pix, ox + r, oy + row, c);
                }
            }
        }
    }
}

// -------------------------------------------------------------- sprite ink

/// Draws a 1 px dark silhouette around every opaque pixel of a sprite cell.
///
/// Soft shadows and glows stay outside the silhouette because only solid pixels
/// count, which keeps the outline crisp while still letting a lamp glow past it.
pub fn outline(pix: &mut Pixmap, ox: i32, oy: i32, w: i32, h: i32, c: Color) {
    let mut solid = vec![false; (w * h) as usize];
    for y in 0..h {
        for x in 0..w {
            if let Some(i) = index(pix, ox + x, oy + y) {
                solid[(y * w + x) as usize] = pix.pixels()[i].alpha() >= 200;
            }
        }
    }
    for y in 0..h {
        for x in 0..w {
            if !solid[(y * w + x) as usize] {
                continue;
            }
            for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let nx = x + dx;
                let ny = y + dy;
                if nx < 0 || ny < 0 || nx >= w || ny >= h {
                    continue;
                }
                if !solid[(ny * w + nx) as usize] {
                    put(pix, ox + nx, oy + ny, c);
                }
            }
        }
    }
}

/// A baked contact shadow: a hard core with a dithered fringe.
#[allow(clippy::too_many_arguments)]
pub fn shadow(pix: &mut Pixmap, cx: f32, cy: f32, rx: f32, ry: f32, c: Rgb8, strength: u8) {
    if rx <= 0.0 || ry <= 0.0 {
        return;
    }
    let x0 = (cx - rx).floor() as i32 - 1;
    let x1 = (cx + rx).ceil() as i32 + 1;
    let y0 = (cy - ry).floor() as i32 - 1;
    let y1 = (cy + ry).ceil() as i32 + 1;
    for y in y0..=y1 {
        for x in x0..=x1 {
            let dx = (x as f32 + 0.5 - cx) / rx;
            let dy = (y as f32 + 0.5 - cy) / ry;
            let d = dx * dx + dy * dy;
            if d > 1.0 {
                continue;
            }
            let a = if d < 0.5 {
                strength
            } else if d < 0.8 {
                if bayer(x, y) < 11 {
                    strength.saturating_sub(12)
                } else {
                    0
                }
            } else if bayer(x, y) < 6 {
                strength.saturating_sub(28)
            } else {
                0
            };
            if a > 0 {
                blend(pix, x, y, c, a);
            }
        }
    }
}

// ------------------------------------------------------------------- random

/// Deterministic noise, so regenerating the sheets is byte-identical.
pub struct Rng(u32);

impl Rng {
    pub fn new(seed: u32) -> Self {
        Self(seed | 1)
    }

    fn next_u32(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        self.0
    }

    pub fn next_f32(&mut self) -> f32 {
        ((self.next_u32() >> 8) & 0xffff) as f32 / 65535.0
    }

    pub fn int(&mut self, n: u32) -> u32 {
        if n == 0 {
            0
        } else {
            (self.next_u32() >> 8) % n
        }
    }

    pub fn chance(&mut self, p: f32) -> bool {
        self.next_f32() < p
    }
}
