//! Guest state, needs and the utility-based decision loop.

use rand::Rng;
use serde::{Deserialize, Serialize};
use shared::*;

use crate::World;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GuestGoal {
    None,
    Ride(RideId),
    Stall(StallId),
    Wander,
    Exit,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Guest {
    pub id: GuestId,
    pub name: String,
    pub shirt: u8,
    pub skin: u8,
    pub state: GuestState,
    pub pos: TilePos,
    pub prev: TilePos,
    pub step_progress: f32,
    pub dir: Dir,
    pub anim: u8,
    pub path: Vec<TilePos>,
    pub path_idx: usize,
    pub path_version: u32,
    pub needs: [f32; 5],
    pub cash: i64,
    pub happiness: f32,
    pub fun: f32,
    /// Personal taste for thrill rides, 0.8..1.2, fixed at spawn.
    pub taste: f32,
    pub in_park_ticks: u32,
    pub target: Option<TilePos>,
    pub goal: GuestGoal,
    pub queue_ride: Option<RideId>,
    pub queue_slot: usize,
    pub wait_ticks: u32,
    pub ride: Option<RideId>,
    pub ride_ticks: u32,
    pub wander_ticks: u32,
    pub spent: i64,
    pub gave_up: u32,
    pub despawn: bool,
    /// Purely cosmetic UI line, not part of the saved state.
    #[serde(skip, default = "default_thought")]
    pub thought: &'static str,
}

fn default_thought() -> &'static str {
    "Looking around"
}

impl Guest {
    pub fn new(id: GuestId, name: String, pos: TilePos, rng: &mut impl Rng) -> Self {
        let mut needs = [0.0f32; 5];
        for slot in needs.iter_mut() {
            *slot = rng.random_range(0.0..0.35);
        }
        Self {
            id,
            name,
            shirt: rng.random_range(0..shared::GUEST_SHIRTS.len() as u8),
            skin: rng.random_range(0..shared::SKIN_TONES.len() as u8),
            state: GuestState::Arriving,
            pos,
            prev: pos,
            step_progress: 0.0,
            dir: Dir::North,
            anim: 0,
            path: Vec::with_capacity(24),
            path_idx: 0,
            path_version: 0,
            needs,
            cash: rng.random_range(GUEST_CASH_MIN..=GUEST_CASH_MAX),
            happiness: 0.62,
            fun: 0.15,
            taste: rng.random_range(0.8..1.2),
            in_park_ticks: 0,
            target: None,
            goal: GuestGoal::None,
            queue_ride: None,
            queue_slot: 0,
            wait_ticks: 0,
            ride: None,
            ride_ticks: 0,
            wander_ticks: 0,
            spent: 0,
            gave_up: 0,
            despawn: false,
            thought: "Just arrived",
        }
    }

    pub fn need(&self, need: Need) -> f32 {
        self.needs[need.index()]
    }

    pub fn add_need(&mut self, need: Need, delta: f32) {
        let slot = &mut self.needs[need.index()];
        *slot = (*slot + delta).clamp(0.0, 1.0);
    }

    pub fn relieve(&mut self, need: Need, amount: f32) {
        self.add_need(need, -amount);
    }

    /// Target happiness from needs and accumulated fun, 0..1.
    pub fn target_happiness(&self) -> f32 {
        let hunger = 1.0 - self.need(Need::Hunger);
        let thirst = 1.0 - self.need(Need::Thirst);
        let bladder = 1.0 - self.need(Need::Bladder);
        let energy = 1.0 - self.need(Need::Energy);
        let fun = self.fun.clamp(0.0, 1.0);
        (0.18 * hunger + 0.16 * thirst + 0.12 * bladder + 0.16 * energy + 0.38 * fun)
            .clamp(0.0, 1.0)
    }

    pub fn is_at_end_of_path(&self) -> bool {
        self.path_idx >= self.path.len()
    }
}

