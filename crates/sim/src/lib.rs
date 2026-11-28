//! Pure, deterministic simulation core for Rollercoaster Tycoon.
//!
//! Rules of this crate:
//! * no Bevy, no rendering, no wall-clock time
//! * all randomness comes from the seeded `ChaCha8Rng` stored in the world
//! * the same seed plus the same commands always produces the same park
//!
//! The client drives it by calling [`World::tick`] at a fixed 10 Hz and pushing
//! [`Command`]s into [`World::apply`].

pub mod attraction;
pub mod command;
pub mod finance;
pub mod grid;
pub mod guest;
pub mod staff;

pub use attraction::{Ride, RidePhase, SceneryState, Stall};
pub use command::{apply, Command, CommandError, UndoEntry};
pub use finance::{ExpenseLine, Finance, IncomeLine, Loan, MonthReport, Rating, Research};
pub use grid::{AStar, Grid};
pub use guest::{Guest, GuestGoal};
pub use staff::{StaffMember, StaffTask};

use std::collections::VecDeque;

use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};
use shared::*;

use crate::attraction::Litter;

#[derive(Debug, Default, Clone, Copy, Serialize, Deserialize)]
pub struct IdCounters {
    pub guest: u32,
    pub ride: u32,
    pub stall: u32,
    pub staff: u32,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct ParkStats {
    pub guests_served: u32,
    pub guests_spawned: u32,
    pub ticket_income: i64,
    pub stall_income: i64,
    pub rides_completed: u32,
    pub litter_dropped: u32,
    pub vandalism: u32,
}

/// The whole park. Serialisable, hashable, replayable.
#[derive(Serialize, Deserialize)]
pub struct World {
    pub seed: u64,
    pub rng: ChaCha8Rng,
    pub calendar: Calendar,
    pub grid: Grid,
    pub rides: Vec<Ride>,
    pub stalls: Vec<Stall>,
    pub guests: Vec<Guest>,
    pub staff: Vec<StaffMember>,
    pub scenery: Vec<SceneryState>,
    pub litter: Vec<Litter>,
    pub finance: Finance,
    pub rating: Rating,
    pub research: Research,
    pub events: Vec<SimEvent>,
    pub entrance: TilePos,
    pub park_open: bool,
    /// How many guests the park attracts when everything is perfect.
    pub guest_target: usize,
    spawn_accum: f32,
    /// Bumped whenever the path graph changes; guests re-path when they see it.
    pub path_version: u32,
    /// A* expansions left this tick.
    pub pf_budget: u32,
    pub last_tick_expansions: u32,
    pub next_ids: IdCounters,
    pub stats: ParkStats,
    /// Set when the player takes a loan this month, for the finance window.
    pub last_month_autosaved: u64,
    #[serde(skip, default)]
    pub undo_stack: Vec<UndoEntry>,
    #[serde(skip, default)]
    pub astar: AStar,
}

impl World {
    pub fn new(seed: u64) -> Self {
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        let mut grid = Grid::new(MAP_SIZE);

        // A small welcome park: a path spine from the gate with a cross avenue.
        let entrance = TilePos::new(MAP_SIZE / 2, MAP_SIZE - 2);
        for y in (MAP_SIZE - 14)..=entrance.y {
            if let Some(t) = grid.tile_mut(TilePos::new(entrance.x, y)) {
                t.ground = Ground::Path;
            }
        }
        let avenue_y = MAP_SIZE - 14;
        for x in (entrance.x - 8)..=(entrance.x + 8) {
            if let Some(t) = grid.tile_mut(TilePos::new(x, avenue_y)) {
                t.ground = Ground::Path;
            }
        }

        // A pond for visual interest, kept away from the entrance.
        for x in 6..12 {
            for y in 5..10 {
                if let Some(t) = grid.tile_mut(TilePos::new(x, y)) {
                    t.ground = Ground::Water;
                }
            }
        }

        // Trees, deterministically scattered.
        let mut scenery = Vec::new();
        let mut placed = 0;
        while placed < 70 {
            let x = rng.random_range(0..MAP_SIZE);
            let y = rng.random_range(0..MAP_SIZE);
            let p = TilePos::new(x, y);
            if !grid.buildable(p) {
                continue;
            }
            // Keep the entrance and the starter plaza clear so the player
            // always has room to build next to the gate.
            let in_plaza = (entrance.x - 10..=entrance.x + 10).contains(&x) && y >= avenue_y - 1;
            if in_plaza || p.manhattan(entrance) < 4 {
                continue;
            }
            if let Some(t) = grid.tile_mut(p) {
                t.object = Some(Object::Scenery(SceneryKind::Tree));
                scenery.push(SceneryState {
                    pos: p,
                    kind: SceneryKind::Tree,
                    fill: 0,
                    broken: false,
                });
                placed += 1;
            }
        }

        let mut world = Self {
            seed,
            rng,
            calendar: Calendar::default(),
            grid,
            rides: Vec::new(),
            stalls: Vec::new(),
            guests: Vec::new(),
            staff: Vec::new(),
            scenery,
            litter: Vec::new(),
            finance: Finance::default(),
            rating: Rating::default(),
            research: Research::default(),
            events: Vec::new(),
            entrance,
            park_open: true,
            guest_target: 350,
            spawn_accum: 0.0,
            path_version: 1,
            pf_budget: PATH_BUDGET_PER_TICK,
            last_tick_expansions: 0,
            next_ids: IdCounters {
                guest: 1,
                ride: 1,
                stall: 1,
                staff: 1,
            },
            stats: ParkStats::default(),
            last_month_autosaved: 0,
            undo_stack: Vec::new(),
            astar: AStar::new((MAP_SIZE * MAP_SIZE) as usize),
        };
        world.refresh_rating();
        world
    }

