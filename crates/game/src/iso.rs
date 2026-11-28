//! Isometric projection and its inverse.
//!
//! Tiles are 2:1 diamonds: moving one tile east moves the sprite half a tile
//! right and half a tile down on screen. Everything else in the renderer is
//! expressed through these two functions, so picking and drawing can never
//! disagree.

use bevy::prelude::Vec2;
use shared::{TilePos, MAP_SIZE, TILE_H, TILE_W};

pub const HALF_W: f32 = TILE_W as f32 / 2.0;
pub const HALF_H: f32 = TILE_H as f32 / 2.0;

/// Centre of a tile in world space (pixels, y up the screen is negative).
pub fn tile_to_world(pos: TilePos) -> Vec2 {
    let centre = MAP_SIZE as f32 * HALF_H;
    Vec2::new(
        (pos.x - pos.y) as f32 * HALF_W,
        (pos.x + pos.y) as f32 * HALF_H - centre,
    )
}

/// Fractional tile coordinates for a world-space point. The integer parts are
/// the tile, the fractions say where inside it the pointer is.
pub fn world_to_tile(world: Vec2) -> Vec2 {
    let centre = MAP_SIZE as f32 * HALF_H;
    let sx = world.x / HALF_W;
    let sy = (world.y + centre) / HALF_H;
    Vec2::new((sy + sx) / 2.0, (sy - sx) / 2.0)
}

/// Tile under a world-space point, or `None` outside the map.
pub fn pick_tile(world: Vec2) -> Option<TilePos> {
    let t = world_to_tile(world);
    let pos = TilePos::new(t.x.round() as i32, t.y.round() as i32);
    if (t.x - pos.x as f32).abs() > 0.5 || (t.y - pos.y as f32).abs() > 0.5 {
        return None;
    }
    pos.in_bounds(MAP_SIZE).then_some(pos)
}

/// Depth used to sort sprites: tiles further down the screen win.
pub fn depth(pos: TilePos, layer: f32) -> f32 {
    (pos.x + pos.y) as f32 * 0.01 + layer
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projection_round_trips() {
        for pos in [
            TilePos::new(0, 0),
            TilePos::new(47, 47),
            TilePos::new(24, 3),
            TilePos::new(5, 40),
        ] {
            let back = pick_tile(tile_to_world(pos));
            assert_eq!(back, Some(pos), "tile {pos:?} did not round-trip");
        }
    }

    #[test]
    fn picking_outside_the_map_is_none() {
        assert_eq!(pick_tile(Vec2::new(100_000.0, 100_000.0)), None);
        assert_eq!(pick_tile(Vec2::new(-100_000.0, 5.0)), None);
    }
}
