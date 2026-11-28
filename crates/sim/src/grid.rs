//! Tile grid plus the deterministic, budgeted A* used by guests and staff.

use std::cmp::{Ordering, Reverse};
use std::collections::BinaryHeap;

use serde::{Deserialize, Serialize};
use shared::{Ground, Tile, TilePos};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Grid {
    pub size: i32,
    pub tiles: Vec<Tile>,
}

impl Grid {
    pub fn new(size: i32) -> Self {
        Self {
            size,
            tiles: vec![Tile::default(); (size * size) as usize],
        }
    }

    #[inline]
    pub fn idx(&self, p: TilePos) -> Option<usize> {
        p.index(self.size)
    }

    #[inline]
    pub fn tile(&self, p: TilePos) -> Option<&Tile> {
        self.idx(p).and_then(|i| self.tiles.get(i))
    }

    #[inline]
    pub fn tile_mut(&mut self, p: TilePos) -> Option<&mut Tile> {
        let i = self.idx(p)?;
        self.tiles.get_mut(i)
    }

    #[inline]
    pub fn walkable(&self, p: TilePos) -> bool {
        self.tile(p).is_some_and(|t| t.walkable())
    }

    /// Free grass: what paths, scenery, stalls and ride bases may be built on.
    #[inline]
    pub fn buildable(&self, p: TilePos) -> bool {
        self.tile(p)
            .is_some_and(|t| t.ground == Ground::Grass && !t.is_occupied() && t.object.is_none())
    }

    pub fn count(&self, ground: Ground) -> usize {
        self.tiles.iter().filter(|t| t.ground == ground).count()
    }

    pub fn iter_walkable(&self) -> impl Iterator<Item = TilePos> + '_ {
        let size = self.size;
        self.tiles
            .iter()
            .enumerate()
            .filter(move |(_, t)| t.walkable())
            .map(move |(i, _)| TilePos::new(i as i32 % size, i as i32 / size))
    }

    pub fn all_positions(&self) -> impl Iterator<Item = TilePos> + '_ {
        let size = self.size;
        (0..self.tiles.len()).map(move |i| TilePos::new(i as i32 % size, i as i32 / size))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct OpenNode {
    f: u32,
    g: u32,
    pos: TilePos,
}

impl Ord for OpenNode {
    fn cmp(&self, other: &Self) -> Ordering {
        // Total order, so A* results never depend on heap insertion accidents.
        (self.f, self.g, self.pos.y, self.pos.x).cmp(&(other.f, other.g, other.pos.y, other.pos.x))
    }
}

impl PartialOrd for OpenNode {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Reusable A* scratch space: no allocation per query, deterministic tie-breaks.
#[derive(Debug, Default)]
pub struct AStar {
    g: Vec<u32>,
    came: Vec<i32>,
    stamp: Vec<u32>,
    generation: u32,
    open: BinaryHeap<Reverse<OpenNode>>,
}

impl AStar {
    pub fn new(capacity: usize) -> Self {
        Self {
            g: vec![0; capacity],
            came: vec![-1; capacity],
            stamp: vec![0; capacity],
            generation: 0,
            open: BinaryHeap::new(),
        }
    }

    fn ensure(&mut self, capacity: usize) {
        if self.g.len() < capacity {
            self.g.resize(capacity, 0);
            self.came.resize(capacity, -1);
            self.stamp.resize(capacity, 0);
        }
    }

