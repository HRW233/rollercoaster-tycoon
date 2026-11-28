//! Headless soak harness.
//!
//! Runs the simulation for a decade of in-game time with a full-size crowd,
//! asserting invariants every few ticks and printing honest tick-time
//! statistics. Exit status is non-zero if any invariant breaks.
//!
//! Usage: `cargo run -p sim --bin soak -- [--years 10] [--guests 1500] [--seed 7]`

use std::time::Instant;

use shared::*;
use sim::{Command, World};

fn main() {
    let mut years = 10u32;
    let mut guests = 1500usize;
    let mut seed = 7u64;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--years" => years = args.next().and_then(|v| v.parse().ok()).unwrap_or(10),
            "--guests" => guests = args.next().and_then(|v| v.parse().ok()).unwrap_or(1500),
            "--seed" => seed = args.next().and_then(|v| v.parse().ok()).unwrap_or(7),
            other => {
                eprintln!("unknown argument: {other}");
                std::process::exit(2);
            }
        }
    }

    println!("== Rollercoaster Tycoon soak ==");
    println!("seed {seed}, {years} in-game years, {guests} guest target");

    let mut world = World::new(seed);
    world.guest_target = guests;
    world.finance.cash = 400_000;
    world.research.points = 1_000;

    build_lattice(&mut world);
    let built = build_park(&mut world);
    println!(
        "built {built} rides, {} stalls, {} staff, {} path tiles",
        world.stalls.len(),
        world.staff.len(),
        world.grid.count(Ground::Path)
    );
    let reachable = world.grid.iter_walkable().count();
    println!("walkable tiles: {reachable}");

    let ticks = (TICKS_PER_YEAR as u32 * years) as usize;
    let mut samples: Vec<u64> = Vec::with_capacity(ticks);
    let mut tot_expansions = 0u64;
    let mut peak_guests = 0usize;
    let start = Instant::now();

    for tick in 0..ticks {
        let t0 = Instant::now();
        world.tick();
        let elapsed = t0.elapsed().as_nanos() as u64;
        samples.push(elapsed);
        tot_expansions += world.last_tick_expansions as u64;
        peak_guests = peak_guests.max(world.guests.len());

        if tick % 25 == 0 {
            check_invariants(&world, tick);
        }
        // Keep the park solvent so the decade is a fair stress test.
        if world.finance.cash < 20_000 {
            world.finance.cash += 50_000;
        }
    }
    let wall = start.elapsed();

    let events = world.drain_events().len();
    samples.sort_unstable();
    let total: u64 = samples.iter().sum();
    let avg = total as f64 / samples.len() as f64 / 1000.0;
    let p50 = samples[samples.len() / 2] as f64 / 1000.0;
    let p99 = samples[(samples.len() * 99) / 100] as f64 / 1000.0;
    let max = *samples.last().unwrap() as f64 / 1000.0;

    println!("--- results ---");
    println!(
        "{} ticks in {:.2}s wall ({:.0} ticks/s, {:.1}x realtime at 10Hz)",
        ticks,
        wall.as_secs_f64(),
        ticks as f64 / wall.as_secs_f64(),
        ticks as f64 / wall.as_secs_f64() / 10.0
    );
    println!("tick time us: avg {avg:.1}  p50 {p50:.1}  p99 {p99:.1}  max {max:.1}");
    println!(
        "guests now {} peak {} | rides {} | stalls {} | staff {}",
        world.guests.len(),
        peak_guests,
        world.rides.len(),
        world.stalls.len(),
        world.staff.len()
    );
    println!(
        "cash ${} | rating {} | research {} | litter {} | events {}",
        world.finance.cash,
        world.rating.value,
        world.research.points,
        world.litter.len(),
        events
    );
    println!(
        "guests served {} | rides given {} | vandalism {} | A* expansions/tick avg {:.0}",
        world.stats.guests_served,
        world.stats.rides_completed,
        world.stats.vandalism,
        tot_expansions as f64 / ticks as f64
    );
    println!("state hash {:016x}", world.state_hash());
    println!("OK");
}

