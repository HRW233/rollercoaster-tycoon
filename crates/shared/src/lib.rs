//! Shared data model, save format and branding for Rollercoaster Tycoon.
//!
//! This crate is dependency-light on purpose: it is used by the pure simulation
//! (`sim`), the Bevy client (`game`) and the icon/art tooling, and it must not
//! pull in rendering code.

pub mod atlas;
pub mod branding;
pub mod config;
pub mod ids;
pub mod palette;
pub mod save;
pub mod save_io;
pub mod types;

pub use atlas::*;
pub use branding::*;
pub use config::*;
pub use ids::*;
pub use palette::*;
pub use save::*;
pub use save_io::*;
pub use types::*;

/// Simulation ticks per second. Fixed, independent of frame rate.
pub const TICKS_PER_SEC: u32 = 10;
/// Ticks in one in-game month.
pub const TICKS_PER_MONTH: u64 = 300;
/// Ticks in one in-game year.
pub const TICKS_PER_YEAR: u64 = TICKS_PER_MONTH * 12;
/// Edge length of the (square) park grid in tiles.
pub const MAP_SIZE: i32 = 48;
/// Target guest population cap.
pub const GUEST_CAP: usize = 1500;