    /// Find a path from `start` to `goal`, writing tile positions (inclusive of
    /// both ends) into `out`. Returns false when the goal is unreachable or the
    /// node budget runs out; the caller must treat that as "give up visibly".
    pub fn find_path(
        &mut self,
        grid: &Grid,
        start: TilePos,
        goal: TilePos,
        budget: &mut u32,
        out: &mut Vec<TilePos>,
    ) -> bool {
        out.clear();
        if start == goal {
            out.push(start);
            return true;
        }
        if !grid.walkable(start) || !grid.walkable(goal) {
            return false;
        }
        let cap = grid.tiles.len();
        self.ensure(cap);
        self.open.clear();
        self.generation = self.generation.wrapping_add(1);
        if self.generation == 0 {
            // Wrapped: stale stamps must be invalidated.
            self.stamp.iter_mut().for_each(|s| *s = 0);
            self.generation = 1;
        }
        let gen = self.generation;
        let size = grid.size;
        let start_i = match start.index(size) {
            Some(i) => i,
            None => return false,
        };
        self.stamp[start_i] = gen;
        self.g[start_i] = 0;
        self.came[start_i] = -1;

        let heuristic = |p: TilePos| -> u32 {
            ((p.x - goal.x).abs() + (p.y - goal.y).abs()) as u32 * shared::config_min_walk_cost()
        };
        self.open.push(Reverse(OpenNode {
            f: heuristic(start),
            g: 0,
            pos: start,
        }));

        while let Some(Reverse(node)) = self.open.pop() {
            if *budget == 0 {
                return false;
            }
            *budget -= 1;
            let node_i = match node.pos.index(size) {
                Some(i) => i,
                None => continue,
            };
            if self.stamp[node_i] == gen && node.g > self.g[node_i] {
                continue; // stale entry
            }
            if node.pos == goal {
                // Reconstruct.
                out.push(goal);
                let mut cur = node_i;
                while self.came[cur] >= 0 {
                    let prev = self.came[cur] as usize;
                    let p = TilePos::new(prev as i32 % size, prev as i32 / size);
                    out.push(p);
                    cur = prev;
                }
                out.reverse();
                return true;
            }
            for next in node.pos.neighbours() {
                let Some(next_i) = next.index(size) else {
                    continue;
                };
                let Some(tile) = grid.tile(next) else {
                    continue;
                };
                if !tile.walkable() {
                    continue;
                }
                let step = tile.walk_cost();
                let ng = node.g + step;
                if self.stamp[next_i] != gen || ng < self.g[next_i] {
                    self.stamp[next_i] = gen;
                    self.g[next_i] = ng;
                    self.came[next_i] = node_i as i32;
                    self.open.push(Reverse(OpenNode {
                        f: ng + heuristic(next),
                        g: ng,
                        pos: next,
                    }));
                }
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn corridor(len: i32) -> Grid {
        let mut grid = Grid::new(16);
        for x in 0..len {
            if let Some(t) = grid.tile_mut(TilePos::new(x, 0)) {
                t.ground = Ground::Path;
            }
        }
        grid
    }

    #[test]
    fn finds_shortest_corridor_path() {
        let grid = corridor(10);
        let mut astar = AStar::new(256);
        let mut budget = 10_000;
        let mut path = Vec::new();
        assert!(astar.find_path(
            &grid,
            TilePos::new(0, 0),
            TilePos::new(9, 0),
            &mut budget,
            &mut path
        ));
        assert_eq!(path.len(), 10);
        assert_eq!(path.first(), Some(&TilePos::new(0, 0)));
        assert_eq!(path.last(), Some(&TilePos::new(9, 0)));
    }

    #[test]
    fn unreachable_goal_returns_false() {
        let grid = corridor(3);
        let mut astar = AStar::new(256);
        let mut budget = 10_000;
        let mut path = Vec::new();
        assert!(!astar.find_path(
            &grid,
            TilePos::new(0, 0),
            TilePos::new(9, 9),
            &mut budget,
            &mut path
        ));
        assert!(path.is_empty());
    }

    #[test]
    fn budget_exhaustion_is_reported() {
        let mut grid = Grid::new(32);
        for p in grid.all_positions().collect::<Vec<_>>() {
            if let Some(t) = grid.tile_mut(p) {
                t.ground = Ground::Path;
            }
        }
        let mut astar = AStar::new(1024);
        let mut budget = 3;
        let mut path = Vec::new();
        assert!(!astar.find_path(
            &grid,
            TilePos::new(0, 0),
            TilePos::new(31, 31),
            &mut budget,
            &mut path
        ));
        assert_eq!(budget, 0);
    }

    #[test]
    fn path_avoids_unwalkable_tiles() {
        let mut grid = Grid::new(8);
        for p in grid.all_positions().collect::<Vec<_>>() {
            if let Some(t) = grid.tile_mut(p) {
                t.ground = Ground::Path;
            }
        }
        // Wall with a gap at y = 6.
        for y in 0..7 {
            if let Some(t) = grid.tile_mut(TilePos::new(3, y)) {
                t.ground = Ground::Water;
            }
        }
        let mut astar = AStar::new(64);
        let mut budget = 10_000;
        let mut path = Vec::new();
        assert!(astar.find_path(
            &grid,
            TilePos::new(0, 0),
            TilePos::new(7, 0),
            &mut budget,
            &mut path
        ));
        assert!(path.iter().all(|p| grid.walkable(*p)));
        assert!(path.iter().any(|p| p.y == 6));
    }
}
