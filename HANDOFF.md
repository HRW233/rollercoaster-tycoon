# Handoff

## What this is

An unofficial, fan-made isometric amusement-park management game in Rust + Bevy,
with a deterministic headless simulation, procedurally generated art, a browser
build and a native desktop build. MIT licensed, no original game assets or code.

```
crates/shared        data model, save format, palette, sprite-sheet layout, branding
crates/sim           pure simulation (no Bevy, no clock, seeded RNG)
crates/game          Bevy 2D client, egui interface, save backends
crates/tools/gen_art every sprite, icon and the social card, drawn from code
```

## Running it

Desktop:

```bash
cargo run --release -p game
```

Browser:

```bash
rustup target add wasm32-unknown-unknown
cargo install --locked trunk          # or grab the prebuilt binary
cd crates/game && trunk serve         # http://127.0.0.1:8080
```

## Where the phases stand

**Phase 1 - workspace and model.** Four crates with the dependency direction
enforced by Cargo: `shared` and `sim` know nothing about Bevy, and `sim` has no
clock and no unseeded randomness. Pinned versions, committed `Cargo.lock`.

**Phase 2 - simulation.** 48x48 grid, shared A* budget of 4,000 expansions per
tick, guests with five needs and a utility scorer, rides with testing/boarding/
breakdown cycles, stalls, handymen and mechanics, litter and vandalism.

**Phase 3 - economy.** Monthly P&L that must equal the cash that moved, three
loans at 2.5% a month, entry fees, ticket and stall prices, wages, running costs,
bankruptcy, and a fixed research order.

**Phase 4 - determinism.** Same seed plus same commands produces the same park;
`state_hash` is checked across two independent worlds for a full in-game year.
Saves round-trip through bincode + DEFLATE and keep running identically afterwards.

**Phase 5 - art.** `gen_art` draws three sprite sheets (ground, objects, people),
the icon set, the favicon, an SVG mark and a 1200x630 social card. The sheet
layout lives in `crates/shared/src/atlas.rs` and is read by both the generator
and the renderer, so they cannot drift.

**Phase 6 - client.** Bevy 2D isometric rendering from the generated sheets,
camera pan and wheel zoom, mouse picking with inverse projection, ghost preview
that turns red where a building will not fit, pooled guest/staff sprites.

**Phase 7 - interface.** HUD (cash, date, guests, rating, speed, undo, park
open), build palette, and windows for Park, Finances, Rides, Stalls, Staff,
Research, Saves and About. The About window carries the trademark disclaimer.

**Phase 8 - saves.** Three manual slots plus a monthly autosave, files on desktop
and `localStorage` in the browser behind one trait, atomic rename on write,
versioned payload with a readable error on mismatch.

**Phase 9 - build and ship.** Trunk config and `index.html` with manifest, icons
and OG tags; CI (tests, soak, native + wasm check, art reproducibility); Pages
workflow; tagged release workflow for Windows, Linux and macOS.

## Verified here, by running it

* `cargo test -p shared -p sim` - **21 passed, 0 failed**.
* `cargo clippy -p shared -p sim --all-targets -- -D warnings` - clean, and
  `cargo fmt --all --check` - clean. These are the CI gates.
* `cargo run --release -p sim --bin soak -- --years 10 --guests 1500` -
  36,000 ticks in 3.37 s, **10,694 ticks/s**, average tick **92 µs**, p99
  **212 µs**, peak 1,440 guests, 1,068 A* expansions per tick on average, no
  invariant failures, stable state hash.
* `cargo run -p gen_art` - writes all sheets and icons; output inspected by eye.
* **The browser build, played in Chromium.** `trunk build` produces the bundle,
  `python -m http.server` serves `dist/`, and the page boots with no console
  errors, a working WebGL2 pipeline and the isometric park drawn from the
  generated sheets. In that session I:
  * panned and picked tiles, with the ghost preview turning red where a ride
    does not fit;
  * built a Meadow Carousel from the palette - cash fell **$12,000 -> $10,600**;
    a second click on the same spot correctly refused to charge again;
  * opened it from the Rides window: queue **30**, riders **8**, rating climbed
    **373 -> 467**, and the park earned ticket money every month;
  * saved to slot 1 (the dialog showed the date and a "Saved to slot 1" toast),
    saw the monthly autosave appear on its own, then loaded slot 1 back with the
    park intact - both land in `localStorage` under `rct-slot-0` and `rct-slot-1`;
  * ran the clock with Space and 1x/2x/4x and the calendar advanced accordingly.
  Screenshots from that run are in `screenshots/` (`ride-open.png` is the one
  worth looking at). The window is 619x808 there, so the HUD wraps to two rows.

### Two bugs that only showed up in the browser

Both are fixed, but they are the reason the web build is not just "it compiles":

1. The three `Startup` systems were unordered, so the ground spawned before the
   sprite sheets were loaded - a missing-resource error that Bevy escalates into
   a panic. They are now `.chain()`ed.
2. `SystemTime::now()` panics on `wasm32-unknown-unknown`. Save timestamps and the
   "new park" seed now ask `js_sys::Date` for the time when compiled for wasm.

Neither was visible from `cargo check`, and both would have made the Pages build
show a blank canvas.

## Needs your account

* Pushing `HRW233/rollercoaster-tycoon` and enabling Pages. Nothing is deployed
  from this machine. Once pushed, the Pages workflow builds the wasm bundle and
  publishes it at `https://hrw233.github.io/rollercoaster-tycoon/`.
* No secrets, keys or third-party accounts are needed by the game itself.

## Known gaps

* The coaster is the declared fallback: `generate_track` builds an oval circuit
  inside the footprint with an adjustable 12-36 pieces, rather than a
  segment-by-segment track editor. Cost, scores and ride length scale with it.
* egui uses its bundled fonts; a self-hosted display font was not added.
* The interface is mouse and keyboard only; no touch gestures or gamepad.
* Sound is deliberately absent.
* The native binary builds and `cargo check`s but was not launched in this
  session, so the desktop window is unverified by eye; the browser build was the
  one exercised end to end.
* Not every window was opened by hand. Park, Rides, Saves and the About text were
  seen rendering; Finances, Stalls, Staff and Research share the same window code
  and their data is covered by the sim tests.

## Top three improvements

1. **A real track editor** - place track segments, validate the circuit closes,
   and score excitement from drops, turns and speed instead of length.
2. **Path and queue drawing** - drag to lay paths and queue lines, with automatic
   corner sprites, instead of one tile per click.
3. **Scenario goals and a park report card** - guest-count and profit targets
   per scenario, plus a monthly report card that explains why the rating moved.
