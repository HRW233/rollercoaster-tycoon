//! The park data model shared by the simulation, the client and the save format.

use serde::{Deserialize, Serialize};

use crate::ids::{RideId, StallId, TilePos};

/// What a tile's ground layer is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Ground {
    Grass,
    Path,
    Water,
    Queue,
}

impl Ground {
    pub fn walkable(self) -> bool {
        matches!(self, Ground::Path | Ground::Queue)
    }

    pub fn drawable_base(self) -> bool {
        matches!(self, Ground::Grass | Ground::Path | Ground::Queue)
    }
}

/// Something standing on a tile. Only one object per tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Object {
    Scenery(SceneryKind),
    RidePart(RideId),
    RideEntrance(RideId),
    RideExit(RideId),
    Stall(StallId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Tile {
    /// Reserved for future terrain elevation; the simulation is flat for now.
    pub height: i8,
    pub ground: Ground,
    pub object: Option<Object>,
    /// A path tile belonging to a ride's queue line points at that ride.
    pub queue_for: Option<RideId>,
}

impl Object {
    /// Whether this object stops guests from walking over the tile.
    pub fn blocks(self) -> bool {
        match self {
            Object::Scenery(_) | Object::RidePart(_) | Object::Stall(_) => true,
            Object::RideEntrance(_) | Object::RideExit(_) => false,
        }
    }
}

impl Default for Tile {
    fn default() -> Self {
        Self {
            height: 0,
            ground: Ground::Grass,
            object: None,
            queue_for: None,
        }
    }
}

impl Tile {
    pub fn walkable(&self) -> bool {
        self.ground.walkable() && self.object.is_none_or(|o| !o.blocks())
    }

    /// Pathfinding cost in tenths of a tick; queue tiles are free to traverse.
    pub fn walk_cost(&self) -> u32 {
        match self.ground {
            Ground::Queue => 8,
            _ => 10,
        }
    }

    pub fn is_occupied(&self) -> bool {
        self.object.is_some_and(|o| o.blocks())
    }
}

macro_rules! named_enum {
    (
        $(#[$meta:meta])*
        $name:ident { $( $variant:ident => $label:literal ),* $(,)? }
        all = $n:literal
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        pub enum $name {
            $( $variant ),*
        }

        impl $name {
            pub const ALL: [$name; $n] = [ $( $name::$variant ),* ];

            pub fn label(self) -> &'static str {
                match self {
                    $( $name::$variant => $label ),*
                }
            }

            pub fn index(self) -> usize {
                self as usize
            }

            pub fn from_index(i: usize) -> Option<Self> {
                Self::ALL.get(i).copied()
            }
        }
    };
}

named_enum! {
    /// The five rides in the park.
    RideKind {
        Carousel => "Meadow Carousel",
        SwingingShip => "Galleon Swing",
        FerrisWheel => "Skywheel",
        LogFlume => "Splashback Falls",
        Coaster => "Timber Rattler"
    }
    all = 5
}

named_enum! {
    /// Concession stalls.
    StallKind {
        Burger => "Burger Barn",
        Drinks => "Fizzy Fountain",
        Balloon => "Balloon Basket",
        Restroom => "Rest Stop"
    }
    all = 4
}

named_enum! {
    /// Park staff.
    StaffKind {
        Handyman => "Handyman",
        Mechanic => "Mechanic"
    }
    all = 2
}

named_enum! {
    /// Placeable scenery.
    SceneryKind {
        Tree => "Tree",
        Bench => "Bench",
        Bin => "Litter Bin",
        Lamp => "Lamp Post"
    }
    all = 4
}

impl StallKind {
    /// Which guest need this stall serves.
    pub fn need(self) -> Need {
        match self {
            StallKind::Burger => Need::Hunger,
            StallKind::Drinks => Need::Thirst,
            StallKind::Balloon => Need::Fun,
            StallKind::Restroom => Need::Bladder,
        }
    }
}

/// The five tracked guest needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Need {
    Hunger,
    Thirst,
    Bladder,
    Energy,
    Fun,
}

impl Need {
    pub const ALL: [Need; 5] = [
        Need::Hunger,
        Need::Thirst,
        Need::Bladder,
        Need::Energy,
        Need::Fun,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Need::Hunger => "Hunger",
            Need::Thirst => "Thirst",
            Need::Bladder => "Bladder",
            Need::Energy => "Energy",
            Need::Fun => "Fun",
        }
    }

    pub fn index(self) -> usize {
        self as usize
    }
}

/// Explicit guest state machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GuestState {
    Arriving,
    SeekingRide,
    Queuing,
    Riding,
    SeekingFood,
    SeekingDrink,
    SeekingToilet,
    Wandering,
    Leaving,
}

impl GuestState {
    pub fn label(self) -> &'static str {
        match self {
            GuestState::Arriving => "Arriving",
            GuestState::SeekingRide => "Seeking a ride",
            GuestState::Queuing => "Queuing",
            GuestState::Riding => "Riding",
            GuestState::SeekingFood => "Looking for food",
            GuestState::SeekingDrink => "Looking for a drink",
            GuestState::SeekingToilet => "Looking for a restroom",
            GuestState::Wandering => "Wandering",
            GuestState::Leaving => "Leaving",
        }
    }
}