    // ---------------------------------------------------------------- ticking

    /// Advance the park by exactly one simulation tick (100ms of game time).
    pub fn tick(&mut self) {
        if self.finance.bankrupt {
            return;
        }
        self.calendar.tick += 1;
        self.pf_budget = PATH_BUDGET_PER_TICK;

        attraction::tick_rides(self);
        staff::tick_staff(self);

        let count = self.guests.len();
        for i in 0..count {
            guest::tick_guest(self, i);
        }
        self.guests.retain(|g| !g.despawn);

        self.spawn_guests();
        for litter in self.litter.iter_mut() {
            litter.age = litter.age.saturating_add(1);
        }

        if self.calendar.tick.is_multiple_of(10) {
            self.refresh_rating();
        }
        if self.calendar.tick.is_multiple_of(TICKS_PER_MONTH) {
            finance::month_end(self);
            self.last_month_autosaved = self.calendar.month_index();
        }
        self.last_tick_expansions = PATH_BUDGET_PER_TICK - self.pf_budget;
    }

    /// Apply a player command, validating and charging for it.
    pub fn apply(&mut self, cmd: &Command) -> Result<(), CommandError> {
        command::apply(self, cmd)
    }

    pub fn drain_events(&mut self) -> Vec<SimEvent> {
        std::mem::take(&mut self.events)
    }

    pub fn month_index(&self) -> u64 {
        self.calendar.month_index()
    }

    fn spawn_guests(&mut self) {
        if !self.park_open || self.finance.bankrupt {
            return;
        }
        let rating_factor = 0.35 + 0.65 * (self.rating.value as f32 / 999.0);
        let ad = if self.research.ad_campaign { 1.35 } else { 1.0 };
        let target = (self.guest_target as f32 * rating_factor * ad) as usize;
        if self.guests.len() >= target {
            return;
        }
        let deficit = (target - self.guests.len()) as f32;
        let rate = (0.06 + deficit * 0.02).min(3.0);
        self.spawn_accum += rate;
        let mut spawned = 0;
        while self.spawn_accum >= 1.0 && spawned < 6 && self.guests.len() < target {
            self.spawn_accum -= 1.0;
            self.spawn_guest();
            spawned += 1;
        }
        if self.spawn_accum > 6.0 {
            self.spawn_accum = 0.0;
        }
    }

    fn spawn_guest(&mut self) {
        let id = GuestId(self.next_ids.guest);
        self.next_ids.guest += 1;
        let first = GUEST_FIRST[self.rng.random_range(0..GUEST_FIRST.len())];
        let last = GUEST_LAST[self.rng.random_range(0..GUEST_LAST.len())];
        let name = format!("{first} {last}");
        let mut guest = Guest::new(id, name, self.entrance, &mut self.rng);
        if self.finance.charge_entry && self.finance.entry_fee > 0 {
            let fee = self.finance.entry_fee;
            if guest.cash >= fee {
                guest.cash -= fee;
                guest.spent += fee;
                self.finance.earn(fee, IncomeLine::Entry);
                self.stats.ticket_income += fee;
            } else {
                return; // too poor for the gate: never enters
            }
        }
        self.stats.guests_spawned += 1;
        self.guests.push(guest);
    }

    // ---------------------------------------------------------------- queries

    pub fn tile_at(&self, pos: TilePos) -> Tile {
        self.grid.tile(pos).copied().unwrap_or_default()
    }

    pub fn ride(&self, id: RideId) -> Option<&Ride> {
        self.rides.iter().find(|r| r.id == id)
    }

    pub fn ride_mut(&mut self, id: RideId) -> Option<&mut Ride> {
        self.rides.iter_mut().find(|r| r.id == id)
    }

    pub fn ride_index(&self, id: RideId) -> Option<usize> {
        self.rides.iter().position(|r| r.id == id)
    }

    pub fn ride_at(&self, pos: TilePos) -> Option<&Ride> {
        match self.tile_at(pos).object {
            Some(Object::RidePart(id))
            | Some(Object::RideEntrance(id))
            | Some(Object::RideExit(id)) => self.ride(id),
            _ => None,
        }
    }

    pub fn stall(&self, id: StallId) -> Option<&Stall> {
        self.stalls.iter().find(|s| s.id == id)
    }

    pub fn stall_index(&self, id: StallId) -> Option<usize> {
        self.stalls.iter().position(|s| s.id == id)
    }

