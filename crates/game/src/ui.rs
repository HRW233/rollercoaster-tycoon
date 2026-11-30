//! The whole interface: HUD, build palette, management windows, ghost preview
//! and toasts. All of it is egui drawn over the Bevy scene.

#[cfg(not(target_arch = "wasm32"))]
use std::time::{SystemTime, UNIX_EPOCH};

use bevy::prelude::*;
use bevy_egui::{egui, EguiContexts};
use shared::*;
use sim::{Command as ParkCommand, ExpenseLine, IncomeLine, World};

use crate::iso::tile_to_world;
use crate::save::Backend;
use crate::{CommandQueue, Dirty, Game, Saves, Tool, UiState, WindowKind};

/// Bundles the mutable state the interface writes to, so window helpers do not
/// need eight parameters each.
pub struct Ui<'a> {
    pub game: &'a mut Game,
    pub state: &'a mut UiState,
    pub dirty: &'a mut Dirty,
    pub queue: &'a mut CommandQueue,
    pub saves: &'a mut Saves,
}

impl Ui<'_> {
    fn apply(&mut self, command: ParkCommand) {
        match self.game.world.apply(&command) {
            Ok(()) => self.dirty.0 = true,
            Err(err) => self.toast(err.to_string()),
        }
    }

    fn toast(&mut self, message: impl Into<String>) {
        self.state.toast = Some((message.into(), 3.0));
    }
}

// --------------------------------------------------------------------- saves

pub fn write_slot(io: &mut Backend, world: &World, slot: u8) -> Result<(), SaveError> {
    let meta = SaveMeta {
        save_version: SAVE_VERSION,
        game_version: GAME_VERSION.to_string(),
        park_name: PARK_NAME.to_string(),
        seed: world.seed,
        tick: world.calendar.tick,
        cash: world.finance.cash,
        guests: world.guests.len(),
        rating: world.rating.value,
        saved_at: timestamp(),
    };
    let bytes = encode_save(&meta, world)?;
    io.write(slot, &bytes)
}

pub fn read_slot(io: &Backend, slot: u8) -> Result<Option<(SaveMeta, World)>, SaveError> {
    match io.read(slot)? {
        Some(bytes) => decode_save::<World>(&bytes).map(Some),
        None => Ok(None),
    }
}

fn timestamp() -> String {
    // `SystemTime::now()` panics on wasm32-unknown-unknown, so the browser asks
    // the page for the date instead.
    #[cfg(target_arch = "wasm32")]
    {
        return js_sys::Date::new_0()
            .to_iso_string()
            .as_string()
            .unwrap_or_else(|| "just now".to_string());
    }

    #[cfg(not(target_arch = "wasm32"))]
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    #[cfg(not(target_arch = "wasm32"))]
    {
        let days = (secs / 86_400) as i64;
        let (year, month, day) = civil_from_days(days);
        let rem = secs % 86_400;
        format!(
            "{year:04}-{month:02}-{day:02} {:02}:{:02} UTC",
            rem / 3600,
            (rem % 3600) / 60
        )
    }
}

/// A seed for a new park. The browser has no `SystemTime`, so it uses the page
/// clock there.
fn seed_from_clock() -> u64 {
    #[cfg(target_arch = "wasm32")]
    {
        return js_sys::Date::now() as u64;
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(1)
    }
}

/// Howard Hinnant's days-to-civil-date conversion; avoids pulling in a date
/// crate for one label.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

pub fn tick_toast(time: Res<Time>, mut state: ResMut<UiState>) {
    if let Some((_, remaining)) = &mut state.toast {
        *remaining -= time.delta_secs();
        if *remaining <= 0.0 {
            state.toast = None;
        }
    }
}

// --------------------------------------------------------------------- theme
//
// Late-90s chrome: warm taupe plates, hard 1 px borders, a dark taupe title bar
// and one orange accent. No rounded corners and no drop shadows. The taupe is
// the colour of the original windows, not a modern cream UI.

const TAN: egui::Color32 = egui::Color32::from_rgb(0xA7, 0x9A, 0x85);
const TAN_LIGHT: egui::Color32 = egui::Color32::from_rgb(0xC6, 0xBA, 0xA2);
const TAN_DARK: egui::Color32 = egui::Color32::from_rgb(0x7E, 0x73, 0x61);
const CHROME: egui::Color32 = egui::Color32::from_rgb(0x2E, 0x27, 0x19);
const TITLE_BAR: egui::Color32 = egui::Color32::from_rgb(0x4D, 0x45, 0x35);
const CREAM_TEXT: egui::Color32 = egui::Color32::from_rgb(0xF4, 0xEA, 0xD2);
const INK_TEXT: egui::Color32 = egui::Color32::from_rgb(0x17, 0x13, 0x10);
const ORANGE: egui::Color32 = egui::Color32::from_rgb(0xD9, 0x82, 0x2B);
/// Section headings inside a panel: a dark olive that reads on taupe.
const LABEL: egui::Color32 = egui::Color32::from_rgb(0x33, 0x40, 0x1F);
/// Light sage for progress fills, so the dark text riding on them stays legible.
const PROGRESS: egui::Color32 = egui::Color32::from_rgb(0x9C, 0xC4, 0x86);

