//! Player commands: validated, costed mutations of the world.

use std::fmt;

use serde::{Deserialize, Serialize};
use shared::*;

use crate::attraction::{generate_track, score_ride, Ride, RidePhase, SceneryState, Stall};
use crate::staff::{StaffMember, StaffTask};
use crate::{ExpenseLine, IncomeLine, Loan, World};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Command {
    BuildPath(TilePos),
    PlaceScenery(SceneryKind, TilePos),
    PlaceRide {
        kind: RideKind,
        origin: TilePos,
        track_len: u32,
    },
    PlaceStall(StallKind, TilePos),
    Bulldoze(TilePos),
    SetRidePrice(RideId, i64),
    SetRideStatus(RideId, RideStatus),
    SetStallPrice(StallId, i64),
    HireStaff(StaffKind),
    FireStaff(StaffId),
    TakeLoan,
    RepayLoan,
    SetEntryFee {
        fee: i64,
        enabled: bool,
    },
    SetParkOpen(bool),
    Undo,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CommandError {
    OutOfBounds,
    NotBuildable,
    NoPathAccess,
    NotEnoughCash,
    NotFound,
    NotUnlocked,
    InvalidTrackLength,
    InvalidPrice,
    TooMuchDebt,
}

impl fmt::Display for CommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            CommandError::OutOfBounds => "that is outside the park",
            CommandError::NotBuildable => "that tile is already in use",
            CommandError::NoPathAccess => "guests need a path tile right next to it",
            CommandError::NotEnoughCash => "not enough cash",
            CommandError::NotFound => "no longer there",
            CommandError::NotUnlocked => "research has not unlocked this yet",
            CommandError::InvalidTrackLength => "track length must be between 12 and 36 pieces",
            CommandError::InvalidPrice => "price must be between $0 and $99",
            CommandError::TooMuchDebt => "no more loans available",
        };
        f.write_str(text)
    }
}

impl std::error::Error for CommandError {}

/// One reversible build/ bulldoze operation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UndoEntry {
    pub label: &'static str,
    pub tiles: Vec<(TilePos, Tile)>,
    /// Cash to add back when undone (what the player paid).
    pub refund: i64,
    pub remove_ride: Option<RideId>,
    pub remove_stall: Option<StallId>,
    pub remove_scenery_at: Option<TilePos>,
    pub restore_ride: Option<Ride>,
    pub restore_stall: Option<Stall>,
    pub restore_scenery: Option<SceneryState>,
}

pub fn apply(world: &mut World, cmd: &Command) -> Result<(), CommandError> {
    match cmd {
        Command::BuildPath(pos) => build_path(world, *pos),
        Command::PlaceScenery(kind, pos) => place_scenery(world, *kind, *pos),
        Command::PlaceRide {
            kind,
            origin,
            track_len,
        } => place_ride(world, *kind, *origin, *track_len),
        Command::PlaceStall(kind, pos) => place_stall(world, *kind, *pos),
        Command::Bulldoze(pos) => bulldoze(world, *pos),
        Command::SetRidePrice(id, price) => set_ride_price(world, *id, *price),
        Command::SetRideStatus(id, status) => set_ride_status(world, *id, *status),
        Command::SetStallPrice(id, price) => set_stall_price(world, *id, *price),
        Command::HireStaff(kind) => hire_staff(world, *kind),
        Command::FireStaff(id) => fire_staff(world, *id),
        Command::TakeLoan => take_loan(world),
        Command::RepayLoan => repay_loan(world),
        Command::SetEntryFee { fee, enabled } => {
            if !(0..=99).contains(fee) {
                return Err(CommandError::InvalidPrice);
            }
            world.finance.entry_fee = *fee;
            world.finance.charge_entry = *enabled;
            Ok(())
        }
        Command::SetParkOpen(open) => {
            world.park_open = *open;
            Ok(())
        }
        Command::Undo => world.undo_last().map(|_| ()).ok_or(CommandError::NotFound),
    }
}

fn snapshot_tiles(world: &World, tiles: &[TilePos]) -> Vec<(TilePos, Tile)> {
    tiles
        .iter()
        .filter_map(|p| world.grid.tile(*p).map(|t| (*p, *t)))
        .collect()
}

