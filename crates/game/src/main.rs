//! Rollercoaster Tycoon - a Bevy 2D isometric park manager.
//!
//! The simulation lives in the `sim` crate and knows nothing about rendering.
//! This binary owns the window, the sprites, the egui interface and the save
//! files, and drives `sim::World` at a fixed 10 ticks per second.

mod art;
mod input;
mod iso;
mod render;
mod save;
mod ui;

use bevy::prelude::*;
use bevy::winit::{UpdateMode, WinitSettings};
use bevy_egui::{EguiPlugin, EguiPrimaryContextPass};
use shared::*;
use sim::{Command as ParkCommand, World};

/// Which build tool the player has selected.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    Inspect,
    Path,
    Scenery(SceneryKind),
    Ride(RideKind),
    Stall(StallKind),
    Bulldoze,
}

impl Tool {
    pub fn label(self) -> String {
        match self {
            Tool::Inspect => "Inspect".into(),
            Tool::Path => "Paving".into(),
            Tool::Scenery(kind) => kind.label().into(),
            Tool::Ride(kind) => ride_spec(kind).name.into(),
            Tool::Stall(kind) => stall_spec(kind).name.into(),
            Tool::Bulldoze => "Bulldozer".into(),
        }
    }

    pub fn cost(self) -> i64 {
        match self {
            Tool::Inspect => 0,
            Tool::Bulldoze => BULLDOZE_COST,
            Tool::Path => PATH_COST,
            Tool::Scenery(kind) => scenery_cost(kind),
            Tool::Ride(kind) => ride_spec(kind).cost,
            Tool::Stall(kind) => stall_spec(kind).cost,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum WindowKind {
    Park,
    Finances,
    Rides,
    Stalls,
    Staff,
    Research,
    Saves,
    About,
}

/// Live park state plus the clock that drives it.
#[derive(Resource)]
pub struct Game {
    pub world: World,
    pub speed: Speed,
    /// Leftover simulation time, in ticks.
    accumulator: f32,
    pub tick_ms: f32,
    pub frame_ms: f32,
}

impl Game {
    fn new() -> Self {
        Self {
            world: World::new(2026),
            speed: Speed::Normal,
            accumulator: 0.0,
            tick_ms: 0.0,
            frame_ms: 0.0,
        }
    }
}

/// Everything the interface needs to remember between frames.
#[derive(Resource)]
pub struct UiState {
    pub tool: Tool,
    pub track_len: u32,
    pub window: Option<WindowKind>,
    pub toast: Option<(String, f32)>,
    pub hover: Option<TilePos>,
    pub selected_ride: Option<RideId>,
    pub selected_stall: Option<StallId>,
    pub autosaved_month: u64,
    pub show_controls: bool,
    pub last_save_message: Option<String>,
    /// Rects of the HUD, palette and windows in window points, refreshed every
    /// frame by the interface pass so the park can ignore the pointer inside them.
    pub panel_rects: Vec<(f32, f32, f32, f32)>,
}

impl UiState {
    /// True when `point` sits inside a panel, so clicks and the wheel belong to
    /// the interface rather than the park underneath.
    pub fn over_interface(&self, point: Vec2) -> bool {
        self.panel_rects
            .iter()
            .any(|&(min_x, min_y, max_x, max_y)| {
                point.x >= min_x && point.x <= max_x && point.y >= min_y && point.y <= max_y
            })
    }
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            tool: Tool::Inspect,
            track_len: 24,
            window: None,
            toast: None,
            hover: None,
            selected_ride: None,
            selected_stall: None,
            autosaved_month: 0,
            show_controls: true,
            last_save_message: None,
            panel_rects: Vec::new(),
        }
    }
}

/// Commands produced by the interface and applied on the next update, so no
/// system ever mutates the world while it is being drawn.
#[derive(Resource, Default)]
pub struct CommandQueue(pub Vec<ParkCommand>);

/// Set when the tiles or objects changed and the static sprites must be rebuilt.
#[derive(Resource, Default)]
pub struct Dirty(pub bool);

/// Save backend: files on the desktop, `localStorage` in the browser.
#[derive(Resource)]
pub struct Saves(pub save::Backend);

/// Guest and staff sprites are pooled rather than respawned every frame.
#[derive(Resource, Default)]
pub struct PeoplePool {
    pub entities: Vec<Entity>,
}

fn main() {
    #[cfg(target_arch = "wasm32")]
    console_error_panic_hook::set_once();

    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: format!("{GAME_TITLE} {GAME_VERSION}"),
                    canvas: Some("#bevy".into()),
                    fit_canvas_to_parent: true,
                    prevent_default_event_handling: false,
                    ..default()
                }),
                ..default()
            })
            .set(AssetPlugin {
                file_path: asset_root(),
                ..default()
            })
            .set(ImagePlugin::default_nearest()),
    )
    .add_plugins(EguiPlugin::default())
    // Winit's web runner re-enters its RefCell when it schedules a low-power
    // wait, which panics in the browser. A game loop wants continuous frames
    // anyway, so both focus modes stay continuous.
    .insert_resource(WinitSettings {
        focused_mode: UpdateMode::Continuous,
        unfocused_mode: UpdateMode::Continuous,
    })
    .insert_resource(ClearColor(Color::srgb(0.13, 0.16, 0.20)))
    .insert_resource(Game::new())
    .insert_resource(UiState::default())
    .insert_resource(CommandQueue::default())
    .insert_resource(Dirty(true))
    .insert_resource(PeoplePool::default())
    .insert_resource(Saves(save::make_backend()))
    .add_systems(
        Startup,
        (art::load_art, render::setup_camera, render::spawn_ground).chain(),
    )
    .add_systems(
        Update,
        (
            input::camera_and_picking,
            step_simulation,
            apply_commands,
            render::rebuild_static,
            render::sync_people,
            render::animate,
            ui::tick_toast,
        )
            .chain(),
    )
    .add_systems(EguiPrimaryContextPass, ui::draw_ui)
    .run();
}

