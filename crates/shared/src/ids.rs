//! Entity identifiers and grid coordinates.

use serde::{Deserialize, Serialize};

/// A tile on the park grid. `x` grows right-down, `y` grows left-down; screen
/// space is derived by an isometric projection, never stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct TilePos {
    pub x: i32,
    pub y: i32,
}

impl TilePos {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }

    pub fn manhattan(self, other: TilePos) -> i32 {
        (self.x - other.x).abs() + (self.y - other.y).abs()
    }

    pub fn distance(self, other: TilePos) -> f32 {
        let dx = (self.x - other.x) as f32;
        let dy = (self.y - other.y) as f32;
        (dx * dx + dy * dy).sqrt()
    }

    pub fn in_bounds(self, size: i32) -> bool {
        self.x >= 0 && self.y >= 0 && self.x < size && self.y < size
    }

    /// Four-connected neighbours, in a fixed order so pathfinding is stable.
    pub fn neighbours(self) -> [TilePos; 4] {
        [
            TilePos::new(self.x + 1, self.y),
            TilePos::new(self.x, self.y + 1),
            TilePos::new(self.x - 1, self.y),
            TilePos::new(self.x, self.y - 1),
        ]
    }

    pub fn index(self, size: i32) -> Option<usize> {
        if self.in_bounds(size) {
            Some((self.y * size + self.x) as usize)
        } else {
            None
        }
    }
}

macro_rules! id_type {
    ($name:ident) => {
        #[derive(
            Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
        )]
        pub struct $name(pub u32);

        impl $name {
            pub fn raw(self) -> u32 {
                self.0
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                write!(f, "{}", self.0)
            }
        }
    };
}

id_type!(GuestId);
id_type!(StaffId);
id_type!(RideId);
id_type!(StallId);

/// Handle returned by the art generator for a sprite, stable across runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Sprite {
    Ground(GroundSprite),
    Object(ObjectSprite),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GroundSprite {
    GrassA,
    GrassB,
    GrassC,
    Path,
    PathCorner,
    PathEnd,
    Queue,
    Water,
    /// A grass tile with a trodden dirt patch, so large lawns are not uniform.
    GrassWorn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ObjectSprite {
    Tree,
    Bench,
    Bin,
    Lamp,
    CarouselBase,
    CarouselCanopy,
    ShipBase,
    ShipArm,
    ShipBoat,
    WheelBase,
    WheelSpoke,
    WheelPod,
    FlumeChute,
    FlumeBoat,
    TrackStraight,
    TrackTurn,
    TrackLift,
    CoasterCar,
    StallBurger,
    StallDrinks,
    StallBalloon,
    StallRestroom,
    GuestFrame(u8, u8),
    StaffFrame(u8, u8),
    EntranceSign,
    ExitSign,
}
