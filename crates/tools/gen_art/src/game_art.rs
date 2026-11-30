//! The three in-game sprite sheets: ground tiles, static objects and people.
//!
//! Everything here is drawn with anti-aliasing off and snapped to whole pixels.
//! Objects get an upper-left light, a 1 px ink silhouette and a baked contact
//! shadow, so they read as pre-rendered sprites sitting on the isometric grid
//! rather than flat vector stickers.

use shared::*;
use tiny_skia::Pixmap;

use crate::pixel as p;

// ---------------------------------------------------------------- art colours

const BARK: Rgb8 = Rgb8::hex(0x6B4526);
const BARK_LIGHT: Rgb8 = Rgb8::hex(0x8A5E36);
const BARK_DARK: Rgb8 = Rgb8::hex(0x452A16);

const LEAF_DEEP: Rgb8 = Rgb8::hex(0x24501F);
const LEAF_DARK: Rgb8 = Rgb8::hex(0x35672A);
const LEAF_MID: Rgb8 = Rgb8::hex(0x478437);
const LEAF_LIGHT: Rgb8 = Rgb8::hex(0x5FA845);
const LEAF_HI: Rgb8 = Rgb8::hex(0x86C766);

const IRON: Rgb8 = Rgb8::hex(0x4A5261);
const IRON_LIGHT: Rgb8 = Rgb8::hex(0x7B8794);
const IRON_DARK: Rgb8 = Rgb8::hex(0x2A303C);

const WOOD: Rgb8 = Rgb8::hex(0x9C6B3F);
const WOOD_LIGHT: Rgb8 = Rgb8::hex(0xC08A55);
const WOOD_DARK: Rgb8 = Rgb8::hex(0x6B4526);

const CREAM_DARK: Rgb8 = Rgb8::hex(0xD9C9A3);
const RIDE_RED: Rgb8 = Rgb8::hex(0xC4453C);
const RIDE_RED_DARK: Rgb8 = Rgb8::hex(0x8E2C27);
const RIDE_RED_LIGHT: Rgb8 = Rgb8::hex(0xE0645A);
const GOLD: Rgb8 = Rgb8::hex(0xE0B040);
const GOLD_DARK: Rgb8 = Rgb8::hex(0xA87A22);

const STEEL: Rgb8 = Rgb8::hex(0x55606E);
const STEEL_LIGHT: Rgb8 = Rgb8::hex(0x8794A2);
const STEEL_DARK: Rgb8 = Rgb8::hex(0x333B47);

const RAIL: Rgb8 = Rgb8::hex(0xA9713C);
const RAIL_LIGHT: Rgb8 = Rgb8::hex(0xD0A06A);
const RAIL_DARK: Rgb8 = Rgb8::hex(0x6E4630);

const BIN_BODY: Rgb8 = Rgb8::hex(0x2F6B4F);
const BIN_LIGHT: Rgb8 = Rgb8::hex(0x43896A);
const BIN_DARK: Rgb8 = Rgb8::hex(0x1F4A36);

const GLASS: Rgb8 = Rgb8::hex(0xF6D97A);
const GLASS_LIGHT: Rgb8 = Rgb8::hex(0xFFF3C0);

const HAIR: Rgb8 = Rgb8::hex(0x4A3728);
const HAIR_DARK: Rgb8 = Rgb8::hex(0x2E2018);
const TROUSER: Rgb8 = Rgb8::hex(0x3B4252);
const TROUSER_DARK: Rgb8 = Rgb8::hex(0x2A303C);
const SHOE: Rgb8 = Rgb8::hex(0x201C18);

const TAU: f32 = std::f32::consts::TAU;

// ------------------------------------------------------------------ wrappers

fn rect(pix: &mut Pixmap, x: i32, y: i32, w: i32, h: i32, c: Rgb8) {
    p::rect(pix, x, y, w, h, p::color(c));
}

fn poly(pix: &mut Pixmap, points: &[(f32, f32)], c: Rgb8) {
    p::poly(pix, points, p::color(c));
}

fn circle(pix: &mut Pixmap, cx: f32, cy: f32, r: f32, c: Rgb8) {
    p::circle(pix, cx, cy, r, p::color(c));
}

fn oval(pix: &mut Pixmap, cx: f32, cy: f32, rx: f32, ry: f32, c: Rgb8) {
    p::oval(pix, cx, cy, rx, ry, p::color(c));
}

fn line(pix: &mut Pixmap, points: &[(f32, f32)], c: Rgb8, width: f32) {
    p::line(pix, points, p::color(c), width);
}

fn shade(c: Rgb8, amount: f32) -> Rgb8 {
    c.lerp(INK, amount)
}

fn tint(c: Rgb8, amount: f32) -> Rgb8 {
    c.lerp(WHITE, amount)
}

// -------------------------------------------------------------------- ground

/// Must match `ground_index` in the shared atlas.
const GROUND_ORDER: [GroundSprite; 9] = [
    GroundSprite::GrassA,
    GroundSprite::GrassB,
    GroundSprite::GrassC,
    GroundSprite::Path,
    GroundSprite::PathCorner,
    GroundSprite::PathEnd,
    GroundSprite::Queue,
    GroundSprite::Water,
    GroundSprite::GrassWorn,
];

pub fn ground_sheet() -> Pixmap {
    let mut pix = Pixmap::new(GROUND_COLS * TILE_W, TILE_H).expect("ground sheet");
    for (i, sprite) in GROUND_ORDER.iter().enumerate() {
        let ox = (i as u32 * TILE_W) as i32;
        draw_ground(&mut pix, ox, *sprite, i as u32);
    }
    pix
}

fn draw_ground(pix: &mut Pixmap, ox: i32, sprite: GroundSprite, seed: u32) {
    let mut rng = p::Rng::new(seed.wrapping_mul(0x9E37_79B1) ^ 0x51ED_2701);
    let rim = match sprite {
        GroundSprite::GrassA | GroundSprite::GrassB | GroundSprite::GrassC => {
            draw_grass(pix, ox, sprite, &mut rng);
            (GRASS_LIGHT, GRASS_DARK, 1)
        }
        GroundSprite::GrassWorn => {
            draw_grass(pix, ox, sprite, &mut rng);
            (GRASS_LIGHT, GRASS_SHADE, 1)
        }
        GroundSprite::Path | GroundSprite::PathCorner | GroundSprite::PathEnd => {
            draw_path(pix, ox, &mut rng);
            (PATH_LIGHT, PATH_EDGE, 2)
        }
        GroundSprite::Queue => {
            draw_queue(pix, ox, &mut rng);
            (CREAM, Rgb8::hex(0x6E3A34), 1)
        }
        GroundSprite::Water => {
            draw_water(pix, ox, &mut rng);
            (WATER_LIGHT, WATER_DARK, 1)
        }
    };
    p::mask_diamond(pix, ox, 0, 32.0, 16.0);
    p::tile_rim(
        pix,
        ox,
        0,
        32.0,
        16.0,
        p::color(rim.0),
        p::color(rim.1),
        rim.2,
    );
}

