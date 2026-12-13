//! Map generation as a builder chain, following the pattern in the Rust Roguelike Tutorial:
//! one [`InitialMapBuilder`] makes the first layout, then any number of [`MetaMapBuilder`]s
//! modify it. Every stage appends a snapshot so a failing seed can be inspected stage by stage.
//!
//! Guarantee: the finished map has a player start and an exit, and the exit is reachable.
//! [`BuilderChain::build`] retries with a forked RNG until that holds.

use rf_core::{Map, Rng, TileKind};

pub const MAX_ATTEMPTS: u32 = 20;

/// Shared state passed through the chain.
#[derive(Clone)]
pub struct BuilderMap {
    pub map: Map,
    pub rooms: Vec<Rect>,
    pub start: Option<(i32, i32)>,
    pub history: Vec<Snapshot>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub stage: &'static str,
    pub ascii: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x1: i32,
    pub y1: i32,
    pub x2: i32,
    pub y2: i32,
}

impl Rect {
    pub fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Rect {
            x1: x,
            y1: y,
            x2: x + w,
            y2: y + h,
        }
    }
    pub fn intersects(&self, other: &Rect) -> bool {
        self.x1 <= other.x2 && self.x2 >= other.x1 && self.y1 <= other.y2 && self.y2 >= other.y1
    }
    pub fn center(&self) -> (i32, i32) {
        ((self.x1 + self.x2) / 2, (self.y1 + self.y2) / 2)
    }
}

impl BuilderMap {
    pub fn new(width: i32, height: i32) -> Self {
        BuilderMap {
            map: Map::new(width, height),
            rooms: Vec::new(),
            start: None,
            history: Vec::new(),
        }
    }

    pub fn snapshot(&mut self, stage: &'static str) {
        let ascii = render_ascii(&self.map, self.start);
        self.history.push(Snapshot { stage, ascii });
    }
}

pub trait InitialMapBuilder {
    fn name(&self) -> &'static str;
    fn build(&self, rng: &mut Rng, build: &mut BuilderMap);
}

pub trait MetaMapBuilder {
    fn name(&self) -> &'static str;
    fn build(&self, rng: &mut Rng, build: &mut BuilderMap);
}

pub struct BuilderChain {
    width: i32,
    height: i32,
    starter: Box<dyn InitialMapBuilder>,
    builders: Vec<Box<dyn MetaMapBuilder>>,
}

/// The result of a successful build.
pub struct Built {
    pub map: Map,
    pub start: (i32, i32),
    pub exit: (i32, i32),
    pub history: Vec<Snapshot>,
    pub attempts: u32,
}

impl BuilderChain {
    pub fn new(width: i32, height: i32, starter: impl InitialMapBuilder + 'static) -> Self {
        BuilderChain {
            width,
            height,
            starter: Box::new(starter),
            builders: Vec::new(),
        }
    }

    pub fn with(mut self, builder: impl MetaMapBuilder + 'static) -> Self {
        self.builders.push(Box::new(builder));
        self
    }

    /// Build a valid map from `rng`. Returns `None` only if every attempt failed validation.
    pub fn build(&self, rng: &mut Rng) -> Option<Built> {
        for attempt in 1..=MAX_ATTEMPTS {
            let mut attempt_rng = rng.fork();
            let mut bm = BuilderMap::new(self.width, self.height);
            self.starter.build(&mut attempt_rng, &mut bm);
            bm.snapshot(self.starter.name());
            for b in &self.builders {
                b.build(&mut attempt_rng, &mut bm);
                bm.snapshot(b.name());
            }
            if let Some((start, exit)) = validate(&bm) {
                return Some(Built {
                    map: bm.map,
                    start,
                    exit,
                    history: bm.history,
                    attempts: attempt,
                });
            }
        }
        None
    }
}

fn validate(bm: &BuilderMap) -> Option<((i32, i32), (i32, i32))> {
    let start = bm.start?;
    if !bm.map.is_walkable(start.0, start.1) {
        return None;
    }
    let exits = bm.map.find_all(TileKind::Exit);
    let exit = *exits.first()?;
    bm.map.is_reachable(start, exit).then_some((start, exit))
}