/// Ride life cycle: `Closed -> Testing -> Open -> Broken -> Repaired`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RideStatus {
    Closed,
    Testing,
    Open,
    Broken,
    Repaired,
}

impl RideStatus {
    pub fn label(self) -> &'static str {
        match self {
            RideStatus::Closed => "Closed",
            RideStatus::Testing => "Testing",
            RideStatus::Open => "Open",
            RideStatus::Broken => "Broken down",
            RideStatus::Repaired => "Inspected",
        }
    }

    pub fn can_sell_tickets(self) -> bool {
        self == RideStatus::Open
    }
}

/// Simulation speed control.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Speed {
    Paused,
    Normal,
    Fast,
    Ultra,
}

impl Speed {
    pub const ALL: [Speed; 4] = [Speed::Paused, Speed::Normal, Speed::Fast, Speed::Ultra];

    pub fn ticks_per_frame(self) -> u32 {
        match self {
            Speed::Paused => 0,
            Speed::Normal => 1,
            Speed::Fast => 2,
            Speed::Ultra => 4,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Speed::Paused => "Paused",
            Speed::Normal => "1x",
            Speed::Fast => "2x",
            Speed::Ultra => "4x",
        }
    }
}

/// Which direction a guest is facing; the art generator bakes four frames.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Dir {
    /// Towards +x (screen right-down).
    East,
    /// Towards +y (screen left-down).
    South,
    West,
    North,
}

impl Dir {
    pub fn from_delta(dx: i32, dy: i32) -> Dir {
        if dx.abs() >= dy.abs() {
            if dx >= 0 {
                Dir::East
            } else {
                Dir::West
            }
        } else if dy >= 0 {
            Dir::South
        } else {
            Dir::North
        }
    }

    pub fn index(self) -> u8 {
        match self {
            Dir::East => 0,
            Dir::South => 1,
            Dir::West => 2,
            Dir::North => 3,
        }
    }

    pub fn delta(self) -> (i32, i32) {
        match self {
            Dir::East => (1, 0),
            Dir::South => (0, 1),
            Dir::West => (-1, 0),
            Dir::North => (0, -1),
        }
    }
}

/// A coaster track piece produced from a blueprint plus a length setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TrackPiece {
    pub pos: TilePos,
    pub dir: Dir,
    pub kind: TrackKind,
    /// Sequential index along the circuit; the train moves by increasing this.
    pub order: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TrackKind {
    Straight,
    GentleTurn,
    LiftHill,
}

/// Timestamp in the park's calendar.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Calendar {
    /// Total elapsed simulation ticks.
    pub tick: u64,
}

impl Calendar {
    pub fn month_index(self) -> u64 {
        self.tick / crate::TICKS_PER_MONTH
    }

    pub fn month(self) -> u32 {
        (self.month_index() % 12) as u32 + 1
    }

    pub fn year(self) -> u32 {
        (self.month_index() / 12) as u32 + 1
    }

    pub fn label(self) -> String {
        const MONTHS: [&str; 12] = [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ];
        format!(
            "{} Year {}",
            MONTHS[(self.month() - 1) as usize],
            self.year()
        )
    }

    pub fn day_fraction(self) -> f32 {
        (self.tick % crate::TICKS_PER_MONTH) as f32 / crate::TICKS_PER_MONTH as f32
    }
}

/// Ride scores, computed from the ride type plus surroundings.
#[derive(Debug, Default, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RideScores {
    pub excitement: f32,
    pub intensity: f32,
    pub nausea: f32,
}

/// Events the simulation reports to whatever is driving it (UI toasts, logs).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum SimEvent {
    RideBrokeDown {
        ride: RideId,
        name: String,
    },
    RideFixed {
        ride: RideId,
        name: String,
    },
    RideTested {
        ride: RideId,
        name: String,
    },
    GuestVeryUnhappy {
        guest: u32,
        reason: String,
    },
    GuestVandalised {
        pos: TilePos,
    },
    LitterDropped {
        pos: TilePos,
    },
    MonthEnded {
        month: u32,
        year: u32,
        profit: i64,
        cash: i64,
    },
    ResearchComplete {
        name: String,
    },
    Bankrupt,
    LoanTaken {
        amount: i64,
    },
}

/// A guest name is generated, never copied from anywhere.
pub const GUEST_FIRST: [&str; 24] = [
    "Ada", "Bo", "Cleo", "Dev", "Eli", "Fern", "Gus", "Hana", "Iris", "Jo", "Kit", "Lex", "Mira",
    "Ned", "Opal", "Pax", "Quin", "Rae", "Sol", "Tam", "Uma", "Vic", "Wren", "Zed",
];
pub const GUEST_LAST: [&str; 16] = [
    "Alder", "Bramble", "Cobb", "Dune", "Elm", "Fenn", "Grove", "Holt", "Ivy", "Juniper", "Kell",
    "Lark", "Moss", "Nettle", "Oak", "Pike",
];
