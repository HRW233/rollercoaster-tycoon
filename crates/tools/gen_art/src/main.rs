//! Procedural art generator.
//!
//! Every pixel the game ships is produced by this binary: the isometric tile
//! sheet, the object sheet, the guest/staff sheet, the app icons, the favicon,
//! the SVG mark and the 1200x630 social card. Nothing is copied from anywhere.
//!
//! Run with `cargo run -p gen_art`. Output lands in `crates/game/assets/art`
//! and `crates/game/static`; both are committed so a plain `cargo run` or a
//! Trunk build works without regenerating art first.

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

    write_png(&ground_sheet(), &art.join("ground.png"))?;
    write_png(&object_sheet(), &art.join("objects.png"))?;
    write_png(&people_sheet(), &art.join("people.png"))?;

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

// ------------------------------------------------------------------- helpers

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

fn poly_path(points: &[(f32, f32)]) -> SkPath {
    let mut pb = PathBuilder::new();
    if let Some((x, y)) = points.first() {
        pb.move_to(*x, *y);
    }
    for (x, y) in points.iter().skip(1) {
        pb.line_to(*x, *y);
    }
    pb.close();
    pb.finish().expect("closed path")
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

/// Filled polygon, the shape primitive every object is built from.
fn poly(pix: &mut Pixmap, points: &[(f32, f32)], color: Color) {
    fill(pix, &poly_path(points), color);
}

fn diamond(cx: f32, cy: f32, hw: f32, hh: f32) -> SkPath {
    poly_path(&[(cx, cy - hh), (cx + hw, cy), (cx, cy + hh), (cx - hw, cy)])
}

fn write_png(pix: &Pixmap, path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let bytes = pix.encode_png()?;
    fs::write(path, bytes)?;
    Ok(())
}

/// A tiny deterministic noise source, so regenerating art is byte-identical.
struct Noise(u32);

impl Noise {
    fn new(seed: u32) -> Self {
        Self(seed)
    }
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        ((self.0 >> 8) & 0xffff) as f32 / 65535.0
    }
}

// -------------------------------------------------------------------- ground

fn ground_sheet() -> Pixmap {
    let mut pix = pixmap(GROUND_COLS * TILE_W, TILE_H);
    let order = [
        GroundSprite::GrassA,
        GroundSprite::GrassB,
        GroundSprite::GrassC,
        GroundSprite::Path,
        GroundSprite::PathCorner,
        GroundSprite::PathEnd,
        GroundSprite::Queue,
        GroundSprite::Water,
    ];
    for (i, sprite) in order.iter().enumerate() {
        let ox = i as f32 * TILE_W as f32;
        draw_ground(&mut pix, ox, *sprite, i as u32);
    }
    pix
}

