//! Drawing the park: static ground, rebuildable props and rides, and the
//! pooled guest/staff layer.

use bevy::prelude::*;
use bevy::sprite::Anchor;
use shared::{
    grass_variant, Ground, GroundSprite, ObjectSprite, RideId, RideKind, SceneryKind, StallKind,
    TilePos, TrackKind, MAP_SIZE,
};
use sim::Ride;

use crate::art::Art;
use crate::iso::{depth, tile_to_world};
use crate::{Dirty, Game, PeoplePool};

/// The tile grid, spawned once.
#[derive(Component)]
pub struct GroundTile;

/// Anything derived from the world grid; all of it is respawned on change.
#[derive(Component)]
pub struct StaticProp;

/// A guest or staff sprite; the payload is its slot in the people list.
#[derive(Component)]
pub struct PersonSprite(pub usize);

/// A decoration that turns slowly (carousel canopy, ferris wheel).
#[derive(Component)]
pub struct Spin(pub f32);

/// A coaster train that follows its circuit.
#[derive(Component)]
pub struct CoasterCar(pub RideId);

pub fn setup_camera(mut commands: Commands) {
    commands.spawn((
        Camera2d,
        // One world pixel per screen pixel: the sheets are drawn at their
        // native size, so the whole park stays on the pixel lattice.
        Projection::Orthographic(OrthographicProjection {
            scale: 1.0,
            ..OrthographicProjection::default_2d()
        }),
        // Look at the entrance plaza, where the starter paths and guests are.
        Transform::from_xyz(-300.0, 260.0, 100.0),
    ));
}

pub fn spawn_ground(mut commands: Commands, art: Res<Art>, game: Res<Game>) {
    let world = &game.world;
    for y in 0..MAP_SIZE {
        for x in 0..MAP_SIZE {
            let pos = TilePos::new(x, y);
            let tile = world.tile_at(pos);
            let ground = match tile.ground {
                Ground::Water => GroundSprite::Water,
                Ground::Queue => GroundSprite::Queue,
                Ground::Path => {
                    let links = pos
                        .neighbours()
                        .into_iter()
                        .filter(|p| world.tile_at(*p).ground.walkable())
                        .count();
                    if links <= 1 {
                        GroundSprite::PathEnd
                    } else if links == 2 {
                        GroundSprite::PathCorner
                    } else {
                        GroundSprite::Path
                    }
                }
                Ground::Grass => grass_variant(x, y),
            };
            let at = tile_to_world(pos);
            commands.spawn((
                GroundTile,
                art.ground_sprite(ground),
                Transform::from_xyz(at.x, at.y, 0.0),
            ));
        }
    }
}

fn spawn_prop(commands: &mut Commands, art: &Art, pos: TilePos, sprite: ObjectSprite, layer: f32) {
    let Some(mut s) = art.object_sprite(sprite) else {
        return;
    };
    let at = tile_to_world(pos);
    s.color = Color::WHITE;
    // The sprite art's ground line is drawn ten pixels above the cell bottom;
    // anchoring here puts that line on the tile centre, where a prop stands.
    commands.spawn((
        StaticProp,
        Anchor::BOTTOM_CENTER,
        s,
        Transform::from_xyz(at.x, at.y - 8.0, depth(pos, layer)),
    ));
}