/// Plain-text picture of a map. `@` is the start, `>` the exit, `#` wall, `.` floor.
pub fn render_ascii(map: &Map, start: Option<(i32, i32)>) -> String {
    let mut out = String::new();
    for y in 0..map.height {
        for x in 0..map.width {
            let ch = if Some((x, y)) == start {
                '@'
            } else {
                match map.get(x, y) {
                    Some(TileKind::Wall) | None => '#',
                    Some(TileKind::Floor) => '.',
                    Some(TileKind::Exit) => '>',
                }
            };
            out.push(ch);
        }
        out.push('\n');
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Builders
// ---------------------------------------------------------------------------------------------

/// Random non-overlapping rooms joined by L-shaped corridors.
pub struct SimpleRooms {
    pub max_rooms: u32,
    pub min_size: i32,
    pub max_size: i32,
}

impl Default for SimpleRooms {
    fn default() -> Self {
        SimpleRooms {
            max_rooms: 30,
            min_size: 6,
            max_size: 10,
        }
    }
}

impl InitialMapBuilder for SimpleRooms {
    fn name(&self) -> &'static str {
        "simple_rooms"
    }

    fn build(&self, rng: &mut Rng, build: &mut BuilderMap) {
        let (w, h) = (build.map.width, build.map.height);
        for _ in 0..self.max_rooms {
            let rw = rng.range(self.min_size, self.max_size);
            let rh = rng.range(self.min_size, self.max_size);
            if w - rw - 2 < 1 || h - rh - 2 < 1 {
                continue;
            }
            let x = rng.range(1, w - rw - 1);
            let y = rng.range(1, h - rh - 1);
            let room = Rect::new(x, y, rw, rh);
            if build.rooms.iter().any(|r| room.intersects(r)) {
                continue;
            }
            carve_room(&mut build.map, &room);
            if let Some(prev) = build.rooms.last().copied() {
                let (nx, ny) = room.center();
                let (px, py) = prev.center();
                if rng.chance(1, 2) {
                    carve_h(&mut build.map, px, nx, py);
                    carve_v(&mut build.map, py, ny, nx);
                } else {
                    carve_v(&mut build.map, py, ny, px);
                    carve_h(&mut build.map, px, nx, ny);
                }
            }
            build.rooms.push(room);
        }
    }
}

fn carve_room(map: &mut Map, room: &Rect) {
    for y in (room.y1 + 1)..=room.y2 {
        for x in (room.x1 + 1)..=room.x2 {
            map.set(x, y, TileKind::Floor);
        }
    }
}

fn carve_h(map: &mut Map, x1: i32, x2: i32, y: i32) {
    for x in x1.min(x2)..=x1.max(x2) {
        map.set(x, y, TileKind::Floor);
    }
}

fn carve_v(map: &mut Map, y1: i32, y2: i32, x: i32) {
    for y in y1.min(y2)..=y1.max(y2) {
        map.set(x, y, TileKind::Floor);
    }
}

/// Put the player in the first room's centre.
pub struct RoomBasedStartingPosition;

impl MetaMapBuilder for RoomBasedStartingPosition {
    fn name(&self) -> &'static str {
        "room_based_starting_position"
    }

    fn build(&self, _rng: &mut Rng, build: &mut BuilderMap) {
        build.start = build.rooms.first().map(Rect::center);
    }
}

/// Put the exit in the last room's centre.
pub struct RoomBasedStairs;

impl MetaMapBuilder for RoomBasedStairs {
    fn name(&self) -> &'static str {
        "room_based_stairs"
    }

    fn build(&self, _rng: &mut Rng, build: &mut BuilderMap) {
        if let Some(room) = build.rooms.last() {
            let (x, y) = room.center();
            build.map.set(x, y, TileKind::Exit);
        }
    }
}

/// The default dungeon: rooms, a start and an exit.
pub fn default_chain(width: i32, height: i32) -> BuilderChain {
    BuilderChain::new(width, height, SimpleRooms::default())
        .with(RoomBasedStartingPosition)
        .with(RoomBasedStairs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rf_core::{Game, Rng};

    const W: i32 = 80;
    const H: i32 = 50;

    #[test]
    fn same_seed_same_map() {
        let a = default_chain(W, H)
            .build(&mut Rng::seeded(7))
            .expect("builds");
        let b = default_chain(W, H)
            .build(&mut Rng::seeded(7))
            .expect("builds");
        assert_eq!(a.history, b.history);
        assert_eq!(a.start, b.start);
        assert_eq!(a.exit, b.exit);
    }

    #[test]
    fn different_seeds_give_different_maps() {
        let a = default_chain(W, H)
            .build(&mut Rng::seeded(1))
            .expect("builds");
        let b = default_chain(W, H)
            .build(&mut Rng::seeded(2))
            .expect("builds");
        assert_ne!(a.history.last(), b.history.last());
    }

    /// Property test over many seeds: the invariant every other crate relies on.
    #[test]
    fn exit_is_always_reachable_from_start() {
        for seed in 0..200u64 {
            let built = default_chain(W, H)
                .build(&mut Rng::seeded(seed))
                .unwrap_or_else(|| {
                    panic!("seed {seed}: no valid map after {MAX_ATTEMPTS} attempts")
                });
            assert!(
                built.map.is_reachable(built.start, built.exit),
                "seed {seed}: exit unreachable"
            );
            assert!(
                built.map.is_walkable(built.start.0, built.start.1),
                "seed {seed}: bad start"
            );
        }
    }

    #[test]
    fn every_stage_leaves_a_snapshot() {
        let built = default_chain(W, H)
            .build(&mut Rng::seeded(3))
            .expect("builds");
        let stages: Vec<_> = built.history.iter().map(|s| s.stage).collect();
        assert_eq!(
            stages,
            [
                "simple_rooms",
                "room_based_starting_position",
                "room_based_stairs"
            ]
        );
    }

    #[test]
    fn map_border_stays_wall() {
        for seed in 0..50u64 {
            let built = default_chain(W, H)
                .build(&mut Rng::seeded(seed))
                .expect("builds");
            for x in 0..W {
                assert_eq!(built.map.get(x, 0), Some(TileKind::Wall));
                assert_eq!(built.map.get(x, H - 1), Some(TileKind::Wall));
            }
            for y in 0..H {
                assert_eq!(built.map.get(0, y), Some(TileKind::Wall));
                assert_eq!(built.map.get(W - 1, y), Some(TileKind::Wall));
            }
        }
    }

    #[test]
    fn generated_map_is_playable_in_core() {
        let built = default_chain(W, H)
            .build(&mut Rng::seeded(11))
            .expect("builds");
        let game = Game::new(Rng::seeded(11), built.map, built.start);
        assert_eq!(game.status(), rf_core::Status::Playing);
    }
}