/// A random point well inside the tile diamond.
fn tile_spot(rng: &mut p::Rng) -> (i32, i32) {
    for _ in 0..64 {
        let x = 5 + rng.int(54) as i32;
        let y = 4 + rng.int(24) as i32;
        let dx = (x as f32 + 0.5 - 32.0).abs() / 28.0;
        let dy = (y as f32 + 0.5 - 16.0).abs() / 13.0;
        if dx + dy < 0.92 {
            return (x, y);
        }
    }
    (32, 16)
}

fn draw_grass(pix: &mut Pixmap, ox: i32, sprite: GroundSprite, rng: &mut p::Rng) {
    let base = match sprite {
        GroundSprite::GrassB => GRASS.lerp(GRASS_DARK, 0.17),
        GroundSprite::GrassC => GRASS.lerp(GRASS_LIGHT, 0.16),
        _ => GRASS,
    };
    p::rect(pix, ox, 0, 64, 32, p::color(base));

    // Diagonal stipple along the two isometric axes: short dashes in the light
    // and dark greens, which is how the 1999 lawn was textured. Denser than a
    // dab because at 1:1 a sparse lawn reads as a flat wash.
    for _ in 0..44 {
        let (x, y) = tile_spot(rng);
        let x = ox + x;
        let len = 2 + rng.int(3) as i32;
        let rise = if rng.chance(0.5) { -1 } else { 1 };
        let c = if rng.chance(0.55) {
            GRASS_DARK
        } else {
            GRASS_LIGHT
        };
        for i in 0..len {
            p::blend(
                pix,
                x + i,
                y + rise * (i / 2),
                c,
                if i == 0 { 112 } else { 86 },
            );
        }
    }
    // Single-pixel flecks fill the gaps between the dashes, so the texture
    // holds up when the sheet is viewed at its native size.
    for _ in 0..44 {
        let (x, y) = tile_spot(rng);
        let c = if rng.chance(0.5) {
            GRASS_DARK
        } else {
            GRASS_LIGHT
        };
        p::blend(pix, ox + x, y, c, 80);
    }

    // Blade tufts: three strokes each, dark at the root and lit at the tip.
    let tufts = match sprite {
        GroundSprite::GrassC => 3,
        GroundSprite::GrassB => 5,
        _ => 4,
    };
    for _ in 0..tufts {
        let (x, y) = tile_spot(rng);
        let x = ox + x;
        p::put(pix, x, y, p::color(GRASS_DARK));
        p::put(pix, x, y - 1, p::color(GRASS_DARK));
        p::put(pix, x - 1, y - 2, p::color(GRASS_LIGHT));
        p::put(pix, x + 2, y, p::color(GRASS_DARK));
        p::put(pix, x + 2, y - 1, p::color(GRASS_DARK));
        p::put(pix, x + 3, y - 2, p::color(GRASS_LIGHT));
        if rng.chance(0.6) {
            p::put(pix, x + 4, y, p::color(GRASS_DARK));
            p::put(pix, x + 4, y - 1, p::color(GRASS_DARK));
        }
    }

    match sprite {
        GroundSprite::GrassC => {
            if rng.chance(0.55) {
                let (x, y) = tile_spot(rng);
                let x = ox + x;
                p::put(pix, x, y, p::color(CREAM));
                p::put(pix, x + 1, y, p::color(CREAM));
                p::put(pix, x, y + 1, p::color(ACCENT));
            }
        }
        GroundSprite::GrassWorn => {
            // A trodden patch: dirt showing through thinning grass, not a pile
            // of soil. The core is dirt mixed back toward the lawn so a patch
            // reads as wear rather than as a hole in the map.
            let worn = GRASS.lerp(DIRT, 0.38);
            for y in 2..30 {
                for x in 6..58 {
                    let dx = (x as f32 + 0.5 - 32.0) / 16.5;
                    let dy = (y as f32 + 0.5 - 17.0) / 7.5;
                    let d = dx * dx + dy * dy;
                    if d < 0.56 {
                        p::put(pix, ox + x, y, p::color(worn));
                    } else if d < 0.92 && p::bayer(x, y) < 9 {
                        p::put(pix, ox + x, y, p::color(worn));
                    } else if d < 1.12 && p::bayer(x, y) < 5 {
                        p::put(pix, ox + x, y, p::color(GRASS_DEEP));
                    } else if d < 1.3 && p::bayer(x, y) < 3 {
                        p::put(pix, ox + x, y, p::color(DIRT.lerp(GRASS, 0.4)));
                    }
                }
            }
            for _ in 0..4 {
                let (x, y) = tile_spot(rng);
                let x = ox + x;
                p::put(pix, x, y, p::color(worn.lerp(DIRT_DARK, 0.3)));
                p::put(pix, x + 1, y, p::color(worn.lerp(DIRT_DARK, 0.3)));
                p::put(pix, x, y + 1, p::color(worn.lerp(GRASS_LIGHT, 0.3)));
            }
        }
        _ => {
            if rng.chance(0.3) {
                let (x, y) = tile_spot(rng);
                p::put(pix, ox + x, y, p::color(Rgb8::hex(0xA59C86)));
                p::put(pix, ox + x + 1, y, p::color(Rgb8::hex(0x7E7768)));
            }
        }
    }
}

fn draw_path(pix: &mut Pixmap, ox: i32, rng: &mut p::Rng) {
    p::rect(pix, ox, 0, 64, 32, p::color(PATH));
    // Cast concrete slabs: a course every eight pixels, the joints staggered on
    // alternate courses. One pixel wide, so they survive at 1:1.
    for row in 0..4 {
        let y = 4 + row * 8;
        let shift = if row % 2 == 0 { 0 } else { 4 };
        for col in 0..9 {
            let x = ox - 4 + shift + col * 8;
            rect(pix, x, y, 7, 1, PATH_SHADE);
            rect(pix, x, y + 1, 1, 7, PATH_SHADE);
        }
    }
    // Aggregate speckle: single pixels, weighted to the darker tone so the slab
    // looks cast rather than painted.
    for _ in 0..90 {
        let x = ox + rng.int(64) as i32;
        let y = rng.int(32) as i32;
        let c = match rng.int(5) {
            0 | 1 => PATH_DARK,
            2 => PATH_LIGHT,
            _ => continue,
        };
        p::blend(pix, x, y, c, 120);
    }
    // A few slabs are cracked or patched.
    for _ in 0..4 {
        let x = ox + 4 + rng.int(56) as i32;
        let y = 3 + rng.int(26) as i32;
        p::blend(pix, x, y, PATH_EDGE, 80);
        p::blend(pix, x + 1, y + 1, PATH_EDGE, 50);
    }
}