/// Rebuilds every prop when the park changes. A few hundred sprites is cheap
/// enough that correctness beats incremental bookkeeping.
pub fn rebuild_static(
    mut commands: Commands,
    art: Res<Art>,
    game: Res<Game>,
    mut dirty: ResMut<Dirty>,
    props: Query<Entity, With<StaticProp>>,
) {
    if !dirty.0 {
        return;
    }
    dirty.0 = false;
    for entity in &props {
        commands.entity(entity).despawn();
    }

    let world = &game.world;

    // Scenery, stalls and the ride entrance/exit signs come straight from tiles.
    for scenery in &world.scenery {
        let sprite = match scenery.kind {
            SceneryKind::Tree => ObjectSprite::Tree,
            SceneryKind::Bench => ObjectSprite::Bench,
            SceneryKind::Bin => ObjectSprite::Bin,
            SceneryKind::Lamp => ObjectSprite::Lamp,
        };
        let mut sprite = sprite;
        if scenery.broken {
            // A broken bench or lamp is still visible, just tilted over later.
            sprite = match scenery.kind {
                SceneryKind::Tree => ObjectSprite::Tree,
                _ => ObjectSprite::Bench,
            };
        }
        spawn_prop(&mut commands, &art, scenery.pos, sprite, 0.1);
    }
    for stall in &world.stalls {
        let sprite = match stall.kind {
            StallKind::Burger => ObjectSprite::StallBurger,
            StallKind::Drinks => ObjectSprite::StallDrinks,
            StallKind::Balloon => ObjectSprite::StallBalloon,
            StallKind::Restroom => ObjectSprite::StallRestroom,
        };
        spawn_prop(&mut commands, &art, stall.pos, sprite, 0.12);
    }
    for ride in &world.rides {
        spawn_prop(
            &mut commands,
            &art,
            ride.entrance,
            ObjectSprite::EntranceSign,
            0.12,
        );
        if ride.exit != ride.entrance {
            spawn_prop(&mut commands, &art, ride.exit, ObjectSprite::ExitSign, 0.12);
        }
    }

    // Ride structures.
    for ride in &world.rides {
        let centre = ride.center();
        match ride.kind {
            RideKind::Carousel => {
                spawn_prop(
                    &mut commands,
                    &art,
                    centre,
                    ObjectSprite::CarouselBase,
                    0.11,
                );
                if let Some(canopy) = art.object_sprite(ObjectSprite::CarouselCanopy) {
                    let at = tile_to_world(centre);
                    // The canopy cell is centred on the roof, which hangs its rim
                    // just above the poles rising from the platform.
                    commands.spawn((
                        StaticProp,
                        Anchor::CENTER,
                        canopy,
                        Spin(0.35),
                        Transform::from_xyz(at.x, at.y + 98.0, depth(centre, 0.2)),
                    ));
                }
            }
            RideKind::SwingingShip => {
                spawn_prop(&mut commands, &art, centre, ObjectSprite::ShipBase, 0.11);
                spawn_prop(&mut commands, &art, centre, ObjectSprite::ShipBoat, 0.21);
            }
            RideKind::FerrisWheel => {
                spawn_prop(&mut commands, &art, centre, ObjectSprite::WheelBase, 0.11);
                if let Some(spoke) = art.object_sprite(ObjectSprite::WheelSpoke) {
                    let at = tile_to_world(centre);
                    commands.spawn((
                        StaticProp,
                        Anchor::CENTER,
                        spoke,
                        Spin(0.12),
                        Transform::from_xyz(at.x, at.y + 110.0, depth(centre, 0.22)),
                    ));
                }
                for corner in [(-1, -1), (1, -1), (-1, 1), (1, 1)] {
                    let pod_pos = TilePos::new(centre.x + corner.0, centre.y + corner.1);
                    spawn_prop(&mut commands, &art, pod_pos, ObjectSprite::WheelPod, 0.23);
                }
            }
            RideKind::LogFlume => {
                spawn_prop(&mut commands, &art, centre, ObjectSprite::FlumeChute, 0.11);
                spawn_prop(
                    &mut commands,
                    &art,
                    TilePos::new(centre.x + 2, centre.y - 1),
                    ObjectSprite::FlumeBoat,
                    0.2,
                );
            }
            RideKind::Coaster => {
                for piece in &ride.track {
                    let sprite = match piece.kind {
                        TrackKind::LiftHill => ObjectSprite::TrackLift,
                        TrackKind::GentleTurn => ObjectSprite::TrackTurn,
                        TrackKind::Straight => ObjectSprite::TrackStraight,
                    };
                    spawn_prop(&mut commands, &art, piece.pos, sprite, 0.14);
                }
                if let Some(car) = art.object_sprite(ObjectSprite::CoasterCar) {
                    let at = tile_to_world(ride.track.first().map(|p| p.pos).unwrap_or(centre));
                    commands.spawn((
                        StaticProp,
                        Anchor::BOTTOM_CENTER,
                        car,
                        CoasterCar(ride.id),
                        Transform::from_xyz(at.x, at.y - 8.0, depth(centre, 0.3)),
                    ));
                }
            }
        }
    }
}