/// Full-width path rows and columns so every corner of the park is reachable.
fn build_lattice(world: &mut World) {
    let size = MAP_SIZE;
    let mut tiles = Vec::new();
    for y in (1..size).step_by(9) {
        for x in 0..size {
            tiles.push(TilePos::new(x, y));
        }
    }
    for x in (1..size).step_by(9) {
        for y in 0..size {
            tiles.push(TilePos::new(x, y));
        }
    }
    for pos in tiles {
        let _ = world.apply(&Command::BuildPath(pos));
    }
}

fn build_park(world: &mut World) -> usize {
    let mut built = 0;
    for kind in RideKind::ALL {
        if place_ride_somewhere(world, kind) {
            built += 1;
        }
    }
    for kind in StallKind::ALL {
        place_stall_somewhere(world, kind);
    }
    for _ in 0..4 {
        let _ = world.apply(&Command::HireStaff(StaffKind::Handyman));
    }
    for _ in 0..3 {
        let _ = world.apply(&Command::HireStaff(StaffKind::Mechanic));
    }
    for ride in world.rides.clone() {
        let _ = world.apply(&Command::SetRideStatus(ride.id, RideStatus::Open));
    }
    built
}

fn place_ride_somewhere(world: &mut World, kind: RideKind) -> bool {
    let spec = ride_spec(kind);
    for y in 1..(MAP_SIZE - spec.footprint.1) {
        for x in 1..(MAP_SIZE - spec.footprint.0) {
            let origin = TilePos::new(x, y);
            if world
                .apply(&Command::PlaceRide {
                    kind,
                    origin,
                    track_len: 20,
                })
                .is_ok()
            {
                return true;
            }
            // Try to give it a path neighbour then place again.
            let neighbour = TilePos::new(x.saturating_sub(1), y);
            let _ = world.apply(&Command::BuildPath(neighbour));
            if world
                .apply(&Command::PlaceRide {
                    kind,
                    origin,
                    track_len: 20,
                })
                .is_ok()
            {
                return true;
            }
        }
    }
    false
}

fn place_stall_somewhere(world: &mut World, kind: StallKind) {
    for y in 1..(MAP_SIZE - 1) {
        for x in 1..(MAP_SIZE - 1) {
            if world
                .apply(&Command::PlaceStall(kind, TilePos::new(x, y)))
                .is_ok()
            {
                return;
            }
        }
    }
}

fn check_invariants(world: &World, tick: usize) {
    let fail = |msg: String| {
        println!("INVARIANT FAILED at tick {tick}: {msg}");
        std::process::exit(1);
    };
    if world.rating.value > 999 {
        fail(format!("rating out of range: {}", world.rating.value));
    }
    if world.finance.cash.unsigned_abs() > 10_000_000_000 {
        fail(format!("cash out of sane range: {}", world.finance.cash));
    }
    for g in &world.guests {
        for need in g.needs {
            if !need.is_finite() || need < 0.0 || need > 1.0 {
                fail(format!("guest {} need out of range: {need}", g.id));
            }
        }
        if !g.pos.in_bounds(MAP_SIZE) {
            fail(format!("guest {} outside the map at {:?}", g.id, g.pos));
        }
        if g.cash < 0 {
            fail(format!("guest {} has negative cash", g.id));
        }
        if !g.happiness.is_finite() {
            fail(format!("guest {} happiness NaN", g.id));
        }
    }
    for ride in &world.rides {
        let mut seen = std::collections::HashSet::new();
        for q in ride.queue.iter().chain(ride.riders.iter()) {
            if !seen.insert(*q) {
                fail(format!("guest {q} is in ride {} twice", ride.id));
            }
        }
    }
    for p in world.grid.iter_walkable() {
        if !world.grid.walkable(p) {
            fail("walkable tile is not walkable".into());
        }
    }
}
