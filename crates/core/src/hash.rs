//! A stable state hash used by golden replays, same-seed tests and save round trips.
//!
//! FNV-1a 64-bit, implemented here so the value never depends on a dependency's version
//! or on the standard library's hasher (which is randomised per process).

use crate::components::{Name, Position, StableId};
use crate::game::{Game, TurnCounter};
use crate::map::Map;

const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const PRIME: u64 = 0x0000_0100_0000_01b3;

struct Fnv(u64);

impl Fnv {
    fn new() -> Self {
        Fnv(OFFSET)
    }
    fn byte(&mut self, b: u8) {
        self.0 ^= u64::from(b);
        self.0 = self.0.wrapping_mul(PRIME);
    }
    fn bytes(&mut self, bs: &[u8]) {
        for &b in bs {
            self.byte(b);
        }
    }
    fn u32(&mut self, v: u32) {
        self.bytes(&v.to_le_bytes());
    }
    fn i32(&mut self, v: i32) {
        self.bytes(&v.to_le_bytes());
    }
    fn str(&mut self, s: &str) {
        self.u32(s.len() as u32);
        self.bytes(s.as_bytes());
    }
}

/// Hash of everything that matters to reproducibility: the map, the turn counter and every
/// entity that has a [`StableId`], visited in `StableId` order.
pub fn state_hash(game: &mut Game) -> u64 {
    let world = game.world_mut();
    let mut h = Fnv::new();

    {
        let map = world.resource::<Map>();
        h.i32(map.width);
        h.i32(map.height);
        for t in &map.tiles {
            h.byte(t.as_u8());
        }
    }
    h.u32(world.resource::<TurnCounter>().0);

    let mut rows: Vec<(StableId, Option<Position>, Option<String>)> = world
        .query::<(&StableId, Option<&Position>, Option<&Name>)>()
        .iter(world)
        .map(|(id, pos, name)| (*id, pos.copied(), name.map(|n| n.0.clone())))
        .collect();
    rows.sort_by_key(|(id, _, _)| *id);

    for (id, pos, name) in rows {
        h.u32(id.0);
        match pos {
            Some(p) => {
                h.byte(1);
                h.i32(p.x);
                h.i32(p.y);
            }
            None => h.byte(0),
        }
        match name {
            Some(n) => {
                h.byte(1);
                h.str(&n);
            }
            None => h.byte(0),
        }
    }
    h.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{Direction, Input};
    use crate::map::TileKind;
    use crate::rng::Rng;

    fn tiny() -> Game {
        let mut m = Map::new(5, 5);
        for y in 1..4 {
            for x in 1..4 {
                m.set(x, y, TileKind::Floor);
            }
        }
        Game::new(Rng::seeded(1), m, (2, 2))
    }

    #[test]
    fn same_inputs_same_hash() {
        let mut a = tiny();
        let mut b = tiny();
        for g in [&mut a, &mut b] {
            g.step(Input::Move(Direction::East));
            g.step(Input::Move(Direction::North));
        }
        assert_eq!(state_hash(&mut a), state_hash(&mut b));
    }

    #[test]
    fn different_inputs_different_hash() {
        let mut a = tiny();
        let mut b = tiny();
        a.step(Input::Move(Direction::East));
        b.step(Input::Move(Direction::West));
        assert_ne!(state_hash(&mut a), state_hash(&mut b));
    }
}