fn apply_og_theme(ctx: &egui::Context) {
    let mut v = egui::Visuals::light();
    v.dark_mode = false;
    // No `override_text_color`: it also overrides the colour of selected labels
    // and strong text, which egui picks from the widget state.
    v.override_text_color = None;
    v.panel_fill = TAN;
    v.window_fill = TAN;
    v.faint_bg_color = TAN_LIGHT;
    v.extreme_bg_color = TAN_DARK;
    v.window_stroke = egui::Stroke::new(1.0, CHROME);
    v.window_corner_radius = egui::CornerRadius::ZERO;
    v.menu_corner_radius = egui::CornerRadius::ZERO;
    v.window_shadow = egui::epaint::Shadow::NONE;
    v.popup_shadow = egui::epaint::Shadow::NONE;
    v.selection.bg_fill = TITLE_BAR;
    v.selection.stroke = egui::Stroke::new(1.0, CREAM_TEXT);
    v.hyperlink_color = ORANGE;
    v.slider_trailing_fill = true;
    v.striped = false;

    v.widgets.noninteractive.bg_fill = TAN;
    v.widgets.noninteractive.weak_bg_fill = TAN;
    v.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, CHROME);
    v.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, INK_TEXT);
    v.widgets.noninteractive.corner_radius = egui::CornerRadius::ZERO;

    v.widgets.inactive.bg_fill = TAN;
    v.widgets.inactive.weak_bg_fill = TAN;
    v.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, CHROME);
    v.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, INK_TEXT);
    v.widgets.inactive.corner_radius = egui::CornerRadius::ZERO;

    v.widgets.hovered.bg_fill = TAN_LIGHT;
    v.widgets.hovered.weak_bg_fill = TAN_LIGHT;
    v.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, CHROME);
    v.widgets.hovered.fg_stroke = egui::Stroke::new(1.0, INK_TEXT);
    v.widgets.hovered.corner_radius = egui::CornerRadius::ZERO;

    // Pressed widgets stay tan: egui also takes the "strong text" colour from
    // this state, so a cream foreground would wash out every bold label.
    v.widgets.active.bg_fill = TAN_DARK;
    v.widgets.active.weak_bg_fill = TAN_DARK;
    v.widgets.active.bg_stroke = egui::Stroke::new(1.0, CHROME);
    v.widgets.active.fg_stroke = egui::Stroke::new(1.0, INK_TEXT);
    v.widgets.active.corner_radius = egui::CornerRadius::ZERO;

    v.widgets.open.bg_fill = TAN_DARK;
    v.widgets.open.weak_bg_fill = TAN_DARK;
    v.widgets.open.bg_stroke = egui::Stroke::new(1.0, CHROME);
    v.widgets.open.fg_stroke = egui::Stroke::new(1.0, INK_TEXT);
    v.widgets.open.corner_radius = egui::CornerRadius::ZERO;

    ctx.set_visuals(v);
    ctx.style_mut_of(egui::Theme::Light, |style| {
        style.spacing.item_spacing = egui::vec2(6.0, 4.0);
        style.spacing.button_padding = egui::vec2(6.0, 3.0);
        style.spacing.slider_width = 140.0;
    });
}

// ------------------------------------------------------------------ assembly

pub fn draw_ui(
    mut contexts: EguiContexts,
    mut game: ResMut<Game>,
    mut state: ResMut<UiState>,
    mut dirty: ResMut<Dirty>,
    mut queue: ResMut<CommandQueue>,
    mut saves: ResMut<Saves>,
    camera: Query<(&Transform, &Projection), With<Camera2d>>,
) {
    let Ok(ctx) = contexts.ctx_mut() else {
        return;
    };
    apply_og_theme(ctx);
    // The panels below record the screen rects they occupy.
    state.panel_rects.clear();

    {
        let mut ui = Ui {
            game: &mut game,
            state: &mut state,
            dirty: &mut dirty,
            queue: &mut queue,
            saves: &mut saves,
        };
        hud(ctx, &mut ui);
        build_palette(ctx, &mut ui);
        management_windows(ctx, &mut ui);
    }

    ghost_overlay(ctx, &game, &state, &camera);
    toast_overlay(ctx, &state);
}

