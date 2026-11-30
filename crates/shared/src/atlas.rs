//! Sprite-sheet layout shared by the art generator (`gen_art`) and the renderer
//! (`game`).
//!
//! Both sides read these constants, so a sheet and the code that slices it can
//! never drift apart: change a cell size here and both ends follow.

use crate::ids::{GroundSprite, ObjectSprite};
use crate::types::{Dir, StaffKind};

/// Isometric tile footprint in pixels. Tiles are 2:1 diamonds.
pub const TILE_W: u32 = 64;
pub const TILE_H: u32 = 32;

// ------------------------------------------------------------------- ground

pub const GROUND_SHEET: &str = "art/ground.png";
pub const GROUND_COLS: u32 = 9;

/// Column of a ground tile inside [`GROUND_SHEET`].
pub fn ground_index(sprite: GroundSprite) -> u32 {
    match sprite {
        GroundSprite::GrassA => 0,
        GroundSprite::GrassB => 1,
        GroundSprite::GrassC => 2,
        GroundSprite::Path => 3,
        GroundSprite::PathCorner => 4,
        GroundSprite::PathEnd => 5,
        GroundSprite::Queue => 6,
        GroundSprite::Water => 7,
        GroundSprite::GrassWorn => 8,
    }
}

/// Ground tile a grass tile should use, chosen deterministically from a tile
/// coordinate so the lawn has texture without any runtime randomness.
pub fn grass_variant(x: i32, y: i32) -> GroundSprite {
    // A cheap integer hash, mixed so neighbouring tiles do not fall into the
    // diagonal bands a plain multiply/xor produces. Identical on every platform.
    let mut h = x.wrapping_mul(0x2C92_77B5) ^ y.wrapping_mul(0x6C8E_9CF5);
    h ^= h >> 15;
    h = h.wrapping_mul(0x0045_D9F3);
    h ^= h >> 13;
    let h = h as u32;

    // Low-frequency worn patches: two-tile blocks, and only some tiles inside
    // them, so the lawn gets bare scuffs instead of a checkerboard.
    let patch = ((x >> 1).wrapping_mul(0x3721_9153) ^ (y >> 1).wrapping_mul(0x5032_1221)) as u32;
    if (patch >> 11).is_multiple_of(23) && (h >> 9).is_multiple_of(11) {
        return GroundSprite::GrassWorn;
    }

    match (h >> 7) % 3 {
        0 => GroundSprite::GrassA,
        1 => GroundSprite::GrassB,
        _ => GroundSprite::GrassC,
    }
}

// ------------------------------------------------------------------ objects

pub const OBJECT_SHEET: &str = "art/objects.png";
pub const OBJECT_CELL: u32 = 160;
pub const OBJECT_COLS: u32 = 8;

/// Cell index of a static object sprite, or `None` for the per-frame people
/// sprites (which live in [`PEOPLE_SHEET`]).
pub fn object_index(sprite: ObjectSprite) -> Option<u32> {
    let index = match sprite {
        ObjectSprite::Tree => 0,
        ObjectSprite::Bench => 1,
        ObjectSprite::Bin => 2,
        ObjectSprite::Lamp => 3,
        ObjectSprite::CarouselBase => 4,
        ObjectSprite::CarouselCanopy => 5,
        ObjectSprite::ShipBase => 6,
        ObjectSprite::ShipArm => 7,
        ObjectSprite::ShipBoat => 8,
        ObjectSprite::WheelBase => 9,
        ObjectSprite::WheelSpoke => 10,
        ObjectSprite::WheelPod => 11,
        ObjectSprite::FlumeChute => 12,
        ObjectSprite::FlumeBoat => 13,
        ObjectSprite::TrackStraight => 14,
        ObjectSprite::TrackTurn => 15,
        ObjectSprite::TrackLift => 16,
        ObjectSprite::CoasterCar => 17,
        ObjectSprite::StallBurger => 18,
        ObjectSprite::StallDrinks => 19,
        ObjectSprite::StallBalloon => 20,
        ObjectSprite::StallRestroom => 21,
        ObjectSprite::EntranceSign => 22,
        ObjectSprite::ExitSign => 23,
        ObjectSprite::GuestFrame(..) | ObjectSprite::StaffFrame(..) => return None,
    };
    Some(index)
}

// ------------------------------------------------------------------- people

pub const PEOPLE_SHEET: &str = "art/people.png";
pub const PEOPLE_CELL_W: u32 = 32;
pub const PEOPLE_CELL_H: u32 = 48;
pub const PEOPLE_COLS: u32 = 8;

/// One row per shirt colour; `crate::GUEST_SHIRTS` must stay this size.
pub const GUEST_ROWS: u32 = 6;
pub const STAFF_ROW_HANDYMAN: u32 = 6;
pub const STAFF_ROW_MECHANIC: u32 = 7;

/// Cell index for a guest: rows are shirt colours, columns are the four facing
/// directions with two walk frames each.
pub fn guest_index(shirt: u8, dir: Dir, frame: u8) -> u32 {
    let row = (shirt as u32) % GUEST_ROWS;
    row * PEOPLE_COLS + dir.index() as u32 * 2 + (frame & 1) as u32
}

/// Cell index for a staff member, same layout as guests.
pub fn staff_index(kind: StaffKind, dir: Dir, frame: u8) -> u32 {
    let row = match kind {
        StaffKind::Handyman => STAFF_ROW_HANDYMAN,
        StaffKind::Mechanic => STAFF_ROW_MECHANIC,
    };
    row * PEOPLE_COLS + dir.index() as u32 * 2 + (frame & 1) as u32
}

/// Pixel size of a whole people sheet, handy for tests.
pub const PEOPLE_SHEET_SIZE: (u32, u32) = (PEOPLE_COLS * PEOPLE_CELL_W, 8 * PEOPLE_CELL_H);