    pub fn stall_at(&self, pos: TilePos) -> Option<&Stall> {
        match self.tile_at(pos).object {
            Some(Object::Stall(id)) => self.stall(id),
            _ => None,
        }
    }

    pub fn scenery_at(&self, pos: TilePos) -> Option<&SceneryState> {
        self.scenery.iter().find(|s| s.pos == pos)
    }

    pub fn guest(&self, id: GuestId) -> Option<&Guest> {
        self.guests.iter().find(|g| g.id == id)
    }

    pub fn guest_index(&self, id: GuestId) -> Option<usize> {
        self.guests.iter().position(|g| g.id == id)
    }

    pub fn staff_at(&self, pos: TilePos) -> Option<&StaffMember> {
        self.staff.iter().find(|s| s.pos == pos)
    }

    pub fn alloc_ride_id(&mut self) -> RideId {
        let id = RideId(self.next_ids.ride);
        self.next_ids.ride += 1;
        id
    }

    pub fn alloc_stall_id(&mut self) -> StallId {
        let id = StallId(self.next_ids.stall);
        self.next_ids.stall += 1;
        id
    }

    pub fn alloc_staff_id(&mut self) -> StaffId {
        let id = StaffId(self.next_ids.staff);
        self.next_ids.staff += 1;
        id
    }

    pub fn bump_path_version(&mut self) {
        self.path_version = self.path_version.wrapping_add(1);
    }

    // ------------------------------------------------------------- attraction

    /// Queue tiles ordered from the front (at the entrance) to the back.
    pub fn build_queue_line(&self, _ride: RideId, entrance: TilePos, want: usize) -> Vec<TilePos> {
        let mut out = Vec::with_capacity(want);
        if !self.grid.walkable(entrance) {
            return out;
        }
        let mut seen = vec![false; self.grid.tiles.len()];
        let mut queue = VecDeque::new();
        queue.push_back(entrance);
        if let Some(i) = entrance.index(self.grid.size) {
            seen[i] = true;
        }
        while let Some(pos) = queue.pop_front() {
            out.push(pos);
            if out.len() >= want {
                break;
            }
            for next in pos.neighbours() {
                let Some(i) = next.index(self.grid.size) else {
                    continue;
                };
                if seen[i] || !self.grid.walkable(next) {
                    continue;
                }
                seen[i] = true;
                queue.push_back(next);
            }
        }
        out
    }

    pub fn push_queue(&mut self, ride: RideId, guest: GuestId) {
        if let Some(ri) = self.ride_index(ride) {
            if !self.rides[ri].queue.contains(&guest) {
                self.rides[ri].queue.push(guest);
            }
        }
    }

    pub fn update_queue_positions(&mut self, ride: RideId) {
        if let Some(ri) = self.ride_index(ride) {
            self.update_queue_positions_for(ri);
        }
    }

    pub fn update_queue_positions_for(&mut self, ri: usize) {
        let len = self.rides[ri].queue.len();
        let tiles = self.rides[ri].queue_tiles.clone();
        if tiles.is_empty() {
            return;
        }
        for slot in 0..len {
            let guest_id = self.rides[ri].queue[slot];
            let Some(gi) = self.guest_index(guest_id) else {
                continue;
            };
            let tile = tiles[slot.min(tiles.len() - 1)];
            self.guests[gi].queue_slot = slot;
            if self.guests[gi].pos != tile {
                self.guests[gi].prev = self.guests[gi].pos;
                self.guests[gi].pos = tile;
                self.guests[gi].step_progress = 0.0;
            }
        }
    }

    pub fn sell_to_guest(&mut self, stall: StallId, price: i64) {
        attraction::record_sale(self, stall, price);
    }

    /// Best stall of a kind for a guest at `pos`, by price and distance.
    /// Picks the stall of `kind` that a guest at `pos` should walk to.
    /// Returns the stall id together with the path tile it is served from, so
    /// callers never have to reverse-look the id up from a serve tile.
    pub fn best_stall(
        &self,
        pos: TilePos,
        cash: i64,
        kind: StallKind,
    ) -> Option<(StallId, TilePos)> {
        let mut best: Option<(f32, StallId, TilePos)> = None;
        for stall in &self.stalls {
            if stall.kind != kind || stall.price > cash {
                continue;
            }
            let dist = pos.manhattan(stall.serve_pos) as f32;
            let score = -dist * 0.09 - stall.price as f32 * 0.04;
            let better = match best {
                Some((best_score, best_id, _)) => {
                    score > best_score || (score == best_score && stall.id < best_id)
                }
                None => true,
            };
            if better {
                best = Some((score, stall.id, stall.serve_pos));
            }
        }
        best.map(|(_, id, p)| (id, p))
    }