fn hud(ctx: &egui::Context, ui: &mut Ui) {
    let area = egui::Area::new(egui::Id::new("hud"))
        .anchor(egui::Align2::LEFT_TOP, egui::vec2(10.0, 10.0))
        .show(ctx, |root| {
            egui::Frame::new()
                .fill(TAN)
                .stroke(egui::Stroke::new(1.0, CHROME))
                .inner_margin(egui::Margin::symmetric(10, 6))
                .show(root, |bar| {
                    bar.horizontal_wrapped(|bar| {
                        bar.vertical(|bar| {
                            bar.strong(GAME_TITLE);
                            bar.small(format!(
                                "{}  ·  {} guests  ·  rating {}",
                                ui.game.world.calendar.label(),
                                ui.game.world.guests.len(),
                                ui.game.world.rating.value
                            ));
                        });
                        bar.separator();
                        bar.vertical(|bar| {
                            bar.small("CASH");
                            bar.strong(format!("${}", ui.game.world.finance.cash));
                        });
                        bar.separator();
                        bar.vertical(|bar| {
                            bar.small("SPEED");
                            bar.horizontal(|bar| {
                                for speed in Speed::ALL {
                                    let label = speed.label();
                                    if bar
                                        .selectable_label(ui.game.speed == speed, label)
                                        .clicked()
                                    {
                                        ui.game.speed = speed;
                                    }
                                }
                            });
                        });
                        bar.separator();
                        if bar.button("Undo").clicked() {
                            let cmd = ParkCommand::Undo;
                            ui.apply(cmd);
                        }
                        let open = ui.game.world.park_open;
                        if bar
                            .selectable_label(open, if open { "Park open" } else { "Park closed" })
                            .clicked()
                        {
                            let cmd = ParkCommand::SetParkOpen(!open);
                            ui.apply(cmd);
                        }
                        bar.separator();
                        for (kind, label) in [
                            (WindowKind::Park, "Park"),
                            (WindowKind::Finances, "Money"),
                            (WindowKind::Rides, "Rides"),
                            (WindowKind::Stalls, "Stalls"),
                            (WindowKind::Staff, "Staff"),
                            (WindowKind::Research, "Research"),
                            (WindowKind::Saves, "Saves"),
                            (WindowKind::About, "About"),
                        ] {
                            let active = ui.state.window == Some(kind);
                            if bar.selectable_label(active, label).clicked() {
                                ui.state.window = if active { None } else { Some(kind) };
                            }
                        }
                    });
                });
        });
    mark_ui_rect(ui.state, area.response.rect);
}

fn build_palette(ctx: &egui::Context, ui: &mut Ui) {
    let area = egui::Area::new(egui::Id::new("palette"))
        .anchor(egui::Align2::LEFT_TOP, egui::vec2(10.0, 96.0))
        .show(ctx, |root| {
            let max_height = (ctx.content_rect().height() - 96.0).max(140.0);
            egui::Frame::new()
                .fill(TAN)
                .stroke(egui::Stroke::new(1.0, CHROME))
                .inner_margin(egui::Margin::symmetric(10, 6))
                .show(root, |panel| {
                    panel.set_max_width(212.0);
                    panel.label(
                        egui::RichText::new("Build")
                            .strong()
                            .size(16.0)
                            .color(LABEL),
                    );
                    // Inspecting is free, so it shows no price at all.
                    let tool = ui.state.tool;
                    let cost = tool.cost();
                    if cost > 0 {
                        panel.small(format!("Tool: {} (${cost})", tool.label()));
                    } else {
                        panel.small(format!("Tool: {}", tool.label()));
                    }
                    panel.separator();
                    egui::ScrollArea::vertical()
                        .max_height(max_height)
                        .show(panel, |panel| {
                            section(panel, "Ground");
                            tool_row(panel, ui, Tool::Inspect, "Inspect / select");
                            tool_row(panel, ui, Tool::Path, &format!("Paving  ${PATH_COST}"));
                            tool_row(
                                panel,
                                ui,
                                Tool::Bulldoze,
                                &format!("Bulldozer  ${BULLDOZE_COST}"),
                            );

                            section(panel, "Scenery");
                            for kind in SceneryKind::ALL {
                                let label = format!("{}  ${}", kind.label(), scenery_cost(kind));
                                tool_row(panel, ui, Tool::Scenery(kind), &label);
                            }

                            section(panel, "Rides");
                            for kind in RideKind::ALL {
                                let unlocked = ui.game.world.research.is_unlocked(kind);
                                let spec = ride_spec(kind);
                                let label = if unlocked {
                                    format!("{}  ${}", spec.name, spec.cost)
                                } else {
                                    format!("{}  ({} research)", spec.name, spec.research)
                                };
                                if unlocked {
                                    tool_row(panel, ui, Tool::Ride(kind), &label);
                                } else {
                                    panel.add_enabled(false, egui::Button::new(label));
                                }
                            }
                            if matches!(ui.state.tool, Tool::Ride(RideKind::Coaster)) {
                                panel.add(
                                    egui::Slider::new(&mut ui.state.track_len, 12..=36)
                                        .text("track pieces"),
                                );
                            }

                            section(panel, "Stalls");
                            for kind in StallKind::ALL {
                                let spec = stall_spec(kind);
                                let label = format!("{}  ${}", spec.name, spec.cost);
                                tool_row(panel, ui, Tool::Stall(kind), &label);
                            }

                            section(panel, "Staff");
                            for kind in StaffKind::ALL {
                                let spec = staff_spec(kind);
                                if panel
                                    .button(format!("Hire {}  ${}", spec.name, spec.hire_cost))
                                    .clicked()
                                {
                                    let cmd = ParkCommand::HireStaff(kind);
                                    ui.apply(cmd);
                                }
                            }

                            panel.separator();
                            panel.small("Camera: WASD / arrows to pan, wheel to zoom.");
                            panel.small("Space pauses. 1/2/3 set speed. U undoes.");
                        });
                });
        });
    mark_ui_rect(ui.state, area.response.rect);
}