/// One pass over the people pool: position, frame and visibility come from the
/// simulation, so there is no per-frame spawn churn.
pub fn sync_people(
    mut commands: Commands,
    art: Res<Art>,
    game: Res<Game>,
    mut pool: ResMut<PeoplePool>,
    mut people: Query<(&PersonSprite, &mut Transform, &mut Sprite, &mut Visibility)>,
) {
    let world = &game.world;
    let total = world.guests.len() + world.staff.len();

    while pool.entities.len() < total {
        let slot = pool.entities.len();
        let entity = commands
            .spawn((
                PersonSprite(slot),
                art.person_sprite(0),
                Anchor::BOTTOM_CENTER,
                Transform::from_xyz(0.0, 0.0, 0.0),
                Visibility::Hidden,
            ))
            .id();
        pool.entities.push(entity);
    }

    for (slot, mut transform, mut sprite, mut visibility) in &mut people {
        let index = slot.0;
        let person = if index < world.guests.len() {
            let guest = &world.guests[index];
            let from = tile_to_world(guest.prev);
            let to = tile_to_world(guest.pos);
            let t = guest.step_progress.clamp(0.0, 1.0);
            Some((
                from.lerp(to, t),
                art.guest_cell(guest),
                depth(guest.pos, 0.25),
            ))
        } else if index < total {
            let staff = &world.staff[index - world.guests.len()];
            let from = tile_to_world(staff.prev);
            let to = tile_to_world(staff.pos);
            let t = staff.step_progress.clamp(0.0, 1.0);
            Some((
                from.lerp(to, t),
                art.staff_cell(staff),
                depth(staff.pos, 0.25),
            ))
        } else {
            None
        };

        match person {
            Some((at, cell, z)) => {
                transform.translation = Vec3::new(at.x, at.y - 4.0, z);
                sprite.texture_atlas = Some(TextureAtlas {
                    layout: art.people_layout.clone(),
                    index: cell as usize,
                });
                sprite.image = art.people_image.clone();
                *visibility = Visibility::Inherited;
            }
            None => *visibility = Visibility::Hidden,
        }
    }
}

/// Slow rotation for the decorative rides and movement for coaster trains.
pub fn animate(
    time: Res<Time>,
    game: Res<Game>,
    mut spinners: Query<(&Spin, &mut Transform), Without<CoasterCar>>,
    mut cars: Query<(&CoasterCar, &mut Transform), Without<Spin>>,
) {
    let dt = time.delta_secs();
    for (spin, mut transform) in &mut spinners {
        transform.rotate_z(spin.0 * dt);
    }

    for (car, mut transform) in &mut cars {
        let Some(ride) = game.world.ride(car.0) else {
            continue;
        };
        if ride.track.is_empty() {
            continue;
        }
        let progress = ride.cycle_progress();
        let count = ride.track.len();
        let exact = progress * count as f32;
        let index = (exact as usize) % count;
        let next = (index + 1) % count;
        let t = exact.fract();
        let from = tile_to_world(ride.track[index].pos);
        let to = tile_to_world(ride.track[next].pos);
        let at = from.lerp(to, t);
        transform.translation = Vec3::new(at.x, at.y + 4.0, depth(ride.track[index].pos, 0.3));
    }
}