/// Per-tick need decay. Rates live in `shared::config` so playtesting can tune
/// them without touching this logic.
pub fn decay_needs(guest: &mut Guest, tick: u64) {
    // A slow day/night-ish rhythm: energy drains faster later in the month so
    // parks visibly empty out and refill.
    let cycle = ((tick as f32 * 0.02).sin() * 0.25 + 1.0).clamp(0.5, 1.5);
    for need in Need::ALL {
        let rate = NEED_RATES[need.index()];
        let scale = match need {
            Need::Energy => cycle,
            _ => 1.0,
        };
        guest.add_need(need, rate * scale);
    }
    // Fun fades slowly; it is replenished by rides and balloons.
    guest.fun = (guest.fun - 0.0006).max(0.0);
    // Guests get peckish in a hurry when the park has food on offer.
    guest.happiness = guest.happiness.clamp(0.0, 1.0);
    let target = guest.target_happiness();
    guest.happiness += (target - guest.happiness) * 0.02;
    guest.happiness = guest.happiness.clamp(0.0, 1.0);
}

/// Advance a guest one sub-tile step. Returns true when they land on a new tile.
pub fn advance(guest: &mut Guest) -> bool {
    if guest.is_at_end_of_path() {
        return false;
    }
    guest.step_progress += 1.0 / TILE_TICKS as f32;
    if guest.step_progress < 1.0 {
        return false;
    }
    guest.step_progress -= 1.0;
    let prev = guest.pos;
    let next = guest.path[guest.path_idx];
    guest.path_idx += 1;
    guest.prev = prev;
    guest.pos = next;
    guest.dir = Dir::from_delta(next.x - prev.x, next.y - prev.y);
    guest.anim = guest.anim.wrapping_add(1) % 4;
    true
}

/// Everything a guest does when they are not on a ride or in a queue.
pub fn tick_guest(world: &mut World, i: usize) {
    {
        let g = &mut world.guests[i];
        if g.state == GuestState::Riding || g.state == GuestState::Queuing {
            return;
        }
        g.in_park_ticks = g.in_park_ticks.saturating_add(1);
        decay_needs(g, world.calendar.tick);
    }
    // The path graph changed under our feet: re-path once, immediately.
    if world.guests[i].path_version != world.path_version
        && !world.guests[i].path.is_empty()
        && world.guests[i].target.is_some()
    {
        let target = world.guests[i].target.unwrap();
        let goal = world.guests[i].goal;
        install_path(world, i, target, goal);
    }
    if advance(&mut world.guests[i]) {
        if world.guests[i].state == GuestState::Wandering {
            world.maybe_vandalise(i);
        }
        on_arrive(world, i);
    } else if world.guests[i].is_at_end_of_path() {
        // No path at all: decide what to do.
        on_arrive(world, i);
    }
}

/// Reset movement bookkeeping when a new path is installed.
fn install_path(world: &mut World, i: usize, target: TilePos, goal: GuestGoal) -> bool {
    let start = world.guests[i].pos;
    let mut path = std::mem::take(&mut world.guests[i].path);
    let found = world
        .astar
        .find_path(&world.grid, start, target, &mut world.pf_budget, &mut path);
    let g = &mut world.guests[i];
    g.path = path;
    if found {
        g.path_idx = 1.min(g.path.len());
        g.target = Some(target);
        g.step_progress = 0.0;
        g.prev = start;
        g.goal = goal;
        g.path_version = world.path_version;
        g.thought = "On my way";
    } else {
        g.path_idx = 0;
        g.target = None;
        g.goal = GuestGoal::None;
        g.gave_up = g.gave_up.saturating_add(1);
        g.thought = "Can't get there";
    }
    found
}

fn on_arrive(world: &mut World, i: usize) {
    let state = world.guests[i].state;
    let at_end = world.guests[i].is_at_end_of_path();
    match state {
        GuestState::SeekingRide => {
            if !at_end {
                return;
            }
            match world.guests[i].goal {
                GuestGoal::Ride(ride_id) => try_enter_queue(world, i, ride_id),
                _ => decide(world, i),
            }
        }
        GuestState::SeekingFood | GuestState::SeekingDrink | GuestState::SeekingToilet => {
            if !at_end {
                return;
            }
            match world.guests[i].goal {
                GuestGoal::Stall(stall_id) => use_stall(world, i, stall_id),
                _ => decide(world, i),
            }
        }
        GuestState::Wandering | GuestState::Arriving => {
            if at_end {
                decide(world, i);
            }
        }
        GuestState::Leaving if at_end => {
            world.guests[i].despawn = true;
        }
        _ => {}
    }
}