/// Records the screen area a panel covers, so the park ignores the pointer there.
fn mark_ui_rect(state: &mut UiState, rect: egui::Rect) {
    state
        .panel_rects
        .push((rect.min.x, rect.min.y, rect.max.x, rect.max.y));
}

fn section(panel: &mut egui::Ui, title: &str) {
    panel.add_space(6.0);
    panel.label(egui::RichText::new(title).strong().color(LABEL));
}

fn tool_row(panel: &mut egui::Ui, ui: &mut Ui, tool: Tool, label: &str) {
    if panel
        .selectable_label(ui.state.tool == tool, label)
        .clicked()
    {
        ui.state.tool = tool;
    }
}

fn management_windows(ctx: &egui::Context, ui: &mut Ui) {
    let Some(kind) = ui.state.window else {
        return;
    };
    let title = match kind {
        WindowKind::Park => "Park",
        WindowKind::Finances => "Finances",
        WindowKind::Rides => "Rides",
        WindowKind::Stalls => "Stalls",
        WindowKind::Staff => "Staff",
        WindowKind::Research => "Research",
        WindowKind::Saves => "Saves",
        WindowKind::About => "About",
    };
    let mut open = true;
    let pos = egui::pos2(ui.state.window_pos.0, ui.state.window_pos.1);
    let shown = egui::Window::new(title)
        .title_bar(false)
        .resizable(false)
        .collapsible(false)
        .current_pos(pos)
        .default_width(380.0)
        .show(ctx, |window| {
            // A hand-drawn green title strip with the window's own close button.
            egui::Frame::new()
                .fill(TITLE_BAR)
                .stroke(egui::Stroke::new(1.0, CHROME))
                .inner_margin(egui::Margin::symmetric(8, 4))
                .show(window, |bar| {
                    bar.horizontal(|row| {
                        let drag = row.add(
                            egui::Label::new(egui::RichText::new(title).strong().color(CREAM_TEXT))
                                .sense(egui::Sense::click_and_drag()),
                        );
                        if drag.dragged() {
                            let delta = drag.drag_delta();
                            ui.state.window_pos.0 += delta.x;
                            ui.state.window_pos.1 += delta.y;
                        }
                        row.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |right| {
                                if right
                                    .add(
                                        egui::Button::new(
                                            egui::RichText::new("X").color(CREAM_TEXT),
                                        )
                                        .frame(false),
                                    )
                                    .clicked()
                                {
                                    open = false;
                                }
                            },
                        );
                    });
                });
            window.add_space(8.0);
            match kind {
                WindowKind::Park => park_window(window, ui),
                WindowKind::Finances => finance_window(window, ui),
                WindowKind::Rides => rides_window(window, ui),
                WindowKind::Stalls => stalls_window(window, ui),
                WindowKind::Staff => staff_window(window, ui),
                WindowKind::Research => research_window(window, ui),
                WindowKind::Saves => saves_window(window, ui),
                WindowKind::About => about_window(window),
            }
        });
    if let Some(shown) = &shown {
        mark_ui_rect(ui.state, shown.response.rect);
    }
    if !open {
        ui.state.window = None;
    }
}