fn draw_queue(pix: &mut Pixmap, ox: i32, _rng: &mut p::Rng) {
    p::rect(pix, ox, 0, 64, 32, p::color(Rgb8::hex(0xA8544A)));
    // Cream dashes: a painted queue mat.
    for row in 0..4 {
        let y = 5 + row * 7;
        for col in 0..4 {
            let x = ox + 5 + col * 15 + if row % 2 == 0 { 0 } else { 5 };
            rect(pix, x, y, 8, 3, CREAM);
            rect(pix, x, y + 3, 8, 1, CREAM_DARK);
        }
    }
    // Posts and a sagging rope along the front edges.
    for x in [ox + 4, ox + 59] {
        rect(pix, x - 1, 7, 3, 11, WOOD_DARK);
        rect(pix, x - 1, 5, 3, 2, GOLD);
        p::put(pix, x, 18, p::color(Rgb8::hex(0x4A2E18)));
    }
    line(
        pix,
        &[
            ((ox + 5) as f32, 12.0),
            ((ox + 32) as f32, 27.0),
            ((ox + 58) as f32, 12.0),
        ],
        Rgb8::hex(0x7A2A26),
        1.0,
    );
}

fn draw_water(pix: &mut Pixmap, ox: i32, rng: &mut p::Rng) {
    p::rect(pix, ox, 0, 64, 32, p::color(WATER));
    // Depth bands with a dithered edge, so the water is not one flat blue.
    p::rect(pix, ox, 0, 64, 8, p::color(WATER_MID));
    for x in 0..64 {
        if p::bayer(x, 8) < 8 {
            p::put(pix, ox + x, 8, p::color(WATER_MID));
        }
    }
    p::rect(pix, ox, 23, 64, 9, p::color(WATER_DARK));
    for x in 0..64 {
        if p::bayer(x, 23) < 7 {
            p::put(pix, ox + x, 23, p::color(WATER_MID));
        }
    }
    // Glints and ripple dashes.
    for _ in 0..3 {
        let x = 14 + rng.int(24) as i32;
        let y = 9 + rng.int(14) as i32;
        let len = 7 + rng.int(6) as i32;
        p::hline(pix, ox + x, ox + x + len, y, p::color(WATER_FOAM));
        p::hline(
            pix,
            ox + x + 2,
            ox + x + len - 2,
            y + 1,
            p::color(WATER_LIGHT),
        );
    }
    p::hline(pix, ox + 26, ox + 40, 19, p::color(WATER_LIGHT));
    p::hline(pix, ox + 29, ox + 37, 20, p::color(WATER_FOAM));
    // Single-pixel sparkles scattered over the surface.
    for _ in 0..7 {
        let x = ox + 8 + rng.int(48) as i32;
        let y = 6 + rng.int(20) as i32;
        p::put(pix, x, y, p::color(WATER_FOAM));
    }
}

// ------------------------------------------------------------------- objects

