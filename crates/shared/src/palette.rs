//! The project palette. Every colour in the game comes from here.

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

pub const GRASS: Rgb8 = Rgb8::hex(0x6DBE45);
pub const GRASS_DARK: Rgb8 = Rgb8::hex(0x57A336);
pub const PATH: Rgb8 = Rgb8::hex(0xD9C08C);
pub const PATH_DARK: Rgb8 = Rgb8::hex(0xC0A671);
pub const WATER: Rgb8 = Rgb8::hex(0x3FA9E0);
pub const WATER_DARK: Rgb8 = Rgb8::hex(0x2E86B8);
pub const SKY_TOP: Rgb8 = Rgb8::hex(0xFFD9A0);
pub const SKY_BOTTOM: Rgb8 = Rgb8::hex(0x7FC6E8);
pub const INK: Rgb8 = Rgb8::hex(0x20242B);
pub const INK_SOFT: Rgb8 = Rgb8::hex(0x4A5261);
pub const ACCENT: Rgb8 = Rgb8::hex(0xFF7A2F);
pub const POSITIVE: Rgb8 = Rgb8::hex(0x3FBF7F);
pub const NEGATIVE: Rgb8 = Rgb8::hex(0xE04B4B);
pub const WARN: Rgb8 = Rgb8::hex(0xF2C14E);
pub const PANEL: Rgb8 = Rgb8::hex(0xF7F2E7);
pub const PANEL_DARK: Rgb8 = Rgb8::hex(0xE4DCC9);
pub const WHITE: Rgb8 = Rgb8::hex(0xFFFFFF);

/// Tint variants used for guest/staff palette swaps (deterministic per guest).
pub const GUEST_SHIRTS: [Rgb8; 6] = [
    Rgb8::hex(0xE5533D),
    Rgb8::hex(0x3A7BD5),
    Rgb8::hex(0xF2B33D),
    Rgb8::hex(0x8E5AC8),
    Rgb8::hex(0x2FAE8F),
    Rgb8::hex(0xE8639B),
];
pub const SKIN_TONES: [Rgb8; 4] = [
    Rgb8::hex(0xF1C9A5),
    Rgb8::hex(0xD8A077),
    Rgb8::hex(0xA9744B),
    Rgb8::hex(0x6F4A2F),
];