fn park_window(window: &mut egui::Ui, ui: &mut Ui) {
    // Snapshot what the window shows, so the borrow of the world ends before the
    // buttons ask for a mutable one.
    let (rating, calendar, guests, target, litter, bankrupt, open, mut fee, mut charge) = {
        let world = &ui.game.world;
        (
            world.rating.clone(),
            world.calendar.label(),
            world.guests.len(),
            world.guest_target,
            world.litter.len(),
            world.finance.bankrupt,
            world.park_open,
            world.finance.entry_fee,
            world.finance.charge_entry,
        )
    };
    window.heading(format!("{} - rating {}", PARK_NAME, rating.value));
    window.small(format!(
        "{calendar}  ·  {guests} guests  ·  target {target}"
    ));
    window.separator();
    for (label, value) in [
        ("Guest happiness", rating.happiness),
        ("Cleanliness", rating.cleanliness),
        ("Not too crowded", rating.crowding),
        ("Rides and variety", rating.ride_score),
    ] {
        // egui paints progress text in the selection colour, which is cream for
        // selected labels; on the sage fill that vanishes. Set it explicitly.
        window.add(
            egui::ProgressBar::new(value.clamp(0.0, 1.0))
                .fill(PROGRESS)
                .text(
                    egui::RichText::new(format!("{label}: {:.0}%", value * 100.0)).color(INK_TEXT),
                ),
        );
    }
    window.separator();
    window.label(format!(
        "{} rides open  ·  {} ride types  ·  {} litter on the paths",
        rating.open_rides, rating.variety, litter
    ));
    if bankrupt {
        window.colored_label(
            egui::Color32::from_rgb(200, 60, 60),
            "Bankrupt: the loans were called in.",
        );
    }
    window.separator();
    window.label("Gate");
    let mut changed = false;
    changed |= window
        .add(egui::Slider::new(&mut fee, 0..=99).text("entry fee $"))
        .changed();
    changed |= window.checkbox(&mut charge, "charge at the gate").changed();
    if changed {
        let cmd = ParkCommand::SetEntryFee {
            fee,
            enabled: charge,
        };
        ui.apply(cmd);
    }
    if window
        .button(if open {
            "Close the park"
        } else {
            "Open the park"
        })
        .clicked()
    {
        let cmd = ParkCommand::SetParkOpen(!open);
        ui.apply(cmd);
    }
}

fn finance_window(window: &mut egui::Ui, ui: &mut Ui) {
    let finance = ui.game.world.finance.clone();
    window.heading(format!("Cash ${}", finance.cash));
    window.label(format!(
        "This month: income ${}  ·  costs ${}  ·  profit {}",
        finance.month_income,
        finance.month_expense,
        signed(finance.month_income - finance.month_expense)
    ));
    window.separator();
    window.strong("Where the money went");
    egui::Grid::new("pnl").num_columns(2).show(window, |grid| {
        for (index, label) in IncomeLine::labels().iter().enumerate() {
            grid.label(*label);
            grid.label(format!("+${}", finance.month_income_lines[index]));
            grid.end_row();
        }
        for (index, label) in ExpenseLine::labels().iter().enumerate() {
            grid.label(*label);
            grid.label(format!("-${}", finance.month_expense_lines[index]));
            grid.end_row();
        }
    });

    window.separator();
    window.strong(format!("Loans: ${} owed", finance.debt()));
    window.horizontal(|row| {
        let can_borrow = finance.can_borrow() && !finance.bankrupt;
        if row
            .add_enabled(
                can_borrow,
                egui::Button::new(format!("Borrow ${LOAN_PRINCIPAL}")),
            )
            .clicked()
        {
            let cmd = ParkCommand::TakeLoan;
            ui.apply(cmd);
        }
        if row
            .add_enabled(!finance.loans.is_empty(), egui::Button::new("Repay a loan"))
            .clicked()
        {
            let cmd = ParkCommand::RepayLoan;
            ui.apply(cmd);
        }
    });
    window.small(format!(
        "{}/{} loans used, {:.1}% interest a month",
        finance.loans.len(),
        MAX_LOANS,
        LOAN_INTEREST_BPS as f32 / 100.0
    ));

    window.separator();
    window.strong("Monthly history");
    if finance.history.is_empty() {
        window.small("The first month is still running.");
    } else {
        egui::Grid::new("history")
            .num_columns(5)
            .show(window, |grid| {
                for heading in ["Month", "Income", "Costs", "Profit", "Cash"] {
                    grid.strong(heading);
                }
                grid.end_row();
                for report in finance.history.iter().rev().take(12) {
                    grid.label(format!("{}/{}", report.month, report.year));
                    grid.label(format!("${}", report.income));
                    grid.label(format!("${}", report.expense));
                    grid.label(signed(report.profit));
                    grid.label(format!("${}", report.cash));
                    grid.end_row();
                }
            });
    }
}