fn draw_ground(pix: &mut Pixmap, ox: f32, sprite: GroundSprite, seed: u32) {
    let cx = ox + TILE_W as f32 / 2.0;
    let cy = TILE_H as f32 / 2.0;
    let hw = TILE_W as f32 / 2.0;
    let hh = TILE_H as f32 / 2.0;

    let (base, _dark) = match sprite {
        GroundSprite::GrassA => (GRASS, GRASS_DARK),
        GroundSprite::GrassB => (GRASS.lerp(GRASS_DARK, 0.12), GRASS_DARK),
        GroundSprite::GrassC => (GRASS.lerp(WHITE, 0.05), GRASS_DARK),
        GroundSprite::Path | GroundSprite::PathCorner | GroundSprite::PathEnd => (PATH, PATH_DARK),
        GroundSprite::Queue => (PATH.lerp(PANEL, 0.25), PATH_DARK),
        GroundSprite::Water => (WATER, WATER_DARK),
    };
    fill(pix, &diamond(cx, cy, hw, hh), rgb(base));

    match sprite {
        GroundSprite::Water => {
            let mut noise = Noise::new(seed + 9);
            for wave in 0..4 {
                let y = cy - 8.0 + wave as f32 * 4.5;
                let x = cx - 14.0 + noise.next() * 6.0;
                stroke(
                    pix,
                    &line(&[(x, y), (x + 8.0, y + 1.0), (x + 16.0, y)]),
                    rgba(WHITE, 90),
                    1.2,
                );
            }
        }
        GroundSprite::Path | GroundSprite::PathCorner | GroundSprite::PathEnd => {
            // Cobble texture plus a darker rim on the two lower edges.
            let mut noise = Noise::new(seed + 31);
            for _ in 0..9 {
                let x = cx - hw * 0.62 + noise.next() * hw * 1.24;
                let spread = (1.0 - ((x - cx).abs() / hw)) * hh;
                let y = cy - spread * 0.55 + noise.next() * spread * 1.1;
                circle(pix, x, y, 0.9, rgba(PATH_DARK, 70));
            }
            stroke(
                pix,
                &line(&[(cx - hw, cy), (cx, cy + hh), (cx + hw, cy)]),
                rgba(PATH_DARK, 150),
                1.5,
            );
        }
        GroundSprite::Queue => {
            // Rope-and-post queue border.
            stroke(
                pix,
                &line(&[(cx - hw, cy), (cx, cy + hh), (cx + hw, cy)]),
                rgba(INK_SOFT, 120),
                1.5,
            );
            for t in [-0.55f32, 0.0, 0.55] {
                let x = cx + t * hw;
                let y = cy + (1.0 - t.abs()) * hh * 0.5;
                circle(pix, x, y, 2.0, rgb(INK_SOFT));
            }
        }
        _ => {
            // Grass: a few blades and the odd flower.
            let mut noise = Noise::new(seed + 17);
            for _ in 0..10 {
                let x = cx - hw * 0.6 + noise.next() * hw * 1.2;
                let spread = (1.0 - ((x - cx).abs() / hw)) * hh;
                let y = cy - spread * 0.5 + noise.next() * spread;
                stroke(
                    pix,
                    &line(&[(x, y), (x - 1.0, y - 2.5)]),
                    rgba(GRASS_DARK, 150),
                    1.0,
                );
            }
            if matches!(sprite, GroundSprite::GrassC) {
                circle(pix, cx + 7.0, cy - 2.0, 1.6, rgb(Rgb8::hex(0xF2E27A)));
                circle(pix, cx - 9.0, cy + 1.5, 1.6, rgb(Rgb8::hex(0xF2E27A)));
            }
        }
    }

    // Crisp top-left highlight on every tile keeps the grid readable.
    stroke(
        pix,
        &line(&[(cx - hw, cy), (cx, cy - hh), (cx + hw, cy)]),
        rgba(WHITE, 40),
        1.0,
    );
}

// ------------------------------------------------------------------- objects

fn object_sheet() -> Pixmap {
    let cells: u32 = 24;
    let rows = cells.div_ceil(OBJECT_COLS);
    let mut pix = pixmap(OBJECT_COLS * OBJECT_CELL, rows * OBJECT_CELL);
    let order = [
        ObjectSprite::Tree,
        ObjectSprite::Bench,
        ObjectSprite::Bin,
        ObjectSprite::Lamp,
        ObjectSprite::CarouselBase,
        ObjectSprite::CarouselCanopy,
        ObjectSprite::ShipBase,
        ObjectSprite::ShipArm,
        ObjectSprite::ShipBoat,
        ObjectSprite::WheelBase,
        ObjectSprite::WheelSpoke,
        ObjectSprite::WheelPod,
        ObjectSprite::FlumeChute,
        ObjectSprite::FlumeBoat,
        ObjectSprite::TrackStraight,
        ObjectSprite::TrackTurn,
        ObjectSprite::TrackLift,
        ObjectSprite::CoasterCar,
        ObjectSprite::StallBurger,
        ObjectSprite::StallDrinks,
        ObjectSprite::StallBalloon,
        ObjectSprite::StallRestroom,
        ObjectSprite::EntranceSign,
        ObjectSprite::ExitSign,
    ];
    for sprite in order {
        let Some(index) = object_index(sprite) else {
            continue;
        };
        let ox = (index % OBJECT_COLS) as f32 * OBJECT_CELL as f32;
        let oy = (index / OBJECT_COLS) as f32 * OBJECT_CELL as f32;
        draw_object(&mut pix, ox, oy, sprite);
    }
    pix
}

