//! The headless game: a Bevy ECS `World` and one `Schedule`, advanced one turn at a time.
//!
//! There is no render loop here. `Game::step(input)` applies one player input and runs the
//! turn schedule exactly once. Rendering, bots and tests all drive the game through this
//! one function, so a recorded list of inputs reproduces a run exactly.

use bevy_ecs::prelude::*;
use bevy_ecs::schedule::{LogLevel, ScheduleBuildSettings, SingleThreadedExecutor};
use serde::{Deserialize, Serialize};

use crate::components::{Name, Player, Position, Renderable, StableId};
use crate::map::{Map, TileKind};
use crate::rng::Rng;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Direction {
    North,
    East,
    South,
    West,
}

impl Direction {
    /// Fixed order. Anything that iterates directions uses this, never a hash map.
    pub const ALL: [Direction; 4] = [
        Direction::North,
        Direction::East,
        Direction::South,
        Direction::West,
    ];

    pub fn delta(self) -> (i32, i32) {
        match self {
            Direction::North => (0, -1),
            Direction::East => (1, 0),
            Direction::South => (0, 1),
            Direction::West => (-1, 0),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Input {
    Move(Direction),
    Wait,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Resource)]
pub enum Status {
    Playing,
    Won,
}

/// What happened during one call to [`Game::step`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Turn {
    pub number: u32,
    pub moved: bool,
    pub status: Status,
}

#[derive(Resource, Default)]
pub(crate) struct TurnCounter(pub u32);

#[derive(Resource, Default)]
struct PendingInput(Option<Input>);

#[derive(Resource, Default)]
struct MovedThisTurn(bool);

pub struct Game {
    world: World,
    schedule: Schedule,
}

impl Game {
    /// Create a game from a seeded RNG, a generated map and the player's start position.
    pub fn new(rng: Rng, map: Map, player_start: (i32, i32)) -> Self {
        let mut world = World::new();
        world.insert_resource(rng);
        world.insert_resource(map);
        world.insert_resource(Status::Playing);
        world.insert_resource(TurnCounter::default());
        world.insert_resource(PendingInput::default());
        world.insert_resource(MovedThisTurn::default());

        world.spawn((
            Player,
            StableId(0),
            Name("Player".to_string()),
            Position {
                x: player_start.0,
                y: player_start.1,
            },
            Renderable {
                tile: "player".to_string(),
            },
        ));

        Game {
            world,
            schedule: build_schedule(),
        }
    }

    /// Apply one input and run the turn schedule once.
    pub fn step(&mut self, input: Input) -> Turn {
        if *self.world.resource::<Status>() == Status::Won {
            let number = self.world.resource::<TurnCounter>().0;
            return Turn {
                number,
                moved: false,
                status: Status::Won,
            };
        }
        self.world.resource_mut::<PendingInput>().0 = Some(input);
        self.world.resource_mut::<MovedThisTurn>().0 = false;
        self.schedule.run(&mut self.world);
        Turn {
            number: self.world.resource::<TurnCounter>().0,
            moved: self.world.resource::<MovedThisTurn>().0,
            status: *self.world.resource::<Status>(),
        }
    }

    pub fn status(&self) -> Status {
        *self.world.resource::<Status>()
    }

    pub fn turn(&self) -> u32 {
        self.world.resource::<TurnCounter>().0
    }

    pub fn map(&self) -> &Map {
        self.world.resource::<Map>()
    }

    pub fn player_position(&mut self) -> (i32, i32) {
        let mut q = self.world.query_filtered::<&Position, With<Player>>();
        let p = q.single(&self.world).expect("exactly one player");
        (p.x, p.y)
    }

    pub fn world(&self) -> &World {
        &self.world
    }

    pub fn world_mut(&mut self) -> &mut World {
        &mut self.world
    }
}

fn build_schedule() -> Schedule {
    let mut schedule = Schedule::default();
    // Single-threaded: system order is exactly the order we declare, on every platform,
    // and the browser build (which is single-threaded by default) behaves identically.
    schedule.set_executor(SingleThreadedExecutor::new());
    // Any two systems with conflicting data access and no declared order fail the build.
    schedule.set_build_settings(ScheduleBuildSettings {
        ambiguity_detection: LogLevel::Error,
        ..Default::default()
    });
    schedule.add_systems((player_move, check_exit, advance_turn).chain());
    schedule
}

fn player_move(
    pending: Res<PendingInput>,
    map: Res<Map>,
    mut moved: ResMut<MovedThisTurn>,
    mut players: Query<&mut Position, With<Player>>,
) {
    let Some(Input::Move(dir)) = pending.0 else {
        return;
    };
    let (dx, dy) = dir.delta();
    for mut pos in &mut players {
        let (nx, ny) = (pos.x + dx, pos.y + dy);
        if map.is_walkable(nx, ny) {
            pos.x = nx;
            pos.y = ny;
            moved.0 = true;
        }
    }
}

fn check_exit(map: Res<Map>, mut status: ResMut<Status>, players: Query<&Position, With<Player>>) {
    for pos in &players {
        if map.get(pos.x, pos.y) == Some(TileKind::Exit) {
            *status = Status::Won;
        }
    }
}

fn advance_turn(mut counter: ResMut<TurnCounter>, mut pending: ResMut<PendingInput>) {
    counter.0 += 1;
    pending.0 = None;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn corridor() -> Game {
        let mut m = Map::new(7, 3);
        for x in 1..6 {
            m.set(x, 1, TileKind::Floor);
        }
        m.set(5, 1, TileKind::Exit);
        Game::new(Rng::seeded(1), m, (1, 1))
    }

    #[test]
    fn player_moves_and_is_blocked_by_walls() {
        let mut g = corridor();
        let t = g.step(Input::Move(Direction::East));
        assert!(t.moved);
        assert_eq!(g.player_position(), (2, 1));
        let t = g.step(Input::Move(Direction::North));
        assert!(!t.moved, "wall above the corridor");
        assert_eq!(g.player_position(), (2, 1));
    }

    #[test]
    fn reaching_the_exit_wins() {
        let mut g = corridor();
        for _ in 0..4 {
            g.step(Input::Move(Direction::East));
        }
        assert_eq!(g.status(), Status::Won);
        let after = g.step(Input::Move(Direction::West));
        assert!(!after.moved, "no input is accepted after winning");
    }

    #[test]
    fn turn_counter_advances_once_per_step() {
        let mut g = corridor();
        g.step(Input::Wait);
        g.step(Input::Wait);
        assert_eq!(g.turn(), 2);
    }

    /// The schedule must build with ambiguity detection set to an error. If someone adds
    /// two conflicting systems without ordering them, this fails (the first `step` panics).
    #[test]
    fn schedule_has_no_ambiguities() {
        let mut g = corridor();
        g.step(Input::Wait);
    }
}
