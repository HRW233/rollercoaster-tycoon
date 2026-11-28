//! Camera control, tile picking and turning clicks into park commands.

use bevy::input::mouse::AccumulatedMouseScroll;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use shared::*;
use sim::Command as ParkCommand;

use crate::iso::pick_tile;
use crate::{CommandQueue, Game, Tool, UiState};

pub fn camera_and_picking(
    windows: Query<&Window, With<PrimaryWindow>>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    scroll: Res<AccumulatedMouseScroll>,
    time: Res<Time>,
    mut camera: Query<(&mut Transform, &mut Projection), With<Camera2d>>,
    mut ui: ResMut<UiState>,
    mut queue: ResMut<CommandQueue>,
    mut game: ResMut<Game>,
) {
    let Ok(window) = windows.single() else {
        return;
    };
    let Ok((mut camera_transform, mut projection)) = camera.single_mut() else {
        return;
    };
    let Projection::Orthographic(ortho) = &mut *projection else {
        return;
    };

    // Remember the raw cursor: the interface pass uses it to decide whether the
    // pointer is over a panel, which we cannot ask egui reliably in the browser.
    ui.pointer_pos = window.cursor_position();

    // Zoom with the wheel, clamped so the park never shrinks to nothing.  The
    // wheel is ignored while the pointer is over the interface, so scrolling the
    // build palette does not also zoom the park out from under it.
    if scroll.delta.y != 0.0 && !ui.pointer_over_ui {
        ortho.scale = (ortho.scale * (1.0 - scroll.delta.y * 0.0015 * 60.0)).clamp(0.7, 4.5);
    }

    // Keyboard panning, in screen units per second.
    let dt = time.delta_secs();
    let mut pan = Vec2::ZERO;
    if keys.pressed(KeyCode::KeyA) || keys.pressed(KeyCode::ArrowLeft) {
        pan.x -= 1.0;
    }
    if keys.pressed(KeyCode::KeyD) || keys.pressed(KeyCode::ArrowRight) {
        pan.x += 1.0;
    }
    if keys.pressed(KeyCode::KeyW) || keys.pressed(KeyCode::ArrowUp) {
        pan.y += 1.0;
    }
    if keys.pressed(KeyCode::KeyS) || keys.pressed(KeyCode::ArrowDown) {
        pan.y -= 1.0;
    }
    if pan != Vec2::ZERO {
        let speed = 900.0 * ortho.scale;
        camera_transform.translation.x += pan.x * speed * dt;
        camera_transform.translation.y += pan.y * speed * dt;
    }
    // Keep the camera near the park.
    let limit = 1_900.0;
    camera_transform.translation.x = camera_transform.translation.x.clamp(-limit, limit);
    camera_transform.translation.y = camera_transform.translation.y.clamp(-limit, limit);

    // Pointer -> tile.
    let cursor = window.cursor_position();
    let size = window.size();
    let world_point = cursor.map(|cursor| {
        let scale = ortho.scale;
        Vec2::new(
            camera_transform.translation.x + (cursor.x - size.x * 0.5) * scale,
            camera_transform.translation.y - (cursor.y - size.y * 0.5) * scale,
        )
    });
    ui.hover = world_point.and_then(pick_tile);

    if keys.just_pressed(KeyCode::Space) {
        game.speed = if game.speed == Speed::Paused {
            Speed::Normal
        } else {
            Speed::Paused
        };
    }
    if keys.just_pressed(KeyCode::Digit1) {
        game.speed = Speed::Normal;
    }
    if keys.just_pressed(KeyCode::Digit2) {
        game.speed = Speed::Fast;
    }
    if keys.just_pressed(KeyCode::Digit3) {
        game.speed = Speed::Ultra;
    }
    if keys.just_pressed(KeyCode::KeyU) {
        queue.0.push(ParkCommand::Undo);
    }
    if keys.just_pressed(KeyCode::Escape) {
        ui.tool = Tool::Inspect;
        ui.window = None;
    }

    // Left click builds with the current tool; right click inspects.
    if mouse.just_pressed(MouseButton::Left) && !ui.pointer_over_ui {
        if let Some(pos) = ui.hover {
            match ui.tool {
                Tool::Inspect => select_at(&game, &mut ui, pos),
                Tool::Path => queue.0.push(ParkCommand::BuildPath(pos)),
                Tool::Scenery(kind) => queue.0.push(ParkCommand::PlaceScenery(kind, pos)),
                Tool::Ride(kind) => queue.0.push(ParkCommand::PlaceRide {
                    kind,
                    origin: pos,
                    track_len: if kind == RideKind::Coaster {
                        ui.track_len
                    } else {
                        0
                    },
                }),
                Tool::Stall(kind) => queue.0.push(ParkCommand::PlaceStall(kind, pos)),
                Tool::Bulldoze => queue.0.push(ParkCommand::Bulldoze(pos)),
            }
        }
    }
    if mouse.just_pressed(MouseButton::Right) && !ui.pointer_over_ui {
        if let Some(pos) = ui.hover {
            select_at(&game, &mut ui, pos);
            ui.tool = Tool::Inspect;
        }
    }
}

fn select_at(game: &Game, ui: &mut UiState, pos: TilePos) {
    if let Some(ride) = game.world.ride_at(pos) {
        ui.selected_ride = Some(ride.id);
        ui.window = Some(crate::WindowKind::Rides);
        ui.selected_stall = None;
    } else if let Some(stall) = game.world.stall_at(pos) {
        ui.selected_stall = Some(stall.id);
        ui.window = Some(crate::WindowKind::Stalls);
        ui.selected_ride = None;
    }
}