fn draw_object(pix: &mut Pixmap, ox: f32, oy: f32, sprite: ObjectSprite) {
    let cell = OBJECT_CELL as f32;
    let cx = ox + cell / 2.0;
    let base = oy + cell - 10.0;

    match sprite {
        ObjectSprite::Tree => {
            rect(
                pix,
                cx - 3.0,
                base - 16.0,
                6.0,
                16.0,
                rgb(Rgb8::hex(0x7A5230)),
            );
            circle(pix, cx, base - 30.0, 15.0, rgb(Rgb8::hex(0x2F7D32)));
            circle(pix, cx - 8.0, base - 22.0, 10.0, rgb(Rgb8::hex(0x3E9142)));
            circle(pix, cx + 8.0, base - 22.0, 10.0, rgb(Rgb8::hex(0x357F39)));
            circle(pix, cx - 3.0, base - 33.0, 7.0, rgb(Rgb8::hex(0x57A336)));
        }
        ObjectSprite::Bench => {
            for i in 0..3 {
                rect(
                    pix,
                    cx - 16.0,
                    base - 12.0 + i as f32 * 3.0,
                    32.0,
                    2.4,
                    rgb(Rgb8::hex(0xA9713C)),
                );
            }
            rect(pix, cx - 14.0, base - 5.0, 3.0, 5.0, rgb(INK_SOFT));
            rect(pix, cx + 11.0, base - 5.0, 3.0, 5.0, rgb(INK_SOFT));
        }
        ObjectSprite::Bin => {
            rect(
                pix,
                cx - 7.0,
                base - 18.0,
                14.0,
                18.0,
                rgb(Rgb8::hex(0x2F6B4F)),
            );
            rect(
                pix,
                cx - 8.0,
                base - 20.0,
                16.0,
                4.0,
                rgb(Rgb8::hex(0x245640)),
            );
            rect(pix, cx - 7.0, base - 12.0, 14.0, 2.0, rgba(WHITE, 40));
        }
        ObjectSprite::Lamp => {
            rect(pix, cx - 2.0, base - 30.0, 4.0, 30.0, rgb(INK_SOFT));
            circle(pix, cx, base - 34.0, 7.0, rgba(WARN, 60));
            circle(pix, cx, base - 34.0, 4.0, rgb(Rgb8::hex(0xFFE9A8)));
            rect(pix, cx - 5.0, base - 2.0, 10.0, 3.0, rgb(INK));
        }
        ObjectSprite::CarouselBase => {
            oval(pix, cx, base - 6.0, 34.0, 16.0, rgb(PANEL_DARK));
            oval(pix, cx, base - 9.0, 34.0, 16.0, rgb(Rgb8::hex(0xE8C97A)));
            oval(pix, cx, base - 9.0, 26.0, 11.0, rgb(Rgb8::hex(0xF7E2A8)));
        }
        ObjectSprite::CarouselCanopy => {
            poly(
                pix,
                &[
                    (cx, base - 56.0),
                    (cx + 34.0, base - 26.0),
                    (cx - 34.0, base - 26.0),
                ],
                rgb(Rgb8::hex(0xE0574B)),
            );
            for i in -2..=2 {
                let x = cx + i as f32 * 12.0;
                poly(
                    pix,
                    &[
                        (cx, base - 56.0),
                        (x + 4.0, base - 26.0),
                        (x - 2.0, base - 26.0),
                    ],
                    rgb(PANEL),
                );
            }
            circle(pix, cx, base - 58.0, 3.5, rgb(WARN));
        }
        ObjectSprite::ShipBase => {
            rect(
                pix,
                cx - 30.0,
                base - 8.0,
                60.0,
                8.0,
                rgb(Rgb8::hex(0x6C7A89)),
            );
            poly(
                pix,
                &[
                    (cx - 24.0, base - 8.0),
                    (cx - 16.0, base - 46.0),
                    (cx - 12.0, base - 8.0),
                ],
                rgb(Rgb8::hex(0x8794A2)),
            );
            poly(
                pix,
                &[
                    (cx + 24.0, base - 8.0),
                    (cx + 16.0, base - 46.0),
                    (cx + 12.0, base - 8.0),
                ],
                rgb(Rgb8::hex(0x8794A2)),
            );
        }
        ObjectSprite::ShipArm => {
            rect(
                pix,
                cx - 3.0,
                base - 52.0,
                6.0,
                52.0,
                rgb(Rgb8::hex(0x4A5261)),
            );
            circle(pix, cx, base - 50.0, 5.0, rgb(WARN));
        }
        ObjectSprite::ShipBoat => {
            poly(
                pix,
                &[
                    (cx - 26.0, base - 20.0),
                    (cx + 26.0, base - 20.0),
                    (cx + 18.0, base - 4.0),
                    (cx - 18.0, base - 4.0),
                ],
                rgb(Rgb8::hex(0xB5651D)),
            );
            rect(pix, cx - 2.0, base - 42.0, 4.0, 22.0, rgb(INK_SOFT));
            poly(
                pix,
                &[
                    (cx + 2.0, base - 40.0),
                    (cx + 16.0, base - 26.0),
                    (cx + 2.0, base - 26.0),
                ],
                rgb(PANEL),
            );
        }
        ObjectSprite::WheelBase => {
            poly(
                pix,
                &[
                    (cx - 30.0, base),
                    (cx - 6.0, base - 50.0),
                    (cx + 2.0, base - 50.0),
                    (cx - 18.0, base),
                ],
                rgb(Rgb8::hex(0x55606E)),
            );
            poly(
                pix,
                &[
                    (cx + 30.0, base),
                    (cx + 6.0, base - 50.0),
                    (cx - 2.0, base - 50.0),
                    (cx + 18.0, base),
                ],
                rgb(Rgb8::hex(0x55606E)),
            );
            rect(
                pix,
                cx - 34.0,
                base - 3.0,
                68.0,
                5.0,
                rgb(Rgb8::hex(0x6C7A89)),
            );
        }
        ObjectSprite::WheelSpoke => {
            circle(pix, cx, base - 46.0, 40.0, rgb(Rgb8::hex(0xE8E2D0)));
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8.0;
                let (sin, cos) = a.sin_cos();
                stroke(
                    pix,
                    &line(&[
                        (cx, base - 46.0),
                        (cx + cos * 36.0, base - 46.0 + sin * 36.0),
                    ]),
                    rgb(Rgb8::hex(0xB9A88A)),
                    2.5,
                );
            }
            circle(pix, cx, base - 46.0, 6.0, rgb(Rgb8::hex(0x8E5AC8)));
        }
        ObjectSprite::WheelPod => {
            rect(
                pix,
                cx - 7.0,
                base - 26.0,
                14.0,
                12.0,
                rgb(Rgb8::hex(0x3A7BD5)),
            );
            rect(pix, cx - 7.0, base - 30.0, 14.0, 5.0, rgb(WHITE));
            rect(pix, cx - 2.0, base - 34.0, 4.0, 5.0, rgb(INK_SOFT));
        }
        ObjectSprite::FlumeChute => {
            stroke(
                pix,
                &line(&[
                    (cx - 30.0, base - 28.0),
                    (cx - 6.0, base - 34.0),
                    (cx + 18.0, base - 16.0),
                    (cx + 32.0, base - 4.0),
                ]),
                rgb(Rgb8::hex(0x8FD3F4)),
                13.0,
            );
            stroke(
                pix,
                &line(&[
                    (cx - 30.0, base - 28.0),
                    (cx - 6.0, base - 34.0),
                    (cx + 18.0, base - 16.0),
                    (cx + 32.0, base - 4.0),
                ]),
                rgb(WATER),
                8.0,
            );
            rect(
                pix,
                cx - 26.0,
                base - 26.0,
                3.0,
                26.0,
                rgb(Rgb8::hex(0x8A6A45)),
            );
            rect(
                pix,
                cx + 10.0,
                base - 14.0,
                3.0,
                14.0,
                rgb(Rgb8::hex(0x8A6A45)),
            );
        }
        ObjectSprite::FlumeBoat => {
            poly(
                pix,
                &[
                    (cx - 14.0, base - 12.0),
                    (cx + 14.0, base - 12.0),
                    (cx + 9.0, base),
                    (cx - 9.0, base),
                ],
                rgb(Rgb8::hex(0x9C6B3F)),
            );
            rect(
                pix,
                cx - 12.0,
                base - 15.0,
                24.0,
                4.0,
                rgb(Rgb8::hex(0xC08A55)),
            );
        }
        ObjectSprite::TrackStraight | ObjectSprite::TrackLift | ObjectSprite::TrackTurn => {
            let lift = matches!(sprite, ObjectSprite::TrackLift);
            let color = if lift {
                Rgb8::hex(0xD8B65A)
            } else {
                Rgb8::hex(0x9B6B4A)
            };
            // Two rails running left-to-right across the tile.
            for dy in [-6.0f32, 2.0] {
                stroke(
                    pix,
                    &line(&[
                        (cx - 30.0, base - 12.0 + dy),
                        (cx + 30.0, base - 12.0 + dy + 6.0),
                    ]),
                    rgb(color),
                    3.0,
                );
            }
            for i in 0..6 {
                let t = i as f32 / 5.0;
                let x = cx - 30.0 + t * 60.0;
                let y = base - 12.0 + t * 6.0;
                stroke(
                    pix,
                    &line(&[(x, y - 6.0), (x, y + 2.0)]),
                    rgb(Rgb8::hex(0x6E4C33)),
                    2.0,
                );
            }
            if lift {
                for i in 0..4 {
                    let x = cx - 20.0 + i as f32 * 13.0;
                    circle(pix, x, base - 17.0, 2.0, rgb(WARN));
                }
            }
        }
        ObjectSprite::CoasterCar => {
            poly(
                pix,
                &[
                    (cx - 16.0, base - 12.0),
                    (cx + 16.0, base - 12.0),
                    (cx + 12.0, base - 2.0),
                    (cx - 12.0, base - 2.0),
                ],
                rgb(Rgb8::hex(0xE0574B)),
            );
            rect(
                pix,
                cx - 12.0,
                base - 20.0,
                24.0,
                9.0,
                rgb(Rgb8::hex(0xF2E27A)),
            );
            circle(pix, cx - 9.0, base - 1.0, 3.0, rgb(INK));
            circle(pix, cx + 9.0, base - 1.0, 3.0, rgb(INK));
        }
        ObjectSprite::StallBurger
        | ObjectSprite::StallDrinks
        | ObjectSprite::StallBalloon
        | ObjectSprite::StallRestroom => {
            let (awning, sign) = match sprite {
                ObjectSprite::StallBurger => (Rgb8::hex(0xE0574B), Rgb8::hex(0xF2C14E)),
                ObjectSprite::StallDrinks => (Rgb8::hex(0x3A7BD5), Rgb8::hex(0x8FD3F4)),
                ObjectSprite::StallBalloon => (Rgb8::hex(0x8E5AC8), Rgb8::hex(0xF2B33D)),
                _ => (Rgb8::hex(0x2FAE8F), Rgb8::hex(0xE8E2D0)),
            };
            rect(
                pix,
                cx - 22.0,
                base - 26.0,
                44.0,
                26.0,
                rgb(Rgb8::hex(0xE8DCC4)),
            );
            rect(
                pix,
                cx - 22.0,
                base - 14.0,
                44.0,
                6.0,
                rgb(Rgb8::hex(0xC9B491)),
            );
            poly(
                pix,
                &[
                    (cx - 26.0, base - 26.0),
                    (cx + 26.0, base - 26.0),
                    (cx + 22.0, base - 36.0),
                    (cx - 22.0, base - 36.0),
                ],
                rgb(awning),
            );
            for i in 0..5 {
                let x = cx - 22.0 + i as f32 * 9.0;
                rect(pix, x, base - 36.0, 4.5, 10.0, rgb(PANEL));
            }
            rect(pix, cx - 10.0, base - 50.0, 20.0, 12.0, rgb(sign));
            rect(pix, cx - 8.0, base - 47.0, 16.0, 2.0, rgba(WHITE, 160));
            rect(pix, cx - 8.0, base - 43.0, 10.0, 2.0, rgba(WHITE, 120));
        }
        ObjectSprite::EntranceSign | ObjectSprite::ExitSign => {
            let board = if matches!(sprite, ObjectSprite::EntranceSign) {
                Rgb8::hex(0x2FAE8F)
            } else {
                Rgb8::hex(0xE0574B)
            };
            rect(pix, cx - 26.0, base - 34.0, 6.0, 34.0, rgb(INK_SOFT));
            rect(pix, cx + 20.0, base - 34.0, 6.0, 34.0, rgb(INK_SOFT));
            rect(pix, cx - 26.0, base - 52.0, 52.0, 20.0, rgb(board));
            rect(pix, cx - 22.0, base - 48.0, 44.0, 3.0, rgba(WHITE, 170));
            rect(pix, cx - 22.0, base - 41.0, 30.0, 3.0, rgba(WHITE, 120));
        }
        ObjectSprite::GuestFrame(..) | ObjectSprite::StaffFrame(..) => {}
    }
}