fn rides_window(window: &mut egui::Ui, ui: &mut Ui) {
    if ui.game.world.rides.is_empty() {
        window.small("No rides yet: pick one from the build palette.");
        return;
    }
    let selected = ui.state.selected_ride;
    for index in 0..ui.game.world.rides.len() {
        let ride = ui.game.world.rides[index].clone();
        let spec = ride_spec(ride.kind);
        let header = format!("{} - {}", spec.name, ride.status.label());
        let is_selected = selected == Some(ride.id);
        if window.selectable_label(is_selected, header).clicked() {
            ui.state.selected_ride = Some(ride.id);
        }
        if !is_selected {
            continue;
        }
        window.indent(egui::Id::new(("ride", ride.id.raw())), |body| {
            body.label(format!(
                "Excitement {:.1}  ·  intensity {:.1}  ·  nausea {:.1}",
                ride.scores.excitement, ride.scores.intensity, ride.scores.nausea
            ));
            body.label(format!(
                "Queue {}  ·  riders {}  ·  {} rides given  ·  running cost ${}/month",
                ride.queue.len(),
                ride.riders.len(),
                ride.rides_given,
                spec.running_cost
            ));
            if ride.kind == RideKind::Coaster {
                body.label(format!("{} track pieces", ride.track_len));
            }
            let mut price = ride.price;
            if body
                .add(egui::Slider::new(&mut price, 0..=99).text("ticket $"))
                .changed()
            {
                let cmd = ParkCommand::SetRidePrice(ride.id, price);
                ui.apply(cmd);
            }
            body.horizontal(|row| {
                let open = ride.status == RideStatus::Open;
                if row.button(if open { "Close" } else { "Open" }).clicked() {
                    let status = if open {
                        RideStatus::Closed
                    } else {
                        RideStatus::Testing
                    };
                    let cmd = ParkCommand::SetRideStatus(ride.id, status);
                    ui.apply(cmd);
                }
                if row.button("Demolish").clicked() {
                    let cmd = ParkCommand::Bulldoze(ride.origin);
                    ui.apply(cmd);
                }
            });
        });
        window.separator();
    }
}

fn stalls_window(window: &mut egui::Ui, ui: &mut Ui) {
    if ui.game.world.stalls.is_empty() {
        window.small("No stalls yet: guests get thirsty fast.");
        return;
    }
    let selected = ui.state.selected_stall;
    for index in 0..ui.game.world.stalls.len() {
        let stall = ui.game.world.stalls[index].clone();
        let spec = stall_spec(stall.kind);
        let is_selected = selected == Some(stall.id);
        if window
            .selectable_label(
                is_selected,
                format!("{}  ·  {} sales", spec.name, stall.sales),
            )
            .clicked()
        {
            ui.state.selected_stall = Some(stall.id);
        }
        if !is_selected {
            continue;
        }
        window.indent(egui::Id::new(("stall", stall.id.raw())), |body| {
            body.label(format!(
                "Income ${}  ·  stock ${}  ·  serves from ({}, {})",
                stall.income, stall.stock_cost_paid, stall.serve_pos.x, stall.serve_pos.y
            ));
            let mut price = stall.price;
            if body
                .add(egui::Slider::new(&mut price, 0..=99).text("price $"))
                .changed()
            {
                let cmd = ParkCommand::SetStallPrice(stall.id, price);
                ui.apply(cmd);
            }
            if body.button("Demolish").clicked() {
                let cmd = ParkCommand::Bulldoze(stall.pos);
                ui.apply(cmd);
            }
        });
        window.separator();
    }
}