/// Where the generated art lives. Running from the workspace root and from the
/// crate directory both work on the desktop; the browser always uses `assets`.
fn asset_root() -> String {
    #[cfg(not(target_arch = "wasm32"))]
    if std::path::Path::new("crates/game/assets").is_dir() {
        return "crates/game/assets".to_string();
    }
    "assets".to_string()
}

/// Advances the park by whole ticks at a fixed 10 Hz, scaled by the speed
/// control. Frame rate only changes how many ticks happen per frame, never what
/// a tick does, so the simulation stays deterministic.
fn step_simulation(
    time: Res<Time>,
    mut game: ResMut<Game>,
    mut ui: ResMut<UiState>,
    mut saves: ResMut<Saves>,
) {
    let dt = time.delta_secs().min(0.1);
    game.frame_ms = dt * 1000.0;

    if game.speed != Speed::Paused {
        game.accumulator += dt * TICKS_PER_SEC as f32 * game.speed.ticks_per_frame() as f32;
        let mut steps = 0;
        while game.accumulator >= 1.0 && steps < 40 {
            game.world.tick();
            game.accumulator -= 1.0;
            steps += 1;
        }
        if steps == 40 {
            // Never spiral: drop the backlog instead of freezing the frame.
            game.accumulator = 0.0;
        }
    }

    // Autosave once per in-game month into slot 0.
    let month = game.world.month_index();
    if month > 0 && month != ui.autosaved_month {
        ui.autosaved_month = month;
        if let Err(err) = ui::write_slot(&mut saves.0, &game.world, SLOT_AUTOSAVE) {
            ui.toast = Some((format!("autosave failed: {err}"), 4.0));
        }
    }

    for event in game.world.drain_events() {
        match event {
            SimEvent::RideBrokeDown { name, .. } => {
                ui.toast = Some((format!("{name} has broken down"), 4.0));
            }
            SimEvent::RideFixed { name, .. } => {
                ui.toast = Some((format!("{name} is running again"), 3.0))
            }
            SimEvent::ResearchComplete { name } => {
                ui.toast = Some((format!("Research complete: {name}"), 4.0));
            }
            SimEvent::MonthEnded {
                month,
                year,
                profit,
                ..
            } => {
                ui.toast = Some((
                    format!(
                        "Month {month} of year {year} closed: {}{profit}",
                        if profit >= 0 { "+$" } else { "-$" }
                    ),
                    4.0,
                ));
            }
            SimEvent::Bankrupt => {
                ui.toast = Some(("The bank has called in the loans. Park closed.".into(), 8.0));
                game.speed = Speed::Paused;
            }
            _ => {}
        }
    }
}

fn apply_commands(
    mut game: ResMut<Game>,
    mut queue: ResMut<CommandQueue>,
    mut dirty: ResMut<Dirty>,
    mut ui: ResMut<UiState>,
) {
    for command in queue.0.drain(..) {
        match game.world.apply(&command) {
            Ok(()) => dirty.0 = true,
            Err(err) => ui.toast = Some((err.to_string(), 2.5)),
        }
    }
}