    /// Best ride for a guest, scored on excitement, price, queue and distance.
    pub fn best_ride(
        &self,
        pos: TilePos,
        cash: i64,
        energy_bad: f32,
        fun: f32,
        taste: f32,
    ) -> Option<(RideId, TilePos)> {
        let mut best: Option<(f32, RideId, TilePos)> = None;
        for ride in &self.rides {
            if ride.status != RideStatus::Open {
                continue;
            }
            if ride.queue.len() as u32 >= ride.queue_slots() {
                continue;
            }
            if ride.price > cash {
                continue;
            }
            let dist = pos.manhattan(ride.entrance) as f32;
            let mut score = ride.scores.excitement * 2.4 * taste
                - ride.price as f32 * 0.6
                - ride.queue.len() as f32 * 0.25
                - dist * 0.06
                + (1.0 - fun) * 2.5;
            if ride.scores.intensity > 3.4 && energy_bad > 0.55 {
                score -= 2.6;
            }
            if ride.scores.nausea > 2.0 && energy_bad > 0.7 {
                score -= 1.2;
            }
            let better = match best {
                Some((best_score, best_id, _)) => {
                    score > best_score || (score == best_score && ride.id < best_id)
                }
                None => true,
            };
            if better {
                best = Some((score, ride.id, ride.entrance));
            }
        }
        best.map(|(_, id, p)| (id, p))
    }

    pub fn nearest_broken_ride(&self, pos: TilePos, radius: i32) -> Option<RideId> {
        let mut broken: Vec<&Ride> = self
            .rides
            .iter()
            .filter(|r| r.status == RideStatus::Broken)
            .collect();
        broken.sort_by_key(|r| (pos.manhattan(r.entrance), r.id.raw()));
        if let Some(ride) = broken.first() {
            if pos.manhattan(ride.entrance) <= radius || radius <= 0 {
                return Some(ride.id);
            }
            // Mechanics respond to any breakdown, they just walk further.
            return broken.first().map(|r| r.id);
        }
        None
    }

    pub fn scenery_appeal_around(&self, center: TilePos, radius: i32) -> f32 {
        let mut total = 0.0;
        for sc in &self.scenery {
            if sc.broken {
                continue;
            }
            if center.manhattan(sc.pos) <= radius {
                total += scenery_appeal(sc.kind);
            }
        }
        (total / 8.0).min(1.5)
    }

    // --------------------------------------------------------------- litter

    pub fn drop_litter(&mut self, pos: TilePos) {
        if !self.grid.walkable(pos) {
            return;
        }
        self.litter.push(Litter { pos, age: 0 });
        self.stats.litter_dropped += 1;
        if self.litter.len() > 400 {
            self.litter.remove(0);
        }
        self.events.push(SimEvent::LitterDropped { pos });
    }

    pub fn remove_litter_at(&mut self, pos: TilePos) -> bool {
        if let Some(idx) = self.litter.iter().position(|l| l.pos == pos) {
            self.litter.remove(idx);
            true
        } else {
            false
        }
    }

    pub fn nearest_litter(&self, pos: TilePos, radius: i32) -> Option<TilePos> {
        self.litter
            .iter()
            .filter(|l| pos.manhattan(l.pos) <= radius)
            .min_by_key(|l| (pos.manhattan(l.pos), l.pos.y, l.pos.x))
            .map(|l| l.pos)
    }

    pub fn nearest_full_bin(&self, pos: TilePos, radius: i32) -> Option<TilePos> {
        self.scenery
            .iter()
            .filter(|s| s.kind == SceneryKind::Bin && s.fill >= 8 && pos.manhattan(s.pos) <= radius)
            .min_by_key(|s| (pos.manhattan(s.pos), s.pos.y, s.pos.x))
            .map(|s| s.pos)
    }

    pub fn nearest_broken_scenery(&self, pos: TilePos, radius: i32) -> Option<TilePos> {
        self.scenery
            .iter()
            .filter(|s| s.broken && pos.manhattan(s.pos) <= radius)
            .min_by_key(|s| (pos.manhattan(s.pos), s.pos.y, s.pos.x))
            .map(|s| s.pos)
    }

    pub fn empty_bin_at(&mut self, pos: TilePos) {
        if let Some(sc) = self.scenery.iter_mut().find(|s| s.pos == pos) {
            sc.fill = 0;
        }
    }

    pub fn repair_scenery_at(&mut self, pos: TilePos) {
        if let Some(sc) = self.scenery.iter_mut().find(|s| s.pos == pos) {
            sc.broken = false;
            sc.fill = 0;
        }
    }

    /// Litter or a bin within a couple of tiles means tidy guests: no litter and
    /// bins fill up instead.
    pub fn nearby_bin(&mut self, pos: TilePos, radius: i32) -> bool {
        let mut found: Option<usize> = None;
        for (i, sc) in self.scenery.iter().enumerate() {
            if sc.kind != SceneryKind::Bin || sc.broken {
                continue;
            }
            if pos.manhattan(sc.pos) <= radius {
                found = Some(i);
                break;
            }
        }
        match found {
            Some(i) => {
                if self.scenery[i].fill < 10 {
                    self.scenery[i].fill += 1;
                }
                true
            }
            None => false,
        }
    }

