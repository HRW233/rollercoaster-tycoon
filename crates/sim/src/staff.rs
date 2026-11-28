//! Handymen and mechanics: task selection, walking, cleaning and repairs.

use rand::Rng;
use serde::{Deserialize, Serialize};
use shared::*;

use crate::{ExpenseLine, World};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StaffTask {
    Idle,
    Clean(TilePos),
    EmptyBin(TilePos),
    Repair(RideId),
    Wander(TilePos),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StaffMember {
    pub id: StaffId,
    pub kind: StaffKind,
    pub name: String,
    pub pos: TilePos,
    pub prev: TilePos,
    pub step_progress: f32,
    pub dir: Dir,
    pub anim: u8,
    pub path: Vec<TilePos>,
    pub path_idx: usize,
    pub task: StaffTask,
    pub cooldown: u32,
    pub wage_paid: i64,
    pub jobs_done: u32,
    #[serde(skip, default = "default_thought")]
    pub thought: &'static str,
}

fn default_thought() -> &'static str {
    "Patrolling"
}

impl StaffMember {
    pub fn new(id: StaffId, kind: StaffKind, name: String, pos: TilePos) -> Self {
        Self {
            id,
            kind,
            name,
            pos,
            prev: pos,
            step_progress: 0.0,
            dir: Dir::East,
            anim: 0,
            path: Vec::with_capacity(16),
            path_idx: 0,
            task: StaffTask::Idle,
            cooldown: 0,
            wage_paid: 0,
            jobs_done: 0,
            thought: "Reporting for duty",
        }
    }

    pub fn is_walking(&self) -> bool {
        self.path_idx < self.path.len()
    }
}

/// Give a staff member a destination. Returns false when no route exists.
fn assign_path(world: &mut World, si: usize, target: TilePos, task: StaffTask) -> bool {
    let start = world.staff[si].pos;
    let mut path = Vec::with_capacity(32);
    let found = world
        .astar
        .find_path(&world.grid, start, target, &mut world.pf_budget, &mut path);
    if found {
        let staff = &mut world.staff[si];
        staff.path = path;
        staff.path_idx = 1.min(staff.path.len());
        staff.step_progress = 0.0;
        staff.prev = start;
        staff.task = task;
    } else {
        world.staff[si].task = StaffTask::Idle;
    }
    found
}

/// Ticks between task re-evaluations for an idle staff member.
const IDLE_RECHECK: u32 = 20;

pub fn tick_staff(world: &mut World) {
    let mut events = Vec::new();
    for si in 0..world.staff.len() {
        if world.staff[si].cooldown > 0 {
            world.staff[si].cooldown -= 1;
        }
        // Move along the current path.
        if world.staff[si].is_walking() {
            let speed = staff_spec(world.staff[si].kind).speed as f32 / 100.0;
            world.staff[si].step_progress += speed;
            if world.staff[si].step_progress >= 1.0 {
                world.staff[si].step_progress -= 1.0;
                let prev = world.staff[si].pos;
                let next = world.staff[si].path[world.staff[si].path_idx];
                world.staff[si].path_idx += 1;
                world.staff[si].prev = prev;
                world.staff[si].pos = next;
                world.staff[si].dir = Dir::from_delta(next.x - prev.x, next.y - prev.y);
                world.staff[si].anim = world.staff[si].anim.wrapping_add(1) % 4;
            }
        }

        let arrived =
            !world.staff[si].is_walking() && !matches!(world.staff[si].task, StaffTask::Idle);
        if arrived {
            let task = world.staff[si].task;
            match task {
                StaffTask::Clean(pos) => {
                    world.remove_litter_at(pos);
                    world.repair_scenery_at(pos);
                    world.staff[si].jobs_done += 1;
                    world.staff[si].cooldown = 4;
                    world.staff[si].task = StaffTask::Idle;
                    world.staff[si].thought = "Tidying up";
                }
                StaffTask::EmptyBin(pos) => {
                    world.empty_bin_at(pos);
                    world.staff[si].jobs_done += 1;
                    world.staff[si].cooldown = 6;
                    world.staff[si].task = StaffTask::Idle;
                    world.staff[si].thought = "Emptying bins";
                }
                StaffTask::Repair(ride_id) => {
                    let Some(ri) = world.ride_index(ride_id) else {
                        world.staff[si].task = StaffTask::Idle;
                        continue;
                    };
                    if world.rides[ri].status != RideStatus::Broken {
                        world.staff[si].task = StaffTask::Idle;
                        continue;
                    }
                    world.rides[ri].repair_progress =
                        world.rides[ri].repair_progress.saturating_add(9);
                    if world.rides[ri].repair_progress >= 100 {
                        world.rides[ri].status = RideStatus::Open;
                        world.rides[ri].phase = crate::RidePhase::Boarding;
                        world.rides[ri].timer = 30;
                        world.rides[ri].reliability = 1.0;
                        world.rides[ri].repair_progress = 0;
                        world.rides[ri].mechanic = None;
                        world.staff[si].jobs_done += 1;
                        world.staff[si].task = StaffTask::Idle;
                        world.staff[si].thought = "All fixed";
                        world.finance.spend(90, ExpenseLine::Running);
                        events.push(SimEvent::RideFixed {
                            ride: ride_id,
                            name: ride_spec(world.rides[ri].kind).name.to_string(),
                        });
                    }
                }
                StaffTask::Wander(_) => {
                    world.staff[si].task = StaffTask::Idle;
                }
                StaffTask::Idle => {}
            }
            continue;
        }

        if !world.staff[si].is_walking() && matches!(world.staff[si].task, StaffTask::Idle) {
            choose_task(world, si);
        }
    }
    world.events.extend(events);
}

