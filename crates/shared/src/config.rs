//! Balance tables. All gameplay numbers live here so tuning never needs a code hunt.

use crate::types::{RideKind, SceneryKind, StaffKind, StallKind};

pub const START_CASH: i64 = 12_000;
pub const PARK_NAME: &str = "Sunset Meadows";
pub const PATH_COST: i64 = 12;
pub const BULLDOZE_COST: i64 = 4;
pub const LOAN_PRINCIPAL: i64 = 10_000;
pub const LOAN_INTEREST_BPS: i64 = 250; // 2.5% of outstanding principal per month
pub const MAX_LOANS: usize = 3;
pub const ENTRY_FEE_DEFAULT: i64 = 0;
pub const AUTOSAVE_MONTHS: u32 = 6;
pub const RESEARCH_PER_MONTH: u32 = 22;

/// Guests never let a need go above this before they act on it.
pub const NEED_ACT_THRESHOLD: f32 = 0.45;

pub struct RideSpec {
    pub kind: RideKind,
    pub name: &'static str,
    /// Footprint in tiles (width, height), always axis aligned.
    pub footprint: (i32, i32),
    /// Build cost before track length multipliers.
    pub cost: i64,
    pub capacity: u32,
    /// Ticks for one complete ride cycle (load + ride + unload).
    pub cycle_ticks: u32,
    pub ticket_default: i64,
    pub running_cost: i64,
    pub excitement: f32,
    pub intensity: f32,
    pub nausea: f32,
    /// Per-tick break chance while running, scaled by reliability upgrades.
    pub break_chance: f32,
    /// Research points required before the ride appears in the build menu.
    pub research: u32,
    /// Rough visual height in tiles, used for depth sorting and drawing.
    pub height: f32,
    /// Cost per extra track tile (coaster family only).
    pub track_cost: i64,
}

pub const RIDE_SPECS: [RideSpec; 5] = [
    RideSpec {
        kind: RideKind::Carousel,
        name: "Meadow Carousel",
        footprint: (3, 3),
        cost: 1_400,
        capacity: 12,
        cycle_ticks: 62,
        ticket_default: 3,
        running_cost: 90,
        excitement: 2.6,
        intensity: 1.1,
        nausea: 0.6,
        break_chance: 0.0020,
        research: 0,
        height: 1.0,
        track_cost: 0,
    },
    RideSpec {
        kind: RideKind::SwingingShip,
        name: "Galleon Swing",
        footprint: (4, 3),
        cost: 2_100,
        capacity: 16,
        cycle_ticks: 74,
        ticket_default: 4,
        running_cost: 130,
        excitement: 4.1,
        intensity: 3.2,
        nausea: 2.4,
        break_chance: 0.0026,
        research: 0,
        height: 2.2,
        track_cost: 0,
    },
    RideSpec {
        kind: RideKind::FerrisWheel,
        name: "Skywheel",
        footprint: (3, 3),
        cost: 2_600,
        capacity: 24,
        cycle_ticks: 88,
        ticket_default: 4,
        running_cost: 150,
        excitement: 3.8,
        intensity: 1.4,
        nausea: 0.9,
        break_chance: 0.0022,
        research: 90,
        height: 3.4,
        track_cost: 0,
    },
    RideSpec {
        kind: RideKind::LogFlume,
        name: "Splashback Falls",
        footprint: (6, 4),
        cost: 3_400,
        capacity: 8,
        cycle_ticks: 82,
        ticket_default: 6,
        running_cost: 210,
        excitement: 5.6,
        intensity: 3.9,
        nausea: 1.8,
        break_chance: 0.0030,
        research: 200,
        height: 1.6,
        track_cost: 0,
    },
    RideSpec {
        kind: RideKind::Coaster,
        name: "Timber Rattler",
        footprint: (8, 6),
        cost: 4_800,
        capacity: 12,
        cycle_ticks: 112,
        ticket_default: 8,
        running_cost: 320,
        excitement: 7.2,
        intensity: 5.1,
        nausea: 2.6,
        break_chance: 0.0034,
        research: 340,
        height: 2.6,
        track_cost: 55,
    },
];

pub fn ride_spec(kind: RideKind) -> &'static RideSpec {
    &RIDE_SPECS[kind.index()]
}