fn push_undo(world: &mut World, entry: UndoEntry) {
    world.undo_stack.push(entry);
    if world.undo_stack.len() > 20 {
        world.undo_stack.remove(0);
    }
}

fn build_path(world: &mut World, pos: TilePos) -> Result<(), CommandError> {
    if !pos.in_bounds(world.grid.size) {
        return Err(CommandError::OutOfBounds);
    }
    let tile = world
        .grid
        .tile(pos)
        .copied()
        .ok_or(CommandError::OutOfBounds)?;
    if tile.ground != Ground::Grass || tile.object.is_some() {
        return Err(CommandError::NotBuildable);
    }
    if !world.finance.can_afford(PATH_COST) {
        return Err(CommandError::NotEnoughCash);
    }
    let before = snapshot_tiles(world, &[pos]);
    world.finance.spend(PATH_COST, ExpenseLine::Build);
    if let Some(t) = world.grid.tile_mut(pos) {
        t.ground = Ground::Path;
        t.object = None;
    }
    push_undo(
        world,
        UndoEntry {
            label: "path",
            tiles: before,
            refund: PATH_COST,
            remove_ride: None,
            remove_stall: None,
            remove_scenery_at: None,
            restore_ride: None,
            restore_stall: None,
            restore_scenery: None,
        },
    );
    world.bump_path_version();
    Ok(())
}

fn place_scenery(world: &mut World, kind: SceneryKind, pos: TilePos) -> Result<(), CommandError> {
    if !pos.in_bounds(world.grid.size) {
        return Err(CommandError::OutOfBounds);
    }
    if !world.grid.buildable(pos) {
        return Err(CommandError::NotBuildable);
    }
    let cost = scenery_cost(kind);
    if !world.finance.can_afford(cost) {
        return Err(CommandError::NotEnoughCash);
    }
    let before = snapshot_tiles(world, &[pos]);
    world.finance.spend(cost, ExpenseLine::Build);
    if let Some(t) = world.grid.tile_mut(pos) {
        t.object = Some(Object::Scenery(kind));
    }
    world.scenery.push(SceneryState {
        pos,
        kind,
        fill: 0,
        broken: false,
    });
    push_undo(
        world,
        UndoEntry {
            label: "scenery",
            tiles: before,
            refund: cost,
            remove_ride: None,
            remove_stall: None,
            remove_scenery_at: Some(pos),
            restore_ride: None,
            restore_stall: None,
            restore_scenery: None,
        },
    );
    world.bump_path_version();
    Ok(())
}