fn choose_task(world: &mut World, si: usize) {
    if world.staff[si].cooldown > 0 {
        return;
    }
    let kind = world.staff[si].kind;
    let pos = world.staff[si].pos;
    let radius = staff_spec(kind).patrol_radius;
    match kind {
        StaffKind::Handyman => {
            // Litter first, then broken scenery, then full bins.
            if let Some(target) = world.nearest_litter(pos, radius) {
                if assign_path(world, si, target, StaffTask::Clean(target)) {
                    world.staff[si].thought = "Off to clear some litter";
                    return;
                }
            }
            if let Some(target) = world.nearest_broken_scenery(pos, radius) {
                if assign_path(world, si, target, StaffTask::Clean(target)) {
                    world.staff[si].thought = "Repairing that bench";
                    return;
                }
            }
            if let Some(target) = world.nearest_full_bin(pos, radius) {
                if assign_path(world, si, target, StaffTask::EmptyBin(target)) {
                    world.staff[si].thought = "Bin is overflowing";
                    return;
                }
            }
        }
        StaffKind::Mechanic => {
            if let Some(ride_id) = world.nearest_broken_ride(pos, radius) {
                let entrance = world.rides[world.ride_index(ride_id).unwrap()].entrance;
                if assign_path(world, si, entrance, StaffTask::Repair(ride_id)) {
                    let ri = world.ride_index(ride_id).unwrap();
                    world.rides[ri].mechanic = Some(world.staff[si].id);
                    world.staff[si].thought = "Heading to a breakdown";
                    return;
                }
            }
            // Nothing broken: inspect the least reliable open ride.
            let candidate = world
                .rides
                .iter()
                .filter(|r| r.status == RideStatus::Open && r.reliability < 0.999)
                .min_by(|a, b| {
                    a.reliability
                        .partial_cmp(&b.reliability)
                        .unwrap_or(std::cmp::Ordering::Equal)
                        .then(a.id.raw().cmp(&b.id.raw()))
                })
                .map(|r| (r.id, r.entrance));
            if let Some((id, entrance)) = candidate {
                if assign_path(world, si, entrance, StaffTask::Repair(id)) {
                    world.staff[si].thought = "Routine inspection";
                    return;
                }
            }
        }
    }

    // Idle patrol: stroll somewhere nearby.
    let walkable: Vec<TilePos> = world
        .grid
        .iter_walkable()
        .filter(|p| pos.distance(*p) <= radius as f32)
        .collect();
    if !walkable.is_empty() {
        let pick = world.rng.random_range(0..walkable.len());
        let target = walkable[pick];
        let _ = assign_path(world, si, target, StaffTask::Wander(target));
        world.staff[si].thought = "Patrolling";
    }
    world.staff[si].cooldown = IDLE_RECHECK;
}