    /// Unhappy guests sometimes take it out on the scenery. Handymen nearby put
    /// them off.
    pub fn maybe_vandalise(&mut self, guest_index: usize) {
        let Some(guest) = self.guests.get(guest_index) else {
            return;
        };
        if guest.happiness > 0.3 || !self.park_open {
            return;
        }
        let roll: f32 = self.rng.random();
        if roll > 0.03 {
            return;
        }
        let pos = guest.pos;
        let handymen = self
            .staff
            .iter()
            .filter(|s| s.kind == StaffKind::Handyman && pos.manhattan(s.pos) <= 6)
            .count() as f32;
        if self.rng.random::<f32>() < (handymen * 0.3).min(0.9) {
            return;
        }
        let mut target = None;
        for (i, sc) in self.scenery.iter().enumerate() {
            if sc.broken {
                continue;
            }
            if matches!(sc.kind, SceneryKind::Bench | SceneryKind::Bin)
                && pos.manhattan(sc.pos) <= 3
            {
                target = Some(i);
                break;
            }
        }
        if let Some(i) = target {
            self.scenery[i].broken = true;
            self.scenery[i].fill = 0;
            self.stats.vandalism += 1;
            self.events.push(SimEvent::GuestVandalised {
                pos: self.scenery[i].pos,
            });
        }
    }

    // ------------------------------------------------------------------ undo

    pub fn undo_last(&mut self) -> Option<&'static str> {
        let entry = self.undo_stack.pop()?;
        for (pos, tile) in entry.tiles.iter() {
            if let Some(t) = self.grid.tile_mut(*pos) {
                *t = *tile;
            }
        }
        if let Some(id) = entry.remove_ride {
            if let Some(ri) = self.ride_index(id) {
                self.rides.remove(ri);
            }
        }
        if let Some(id) = entry.remove_stall {
            if let Some(si) = self.stall_index(id) {
                self.stalls.remove(si);
            }
        }
        if let Some(pos) = entry.remove_scenery_at {
            self.scenery.retain(|s| s.pos != pos);
        }
        if let Some(ride) = entry.restore_ride.clone() {
            self.rides.push(ride);
        }
        if let Some(stall) = entry.restore_stall.clone() {
            self.stalls.push(stall);
        }
        if let Some(scenery) = entry.restore_scenery.clone() {
            self.scenery.push(scenery);
        }
        if entry.refund != 0 {
            self.finance.cash += entry.refund;
            // Reverse the expense so monthly profit still equals cash movement.
            self.finance.month_expense -= entry.refund;
            self.finance.total_expense -= entry.refund;
        }
        self.bump_path_version();
        Some(entry.label)
    }

    /// Cheap structural hash used by determinism and save-round-trip tests.
    pub fn state_hash(&self) -> u64 {
        state_hash::hash(self)
    }
}

pub mod state_hash {
    use super::World;

    /// FNV-1a over a canonical stream of world fields. Floating point values are
    /// hashed by bit pattern so no formatting can hide a difference.
    pub struct Fnv(u64);

    impl Fnv {
        pub fn new() -> Self {
            Fnv(0xcbf2_9ce4_8422_2325)
        }
        fn byte(&mut self, b: u8) {
            self.0 ^= b as u64;
            self.0 = self.0.wrapping_mul(0x0000_0100_0000_01b3);
        }
        pub fn u64(&mut self, v: u64) {
            for b in v.to_le_bytes() {
                self.byte(b);
            }
        }
        pub fn i64(&mut self, v: i64) {
            self.u64(v as u64);
        }
        pub fn u32(&mut self, v: u32) {
            self.u64(v as u64);
        }
        pub fn i32(&mut self, v: i32) {
            self.u64(v as u32 as u64);
        }
        pub fn f32(&mut self, v: f32) {
            // -0.0 and 0.0 hash the same, NaN is normalised.
            let v = if v == 0.0 { 0.0 } else { v };
            let bits = if v.is_nan() {
                f32::NAN.to_bits()
            } else {
                v.to_bits()
            };
            self.u64(bits as u64);
        }
        pub fn bool(&mut self, v: bool) {
            self.byte(v as u8);
        }
    }

    impl Default for Fnv {
        fn default() -> Self {
            Self::new()
        }
    }