fn try_enter_queue(world: &mut World, i: usize, ride_id: RideId) {
    let Some(ride) = world.ride(ride_id) else {
        decide(world, i);
        return;
    };
    if !ride.accepts_queuers() {
        world.guests[i].thought = "Ride is closed";
        decide(world, i);
        return;
    }
    if ride.queue.len() as u32 >= ride.queue_slots() {
        world.guests[i].thought = "Queue is full";
        decide(world, i);
        return;
    }
    let price = ride.price;
    let guest_cash = world.guests[i].cash;
    if price > guest_cash {
        world.guests[i].thought = "Too pricey";
        decide(world, i);
        return;
    }
    world.push_queue(ride_id, world.guests[i].id);
    let g = &mut world.guests[i];
    g.state = GuestState::Queuing;
    g.queue_ride = Some(ride_id);
    g.wait_ticks = 0;
    g.path.clear();
    g.path_idx = 0;
    g.target = None;
    g.goal = GuestGoal::Ride(ride_id);
    g.thought = "Waiting for my turn";
    world.update_queue_positions(ride_id);
}

fn use_stall(world: &mut World, i: usize, stall_id: StallId) {
    let Some(stall) = world.stall(stall_id) else {
        decide(world, i);
        return;
    };
    let kind = stall.kind;
    let price = stall.price;
    let relief = stall_spec(kind).relief;
    let guest_cash = world.guests[i].cash;
    let pos = world.guests[i].pos;
    if price > guest_cash {
        world.guests[i].thought = "Can't afford it";
        decide(world, i);
        return;
    }
    world.sell_to_guest(stall_id, price);
    {
        let guest = &mut world.guests[i];
        guest.cash -= price;
        guest.spent += price;
        guest.relieve(kind.need(), relief);
        guest.fun = (guest.fun
            + if kind == StallKind::Balloon {
                0.22
            } else {
                0.03
            })
        .min(1.0);
        guest.thought = match kind {
            StallKind::Burger => "That hit the spot",
            StallKind::Drinks => "Nice and cold",
            StallKind::Balloon => "Love this balloon",
            StallKind::Restroom => "Much better",
        };
    }
    // Eating and drinking near a bin is tidy; otherwise litter happens.
    if matches!(kind, StallKind::Burger | StallKind::Drinks) {
        let roll: f32 = world.rng.random();
        let near_bin = world.nearby_bin(pos, 2);
        if roll < 0.42 && !near_bin {
            world.drop_litter(pos);
            world.guests[i].happiness = (world.guests[i].happiness - 0.01).max(0.0);
        }
    }
    {
        let guest = &mut world.guests[i];
        guest.state = GuestState::Wandering;
        guest.goal = GuestGoal::Wander;
        guest.wander_ticks = 12;
    }
    decide(world, i);
}