fn staff_window(window: &mut egui::Ui, ui: &mut Ui) {
    window.horizontal(|row| {
        for kind in StaffKind::ALL {
            let spec = staff_spec(kind);
            if row
                .button(format!("Hire {}  ${}", spec.name, spec.hire_cost))
                .clicked()
            {
                let cmd = ParkCommand::HireStaff(kind);
                ui.apply(cmd);
            }
        }
    });
    window.separator();
    if ui.game.world.staff.is_empty() {
        window.small("Nobody on the payroll. Litter and breakdowns pile up without staff.");
        return;
    }
    for index in 0..ui.game.world.staff.len() {
        let staff = ui.game.world.staff[index].clone();
        let spec = staff_spec(staff.kind);
        window.horizontal(|row| {
            row.label(format!(
                "{}  ·  ${}/month  ·  {} jobs",
                staff.name, spec.wage, staff.jobs_done
            ));
            if row.button("Dismiss").clicked() {
                let cmd = ParkCommand::FireStaff(staff.id);
                ui.apply(cmd);
            }
        });
        window.small(staff.thought);
    }
}

fn research_window(window: &mut egui::Ui, ui: &mut Ui) {
    let research = &ui.game.world.research;
    window.heading(format!("{} research points", research.points));
    match research.next_unlock() {
        Some((name, points)) => {
            window.label(format!(
                "Next: {name} at {points} points ({} to go)",
                points.saturating_sub(research.points)
            ));
            let progress = research.points as f32 / points as f32;
            window.add(egui::ProgressBar::new(progress.clamp(0.0, 1.0)).fill(PROGRESS));
        }
        None => {
            window.label("Every research item has been unlocked.");
        }
    }
    window.separator();
    window.strong("Unlocked");
    for kind in RideKind::ALL {
        let spec = ride_spec(kind);
        let unlocked = research.is_unlocked(kind);
        window.label(format!(
            "{} {}",
            if unlocked { "yes" } else { "no " },
            spec.name
        ));
    }
    window.separator();
    window.label(format!(
        "Park advertising: {}",
        if research.ad_campaign {
            "running"
        } else {
            "not yet researched"
        }
    ));
    window.label(format!(
        "Litter patrol upgrade: {}",
        if research.litter_upgrade {
            "unlocked"
        } else {
            "not yet researched"
        }
    ));
    window.small(format!(
        "Research earns {RESEARCH_PER_MONTH} points each month."
    ));
}

fn saves_window(window: &mut egui::Ui, ui: &mut Ui) {
    window.small(format!(
        "Saves live in {}",
        crate::save::backend_description()
    ));
    window.separator();
    for slot in 0..SLOT_COUNT {
        let current = read_slot(&ui.saves.0, slot).ok().flatten();
        window.horizontal(|row| {
            let name = if slot == SLOT_AUTOSAVE {
                "Autosave".to_string()
            } else {
                format!("Slot {slot}")
            };
            row.strong(name);
            match &current {
                // describe() already carries the park name, crowd size, cash
                // and rating, so only the timestamp is added here.
                Some((meta, _)) => row.small(format!("{} · {}", meta.saved_at, meta.describe())),
                None => row.small("empty"),
            };
        });
        window.horizontal(|row| {
            if row.button("Save here").clicked() {
                match write_slot(&mut ui.saves.0, &ui.game.world, slot) {
                    Ok(()) => {
                        let message = format!("Saved to slot {slot}");
                        ui.state.last_save_message = Some(message.clone());
                        ui.toast(message);
                    }
                    Err(err) => ui.toast(format!("save failed: {err}")),
                }
            }
            let can_load = current.is_some();
            if row
                .add_enabled(can_load, egui::Button::new("Load"))
                .clicked()
            {
                if let Some((_, world)) = current {
                    ui.game.world = world;
                    ui.dirty.0 = true;
                    ui.state.selected_ride = None;
                    ui.state.selected_stall = None;
                    ui.toast(format!("Loaded slot {slot}"));
                }
            }
            if row
                .add_enabled(can_load, egui::Button::new("Delete"))
                .clicked()
            {
                match ui.saves.0.delete(slot) {
                    Ok(()) => ui.toast(format!("Deleted slot {slot}")),
                    Err(err) => ui.toast(format!("delete failed: {err}")),
                }
            }
        });
        window.separator();
    }
    window.horizontal(|row| {
        if row.button("New park").clicked() {
            ui.game.world = World::new(seed_from_clock());
            ui.dirty.0 = true;
            ui.state.autosaved_month = 0;
            ui.state.selected_ride = None;
            ui.state.selected_stall = None;
            ui.toast("A fresh park, a fresh ledger");
        }
        if let Some(message) = &ui.state.last_save_message {
            row.small(message.clone());
        }
    });
    window.separator();
    window.small(format!(
        "Autosaved every in-game month (currently month {}).",
        ui.game.world.month_index()
    ));
}

