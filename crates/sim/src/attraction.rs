//! Ride and stall state plus their per-tick cycles.

use rand::Rng;
use serde::{Deserialize, Serialize};
use shared::*;

use crate::guest;
use crate::{ExpenseLine, IncomeLine, World};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RidePhase {
    Idle,
    Boarding,
    Running,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ride {
    pub id: RideId,
    pub kind: RideKind,
    pub origin: TilePos,
    pub footprint: (i32, i32),
    pub entrance: TilePos,
    pub exit: TilePos,
    pub status: RideStatus,
    pub price: i64,
    pub queue: Vec<GuestId>,
    pub riders: Vec<GuestId>,
    pub phase: RidePhase,
    pub timer: u32,
    pub cycle_ticks: u32,
    pub reliability: f32,
    pub breakdowns: u32,
    pub rides_given: u32,
    pub income: i64,
    pub scores: RideScores,
    pub track: Vec<TrackPiece>,
    pub track_len: u32,
    pub mechanic: Option<StaffId>,
    pub repair_progress: u32,
    pub queue_tiles: Vec<TilePos>,
    pub scenery_bonus: f32,
    pub opened_once: bool,
}

impl Ride {
    pub fn capacity(&self) -> u32 {
        ride_spec(self.kind).capacity
    }

    pub fn queue_slots(&self) -> u32 {
        self.capacity() * 2 + 6
    }

    pub fn accepts_queuers(&self) -> bool {
        self.status == RideStatus::Open && (self.queue.len() as u32) < self.queue_slots()
    }

    pub fn center(&self) -> TilePos {
        TilePos::new(
            self.origin.x + self.footprint.0 / 2,
            self.origin.y + self.footprint.1 / 2,
        )
    }

    pub fn tiles(&self) -> impl Iterator<Item = TilePos> + '_ {
        let (w, h) = self.footprint;
        let origin = self.origin;
        (0..h).flat_map(move |dy| (0..w).map(move |dx| TilePos::new(origin.x + dx, origin.y + dy)))
    }

    /// 0..1 progress through the current ride cycle, for the renderer.
    pub fn cycle_progress(&self) -> f32 {
        if self.cycle_ticks == 0 {
            return 0.0;
        }
        match self.phase {
            RidePhase::Running => {
                1.0 - (self.timer as f32 / self.cycle_ticks as f32).clamp(0.0, 1.0)
            }
            RidePhase::Boarding => 0.0,
            RidePhase::Idle => 0.0,
        }
    }

    pub fn status_label(&self) -> &'static str {
        self.status.label()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Stall {
    pub id: StallId,
    pub kind: StallKind,
    pub pos: TilePos,
    /// Path tile guests stand on to be served.
    pub serve_pos: TilePos,
    pub price: i64,
    pub income: i64,
    pub sales: u32,
    pub stock_cost_paid: i64,
}

impl Stall {
    pub fn name(&self) -> &'static str {
        stall_spec(self.kind).name
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SceneryState {
    pub pos: TilePos,
    pub kind: SceneryKind,
    /// Litter bins fill up and need a handyman.
    pub fill: u8,
    pub broken: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Litter {
    pub pos: TilePos,
    pub age: u32,
}

/// Build a coaster circuit inside the ride footprint: an oval loop with a lift
/// hill on the long straight. `length` is the number of track pieces the player
/// bought (12..=36), which scales cost, excitement and the actual circuit.
pub fn generate_track(origin: TilePos, footprint: (i32, i32), length: u32) -> Vec<TrackPiece> {
    let (w, h) = footprint;
    let mut pieces = Vec::with_capacity(length as usize);
    let perim: Vec<TilePos> = {
        let mut ring = Vec::new();
        for x in 0..w {
            ring.push(TilePos::new(origin.x + x, origin.y));
        }
        for y in 1..h {
            ring.push(TilePos::new(origin.x + w - 1, origin.y + y));
        }
        for x in (0..w - 1).rev() {
            ring.push(TilePos::new(origin.x + x, origin.y + h - 1));
        }
        for y in (1..h - 1).rev() {
            ring.push(TilePos::new(origin.x, origin.y + y));
        }
        ring
    };
    if perim.is_empty() {
        return pieces;
    }
    let count = length.max(8) as usize;
    for i in 0..count {
        let pos = perim[i % perim.len()];
        let next = perim[(i + 1) % perim.len()];
        let dir = Dir::from_delta(next.x - pos.x, next.y - pos.y);
        let kind = if i == 0 {
            TrackKind::LiftHill
        } else if pos.x != origin.x && pos.x != origin.x + w - 1
            || pos.y != origin.y && pos.y != origin.y + h - 1
        {
            TrackKind::Straight
        } else if (pos.x == origin.x || pos.x == origin.x + w - 1)
            && (pos.y == origin.y || pos.y == origin.y + h - 1)
        {
            TrackKind::GentleTurn
        } else {
            TrackKind::Straight
        };
        pieces.push(TrackPiece {
            pos,
            dir,
            kind,
            order: i as u16,
        });
    }
    pieces
}

/// Score a ride from its type plus the scenery around it.
pub fn score_ride(kind: RideKind, track_len: u32, scenery_bonus: f32) -> RideScores {
    let spec = ride_spec(kind);
    let length_bonus = if kind == RideKind::Coaster {
        let extra = (track_len as f32 - 12.0).max(0.0);
        extra * 0.09
    } else {
        0.0
    };
    RideScores {
        excitement: spec.excitement + length_bonus + scenery_bonus,
        intensity: spec.intensity + length_bonus * 0.7,
        nausea: spec.nausea + length_bonus * 0.35 + scenery_bonus * 0.15,
    }
}

/// Per-tick ride logic: testing timers, boarding, the ride cycle and breakdowns.
pub fn tick_rides(world: &mut World) {
    let mut events: Vec<SimEvent> = Vec::new();
    for ri in 0..world.rides.len() {
        match world.rides[ri].status {
            RideStatus::Closed | RideStatus::Broken | RideStatus::Repaired => continue,
            RideStatus::Testing => {
                if world.rides[ri].timer > 0 {
                    world.rides[ri].timer -= 1;
                } else {
                    world.rides[ri].status = RideStatus::Open;
                    world.rides[ri].phase = RidePhase::Boarding;
                    world.rides[ri].timer = 30;
                    events.push(SimEvent::RideTested {
                        ride: world.rides[ri].id,
                        name: ride_spec(world.rides[ri].kind).name.to_string(),
                    });
                }
                continue;
            }
            RideStatus::Open => {}
        }

        // Boarding: pull guests from the queue until full or the window closes.
        if world.rides[ri].phase == RidePhase::Boarding {
            let ride_id = world.rides[ri].id;
            let price = world.rides[ri].price;
            let capacity = world.rides[ri].capacity();
            loop {
                if world.rides[ri].riders.len() as u32 >= capacity {
                    break;
                }
                let Some(front) = world.rides[ri].queue.first().copied() else {
                    break;
                };
                let gi = match world.guest_index(front) {
                    Some(i) => i,
                    None => {
                        world.rides[ri].queue.remove(0);
                        continue;
                    }
                };
                if world.guests[gi].cash < price {
                    // Priced out at the gate: leave the queue, a little annoyed.
                    world.rides[ri].queue.remove(0);
                    world.guests[gi].state = GuestState::Wandering;
                    world.guests[gi].queue_ride = None;
                    world.guests[gi].happiness = (world.guests[gi].happiness - 0.12).max(0.0);
                    world.guests[gi].thought = "Can't afford the ticket";
                    world.guests[gi].wander_ticks = 10;
                    continue;
                }
                world.rides[ri].queue.remove(0);
                world.guests[gi].cash -= price;
                world.guests[gi].spent += price;
                world.rides[ri].income += price;
                world.rides[ri].riders.push(front);
                guest::board_ride(world, gi, ride_id);
                world.finance.earn(price, IncomeLine::Tickets);
                world.stats.ticket_income += price;
            }
            world.update_queue_positions_for(ri);

            if world.rides[ri].timer > 0 {
                world.rides[ri].timer -= 1;
            }
            let full = world.rides[ri].riders.len() as u32 >= capacity;
            let empty_timeout = world.rides[ri].timer == 0 && !world.rides[ri].riders.is_empty();
            if full || empty_timeout {
                world.rides[ri].phase = RidePhase::Running;
                world.rides[ri].timer = world.rides[ri].cycle_ticks;
            } else if world.rides[ri].timer == 0 {
                world.rides[ri].timer = 25; // keep the gate open for latecomers
            }
        }

        if world.rides[ri].phase == RidePhase::Running {
            if world.rides[ri].timer > 0 {
                world.rides[ri].timer -= 1;
            }
            let reliability = world.rides[ri].reliability;
            let break_chance =
                ride_spec(world.rides[ri].kind).break_chance * (1.0 + (1.0 - reliability) * 6.0);
            let broke = world.rng.random::<f32>() < break_chance;
            if broke {
                let ride_id = world.rides[ri].id;
                let name = ride_spec(world.rides[ri].kind).name.to_string();
                world.rides[ri].status = RideStatus::Broken;
                world.rides[ri].breakdowns += 1;
                world.rides[ri].phase = RidePhase::Idle;
                world.rides[ri].timer = 0;
                world.rides[ri].mechanic = None;
                // Unload riders, unimpressed.
                let riders = std::mem::take(&mut world.rides[ri].riders);
                let exit = world.rides[ri].exit;
                for rider in riders {
                    if let Some(gi) = world.guest_index(rider) {
                        world.guests[gi].happiness = (world.guests[gi].happiness - 0.25).max(0.0);
                        world.guests[gi].state = GuestState::Wandering;
                        world.guests[gi].ride = None;
                        world.guests[gi].pos = exit;
                        world.guests[gi].prev = exit;
                        world.guests[gi].path.clear();
                        world.guests[gi].path_idx = 0;
                        world.guests[gi].thought = "Stuck on a broken ride!";
                        world.guests[gi].wander_ticks = 12;
                    }
                }
                world.finance.spend(180, ExpenseLine::Running);
                events.push(SimEvent::RideBrokeDown {
                    ride: ride_id,
                    name,
                });
                continue;
            }
            if world.rides[ri].timer == 0 {
                // Cycle complete: riders step off, paid and happy.
                let riders = std::mem::take(&mut world.rides[ri].riders);
                let exit = world.rides[ri].exit;
                let scores = world.rides[ri].scores;
                world.rides[ri].rides_given += riders.len() as u32;
                for rider in riders {
                    if let Some(gi) = world.guest_index(rider) {
                        guest::finish_ride(world, gi, exit, scores);
                    }
                }
                world.rides[ri].phase = RidePhase::Boarding;
                world.rides[ri].timer = 30;
                world.rides[ri].reliability = (world.rides[ri].reliability - 0.0015).max(0.35);
                world.stats.rides_completed += 1;
            }
        }

        // Patience re-check for anyone queuing too long.
        let queue_len = world.rides[ri].queue.len();
        let front_capacity = world.rides[ri].capacity() as usize;
        for slot in 0..queue_len {
            let guest_id = world.rides[ri].queue[slot];
            let Some(gi) = world.guest_index(guest_id) else {
                continue;
            };
            world.guests[gi].wait_ticks = world.guests[gi].wait_ticks.saturating_add(1);
            let tolerance = 260 + 30 * slot as u32;
            let impatient = world.guests[gi].wait_ticks > tolerance
                && slot >= front_capacity
                && world.rng.random::<f32>() < 0.02;
            if impatient {
                world.rides[ri].queue.remove(slot);
                world.guests[gi].state = GuestState::Wandering;
                world.guests[gi].queue_ride = None;
                world.guests[gi].happiness = (world.guests[gi].happiness - 0.09).max(0.0);
                world.guests[gi].thought = "Queue is too slow";
                world.guests[gi].wander_ticks = 10;
                if world.guests[gi].happiness < 0.14 {
                    events.push(SimEvent::GuestVeryUnhappy {
                        guest: world.guests[gi].id.raw(),
                        reason: format!("gave up on {}", ride_spec(world.rides[ri].kind).name),
                    });
                }
                break;
            }
        }
        world.update_queue_positions_for(ri);
    }
    world.events.extend(events);
}

/// Stall sales bookkeeping. Called by guests when they buy something.
pub fn record_sale(world: &mut World, stall_id: StallId, price: i64) {
    let Some(si) = world.stall_index(stall_id) else {
        return;
    };
    world.stalls[si].income += price;
    world.stalls[si].sales += 1;
    let unit_cost = stall_spec(world.stalls[si].kind).unit_cost;
    world.stalls[si].stock_cost_paid += unit_cost;
    world.finance.earn(price, IncomeLine::Stalls);
    world.finance.spend(unit_cost, ExpenseLine::Restock);
    world.stats.stall_income += price;
}