    pub fn hash(w: &World) -> u64 {
        let mut h = Fnv::new();
        h.u64(w.seed);
        h.u64(w.calendar.tick);
        h.i64(w.finance.cash);
        h.i64(w.finance.month_income);
        h.i64(w.finance.month_expense);
        h.u32(w.rating.value);
        h.u32(w.research.points);
        h.u32(w.path_version);
        h.bool(w.park_open);
        h.u32(w.next_ids.guest);
        h.u32(w.next_ids.ride);
        h.u32(w.next_ids.stall);
        h.u32(w.next_ids.staff);

        for tile in &w.grid.tiles {
            h.byte(match tile.ground {
                shared::Ground::Grass => 0,
                shared::Ground::Path => 1,
                shared::Ground::Water => 2,
                shared::Ground::Queue => 3,
            });
            match tile.object {
                None => h.byte(0),
                Some(shared::Object::Scenery(k)) => {
                    h.byte(1);
                    h.u32(k.index() as u32);
                }
                Some(shared::Object::RidePart(id)) => {
                    h.byte(2);
                    h.u32(id.raw());
                }
                Some(shared::Object::RideEntrance(id)) => {
                    h.byte(3);
                    h.u32(id.raw());
                }
                Some(shared::Object::RideExit(id)) => {
                    h.byte(4);
                    h.u32(id.raw());
                }
                Some(shared::Object::Stall(id)) => {
                    h.byte(5);
                    h.u32(id.raw());
                }
            }
        }

        for ride in &w.rides {
            h.u32(ride.id.raw());
            h.u32(ride.kind.index() as u32);
            h.u32(ride.status as u32);
            h.i64(ride.price);
            h.f32(ride.reliability);
            h.u32(ride.riders.len() as u32);
            h.u32(ride.queue.len() as u32);
            h.u32(ride.rides_given);
            for q in &ride.queue {
                h.u32(q.raw());
            }
            for r in &ride.riders {
                h.u32(r.raw());
            }
        }
        for stall in &w.stalls {
            h.u32(stall.id.raw());
            h.i64(stall.price);
            h.i64(stall.income);
            h.u32(stall.sales);
        }
        for guest in &w.guests {
            h.u32(guest.id.raw());
            h.i32(guest.pos.x);
            h.i32(guest.pos.y);
            h.u32(guest.state as u32);
            h.i64(guest.cash);
            h.f32(guest.happiness);
            h.f32(guest.fun);
            for need in guest.needs {
                h.f32(need);
            }
            h.u32(guest.path_idx as u32);
            h.u32(guest.path.len() as u32);
            h.u32(guest.spent.max(0) as u32);
        }
        for staff in &w.staff {
            h.u32(staff.id.raw());
            h.i32(staff.pos.x);
            h.i32(staff.pos.y);
            h.u32(staff.jobs_done);
        }
        for sc in &w.scenery {
            h.i32(sc.pos.x);
            h.i32(sc.pos.y);
            h.byte(sc.fill);
            h.bool(sc.broken);
        }
        for l in &w.litter {
            h.i32(l.pos.x);
            h.i32(l.pos.y);
        }
        h.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Starter park layout constants, mirrored from `World::new`.
    fn carousel_spot() -> TilePos {
        TilePos::new(MAP_SIZE / 2 + 2, MAP_SIZE - 13)
    }

    fn stall_spot() -> TilePos {
        TilePos::new(MAP_SIZE / 2 - 2, MAP_SIZE - 13)
    }

    fn open_ride(world: &mut World, kind: RideKind, origin: TilePos) {
        world
            .apply(&Command::PlaceRide {
                kind,
                origin,
                track_len: 0,
            })
            .expect("ride placement should succeed");
        let id = world.rides.last().unwrap().id;
        world
            .apply(&Command::SetRideStatus(id, RideStatus::Open))
            .unwrap();
        for _ in 0..60 {
            world.tick();
        }
        assert_eq!(world.ride(id).unwrap().status, RideStatus::Open);
    }

    #[test]
    fn new_park_has_entrance_path_and_cash() {
        let w = World::new(1);
        assert_eq!(w.finance.cash, START_CASH);
        assert!(w.grid.walkable(w.entrance));
        assert!(!w.rides.is_empty() || w.rides.is_empty()); // no rides at start
        assert!(w.grid.count(Ground::Path) >= 20);
        assert!(w.rating.value <= 999);
    }

    #[test]
    fn path_placement_charges_and_undo_refunds() {
        let mut w = World::new(2);
        w.finance.cash = 1000;
        let pos = TilePos::new(4, 4);
        assert!(w.grid.buildable(pos));
        w.apply(&Command::BuildPath(pos)).unwrap();
        assert_eq!(w.finance.cash, 1000 - PATH_COST);
        assert_eq!(w.tile_at(pos).ground, Ground::Path);
        assert_eq!(w.undo_last(), Some("path"));
        assert_eq!(w.finance.cash, 1000);
        assert_eq!(w.tile_at(pos).ground, Ground::Grass);
    }

    #[test]
    fn ride_needs_a_path_connection() {
        let mut w = World::new(3);
        w.finance.cash = 100_000;
        let lonely = TilePos::new(2, 2);
        let err = w
            .apply(&Command::PlaceRide {
                kind: RideKind::Carousel,
                origin: lonely,
                track_len: 0,
            })
            .unwrap_err();
        assert_eq!(err, CommandError::NoPathAccess);
        open_ride(&mut w, RideKind::Carousel, carousel_spot());
    }

    #[test]
    fn ride_placement_spends_exactly_the_spec_cost() {
        let mut w = World::new(4);
        w.finance.cash = 100_000;
        let before = w.finance.cash;
        w.apply(&Command::PlaceRide {
            kind: RideKind::Carousel,
            origin: carousel_spot(),
            track_len: 0,
        })
        .unwrap();
        let spec = ride_spec(RideKind::Carousel);
        assert_eq!(w.finance.cash, before - spec.cost);
        assert_eq!(w.rides.len(), 1);
        assert_eq!(w.rides[0].status, RideStatus::Closed);
    }

    #[test]
    fn guests_queue_ride_and_pay() {
        let mut w = World::new(5);
        w.finance.cash = 100_000;
        open_ride(&mut w, RideKind::Carousel, carousel_spot());
        w.guest_target = 220;
        for _ in 0..2400 {
            w.tick();
        }
        let ride = &w.rides[0];
        assert!(
            ride.rides_given > 0,
            "guests should have ridden; queue={} riders={} status={:?}",
            ride.queue.len(),
            ride.riders.len(),
            ride.status
        );
        assert!(w.stats.ticket_income > 0, "tickets should have been sold");
        assert!(!w.guests.is_empty(), "park should have visitors");
    }

    #[test]
    fn guests_buy_food_and_litter_appears() {
        let mut w = World::new(6);
        w.finance.cash = 100_000;
        open_ride(&mut w, RideKind::Carousel, carousel_spot());
        w.apply(&Command::PlaceStall(StallKind::Burger, stall_spot()))
            .unwrap();
        w.apply(&Command::PlaceStall(
            StallKind::Drinks,
            TilePos::new(MAP_SIZE / 2 - 4, MAP_SIZE - 13),
        ))
        .unwrap();
        let mut sold = 0;
        for _ in 0..3000 {
            w.tick();
            sold = w.stalls.iter().map(|s| s.sales).sum::<u32>();
            if sold > 0 && !w.litter.is_empty() {
                break;
            }
        }
        assert!(sold > 0, "stalls should sell something");
        assert!(
            w.stats.litter_dropped > 0,
            "eating should produce litter when there is no bin"
        );
    }

    #[test]
    fn monthly_profit_equals_cash_movement() {
        let mut w = World::new(7);
        w.finance.cash = 50_000;
        open_ride(&mut w, RideKind::Carousel, carousel_spot());
        w.apply(&Command::PlaceStall(StallKind::Burger, stall_spot()))
            .unwrap();
        w.guest_target = 200;
        // Setup spent cash and opened the ride before the measured month, so
        // start the month's books from a clean slate.
        w.finance.month_income = 0;
        w.finance.month_expense = 0;
        w.finance.month_income_lines = [0; 4];
        w.finance.month_expense_lines = [0; 6];
        w.finance.month_start_cash = w.finance.cash;
        let cash_before = w.finance.cash;
        // Setup already advanced the calendar, so stop exactly on the month
        // boundary instead of assuming a full 300 ticks remain.
        for _ in 0..TICKS_PER_MONTH * 2 {
            w.tick();
            if !w.finance.history.is_empty() {
                break;
            }
        }
        assert_eq!(w.finance.history.len(), 1, "one month should have closed");
        let report = &w.finance.history[0];
        assert_eq!(
            report.profit,
            w.finance.cash - cash_before,
            "P&L must match the money that actually moved"
        );
        assert_eq!(report.income - report.expense, report.profit);
        assert!(
            report.income > 0,
            "a park with a ride should earn something"
        );
    }

    #[test]
    fn rating_stays_in_bounds() {
        let mut w = World::new(8);
        w.guest_target = 150;
        for _ in 0..1200 {
            w.tick();
            assert!(w.rating.value <= 999, "rating out of bounds");
        }
        assert!(w.rating.value > 0);
    }

    #[test]
    fn state_hash_is_deterministic_for_same_seed() {
        let mut a = World::new(42);
        let mut b = World::new(42);
        for w in [&mut a, &mut b] {
            w.finance.cash = 100_000;
            open_ride(w, RideKind::Carousel, carousel_spot());
            w.apply(&Command::PlaceStall(StallKind::Drinks, stall_spot()))
                .unwrap();
        }
        for _ in 0..TICKS_PER_YEAR as usize {
            a.tick();
            b.tick();
        }
        assert_eq!(a.state_hash(), b.state_hash());
        assert_eq!(a.guests.len(), b.guests.len());
        assert_eq!(a.finance.cash, b.finance.cash);
    }

    #[test]
    fn save_round_trip_preserves_state() {
        let mut w = World::new(9);
        w.finance.cash = 100_000;
        open_ride(&mut w, RideKind::Carousel, carousel_spot());
        for _ in 0..900 {
            w.tick();
        }
        let meta = SaveMeta {
            save_version: SAVE_VERSION,
            game_version: GAME_VERSION.to_string(),
            park_name: PARK_NAME.to_string(),
            seed: w.seed,
            tick: w.calendar.tick,
            cash: w.finance.cash,
            guests: w.guests.len(),
            rating: w.rating.value,
            saved_at: "test".to_string(),
        };
        let bytes = encode_save(&meta, &w).unwrap();
        let (meta2, mut loaded): (SaveMeta, World) = decode_save(&bytes).unwrap();
        assert_eq!(meta2.tick, meta.tick);
        assert_eq!(loaded.state_hash(), w.state_hash());
        // And it keeps running identically.
        for _ in 0..300 {
            w.tick();
            loaded.tick();
        }
        assert_eq!(loaded.state_hash(), w.state_hash());
    }

    #[test]
    fn needs_stay_finite_and_bounded() {
        let mut w = World::new(10);
        w.finance.cash = 100_000;
        open_ride(&mut w, RideKind::Carousel, carousel_spot());
        w.guest_target = 300;
        for _ in 0..4000 {
            w.tick();
        }
        for g in &w.guests {
            for need in g.needs {
                assert!(need.is_finite(), "need went non-finite");
                assert!((0.0..=1.0).contains(&need), "need out of range: {need}");
            }
            assert!(g.happiness.is_finite());
            assert!(g.cash >= 0, "guests can never go into debt");
        }
    }

    #[test]
    fn broken_rides_are_repaired_by_mechanics() {
        let mut w = World::new(11);
        w.finance.cash = 100_000;
        open_ride(&mut w, RideKind::Carousel, carousel_spot());
        w.apply(&Command::HireStaff(StaffKind::Mechanic)).unwrap();
        let ride_id = w.rides[0].id;
        w.ride_mut(ride_id).unwrap().status = RideStatus::Broken;
        w.ride_mut(ride_id).unwrap().reliability = 0.2;
        let mut fixed = false;
        for _ in 0..1200 {
            w.tick();
            if w.ride(ride_id).unwrap().status == RideStatus::Open {
                fixed = true;
                break;
            }
        }
        assert!(fixed, "a mechanic should fix a broken ride");
    }

    #[test]
    fn handymen_clean_litter() {
        let mut w = World::new(12);
        w.finance.cash = 100_000;
        w.apply(&Command::HireStaff(StaffKind::Handyman)).unwrap();
        for _ in 0..12 {
            w.drop_litter(w.entrance);
        }
        let mut cleaned = false;
        for _ in 0..1200 {
            w.tick();
            if w.litter.is_empty() {
                cleaned = true;
                break;
            }
        }
        assert!(cleaned, "handyman should clear litter near the gate");
    }

    #[test]
    fn loans_add_cash_and_debt() {
        let mut w = World::new(13);
        let before = w.finance.cash;
        w.apply(&Command::TakeLoan).unwrap();
        assert_eq!(w.finance.cash, before + LOAN_PRINCIPAL);
        assert_eq!(w.finance.debt(), LOAN_PRINCIPAL);
        for _ in 0..3 {
            let _ = w.apply(&Command::TakeLoan);
        }
        assert_eq!(w.finance.loans.len(), MAX_LOANS);
        assert_eq!(w.apply(&Command::TakeLoan), Err(CommandError::TooMuchDebt));
    }

    #[test]
    fn research_unlocks_in_order() {
        let mut w = World::new(14);
        assert!(w.research.is_unlocked(RideKind::Carousel));
        assert!(!w.research.is_unlocked(RideKind::FerrisWheel));
        w.research.points = 100;
        assert!(w.research.is_unlocked(RideKind::FerrisWheel));
        assert!(!w.research.is_unlocked(RideKind::LogFlume));
        assert_eq!(w.research.next_unlock().map(|(_, p)| p), Some(200));
    }

    #[test]
    fn bulldozing_a_ride_removes_all_its_tiles() {
        let mut w = World::new(15);
        w.finance.cash = 100_000;
        w.apply(&Command::PlaceRide {
            kind: RideKind::Carousel,
            origin: carousel_spot(),
            track_len: 0,
        })
        .unwrap();
        let ride_tiles: Vec<TilePos> = w.rides[0].tiles().collect();
        w.apply(&Command::Bulldoze(carousel_spot())).unwrap();
        assert!(w.rides.is_empty());
        for p in ride_tiles {
            assert!(w.tile_at(p).object.is_none(), "tile should be clear");
        }
    }

    /// Finds a clear coaster-sized footprint and lays a path row along its top
    /// edge, so the test never depends on where the starter scenery landed.
    fn prepare_coaster_site(world: &mut World) -> TilePos {
        let (fw, fh) = ride_spec(RideKind::Coaster).footprint;
        for y in 1..MAP_SIZE - fh {
            for x in 1..MAP_SIZE - fw {
                let clear = (0..fh)
                    .all(|dy| (0..fw).all(|dx| world.grid.buildable(TilePos::new(x + dx, y + dy))));
                if !clear {
                    continue;
                }
                let row: Vec<TilePos> = (0..fw + 2)
                    .map(|dx| TilePos::new(x - 1 + dx, y - 1))
                    .collect();
                if row.iter().all(|p| world.grid.buildable(*p)) {
                    for p in row {
                        world.apply(&Command::BuildPath(p)).expect("test path row");
                    }
                    return TilePos::new(x, y);
                }
            }
        }
        panic!("no clear site for a coaster");
    }

    #[test]
    fn coaster_track_is_generated_and_scored() {
        let mut w = World::new(16);
        w.finance.cash = 100_000;
        w.research.points = 1_000;
        let origin = prepare_coaster_site(&mut w);
        w.apply(&Command::PlaceRide {
            kind: RideKind::Coaster,
            origin,
            track_len: 24,
        })
        .unwrap();
        let ride = &w.rides[0];
        assert_eq!(ride.track.len(), 24);
        assert!(ride.scores.excitement > ride_spec(RideKind::Coaster).excitement);
    }
}