pub struct StallSpec {
    pub kind: StallKind,
    pub name: &'static str,
    pub cost: i64,
    /// Default sale price shown on the info window.
    pub price_default: i64,
    /// Cost of the goods for one sale.
    pub unit_cost: i64,
    /// Ticks a guest spends at the counter.
    pub serve_ticks: u32,
    /// How much of the need one purchase satisfies.
    pub relief: f32,
    pub research: u32,
    pub footprint: (i32, i32),
}

pub const STALL_SPECS: [StallSpec; 4] = [
    StallSpec {
        kind: StallKind::Burger,
        name: "Burger Barn",
        cost: 480,
        price_default: 5,
        unit_cost: 2,
        serve_ticks: 14,
        relief: 0.85,
        research: 0,
        footprint: (1, 1),
    },
    StallSpec {
        kind: StallKind::Drinks,
        name: "Fizzy Fountain",
        cost: 380,
        price_default: 3,
        unit_cost: 1,
        serve_ticks: 10,
        relief: 0.8,
        research: 0,
        footprint: (1, 1),
    },
    StallSpec {
        kind: StallKind::Balloon,
        name: "Balloon Basket",
        cost: 320,
        price_default: 4,
        unit_cost: 1,
        serve_ticks: 8,
        relief: 0.55,
        research: 0,
        footprint: (1, 1),
    },
    StallSpec {
        kind: StallKind::Restroom,
        name: "Rest Stop",
        cost: 420,
        price_default: 2,
        unit_cost: 0,
        serve_ticks: 12,
        relief: 0.95,
        research: 0,
        footprint: (1, 1),
    },
];

pub fn stall_spec(kind: StallKind) -> &'static StallSpec {
    &STALL_SPECS[kind.index()]
}

pub struct StaffSpec {
    pub kind: StaffKind,
    pub name: &'static str,
    pub wage: i64,
    pub hire_cost: i64,
    /// Tiles walked per tick, in hundredths.
    pub speed: u32,
    /// Radius they consider "their patch".
    pub patrol_radius: i32,
}

pub const STAFF_SPECS: [StaffSpec; 2] = [
    StaffSpec {
        kind: StaffKind::Handyman,
        name: "Handyman",
        wage: 45,
        hire_cost: 120,
        speed: 30,
        patrol_radius: 7,
    },
    StaffSpec {
        kind: StaffKind::Mechanic,
        name: "Mechanic",
        wage: 85,
        hire_cost: 220,
        speed: 34,
        patrol_radius: 12,
    },
];

pub fn staff_spec(kind: StaffKind) -> &'static StaffSpec {
    &STAFF_SPECS[kind.index()]
}

pub fn scenery_cost(kind: SceneryKind) -> i64 {
    match kind {
        SceneryKind::Tree => 18,
        SceneryKind::Bench => 26,
        SceneryKind::Bin => 30,
        SceneryKind::Lamp => 34,
    }
}

/// Scenery adds to the excitement of nearby rides and to the park's tidiness.
pub fn scenery_appeal(kind: SceneryKind) -> f32 {
    match kind {
        SceneryKind::Tree => 0.35,
        SceneryKind::Bench => 0.2,
        SceneryKind::Bin => 0.15,
        SceneryKind::Lamp => 0.25,
    }
}

/// Fixed research order: each entry is (label, points needed).
pub const RESEARCH_ORDER: [(&str, u32); 5] = [
    ("Skywheel", 90),
    ("Splashback Falls", 200),
    ("Timber Rattler", 340),
    ("Park advertising", 470),
    ("Litter patrol upgrade", 620),
];

/// Guest spawn rate: base chance per tick, multiplied by park rating.
pub const GUEST_SPAWN_BASE: f32 = 0.055;
/// Cash a guest arrives with.
pub const GUEST_CASH_MIN: i64 = 28;
pub const GUEST_CASH_MAX: i64 = 140;

/// Needs rise (get worse) at these rates per tick.
pub const NEED_RATES: [f32; 5] = [0.0028, 0.0038, 0.0030, 0.0022, 0.0020];

/// Ticks a guest spends walking one tile.
pub const TILE_TICKS: u32 = 4;

/// Lowest per-tile walking cost, used to scale the A* heuristic.
pub const fn config_min_walk_cost() -> u32 {
    8
}

/// Pathfinding work allowed per tick across every guest, in node expansions.
pub const PATH_BUDGET_PER_TICK: u32 = 4_000;

/// How often (ticks) a queuing guest re-evaluates whether to keep waiting.
pub const PATIENCE_RECHECK: u32 = 25;