fn about_window(window: &mut egui::Ui) {
    window.heading(format!("{GAME_TITLE} {GAME_VERSION}"));
    window.label(CREDIT_LINE);
    window.separator();
    window.label(TRADEMARK_DISCLAIMER);
    window.separator();
    window.strong("Controls");
    egui::Grid::new("controls")
        .num_columns(2)
        .show(window, |grid| {
            for (keys, action) in [
                ("Left click", "use the selected tool"),
                ("Right click", "inspect whatever is under the pointer"),
                ("W A S D / arrows", "pan the camera"),
                ("Mouse wheel", "zoom"),
                ("Space", "pause or resume"),
                ("1 / 2 / 3", "1x, 2x and 4x speed"),
                ("U", "undo the last build"),
                ("Escape", "back to inspecting"),
            ] {
                grid.strong(keys);
                grid.label(action);
                grid.end_row();
            }
        });
    window.separator();
    window.label("Art, sound-free design and code are original and MIT licensed.");
    window.label("The simulation is deterministic: same seed, same park.");
}

// ------------------------------------------------------------------- overlays

fn ghost_overlay(
    ctx: &egui::Context,
    game: &Game,
    state: &UiState,
    camera: &Query<(&Transform, &Projection), With<Camera2d>>,
) {
    let Some(hover) = state.hover else {
        return;
    };
    let Ok((transform, projection)) = camera.single() else {
        return;
    };
    let Projection::Orthographic(ortho) = projection else {
        return;
    };
    let scale = ortho.scale;
    let screen = ctx.content_rect();
    let to_screen = |world: Vec2| {
        egui::pos2(
            screen.center().x + (world.x - transform.translation.x) / scale,
            screen.center().y - (world.y - transform.translation.y) / scale,
        )
    };
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::new("ghost-preview"),
    ));

    let tiles: Vec<TilePos> = match state.tool {
        Tool::Ride(kind) => {
            let (w, h) = ride_spec(kind).footprint;
            (0..h)
                .flat_map(|dy| (0..w).map(move |dx| TilePos::new(hover.x + dx, hover.y + dy)))
                .collect()
        }
        _ => vec![hover],
    };

    let allowed = placement_allowed(&game.world, state.tool, hover);
    let fill = if allowed {
        egui::Color32::from_rgba_unmultiplied(63, 191, 127, 70)
    } else {
        egui::Color32::from_rgba_unmultiplied(224, 75, 75, 70)
    };
    let stroke = egui::Stroke::new(
        2.0,
        if allowed {
            egui::Color32::from_rgb(47, 174, 143)
        } else {
            egui::Color32::from_rgb(224, 75, 75)
        },
    );

    for tile in tiles {
        let centre = tile_to_world(tile);
        let corners = vec![
            to_screen(centre + Vec2::new(0.0, -16.0)),
            to_screen(centre + Vec2::new(32.0, 0.0)),
            to_screen(centre + Vec2::new(0.0, 16.0)),
            to_screen(centre + Vec2::new(-32.0, 0.0)),
        ];
        painter.add(egui::Shape::convex_polygon(corners, fill, stroke));
    }
}

fn placement_allowed(world: &World, tool: Tool, pos: TilePos) -> bool {
    let path_adjacent = pos.neighbours().iter().any(|p| world.grid.walkable(*p));
    match tool {
        Tool::Inspect | Tool::Bulldoze => true,
        Tool::Path | Tool::Scenery(_) => world.grid.buildable(pos),
        Tool::Stall(_) => world.grid.buildable(pos) && path_adjacent,
        Tool::Ride(kind) => {
            let (w, h) = ride_spec(kind).footprint;
            let clear = (0..h).all(|dy| {
                (0..w).all(|dx| world.grid.buildable(TilePos::new(pos.x + dx, pos.y + dy)))
            });
            let access = (-1..=h).any(|dy| {
                (-1..=w).any(|dx| {
                    let edge = dx == -1 || dy == -1 || dx == w || dy == h;
                    edge && world.grid.walkable(TilePos::new(pos.x + dx, pos.y + dy))
                })
            });
            clear && access
        }
    }
}

fn toast_overlay(ctx: &egui::Context, state: &UiState) {
    let Some((message, _)) = &state.toast else {
        return;
    };
    egui::Area::new(egui::Id::new("toast"))
        .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -28.0))
        .show(ctx, |area| {
            egui::Frame::new()
                .fill(TITLE_BAR)
                .stroke(egui::Stroke::new(1.0, CREAM_TEXT))
                .inner_margin(egui::Margin::symmetric(12, 6))
                .show(area, |area| {
                    area.colored_label(CREAM_TEXT, message);
                });
        });
}

fn signed(value: i64) -> String {
    if value >= 0 {
        format!("+${value}")
    } else {
        format!("-${}", value.abs())
    }
}