// ------------------------------------------------------------------- people

fn people_sheet() -> Pixmap {
    let mut pix = pixmap(PEOPLE_SHEET_SIZE.0, PEOPLE_SHEET_SIZE.1);
    for shirt in 0..GUEST_ROWS as u8 {
        for dir in [Dir::East, Dir::South, Dir::West, Dir::North] {
            for frame in 0..2u8 {
                let index = guest_index(shirt, dir, frame);
                let ox = (index % PEOPLE_COLS) as f32 * PEOPLE_CELL_W as f32;
                let oy = (index / PEOPLE_COLS) as f32 * PEOPLE_CELL_H as f32;
                let shirt_color = GUEST_SHIRTS[shirt as usize % GUEST_SHIRTS.len()];
                let skin = SKIN_TONES[(shirt as usize * 3) % SKIN_TONES.len()];
                draw_person(&mut pix, ox, oy, dir, frame, shirt_color, skin, false);
            }
        }
    }
    for kind in [StaffKind::Handyman, StaffKind::Mechanic] {
        for dir in [Dir::East, Dir::South, Dir::West, Dir::North] {
            for frame in 0..2u8 {
                let index = staff_index(kind, dir, frame);
                let ox = (index % PEOPLE_COLS) as f32 * PEOPLE_CELL_W as f32;
                let oy = (index / PEOPLE_COLS) as f32 * PEOPLE_CELL_H as f32;
                let (shirt, skin) = match kind {
                    StaffKind::Handyman => (Rgb8::hex(0x2FAE8F), Rgb8::hex(0xD8A077)),
                    StaffKind::Mechanic => (Rgb8::hex(0x3A5FAD), Rgb8::hex(0xA9744B)),
                };
                draw_person(&mut pix, ox, oy, dir, frame, shirt, skin, true);
            }
        }
    }
    pix
}