fn place_ride(
    world: &mut World,
    kind: RideKind,
    origin: TilePos,
    track_len: u32,
) -> Result<(), CommandError> {
    if !world.research.is_unlocked(kind) {
        return Err(CommandError::NotUnlocked);
    }
    let spec = ride_spec(kind);
    if kind == RideKind::Coaster && !(12..=36).contains(&track_len) {
        return Err(CommandError::InvalidTrackLength);
    }
    let (w, h) = spec.footprint;
    let mut tiles = Vec::with_capacity((w * h) as usize);
    for dy in 0..h {
        for dx in 0..w {
            let p = TilePos::new(origin.x + dx, origin.y + dy);
            if !p.in_bounds(world.grid.size) {
                return Err(CommandError::OutOfBounds);
            }
            if !world.grid.buildable(p) {
                return Err(CommandError::NotBuildable);
            }
            tiles.push(p);
        }
    }
    // Entrance and exit must be existing path tiles touching the footprint.
    let mut access: Vec<TilePos> = Vec::new();
    for dy in -1..=h {
        for dx in -1..=w {
            let on_edge = dx == -1 || dy == -1 || dx == w || dy == h;
            if !on_edge {
                continue;
            }
            let p = TilePos::new(origin.x + dx, origin.y + dy);
            if world.grid.walkable(p) && !access.contains(&p) {
                access.push(p);
            }
        }
    }
    if access.is_empty() {
        return Err(CommandError::NoPathAccess);
    }
    access.sort_by_key(|p| (p.y, p.x));
    let entrance = access[0];
    let exit = if access.len() > 1 {
        access[access.len() - 1]
    } else {
        access[0]
    };

    let cost = spec.cost + spec.track_cost * track_len as i64;
    if !world.finance.can_afford(cost) {
        return Err(CommandError::NotEnoughCash);
    }

    let mut all = tiles.clone();
    if entrance != exit {
        all.push(entrance);
        all.push(exit);
    } else {
        all.push(entrance);
    }
    let before = snapshot_tiles(world, &all);

    world.finance.spend(cost, ExpenseLine::Build);
    let id = world.alloc_ride_id();
    for p in &tiles {
        if let Some(t) = world.grid.tile_mut(*p) {
            t.object = Some(Object::RidePart(id));
            t.ground = Ground::Grass;
            t.height = spec.height.ceil() as i8;
        }
    }
    if let Some(t) = world.grid.tile_mut(entrance) {
        t.ground = Ground::Path;
        t.object = Some(Object::RideEntrance(id));
    }
    if let Some(t) = world.grid.tile_mut(exit) {
        t.ground = Ground::Path;
        t.object = Some(Object::RideExit(id));
    }

    let center = TilePos::new(origin.x + w / 2, origin.y + h / 2);
    let scenery_bonus = world.scenery_appeal_around(center, 6);
    let track = if kind == RideKind::Coaster {
        generate_track(origin, (w, h), track_len)
    } else {
        Vec::new()
    };
    let actual_len = if track.is_empty() {
        track_len
    } else {
        track.len() as u32
    };
    let scores = score_ride(kind, actual_len, scenery_bonus);
    let queue_tiles = world.build_queue_line(id, entrance, spec.capacity as usize * 2 + 6);

    world.rides.push(Ride {
        id,
        kind,
        origin,
        footprint: (w, h),
        entrance,
        exit,
        status: RideStatus::Closed,
        price: spec.ticket_default,
        queue: Vec::new(),
        riders: Vec::new(),
        phase: RidePhase::Idle,
        timer: 0,
        cycle_ticks: spec.cycle_ticks,
        reliability: 1.0,
        breakdowns: 0,
        rides_given: 0,
        income: 0,
        scores,
        track,
        track_len: actual_len,
        mechanic: None,
        repair_progress: 0,
        queue_tiles,
        scenery_bonus,
        opened_once: false,
    });

    push_undo(
        world,
        UndoEntry {
            label: "ride",
            tiles: before,
            refund: cost,
            remove_ride: Some(id),
            remove_stall: None,
            remove_scenery_at: None,
            restore_ride: None,
            restore_stall: None,
            restore_scenery: None,
        },
    );
    world.bump_path_version();
    world.events.push(SimEvent::RideTested {
        ride: id,
        name: spec.name.to_string(),
    });
    Ok(())
}

fn place_stall(world: &mut World, kind: StallKind, pos: TilePos) -> Result<(), CommandError> {
    if !pos.in_bounds(world.grid.size) {
        return Err(CommandError::OutOfBounds);
    }
    if !world.research.is_unlocked_any_stall() {
        return Err(CommandError::NotUnlocked);
    }
    if !world.grid.buildable(pos) {
        return Err(CommandError::NotBuildable);
    }
    let serve_pos = pos
        .neighbours()
        .into_iter()
        .find(|p| world.grid.walkable(*p))
        .ok_or(CommandError::NoPathAccess)?;
    let spec = stall_spec(kind);
    if !world.finance.can_afford(spec.cost) {
        return Err(CommandError::NotEnoughCash);
    }
    let before = snapshot_tiles(world, &[pos]);
    world.finance.spend(spec.cost, ExpenseLine::Build);
    let id = world.alloc_stall_id();
    if let Some(t) = world.grid.tile_mut(pos) {
        t.object = Some(Object::Stall(id));
    }
    world.stalls.push(Stall {
        id,
        kind,
        pos,
        serve_pos,
        price: spec.price_default,
        income: 0,
        sales: 0,
        stock_cost_paid: 0,
    });
    push_undo(
        world,
        UndoEntry {
            label: "stall",
            tiles: before,
            refund: spec.cost,
            remove_ride: None,
            remove_stall: Some(id),
            remove_scenery_at: None,
            restore_ride: None,
            restore_stall: None,
            restore_scenery: None,
        },
    );
    world.bump_path_version();
    Ok(())
}

