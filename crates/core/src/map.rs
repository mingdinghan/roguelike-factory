use std::collections::VecDeque;

use bevy_ecs::prelude::Resource;

use crate::game::Direction;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TileKind {
    Wall,
    Floor,
    Exit,
}

impl TileKind {
    pub fn as_u8(self) -> u8 {
        match self {
            TileKind::Wall => 0,
            TileKind::Floor => 1,
            TileKind::Exit => 2,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Resource)]
pub struct Map {
    pub width: i32,
    pub height: i32,
    pub tiles: Vec<TileKind>,
}

impl Map {
    /// A map filled with walls.
    pub fn new(width: i32, height: i32) -> Self {
        assert!(width > 0 && height > 0, "map dimensions must be positive");
        Map {
            width,
            height,
            tiles: vec![TileKind::Wall; (width * height) as usize],
        }
    }

    pub fn in_bounds(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && x < self.width && y < self.height
    }

    pub fn xy_idx(&self, x: i32, y: i32) -> usize {
        (y * self.width + x) as usize
    }

    pub fn get(&self, x: i32, y: i32) -> Option<TileKind> {
        self.in_bounds(x, y).then(|| self.tiles[self.xy_idx(x, y)])
    }

    pub fn set(&mut self, x: i32, y: i32, tile: TileKind) {
        if self.in_bounds(x, y) {
            let idx = self.xy_idx(x, y);
            self.tiles[idx] = tile;
        }
    }

    pub fn is_walkable(&self, x: i32, y: i32) -> bool {
        matches!(self.get(x, y), Some(TileKind::Floor | TileKind::Exit))
    }

    /// Positions of all tiles of a kind, in row-major order (stable).
    pub fn find_all(&self, kind: TileKind) -> Vec<(i32, i32)> {
        let mut out = Vec::new();
        for y in 0..self.height {
            for x in 0..self.width {
                if self.tiles[self.xy_idx(x, y)] == kind {
                    out.push((x, y));
                }
            }
        }
        out
    }

    /// Shortest four-direction path as a list of moves, or `None` if unreachable.
    /// Neighbours are expanded in a fixed order, so the result is deterministic.
    pub fn path(&self, from: (i32, i32), to: (i32, i32)) -> Option<Vec<Direction>> {
        if !self.is_walkable(from.0, from.1) || !self.is_walkable(to.0, to.1) {
            return None;
        }
        if from == to {
            return Some(Vec::new());
        }
        let mut prev: Vec<Option<(usize, Direction)>> = vec![None; self.tiles.len()];
        let mut seen = vec![false; self.tiles.len()];
        let mut queue = VecDeque::new();
        let start = self.xy_idx(from.0, from.1);
        seen[start] = true;
        queue.push_back(from);
        while let Some((x, y)) = queue.pop_front() {
            for dir in Direction::ALL {
                let (dx, dy) = dir.delta();
                let (nx, ny) = (x + dx, y + dy);
                if !self.is_walkable(nx, ny) {
                    continue;
                }
                let nidx = self.xy_idx(nx, ny);
                if seen[nidx] {
                    continue;
                }
                seen[nidx] = true;
                prev[nidx] = Some((self.xy_idx(x, y), dir));
                if (nx, ny) == to {
                    let mut moves = Vec::new();
                    let mut cur = nidx;
                    while let Some((p, d)) = prev[cur] {
                        moves.push(d);
                        cur = p;
                    }
                    moves.reverse();
                    return Some(moves);
                }
                queue.push_back((nx, ny));
            }
        }
        None
    }

    pub fn is_reachable(&self, from: (i32, i32), to: (i32, i32)) -> bool {
        self.path(from, to).is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn room() -> Map {
        let mut m = Map::new(6, 4);
        for y in 1..3 {
            for x in 1..5 {
                m.set(x, y, TileKind::Floor);
            }
        }
        m
    }

    #[test]
    fn path_in_open_room() {
        let m = room();
        let p = m.path((1, 1), (4, 2)).unwrap();
        assert_eq!(p.len(), 4);
    }

    #[test]
    fn no_path_through_walls() {
        let mut m = room();
        m.set(5, 1, TileKind::Floor);
        // (5,1) is floor but separated? it touches (4,1), so connect check against isolated cell
        m.set(0, 0, TileKind::Floor);
        assert!(m.path((1, 1), (0, 0)).is_none());
    }

    #[test]
    fn out_of_bounds_is_not_walkable() {
        let m = room();
        assert!(!m.is_walkable(-1, 0));
        assert!(!m.is_walkable(6, 0));
    }
}