#[allow(clippy::too_many_arguments)]
fn draw_person(
    pix: &mut Pixmap,
    ox: f32,
    oy: f32,
    dir: Dir,
    frame: u8,
    shirt: Rgb8,
    skin: Rgb8,
    staff: bool,
) {
    let cx = ox + PEOPLE_CELL_W as f32 / 2.0;
    let feet = oy + PEOPLE_CELL_H as f32 - 4.0;
    let swing = if frame == 0 { -2.0 } else { 2.0 };

    // Legs.
    let leg = Rgb8::hex(0x3B4252);
    rect(pix, cx - 5.0, feet - 10.0, 4.0, 10.0, rgb(leg));
    rect(pix, cx + 1.0, feet - 10.0, 4.0, 10.0, rgb(leg));
    if !matches!(dir, Dir::North) {
        rect(pix, cx - 5.0 + swing * 0.5, feet - 2.0, 5.0, 2.0, rgb(INK));
        rect(pix, cx + 1.0 - swing * 0.5, feet - 2.0, 5.0, 2.0, rgb(INK));
    }

    // Torso.
    let torso_h = if staff { 15.0 } else { 13.0 };
    rect(
        pix,
        cx - 6.0,
        feet - 10.0 - torso_h,
        12.0,
        torso_h,
        rgb(shirt),
    );
    if staff {
        rect(
            pix,
            cx - 6.0,
            feet - 12.0,
            12.0,
            3.0,
            rgb(Rgb8::hex(0xF2E27A)),
        );
    }
    // Arms.
    if !matches!(dir, Dir::North) {
        rect(pix, cx - 8.0, feet - 22.0, 3.0, 9.0, rgb(skin));
        rect(pix, cx + 5.0, feet - 22.0, 3.0, 9.0, rgb(skin));
    }

    // Head.
    let head_y = feet - 10.0 - torso_h - 6.0;
    circle(pix, cx, head_y, 6.5, rgb(skin));
    match dir {
        Dir::South => {
            // Face.
            circle(pix, cx - 2.4, head_y - 0.5, 0.9, rgb(INK));
            circle(pix, cx + 2.4, head_y - 0.5, 0.9, rgb(INK));
            stroke(
                pix,
                &line(&[(cx - 1.8, head_y + 3.0), (cx + 1.8, head_y + 3.0)]),
                rgba(INK, 200),
                1.0,
            );
            // Hair cap.
            let mut pb = PathBuilder::new();
            if let Some(r) = Rect::from_xywh(cx - 6.5, head_y - 8.0, 13.0, 8.0) {
                pb.push_oval(r);
            }
            if let Some(path) = pb.finish() {
                fill(pix, &path, rgb(Rgb8::hex(0x4A3728)));
            }
        }
        Dir::North => {
            circle(pix, cx, head_y - 1.0, 6.5, rgb(Rgb8::hex(0x4A3728)));
        }
        Dir::East | Dir::West => {
            let sign = if matches!(dir, Dir::East) { 1.0 } else { -1.0 };
            circle(pix, cx + sign * 3.0, head_y - 0.5, 0.9, rgb(INK));
            rect(
                pix,
                cx - 6.5,
                head_y - 7.0,
                9.0,
                5.0,
                rgb(Rgb8::hex(0x4A3728)),
            );
        }
    }
}

// -------------------------------------------------------------------- icons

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