fn bulldoze(world: &mut World, pos: TilePos) -> Result<(), CommandError> {
    if !pos.in_bounds(world.grid.size) {
        return Err(CommandError::OutOfBounds);
    }
    let tile = world
        .grid
        .tile(pos)
        .copied()
        .ok_or(CommandError::OutOfBounds)?;
    // Rides are demolished as a whole.
    if let Some(Object::RidePart(id))
    | Some(Object::RideEntrance(id))
    | Some(Object::RideExit(id)) = tile.object
    {
        return demolish_ride(world, id);
    }
    if let Some(Object::Stall(id)) = tile.object {
        return demolish_stall(world, id);
    }
    if tile.ground == Ground::Grass && tile.object.is_none() {
        return Err(CommandError::NotBuildable);
    }
    let before = snapshot_tiles(world, &[pos]);
    let mut removed_scenery = None;
    if let Some(Object::Scenery(kind)) = tile.object {
        if let Some(idx) = world.scenery.iter().position(|s| s.pos == pos) {
            removed_scenery = Some(world.scenery.remove(idx));
        }
        let _ = kind;
    }
    world.finance.spend(BULLDOZE_COST, ExpenseLine::Build);
    if let Some(t) = world.grid.tile_mut(pos) {
        t.object = None;
        t.ground = Ground::Grass;
        t.height = 0;
    }
    push_undo(
        world,
        UndoEntry {
            label: "demolition",
            tiles: before,
            refund: -BULLDOZE_COST,
            remove_ride: None,
            remove_stall: None,
            remove_scenery_at: None,
            restore_ride: None,
            restore_stall: None,
            restore_scenery: removed_scenery,
        },
    );
    world.bump_path_version();
    Ok(())
}

fn demolish_ride(world: &mut World, id: RideId) -> Result<(), CommandError> {
    let Some(ri) = world.ride_index(id) else {
        return Err(CommandError::NotFound);
    };
    let ride = world.rides[ri].clone();
    let mut tiles: Vec<TilePos> = ride.tiles().collect();
    tiles.push(ride.entrance);
    tiles.push(ride.exit);
    let before = snapshot_tiles(world, &tiles);
    let refund = (ride_spec(ride.kind).cost / 4).max(0);
    for p in &tiles {
        if let Some(t) = world.grid.tile_mut(*p) {
            t.object = None;
            if *p == ride.entrance || *p == ride.exit {
                t.ground = Ground::Path;
            } else {
                t.ground = Ground::Grass;
            }
            t.height = 0;
        }
    }
    // Unload everyone: riders and queue walk away.
    for guest_id in ride.riders.iter().chain(ride.queue.iter()) {
        if let Some(gi) = world.guest_index(*guest_id) {
            world.guests[gi].state = GuestState::Wandering;
            world.guests[gi].queue_ride = None;
            world.guests[gi].ride = None;
            world.guests[gi].pos = ride.exit;
            world.guests[gi].prev = ride.exit;
            world.guests[gi].path.clear();
            world.guests[gi].path_idx = 0;
            world.guests[gi].thought = "Where did the ride go?";
        }
    }
    world.rides.remove(ri);
    world.finance.earn(refund, IncomeLine::Other);
    push_undo(
        world,
        UndoEntry {
            label: "ride demolition",
            tiles: before,
            refund: -refund,
            remove_ride: None,
            remove_stall: None,
            remove_scenery_at: None,
            restore_ride: Some(ride),
            restore_stall: None,
            restore_scenery: None,
        },
    );
    world.bump_path_version();
    Ok(())
}

fn demolish_stall(world: &mut World, id: StallId) -> Result<(), CommandError> {
    let Some(si) = world.stall_index(id) else {
        return Err(CommandError::NotFound);
    };
    let stall = world.stalls[si].clone();
    let before = snapshot_tiles(world, &[stall.pos]);
    let refund = stall_spec(stall.kind).cost / 4;
    if let Some(t) = world.grid.tile_mut(stall.pos) {
        t.object = None;
        t.ground = Ground::Grass;
    }
    world.stalls.remove(si);
    world.finance.earn(refund, IncomeLine::Other);
    push_undo(
        world,
        UndoEntry {
            label: "stall demolition",
            tiles: before,
            refund: -refund,
            remove_ride: None,
            remove_stall: None,
            remove_scenery_at: None,
            restore_ride: None,
            restore_stall: Some(stall),
            restore_scenery: None,
        },
    );
    world.bump_path_version();
    Ok(())
}

