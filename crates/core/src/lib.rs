//! Headless, deterministic game core.
//!
//! Rules this crate keeps (enforced by tests, clippy config and review rules):
//! - one seeded RNG ([`Rng`]), never thread-local or system randomness;
//! - no wall-clock time;
//! - no unordered collections in state that is hashed or serialised;
//! - every pair of conflicting systems has an explicit order (the schedule is built
//!   with ambiguity detection set to an error), and the schedule runs single-threaded;
//! - systems that change state iterate in a stable order (sorted by [`StableId`]).

pub mod components;
pub mod game;
pub mod hash;
pub mod map;
pub mod rng;

pub use components::{Name, Player, Position, Renderable, StableId};
pub use game::{Direction, Game, Input, Status, Turn};
pub use hash::state_hash;
pub use map::{Map, TileKind};
pub use rng::Rng;