/// The utility scorer. Everything is deterministic: rides are examined in id
/// order, and ties resolve to the lower id.
pub fn decide(world: &mut World, i: usize) {
    let (pos, cash, needs, happiness, fun) = {
        let g = &world.guests[i];
        (g.pos, g.cash, g.needs, g.happiness, g.fun)
    };
    let energy_bad = needs[Need::Energy.index()];

    // Leaving conditions, per the brief: broke, exhausted or miserable.
    if cash < 4 || energy_bad > 0.95 || happiness < 0.14 {
        start_leaving(world, i);
        return;
    }

    // Urgent needs get looked after before fun.
    let mut urgent: Option<(Need, f32)> = None;
    for need in [Need::Bladder, Need::Hunger, Need::Thirst, Need::Fun] {
        let value = needs[need.index()];
        if value > NEED_ACT_THRESHOLD {
            let urgency = value
                + match need {
                    Need::Bladder => 0.18,
                    Need::Hunger => 0.12,
                    Need::Thirst => 0.1,
                    _ => 0.0,
                };
            if urgent.is_none_or(|(_, best)| urgency > best) {
                urgent = Some((need, urgency));
            }
        }
    }

    if let Some((need, _)) = urgent {
        let want = match need {
            Need::Hunger => Some(StallKind::Burger),
            Need::Thirst => Some(StallKind::Drinks),
            Need::Bladder => Some(StallKind::Restroom),
            Need::Fun => None,
            Need::Energy => None,
        };
        if let Some(kind) = want {
            if let Some((stall_id, serve)) = world.best_stall(pos, cash, kind) {
                let state = match kind {
                    StallKind::Burger => GuestState::SeekingFood,
                    StallKind::Drinks => GuestState::SeekingDrink,
                    _ => GuestState::SeekingToilet,
                };
                let g = &mut world.guests[i];
                g.state = state;
                g.thought = match kind {
                    StallKind::Burger => "I'm starving",
                    StallKind::Drinks => "So thirsty",
                    _ => "Where's the restroom?",
                };
                install_path(world, i, serve, GuestGoal::Stall(stall_id));
                return;
            }
        }
    }

    // Rides: utility over excitement, price, queue and distance.
    let taste = world.guests[i].taste;
    if let Some((ride_id, entrance)) = world.best_ride(pos, cash, energy_bad, fun, taste) {
        let g = &mut world.guests[i];
        g.state = GuestState::SeekingRide;
        g.thought = "Off to a ride";
        install_path(world, i, entrance, GuestGoal::Ride(ride_id));
        return;
    }

    // Fall back to a snack or souvenir if there is one nearby.
    for kind in [StallKind::Balloon, StallKind::Drinks, StallKind::Burger] {
        if let Some((stall_id, serve)) = world.best_stall(pos, cash, kind) {
            let g = &mut world.guests[i];
            g.state = match kind {
                StallKind::Drinks => GuestState::SeekingDrink,
                _ => GuestState::SeekingFood,
            };
            g.thought = "Let's see what's here";
            install_path(world, i, serve, GuestGoal::Stall(stall_id));
            return;
        }
    }

    wander(world, i);
}

fn wander(world: &mut World, i: usize) {
    let pos = world.guests[i].pos;
    let walkable: Vec<TilePos> = world
        .grid
        .iter_walkable()
        .filter(|p| pos.distance(*p) <= 9.0)
        .collect();
    let g = &mut world.guests[i];
    g.state = GuestState::Wandering;
    g.thought = "Having a stroll";
    if walkable.is_empty() {
        g.wander_ticks = 20;
        g.path.clear();
        g.path_idx = 0;
        return;
    }
    let pick = world.rng.random_range(0..walkable.len());
    let target = walkable[pick];
    install_path(world, i, target, GuestGoal::Wander);
    world.guests[i].wander_ticks = 40;
}

fn start_leaving(world: &mut World, i: usize) {
    let entrance = world.entrance;
    let g = &mut world.guests[i];
    let reason = if g.cash < 4 {
        "I'm out of money"
    } else if g.need(Need::Energy) > 0.95 {
        "I'm exhausted"
    } else {
        "This park is no fun"
    };
    g.state = GuestState::Leaving;
    g.thought = reason;
    g.queue_ride = None;
    if !install_path(world, i, entrance, GuestGoal::Exit) {
        // No route home: leave immediately rather than hang around forever.
        world.guests[i].despawn = true;
    }
}

/// Called by the ride cycle when a guest boards. Returns true if they boarded.
pub fn board_ride(world: &mut World, i: usize, ride_id: RideId) {
    let g = &mut world.guests[i];
    g.state = GuestState::Riding;
    g.ride = Some(ride_id);
    g.ride_ticks = 0;
    g.queue_ride = None;
    g.queue_slot = 0;
    g.path.clear();
    g.path_idx = 0;
    g.thought = "Wheee!";
}

/// Called when a ride cycle ends and the guest steps off.
pub fn finish_ride(world: &mut World, i: usize, exit: TilePos, scores: RideScores) {
    let g = &mut world.guests[i];
    g.state = GuestState::Wandering;
    g.ride = None;
    g.pos = exit;
    g.prev = exit;
    g.step_progress = 0.0;
    g.path.clear();
    g.path_idx = 0;
    g.fun = (g.fun + scores.excitement / 14.0).min(1.0);
    g.relieve(Need::Energy, 0.28);
    g.relieve(Need::Fun, scores.excitement / 12.0);
    g.add_need(Need::Hunger, 0.04);
    g.add_need(Need::Thirst, 0.05);
    if scores.nausea > 2.0 {
        g.add_need(Need::Bladder, 0.06);
    }
    g.happiness = (g.happiness + scores.excitement / 100.0).min(1.0);
    g.wander_ticks = 20;
}