fn set_ride_price(world: &mut World, id: RideId, price: i64) -> Result<(), CommandError> {
    if !(0..=99).contains(&price) {
        return Err(CommandError::InvalidPrice);
    }
    let ri = world.ride_index(id).ok_or(CommandError::NotFound)?;
    world.rides[ri].price = price;
    Ok(())
}

fn set_ride_status(world: &mut World, id: RideId, status: RideStatus) -> Result<(), CommandError> {
    let ri = world.ride_index(id).ok_or(CommandError::NotFound)?;
    match status {
        RideStatus::Open => {
            // Opening always goes through a test cycle first.
            world.rides[ri].status = RideStatus::Testing;
            world.rides[ri].timer = 45;
            world.rides[ri].opened_once = true;
        }
        RideStatus::Closed => {
            world.rides[ri].status = RideStatus::Closed;
            world.rides[ri].phase = RidePhase::Idle;
            world.rides[ri].timer = 0;
            let queue = std::mem::take(&mut world.rides[ri].queue);
            let exit = world.rides[ri].exit;
            for guest_id in queue {
                if let Some(gi) = world.guest_index(guest_id) {
                    world.guests[gi].state = GuestState::Wandering;
                    world.guests[gi].queue_ride = None;
                    world.guests[gi].pos = exit;
                    world.guests[gi].prev = exit;
                    world.guests[gi].happiness = (world.guests[gi].happiness - 0.05).max(0.0);
                    world.guests[gi].thought = "The ride closed!";
                }
            }
        }
        _ => {
            world.rides[ri].status = status;
        }
    }
    Ok(())
}

fn set_stall_price(world: &mut World, id: StallId, price: i64) -> Result<(), CommandError> {
    if !(0..=99).contains(&price) {
        return Err(CommandError::InvalidPrice);
    }
    let si = world.stall_index(id).ok_or(CommandError::NotFound)?;
    world.stalls[si].price = price;
    Ok(())
}

fn hire_staff(world: &mut World, kind: StaffKind) -> Result<(), CommandError> {
    let spec = staff_spec(kind);
    if !world.finance.can_afford(spec.hire_cost) {
        return Err(CommandError::NotEnoughCash);
    }
    world.finance.spend(spec.hire_cost, ExpenseLine::Wages);
    let id = world.alloc_staff_id();
    let name = format!("{} #{}", spec.name, id.raw());
    let pos = world.entrance;
    world.staff.push(StaffMember::new(id, kind, name, pos));
    world.staff.last_mut().unwrap().task = StaffTask::Idle;
    Ok(())
}

fn fire_staff(world: &mut World, id: StaffId) -> Result<(), CommandError> {
    let idx = world
        .staff
        .iter()
        .position(|s| s.id == id)
        .ok_or(CommandError::NotFound)?;
    let staff = world.staff.remove(idx);
    for ride in world.rides.iter_mut() {
        if ride.mechanic == Some(staff.id) {
            ride.mechanic = None;
        }
    }
    Ok(())
}

fn take_loan(world: &mut World) -> Result<(), CommandError> {
    if !world.finance.can_borrow() {
        return Err(CommandError::TooMuchDebt);
    }
    world.finance.cash += LOAN_PRINCIPAL;
    world.finance.loans.push(Loan {
        principal: LOAN_PRINCIPAL,
        interest_bps: LOAN_INTEREST_BPS,
    });
    world.finance.month_income += LOAN_PRINCIPAL;
    world.finance.month_income_lines[IncomeLine::Other.index()] += LOAN_PRINCIPAL;
    world.events.push(SimEvent::LoanTaken {
        amount: LOAN_PRINCIPAL,
    });
    Ok(())
}

fn repay_loan(world: &mut World) -> Result<(), CommandError> {
    if world.finance.loans.is_empty() {
        return Err(CommandError::NotFound);
    }
    if !world.finance.can_afford(LOAN_PRINCIPAL) {
        return Err(CommandError::NotEnoughCash);
    }
    world.finance.spend(LOAN_PRINCIPAL, ExpenseLine::Other);
    world.finance.loans.pop();
    Ok(())
}
