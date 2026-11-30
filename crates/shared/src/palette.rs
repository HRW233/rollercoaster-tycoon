//! The project palette. Every colour in the game comes from here.
//!
//! The ramps are deliberately narrow and earthy: four grass shades, a warm
//! paving set, deep water and a small wood/steel set. Print-era sprites only
//! ever looked right with a limited palette, so the art generator picks from
//! these constants rather than inventing shades at the call site.

use serde::{Deserialize, Serialize};

/// Straight 8-bit sRGB colour, the serialisable form used across the workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rgb8 {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb8 {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    /// `0xRRGGBB` literal helper.
    pub const fn hex(v: u32) -> Self {
        Self {
            r: ((v >> 16) & 0xff) as u8,
            g: ((v >> 8) & 0xff) as u8,
            b: (v & 0xff) as u8,
        }
    }

    pub fn to_array(self) -> [u8; 3] {
        [self.r, self.g, self.b]
    }

    /// Linear-ish blend used for tinting sprites and shading tiles.
    pub fn lerp(self, other: Rgb8, t: f32) -> Rgb8 {
        let t = t.clamp(0.0, 1.0);
        let f = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
        Rgb8::new(f(self.r, other.r), f(self.g, other.g), f(self.b, other.b))
    }
}

// ------------------------------------------------------------------- grass

/// Muted park green, the lit face of a lawn tile. Deliberately duller than a
/// modern "grass green": the 1999 lawn sat between olive and moss.
pub const GRASS: Rgb8 = Rgb8::hex(0x6C9C46);
/// Sunlit blades and the top edge of a tile.
pub const GRASS_LIGHT: Rgb8 = Rgb8::hex(0x8CBA5B);
/// Blade shadow and the lower edge of a tile.
pub const GRASS_DARK: Rgb8 = Rgb8::hex(0x4E7834);
/// Deeper clumps and the outline between grass and dirt.
pub const GRASS_DEEP: Rgb8 = Rgb8::hex(0x3A5C26);
/// The darkest grass, used for the deep rim of a worn patch.
pub const GRASS_SHADE: Rgb8 = Rgb8::hex(0x2B451C);

// -------------------------------------------------------------------- dirt

pub const DIRT: Rgb8 = Rgb8::hex(0x8A7550);
pub const DIRT_DARK: Rgb8 = Rgb8::hex(0x665439);
pub const DIRT_LIGHT: Rgb8 = Rgb8::hex(0xA5926A);

// -------------------------------------------------------------------- path

/// Pale concrete paving, the main pedestrian colour. Slightly warm grey, not
/// sand: the original footpaths were cast slabs, not gravel.
pub const PATH: Rgb8 = Rgb8::hex(0xB9AE94);
pub const PATH_LIGHT: Rgb8 = Rgb8::hex(0xD2C7AC);
pub const PATH_DARK: Rgb8 = Rgb8::hex(0xA1967E);
/// The joint between paving slabs.
pub const PATH_SHADE: Rgb8 = Rgb8::hex(0x837A64);
/// The hard curb along the two lower edges of a path tile.
pub const PATH_EDGE: Rgb8 = Rgb8::hex(0x57503E);

// ------------------------------------------------------------------- water

/// Deep lake blue.
pub const WATER: Rgb8 = Rgb8::hex(0x2A6B9C);
/// Mid-depth banding.
pub const WATER_MID: Rgb8 = Rgb8::hex(0x3C86B4);
/// Sun glint, also the top edge of a water tile.
pub const WATER_LIGHT: Rgb8 = Rgb8::hex(0x7FC4DC);
/// Ripple foam.
pub const WATER_FOAM: Rgb8 = Rgb8::hex(0xDCEFF7);
/// The bottom of the lake and the lower tile edge.
pub const WATER_DARK: Rgb8 = Rgb8::hex(0x1C4E74);

// -------------------------------------------------------------------- misc

pub const SKY_TOP: Rgb8 = Rgb8::hex(0xFFD9A0);
pub const SKY_BOTTOM: Rgb8 = Rgb8::hex(0x7FC6E8);
/// Sprite outline and interface ink.
pub const INK: Rgb8 = Rgb8::hex(0x20242B);
pub const INK_SOFT: Rgb8 = Rgb8::hex(0x4A5261);
pub const ACCENT: Rgb8 = Rgb8::hex(0xD9822B);
pub const POSITIVE: Rgb8 = Rgb8::hex(0x3F9E6A);
pub const NEGATIVE: Rgb8 = Rgb8::hex(0xC8453E);
pub const WARN: Rgb8 = Rgb8::hex(0xE0B040);
/// Interface chrome: the taupe-grey plates of the original windows, with a
/// lighter bevel face and a darker edge.
pub const PANEL: Rgb8 = Rgb8::hex(0xA79A85);
pub const PANEL_LIGHT: Rgb8 = Rgb8::hex(0xC6BAA2);
pub const PANEL_DARK: Rgb8 = Rgb8::hex(0x7E7361);
/// Warm off-white used for highlights and painted trim.
pub const CREAM: Rgb8 = Rgb8::hex(0xF2E6C6);
pub const WHITE: Rgb8 = Rgb8::hex(0xFFFFFF);

/// Tint variants used for guest/staff palette swaps (deterministic per guest).
pub const GUEST_SHIRTS: [Rgb8; 6] = [
    Rgb8::hex(0xC4453C),
    Rgb8::hex(0x2F5FA8),
    Rgb8::hex(0xD99A2B),
    Rgb8::hex(0x7B4A9E),
    Rgb8::hex(0x2A8A78),
    Rgb8::hex(0xC25A81),
];
pub const SKIN_TONES: [Rgb8; 4] = [
    Rgb8::hex(0xEDC4A0),
    Rgb8::hex(0xD8A077),
    Rgb8::hex(0xA9744B),
    Rgb8::hex(0x6F4A2F),
];