const OBJECT_ORDER: [ObjectSprite; 24] = [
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

pub fn object_sheet() -> Pixmap {
    let rows = (OBJECT_ORDER.len() as u32).div_ceil(OBJECT_COLS);
    let mut pix = Pixmap::new(OBJECT_COLS * OBJECT_CELL, rows * OBJECT_CELL).expect("object sheet");
    for (index, sprite) in OBJECT_ORDER.iter().enumerate() {
        let ox = (index as u32 % OBJECT_COLS) as i32 * OBJECT_CELL as i32;
        let oy = (index as u32 / OBJECT_COLS) as i32 * OBJECT_CELL as i32;
        draw_object(&mut pix, ox, oy, *sprite);
    }
    pix
}

fn draw_object(pix: &mut Pixmap, ox: i32, oy: i32, sprite: ObjectSprite) {
    let cell = OBJECT_CELL as i32;
    let cx = ox + cell / 2;
    // The ground line sits two pixels above the tile centre once the renderer
    // anchors the sprite; everything is drawn upward from here.
    let base = oy + cell - 10;

    match sprite {
        ObjectSprite::Tree => {
            p::shadow(pix, cx as f32 + 3.0, base as f32 + 1.0, 28.0, 9.0, INK, 85);
            rect(pix, cx - 6, base - 44, 5, 44, BARK);
            rect(pix, cx - 1, base - 44, 6, 44, BARK_DARK);
            rect(pix, cx - 5, base - 34, 1, 22, BARK_LIGHT);
            rect(pix, cx - 9, base - 6, 7, 6, BARK_DARK);
            rect(pix, cx + 2, base - 6, 7, 6, BARK_DARK);

            // Three overlapping canopy lumps, dark behind, lit on the upper left.
            circle(pix, cx as f32, (base - 62) as f32, 27.0, LEAF_DEEP);
            circle(pix, (cx - 18) as f32, (base - 48) as f32, 20.0, LEAF_DEEP);
            circle(pix, (cx + 18) as f32, (base - 48) as f32, 20.0, LEAF_DEEP);
            circle(pix, cx as f32, (base - 60) as f32, 24.0, LEAF_DARK);
            circle(pix, (cx - 17) as f32, (base - 50) as f32, 17.0, LEAF_DARK);
            circle(pix, (cx + 17) as f32, (base - 50) as f32, 17.0, LEAF_DARK);
            circle(pix, (cx - 4) as f32, (base - 66) as f32, 19.0, LEAF_MID);
            circle(pix, (cx - 20) as f32, (base - 54) as f32, 12.0, LEAF_MID);
            circle(pix, (cx + 6) as f32, (base - 58) as f32, 13.0, LEAF_MID);
            circle(pix, (cx - 10) as f32, (base - 74) as f32, 12.0, LEAF_LIGHT);
            circle(pix, (cx - 26) as f32, (base - 58) as f32, 8.0, LEAF_LIGHT);
            circle(pix, (cx + 4) as f32, (base - 66) as f32, 6.0, LEAF_LIGHT);
            circle(pix, (cx - 14) as f32, (base - 78) as f32, 5.0, LEAF_HI);
            circle(pix, (cx - 28) as f32, (base - 62) as f32, 4.0, LEAF_HI);
            circle(pix, (cx + 8) as f32, (base - 62) as f32, 3.0, LEAF_HI);

            // Shade pockets on the lower right.
            circle(pix, (cx + 18) as f32, (base - 42) as f32, 8.0, LEAF_DEEP);
            circle(pix, (cx + 2) as f32, (base - 38) as f32, 7.0, LEAF_DEEP);

            // Ordered-dither foliage: a light and a dark leaf tone broken up by
            // the 4x4 matrix, clipped to the canopy. Flat circles read as a
            // green balloon at 1:1; dappled ones read as a tree.
            for y in (base - 92)..(base - 46) {
                for x in (cx - 44)..(cx + 44) {
                    let b = p::bayer(x, y);
                    if b < 8 {
                        p::tint_at(pix, x, y, LEAF_DEEP, 78);
                    } else if b > 13 {
                        p::tint_at(pix, x, y, LEAF_HI, 62);
                    }
                }
            }
        }
        ObjectSprite::Bench => {
            p::shadow(pix, cx as f32 + 3.0, base as f32 + 1.0, 24.0, 7.0, INK, 70);
            rect(pix, cx - 20, base - 18, 3, 18, IRON_DARK);
            rect(pix, cx + 17, base - 18, 3, 18, IRON_DARK);
            rect(pix, cx - 20, base - 38, 3, 20, IRON_DARK);
            rect(pix, cx + 17, base - 38, 3, 20, IRON_DARK);
            rect(pix, cx - 24, base - 21, 48, 3, WOOD_LIGHT);
            rect(pix, cx - 24, base - 18, 48, 3, WOOD);
            rect(pix, cx - 24, base - 15, 48, 3, WOOD_DARK);
            rect(pix, cx - 22, base - 37, 44, 4, WOOD_LIGHT);
            rect(pix, cx - 22, base - 33, 44, 3, WOOD);
            rect(pix, cx - 22, base - 30, 44, 3, WOOD_DARK);
            rect(pix, cx - 24, base - 25, 48, 2, IRON_DARK);
            rect(pix, cx - 24, base - 24, 48, 1, IRON_LIGHT);
        }
        ObjectSprite::Bin => {
            p::shadow(pix, cx as f32 + 3.0, base as f32 + 1.0, 11.0, 4.0, INK, 60);
            rect(pix, cx - 8, base - 26, 16, 24, BIN_BODY);
            rect(pix, cx - 8, base - 26, 4, 24, BIN_LIGHT);
            rect(pix, cx + 3, base - 26, 5, 24, BIN_DARK);
            rect(pix, cx - 9, base - 29, 18, 4, BIN_DARK);
            rect(pix, cx - 7, base - 31, 14, 2, Rgb8::hex(0x1C4433));
            oval(
                pix,
                cx as f32,
                (base - 27) as f32,
                6.0,
                1.5,
                Rgb8::hex(0x10291E),
            );
            rect(pix, cx - 8, base - 20, 16, 1, BIN_LIGHT);
            rect(pix, cx - 8, base - 8, 16, 1, BIN_DARK);
        }
        ObjectSprite::Lamp => {
            p::shadow(pix, cx as f32 + 3.0, base as f32 + 1.0, 9.0, 4.0, INK, 55);
            rect(pix, cx - 6, base - 6, 12, 6, IRON_DARK);
            rect(pix, cx - 6, base - 6, 12, 2, IRON_LIGHT);
            rect(pix, cx - 2, base - 48, 4, 42, IRON);
            rect(pix, cx - 2, base - 48, 2, 42, IRON_LIGHT);
            rect(pix, cx - 7, base - 52, 14, 3, IRON_DARK);
            rect(pix, cx - 5, base - 63, 10, 11, IRON_DARK);
            rect(pix, cx - 4, base - 62, 8, 9, GLASS);
            rect(pix, cx - 3, base - 61, 5, 5, GLASS_LIGHT);
            rect(pix, cx - 6, base - 66, 12, 3, IRON_DARK);
            rect(pix, cx - 3, base - 68, 6, 2, IRON);
            circle(pix, cx as f32, (base - 69) as f32, 1.5, GLASS_LIGHT);
            // Dithered halo, drawn solid enough to sit outside the outline.
            for (dx, dy) in [(-8, -58), (-7, -56), (7, -56), (8, -58), (-5, -66)] {
                p::put(pix, cx + dx, base + dy, p::alpha(GLASS, 150));
            }
        }
        ObjectSprite::CarouselBase => {
            p::shadow(pix, cx as f32 + 3.0, base as f32 + 2.0, 46.0, 12.0, INK, 85);
            // Wooden drum, planked around the rim.
            oval(
                pix,
                cx as f32,
                (base - 12) as f32,
                46.0,
                17.0,
                Rgb8::hex(0x7A4B2E),
            );
            oval(
                pix,
                cx as f32,
                (base - 13) as f32,
                46.0,
                17.0,
                Rgb8::hex(0xA06A3E),
            );
            for i in -4..=4 {
                let x = cx + i * 10;
                let t = i as f32 / 4.6;
                let dy = (1.0 - t * t).max(0.0).sqrt() * 15.0;
                p::vline(
                    pix,
                    x,
                    ((base - 13) as f32 - dy) as i32,
                    ((base - 13) as f32 + dy) as i32,
                    p::color(Rgb8::hex(0x8A5530)),
                );
            }
            // Raised deck with painted edge blocks.
            oval(
                pix,
                cx as f32,
                (base - 17) as f32,
                42.0,
                15.0,
                Rgb8::hex(0xE0CFA5),
            );
            oval(
                pix,
                cx as f32,
                (base - 18) as f32,
                37.0,
                12.0,
                Rgb8::hex(0xF2E6C6),
            );
            for i in 0..12 {
                let a = i as f32 * TAU / 12.0;
                let x = cx as f32 + a.cos() * 42.0;
                let y = (base - 17) as f32 - a.sin() * 13.0;
                rect(
                    pix,
                    x as i32,
                    y as i32,
                    3,
                    3,
                    if i % 2 == 0 { RIDE_RED } else { GOLD },
                );
            }
            // Poles up to the canopy rim, then three horses. The roof's valance
            // hangs to just above the horses' heads.
            for i in [-3, -1, 1, 3] {
                rect(pix, cx + i * 9 - 1, base - 68, 2, 50, GOLD_DARK);
                rect(pix, cx + i * 9 - 1, base - 68, 1, 50, GOLD);
            }
            carousel_horse(pix, cx - 22, base - 26, RIDE_RED);
            carousel_horse(pix, cx + 2, base - 30, Rgb8::hex(0x2F5FA8));
            carousel_horse(pix, cx + 24, base - 25, Rgb8::hex(0xD99A2B));
        }
        ObjectSprite::CarouselCanopy => {
            // Finial and pole above a striped cone; the sprite spins around its
            // centre, which is also the middle of the roof.
            rect(pix, cx - 1, oy + 12, 2, 10, GOLD_DARK);
            circle(pix, cx as f32, (oy + 10) as f32, 3.0, GOLD);
            let apex = (cx as f32, (oy + 44) as f32);
            let rim_y = (oy + 108) as f32;
            let half = 62.0;
            let stripes = 8;
            for i in 0..stripes {
                let x0 = cx as f32 - half + i as f32 * 2.0 * half / stripes as f32;
                let x1 = x0 + 2.0 * half / stripes as f32;
                poly(
                    pix,
                    &[apex, (x0, rim_y), (x1, rim_y)],
                    if i % 2 == 0 { RIDE_RED } else { CREAM },
                );
            }
            // Scalloped valance, with a dark band over the tops of the scallops.
            for i in 0..stripes {
                let x = cx as f32 - half + 7.75 + i as f32 * (2.0 * half / stripes as f32);
                circle(
                    pix,
                    x,
                    rim_y + 4.0,
                    7.5,
                    if i % 2 == 0 {
                        RIDE_RED_DARK
                    } else {
                        CREAM_DARK
                    },
                );
            }
            rect(pix, cx - 62, oy + 104, 124, 6, RIDE_RED_DARK);
            rect(pix, cx - 62, oy + 103, 124, 2, GOLD);
        }
        ObjectSprite::ShipBase => {
            p::shadow(pix, cx as f32 + 3.0, base as f32 + 2.0, 40.0, 11.0, INK, 85);
            // Pier deck.
            rect(pix, cx - 40, base - 8, 80, 6, WOOD);
            rect(pix, cx - 40, base - 8, 80, 2, WOOD_LIGHT);
            rect(pix, cx - 40, base - 2, 80, 3, WOOD_DARK);
            // A-frame legs.
            for side in [-1, 1] {
                let outer = cx + side * 44;
                let inner = outer - side * 8;
                let top_l = cx + side * 12 - 3;
                let top_r = cx + side * 12 + 3;
                poly(
                    pix,
                    &[
                        (outer as f32, (base - 6) as f32),
                        (inner as f32, (base - 6) as f32),
                        (top_r as f32, (base - 104) as f32),
                        (top_l as f32, (base - 104) as f32),
                    ],
                    STEEL,
                );
                line(
                    pix,
                    &[
                        ((outer - side * 2) as f32, (base - 8) as f32),
                        ((cx + side * 12) as f32, (base - 102) as f32),
                    ],
                    STEEL_LIGHT,
                    2.0,
                );
            }
            rect(pix, cx - 18, base - 106, 36, 5, STEEL_DARK);
            rect(pix, cx - 18, base - 106, 36, 2, STEEL_LIGHT);
            rect(pix, cx - 12, base - 60, 24, 3, STEEL);
        }
        ObjectSprite::ShipArm => {
            rect(pix, cx - 3, base - 62, 6, 62, STEEL_DARK);
            rect(pix, cx - 3, base - 62, 2, 62, STEEL_LIGHT);
            circle(pix, cx as f32, (base - 62) as f32, 4.0, GOLD);
        }
        ObjectSprite::ShipBoat => {
            // Chains to the crossbar, then a hull with riders in it.
            line(
                pix,
                &[
                    ((cx - 26) as f32, (base - 104) as f32),
                    ((cx - 8) as f32, (base - 74) as f32),
                ],
                STEEL_LIGHT,
                1.0,
            );
            line(
                pix,
                &[
                    ((cx + 26) as f32, (base - 104) as f32),
                    ((cx + 8) as f32, (base - 74) as f32),
                ],
                STEEL_LIGHT,
                1.0,
            );
            poly(
                pix,
                &[
                    ((cx - 32) as f32, (base - 74) as f32),
                    ((cx + 32) as f32, (base - 74) as f32),
                    ((cx + 23) as f32, (base - 50) as f32),
                    ((cx - 23) as f32, (base - 50) as f32),
                ],
                RIDE_RED,
            );
            poly(
                pix,
                &[
                    ((cx - 30) as f32, (base - 62) as f32),
                    ((cx + 30) as f32, (base - 62) as f32),
                    ((cx + 25) as f32, (base - 52) as f32),
                    ((cx - 25) as f32, (base - 52) as f32),
                ],
                RIDE_RED_DARK,
            );
            rect(pix, cx - 32, base - 74, 64, 4, CREAM);
            rect(pix, cx - 32, base - 74, 64, 1, GOLD);
            // Riders: torsos above the gunwale, heads over them.
            for (dx, shirt, skin) in [
                (-12, GUEST_SHIRTS[0], SKIN_TONES[1]),
                (4, GUEST_SHIRTS[1], SKIN_TONES[2]),
                (16, GUEST_SHIRTS[2], SKIN_TONES[0]),
            ] {
                rect(pix, cx + dx, base - 82, 7, 8, shirt);
                circle(pix, (cx + dx + 3) as f32, (base - 84) as f32, 3.0, skin);
            }
        }
        ObjectSprite::WheelBase => {
            p::shadow(pix, cx as f32 + 3.0, base as f32 + 2.0, 40.0, 12.0, INK, 85);
            rect(pix, cx - 42, base - 10, 84, 6, WOOD);
            rect(pix, cx - 42, base - 10, 84, 2, WOOD_LIGHT);
            rect(pix, cx - 42, base - 4, 84, 4, WOOD_DARK);
            for side in [-1, 1] {
                let outer = cx + side * 46;
                let inner = outer - side * 7;
                let top_l = cx + side * 9 - 3;
                let top_r = cx + side * 9 + 3;
                poly(
                    pix,
                    &[
                        (outer as f32, (base - 6) as f32),
                        (inner as f32, (base - 6) as f32),
                        (top_r as f32, (base - 112) as f32),
                        (top_l as f32, (base - 112) as f32),
                    ],
                    STEEL,
                );
                line(
                    pix,
                    &[
                        ((outer - side * 2) as f32, (base - 8) as f32),
                        ((cx + side * 9) as f32, (base - 110) as f32),
                    ],
                    STEEL_LIGHT,
                    2.0,
                );
            }
            rect(pix, cx - 16, base - 114, 32, 5, STEEL_DARK);
            rect(pix, cx - 16, base - 114, 32, 2, STEEL_LIGHT);
            rect(pix, cx - 22, base - 58, 44, 3, STEEL);
        }
        ObjectSprite::WheelSpoke => {
            let hub_x = cx as f32;
            let hub_y = (oy + cell / 2) as f32;
            // Tyre and inner rim, drawn as hard pixel bands.
            for yy in 0..cell {
                for xx in 0..cell {
                    let dx = (ox + xx) as f32 + 0.5 - hub_x;
                    let dy = (oy + yy) as f32 + 0.5 - hub_y;
                    let d = (dx * dx + dy * dy).sqrt();
                    if (58.0..64.0).contains(&d) {
                        p::put(pix, ox + xx, oy + yy, p::color(CREAM));
                    } else if (54.0..57.0).contains(&d) {
                        p::put(pix, ox + xx, oy + yy, p::color(RIDE_RED_DARK));
                    }
                }
            }
            for i in 0..8 {
                let a = i as f32 * TAU / 8.0;
                let (sin, cos) = a.sin_cos();
                line(
                    pix,
                    &[(hub_x, hub_y), (hub_x + cos * 57.0, hub_y + sin * 57.0)],
                    CREAM_DARK,
                    3.0,
                );
                line(
                    pix,
                    &[(hub_x, hub_y), (hub_x + cos * 54.0, hub_y + sin * 54.0)],
                    CREAM,
                    1.0,
                );
            }
            circle(pix, hub_x, hub_y, 9.0, GOLD_DARK);
            circle(pix, hub_x, hub_y, 6.0, GOLD);
            circle(pix, hub_x, hub_y, 2.0, GOLD_DARK);
            // Gondolas on the rim.
            for i in 0..8 {
                let a = i as f32 * TAU / 8.0 + TAU / 16.0;
                let (sin, cos) = a.sin_cos();
                let x = hub_x + cos * 61.0;
                let y = hub_y + sin * 61.0;
                line(
                    pix,
                    &[(hub_x + cos * 56.0, hub_y + sin * 56.0), (x, y - 4.0)],
                    STEEL_DARK,
                    2.0,
                );
                let body = [RIDE_RED, Rgb8::hex(0x2F5FA8), GOLD][i % 3];
                rect(pix, (x - 8.0) as i32, (y - 5.0) as i32, 16, 11, body);
                rect(pix, (x - 8.0) as i32, (y - 6.0) as i32, 16, 2, CREAM);
                rect(pix, (x - 5.0) as i32, (y - 3.0) as i32, 6, 5, WATER_LIGHT);
                p::put(pix, (x + 4.0) as i32, (y + 2.0) as i32, p::color(INK));
            }
        }
        ObjectSprite::WheelPod => {
            p::shadow(pix, cx as f32 + 3.0, base as f32 + 1.0, 16.0, 5.0, INK, 70);
            rect(pix, cx - 14, base - 24, 28, 22, PANEL_DARK);
            rect(pix, cx - 14, base - 24, 6, 22, PANEL_LIGHT);
            rect(pix, cx + 8, base - 24, 6, 22, Rgb8::hex(0xB9AC8E));
            rect(pix, cx - 9, base - 21, 18, 9, Rgb8::hex(0x2A2A26));
            rect(pix, cx - 8, base - 20, 16, 7, WATER_LIGHT);
            rect(pix, cx - 8, base - 20, 16, 1, CREAM);
            rect(pix, cx - 18, base - 29, 36, 5, RIDE_RED);
            rect(pix, cx - 18, base - 32, 36, 3, CREAM);
            rect(pix, cx - 10, base - 38, 20, 6, RIDE_RED_DARK);
            rect(pix, cx - 8, base - 36, 16, 1, GOLD);
        }
        ObjectSprite::FlumeChute => {
            p::shadow(pix, cx as f32 + 3.0, base as f32 + 1.0, 34.0, 10.0, INK, 75);
            rect(pix, cx - 26, base - 24, 4, 24, WOOD_DARK);
            rect(pix, cx + 14, base - 18, 4, 18, WOOD_DARK);
            let pts = [
                ((cx - 34) as f32, (base - 6) as f32),
                ((cx - 10) as f32, (base - 18) as f32),
                ((cx + 12) as f32, (base - 12) as f32),
                ((cx + 34) as f32, (base - 2) as f32),
            ];
            line(pix, &pts, WOOD_DARK, 20.0);
            line(pix, &pts, WOOD, 16.0);
            line(pix, &pts, WATER, 10.0);
            line(pix, &pts, WATER_LIGHT, 5.0);
            for (dx, dy) in [(-16, -12), (6, -16), (22, -8)] {
                rect(pix, cx + dx, base + dy, 5, 1, WATER_FOAM);
            }
        }
        ObjectSprite::FlumeBoat => {
            poly(
                pix,
                &[
                    ((cx - 16) as f32, (base - 16) as f32),
                    ((cx + 16) as f32, (base - 16) as f32),
                    ((cx + 11) as f32, (base - 2) as f32),
                    ((cx - 11) as f32, (base - 2) as f32),
                ],
                Rgb8::hex(0x9C6B3F),
            );
            rect(pix, cx - 16, base - 18, 32, 3, WOOD_LIGHT);
            rect(pix, cx - 11, base - 4, 22, 2, WOOD_DARK);
            for (dx, shirt, skin) in [
                (-6, GUEST_SHIRTS[3], SKIN_TONES[0]),
                (5, GUEST_SHIRTS[4], SKIN_TONES[2]),
            ] {
                rect(pix, cx + dx, base - 26, 6, 9, shirt);
                circle(pix, (cx + dx + 3) as f32, (base - 28) as f32, 3.0, skin);
            }
            rect(pix, cx - 14, base - 3, 4, 1, WATER_FOAM);
            rect(pix, cx + 9, base - 3, 5, 1, WATER_FOAM);
        }
        ObjectSprite::TrackStraight | ObjectSprite::TrackTurn | ObjectSprite::TrackLift => {
            draw_track(pix, cx, base, sprite);
        }
        ObjectSprite::CoasterCar => {
            // Wheels sit on the near rail; the body is lit from the upper left.
            circle(pix, (cx - 11) as f32, (base - 4) as f32, 3.0, IRON_DARK);
            circle(pix, (cx + 11) as f32, (base - 4) as f32, 3.0, IRON_DARK);
            p::put(pix, cx - 11, base - 4, p::color(STEEL_LIGHT));
            p::put(pix, cx + 11, base - 4, p::color(STEEL_LIGHT));
            rect(pix, cx - 16, base - 12, 32, 6, RIDE_RED_DARK);
            poly(
                pix,
                &[
                    ((cx - 17) as f32, (base - 26) as f32),
                    ((cx + 13) as f32, (base - 26) as f32),
                    ((cx + 19) as f32, (base - 11) as f32),
                    ((cx - 17) as f32, (base - 11) as f32),
                ],
                RIDE_RED,
            );
            poly(
                pix,
                &[
                    ((cx - 17) as f32, (base - 26) as f32),
                    ((cx - 6) as f32, (base - 26) as f32),
                    ((cx - 6) as f32, (base - 11) as f32),
                    ((cx - 17) as f32, (base - 11) as f32),
                ],
                RIDE_RED_LIGHT,
            );
            rect(pix, cx - 17, base - 14, 36, 2, CREAM);
            rect(pix, cx - 12, base - 36, 8, 10, CREAM_DARK);
            rect(pix, cx + 2, base - 36, 8, 10, CREAM_DARK);
            circle(pix, (cx - 8) as f32, (base - 39) as f32, 3.5, SKIN_TONES[0]);
            circle(pix, (cx + 6) as f32, (base - 39) as f32, 3.5, SKIN_TONES[2]);
            rect(pix, cx - 11, base - 42, 7, 2, HAIR);
            rect(pix, cx + 3, base - 42, 7, 2, HAIR_DARK);
        }
        ObjectSprite::StallBurger => {
            stall(pix, cx, base, RIDE_RED, Rgb8::hex(0xE0B040), Symbol::Burger);
        }
        ObjectSprite::StallDrinks => {
            stall(
                pix,
                cx,
                base,
                Rgb8::hex(0x2F5FA8),
                Rgb8::hex(0x8FD3F4),
                Symbol::Cup,
            );
        }
        ObjectSprite::StallBalloon => {
            stall(
                pix,
                cx,
                base,
                Rgb8::hex(0x7B4A9E),
                Rgb8::hex(0xD99A2B),
                Symbol::Balloon,
            );
        }
        ObjectSprite::StallRestroom => {
            stall(pix, cx, base, Rgb8::hex(0x2A8A78), CREAM, Symbol::Restroom);
        }
        ObjectSprite::EntranceSign => {
            park_sign(pix, cx, base, Rgb8::hex(0x2A8A78), 1);
        }
        ObjectSprite::ExitSign => {
            park_sign(pix, cx, base, RIDE_RED, -1);
        }
        ObjectSprite::GuestFrame(..) | ObjectSprite::StaffFrame(..) => {}
    }

    p::outline(pix, ox, oy, cell, cell, p::color(INK));
}

// --------------------------------------------------------------- object parts

/// A carousel horse on its brass pole, facing right.
fn carousel_horse(pix: &mut Pixmap, x: i32, foot: i32, saddle: Rgb8) {
    let body = Rgb8::hex(0xF3EAD8);
    let shadow = Rgb8::hex(0xCFC2A8);
    for dx in [-6, -3, 3, 6] {
        rect(pix, x + dx, foot - 6, 2, 6, shadow);
    }
    rect(pix, x - 9, foot - 14, 18, 8, body);
    rect(pix, x - 9, foot - 8, 18, 2, shadow);
    rect(pix, x + 5, foot - 21, 4, 8, body);
    rect(pix, x + 8, foot - 22, 4, 4, body);
    rect(pix, x + 5, foot - 21, 2, 6, BARK);
    p::put(pix, x + 10, foot - 21, p::color(INK));
    rect(pix, x - 11, foot - 14, 3, 7, BARK);
    rect(pix, x - 3, foot - 16, 7, 2, GOLD);
    rect(pix, x - 3, foot - 14, 7, 3, saddle);
    rect(pix, x - 1, foot - 27, 2, 27, GOLD);
    p::put(pix, x - 1, foot - 28, p::color(GOLD));
}

#[derive(Clone, Copy)]
enum Symbol {
    Burger,
    Cup,
    Balloon,
    Restroom,
}

/// A striped-awning kiosk: body, hatch, counter, scalloped awning and sign.
fn stall(pix: &mut Pixmap, cx: i32, base: i32, awning: Rgb8, sign: Rgb8, symbol: Symbol) {
    p::shadow(pix, cx as f32 + 3.0, base as f32 + 1.0, 30.0, 9.0, INK, 80);
    rect(pix, cx - 30, base - 46, 3, 46, WOOD_DARK);
    rect(pix, cx + 27, base - 46, 3, 46, WOOD_DARK);
    rect(pix, cx - 26, base - 44, 52, 38, CREAM);
    rect(pix, cx - 26, base - 44, 8, 38, tint(CREAM, 0.22));
    rect(pix, cx + 16, base - 44, 10, 38, CREAM_DARK);
    rect(pix, cx + 24, base - 44, 2, 38, shade(CREAM, 0.22));
    // Serving hatch.
    rect(pix, cx - 18, base - 38, 36, 12, Rgb8::hex(0x2A2A26));
    rect(pix, cx - 18, base - 38, 36, 1, Rgb8::hex(0x141412));
    // Counter.
    rect(pix, cx - 28, base - 26, 56, 4, WOOD_LIGHT);
    rect(pix, cx - 28, base - 22, 56, 4, WOOD);
    rect(pix, cx - 28, base - 18, 56, 3, WOOD_DARK);
    // Awning with alternating stripes and scallops.
    rect(pix, cx - 31, base - 50, 62, 9, awning);
    for i in 0..5 {
        rect(pix, cx - 31 + i * 13, base - 50, 6, 9, CREAM);
    }
    for i in 0..5 {
        let x = cx - 26 + i * 13;
        circle(
            pix,
            x as f32,
            (base - 41) as f32,
            5.0,
            if i % 2 == 0 { awning } else { CREAM },
        );
    }
    // Sign board above the awning.
    rect(pix, cx - 21, base - 68, 42, 18, shade(sign, 0.35));
    rect(pix, cx - 19, base - 66, 38, 14, sign);
    rect(pix, cx - 19, base - 66, 38, 1, tint(sign, 0.35));
    match symbol {
        Symbol::Burger => {
            rect(pix, cx - 9, base - 64, 18, 4, Rgb8::hex(0xE0B040));
            rect(pix, cx - 8, base - 63, 16, 1, Rgb8::hex(0xF2D07A));
            rect(pix, cx - 10, base - 60, 20, 3, Rgb8::hex(0x6B3A22));
            rect(pix, cx - 9, base - 57, 18, 4, Rgb8::hex(0xE0B040));
        }
        Symbol::Cup => {
            poly(
                pix,
                &[
                    ((cx - 7) as f32, (base - 64) as f32),
                    ((cx + 7) as f32, (base - 64) as f32),
                    ((cx + 5) as f32, (base - 52) as f32),
                    ((cx - 5) as f32, (base - 52) as f32),
                ],
                CREAM,
            );
            rect(pix, cx - 7, base - 64, 14, 2, RIDE_RED);
            rect(pix, cx + 4, base - 64, 2, 5, CREAM);
        }
        Symbol::Balloon => {
            circle(pix, cx as f32, (base - 59) as f32, 6.0, RIDE_RED_LIGHT);
            circle(
                pix,
                (cx - 2) as f32,
                (base - 61) as f32,
                2.0,
                tint(RIDE_RED_LIGHT, 0.4),
            );
            line(
                pix,
                &[
                    (cx as f32, (base - 53) as f32),
                    ((cx + 3) as f32, (base - 46) as f32),
                ],
                INK_SOFT,
                1.0,
            );
        }
        Symbol::Restroom => {
            for dx in [-7, 7] {
                circle(pix, (cx + dx) as f32, (base - 62) as f32, 2.0, CREAM);
                rect(pix, cx + dx - 2, base - 59, 4, 6, CREAM);
                p::put(pix, cx + dx - 2, base - 53, p::color(CREAM));
                p::put(pix, cx + dx + 1, base - 53, p::color(CREAM));
            }
        }
    }
}

/// The park entrance/exit board: two posts, a rimmed board and a cream arrow.
fn park_sign(pix: &mut Pixmap, cx: i32, base: i32, board: Rgb8, dir: i32) {
    p::shadow(pix, cx as f32 + 3.0, base as f32 + 1.0, 30.0, 7.0, INK, 70);
    rect(pix, cx - 24, base - 34, 5, 34, WOOD_DARK);
    rect(pix, cx + 19, base - 34, 5, 34, WOOD_DARK);
    rect(pix, cx - 24, base - 34, 2, 34, WOOD);
    rect(pix, cx + 19, base - 34, 2, 34, WOOD);
    rect(pix, cx - 28, base - 58, 56, 26, shade(board, 0.35));
    rect(pix, cx - 26, base - 56, 52, 22, board);
    rect(pix, cx - 26, base - 56, 52, 2, tint(board, 0.3));
    let arrow = [
        (cx - 13, base - 50),
        (cx + 1, base - 50),
        (cx + 1, base - 53),
        (cx + 12, base - 45),
        (cx + 1, base - 37),
        (cx + 1, base - 40),
        (cx - 13, base - 40),
    ];
    let pts: Vec<(f32, f32)> = arrow
        .iter()
        .map(|(x, y)| {
            let x = if dir > 0 { *x } else { cx - (*x - cx) };
            (x as f32, *y as f32)
        })
        .collect();
    poly(pix, &pts, CREAM);
    for x in [cx - 23, cx + 21] {
        p::put(pix, x, base - 52, p::color(GOLD));
        p::put(pix, x, base - 36, p::color(GOLD));
    }
}

/// Coaster track: sleepers, two chunky rails, optionally a lift chain.
fn draw_track(pix: &mut Pixmap, cx: i32, base: i32, sprite: ObjectSprite) {
    let turn = matches!(sprite, ObjectSprite::TrackTurn);
    let lift = matches!(sprite, ObjectSprite::TrackLift);
    let pts: Vec<(f32, f32)> = if turn {
        (0..=10)
            .map(|i| {
                let t = i as f32 / 10.0;
                let x = cx as f32 - 32.0 + t * 64.0;
                let y = base as f32 - 4.0 - (t * std::f32::consts::PI).sin() * 8.0;
                (x, y)
            })
            .collect()
    } else {
        vec![
            ((cx - 32) as f32, (base - 2) as f32),
            ((cx + 32) as f32, (base - 14) as f32),
        ]
    };

    for i in 0..=6 {
        let (x, y) = sample(&pts, i as f32 / 6.0);
        line(pix, &[(x, y - 6.0), (x + 1.0, y + 6.0)], WOOD_DARK, 4.0);
        line(pix, &[(x, y - 6.0), (x + 1.0, y + 6.0)], WOOD, 2.0);
    }
    for off in [-4.0f32, 4.0] {
        let shifted: Vec<(f32, f32)> = pts.iter().map(|(x, y)| (*x, y + off)).collect();
        line(pix, &shifted, RAIL_DARK, 4.0);
        line(pix, &shifted, RAIL, 2.0);
        let glint: Vec<(f32, f32)> = pts.iter().map(|(x, y)| (*x, y + off - 1.0)).collect();
        line(pix, &glint, RAIL_LIGHT, 1.0);
    }
    if lift {
        for i in 0..=12 {
            let (x, y) = sample(&pts, i as f32 / 12.0);
            rect(pix, x as i32, y as i32 - 1, 2, 2, GOLD);
        }
    }
}

fn sample(points: &[(f32, f32)], t: f32) -> (f32, f32) {
    if points.len() == 2 {
        let (a, b) = (points[0], points[1]);
        return (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
    }
    let last = points.len() - 1;
    let scaled = t.clamp(0.0, 1.0) * last as f32;
    let i = (scaled as usize).min(last - 1);
    let f = scaled - i as f32;
    let (a, b) = (points[i], points[i + 1]);
    (a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f)
}

// -------------------------------------------------------------------- people
//
// Guests are cell-anchored sprites with the feet at the bottom of the cell.
// Proportions follow the 1999 sprites: a seven-pixel head, a short torso and
// visibly separated legs, with a tiny contact shadow.

pub fn people_sheet() -> Pixmap {
    let mut pix = Pixmap::new(PEOPLE_SHEET_SIZE.0, PEOPLE_SHEET_SIZE.1).expect("people sheet");
    for shirt in 0..GUEST_ROWS as u8 {
        for dir in [Dir::East, Dir::South, Dir::West, Dir::North] {
            for frame in 0..2u8 {
                let index = guest_index(shirt, dir, frame);
                let ox = (index % PEOPLE_COLS) as i32 * PEOPLE_CELL_W as i32;
                let oy = (index / PEOPLE_COLS) as i32 * PEOPLE_CELL_H as i32;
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
                let ox = (index % PEOPLE_COLS) as i32 * PEOPLE_CELL_W as i32;
                let oy = (index / PEOPLE_COLS) as i32 * PEOPLE_CELL_H as i32;
                let (shirt, skin) = match kind {
                    StaffKind::Handyman => (Rgb8::hex(0x2A8A78), SKIN_TONES[1]),
                    StaffKind::Mechanic => (Rgb8::hex(0x2F5FA8), SKIN_TONES[2]),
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
    ox: i32,
    oy: i32,
    dir: Dir,
    frame: u8,
    shirt: Rgb8,
    skin: Rgb8,
    staff: bool,
) {
    let cx = ox + PEOPLE_CELL_W as i32 / 2;
    let feet = oy + PEOPLE_CELL_H as i32 - 4;
    let swing = if frame == 0 { -1 } else { 1 };
    let lean = match dir {
        Dir::East => 1,
        Dir::West => -1,
        _ => 0,
    };

    p::shadow(pix, cx as f32, feet as f32 + 1.0, 7.0, 2.5, INK, 55);

    // Legs and shoes.
    rect(pix, cx - 4 + swing, feet - 9, 3, 7, TROUSER);
    rect(pix, cx + 1 - swing, feet - 9, 3, 7, TROUSER_DARK);
    rect(pix, cx - 4 + swing, feet - 2, 4, 2, SHOE);
    rect(pix, cx + 1 - swing, feet - 2, 4, 2, SHOE);

    // Torso, lit from the left.
    let top = feet - 18;
    rect(pix, cx - 5, top, 10, 10, shirt);
    rect(pix, cx - 5, top, 3, 10, tint(shirt, 0.15));
    rect(pix, cx + 3, top, 2, 10, shade(shirt, 0.22));
    if staff {
        // A cream apron stripe makes staff readable at a glance.
        rect(pix, cx - 5, top + 1, 10, 2, tint(shirt, 0.45));
        rect(pix, cx - 1, top + 3, 2, 5, tint(shirt, 0.45));
    }

    // Swinging arms with bare hands.
    let arm = tint(shirt, 0.06);
    rect(pix, cx - 7 + swing, top + 1, 2, 6, arm);
    rect(pix, cx + 5 - swing, top + 1, 2, 6, arm);
    rect(pix, cx - 7 + swing, top + 7, 2, 2, skin);
    rect(pix, cx + 5 - swing, top + 7, 2, 2, skin);

    // Head and hair.
    let hx = cx + lean;
    let head_y = top - 4;
    circle(pix, hx as f32, head_y as f32, 4.0, skin);
    match dir {
        Dir::South => {
            rect(pix, hx - 4, head_y - 4, 8, 3, HAIR);
            rect(pix, hx - 4, head_y - 2, 2, 2, HAIR);
            rect(pix, hx + 3, head_y - 2, 2, 2, HAIR);
            p::put(pix, hx - 2, head_y, p::color(INK));
            p::put(pix, hx + 2, head_y, p::color(INK));
            p::put(pix, hx, head_y + 2, p::color(shade(skin, 0.35)));
        }
        Dir::North => {
            circle(pix, hx as f32, head_y as f32, 4.0, HAIR);
            rect(pix, hx - 3, head_y + 3, 6, 1, skin);
        }
        Dir::East => {
            rect(pix, hx - 4, head_y - 4, 8, 3, HAIR);
            rect(pix, hx - 4, head_y - 2, 3, 3, HAIR);
            p::put(pix, hx + 2, head_y, p::color(INK));
        }
        Dir::West => {
            rect(pix, hx - 4, head_y - 4, 8, 3, HAIR);
            rect(pix, hx + 1, head_y - 2, 3, 3, HAIR);
            p::put(pix, hx - 2, head_y, p::color(INK));
        }
    }

    if staff {
        let cap = tint(shirt, 0.35);
        rect(pix, hx - 4, head_y - 5, 8, 2, cap);
        let brim = match dir {
            Dir::East => hx + 2,
            Dir::West => hx - 5,
            _ => hx - 1,
        };
        rect(pix, brim, head_y - 4, 4, 1, shade(cap, 0.3));
    }

    p::outline(
        pix,
        ox,
        oy,
        PEOPLE_CELL_W as i32,
        PEOPLE_CELL_H as i32,
        p::color(INK),
    );
}
