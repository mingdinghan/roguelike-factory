//! Replays and a simple bot.
//!
//! A [`Replay`] is a seed plus an input script plus the expected outcome. Running it twice must
//! give the same state hash; running it after a code change must still give the recorded hash,
//! or the change altered behaviour and a human has to approve the new golden file.

use rf_core::{Direction, Game, Input, Rng, Status, state_hash};
use rf_mapgen::default_chain;
use serde::{Deserialize, Serialize};

pub const MAP_WIDTH: i32 = 80;
pub const MAP_HEIGHT: i32 = 50;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Replay {
    pub seed: u64,
    pub inputs: Vec<Input>,
    pub expected: Outcome,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Outcome {
    pub won: bool,
    pub turns: u32,
    /// Hex, so the JSON stays readable and does not lose precision in tools that use f64.
    pub state_hash: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ReplayError {
    NoMap { seed: u64 },
    Mismatch { expected: Outcome, actual: Outcome },
}

/// Build the game for a seed. Used by the bot, the replay runner and the renderer so they agree.
pub fn new_game(seed: u64) -> Option<Game> {
    let mut rng = Rng::seeded(seed);
    let built = default_chain(MAP_WIDTH, MAP_HEIGHT).build(&mut rng)?;
    Some(Game::new(rng, built.map, built.start))
}

/// Run an input script and report what happened.
pub fn run(seed: u64, inputs: &[Input]) -> Option<Outcome> {
    let mut game = new_game(seed)?;
    for input in inputs {
        game.step(*input);
        if game.status() == Status::Won {
            break;
        }
    }
    Some(Outcome {
        won: game.status() == Status::Won,
        turns: game.turn(),
        state_hash: format!("{:016x}", state_hash(&mut game)),
    })
}

/// Walk the shortest path to the exit. Returns the input script it used.
pub fn bot_inputs(seed: u64) -> Option<Vec<Input>> {
    let mut rng = Rng::seeded(seed);
    let built = default_chain(MAP_WIDTH, MAP_HEIGHT).build(&mut rng)?;
    let moves: Vec<Direction> = built.map.path(built.start, built.exit)?;
    Some(moves.into_iter().map(Input::Move).collect())
}

/// Record a replay by letting the bot play a seed.
pub fn record(seed: u64) -> Option<Replay> {
    let inputs = bot_inputs(seed)?;
    let expected = run(seed, &inputs)?;
    Some(Replay {
        seed,
        inputs,
        expected,
    })
}

/// Re-run a replay and compare against what it recorded.
pub fn verify(replay: &Replay) -> Result<(), ReplayError> {
    let actual =
        run(replay.seed, &replay.inputs).ok_or(ReplayError::NoMap { seed: replay.seed })?;
    if actual == replay.expected {
        Ok(())
    } else {
        Err(ReplayError::Mismatch {
            expected: replay.expected.clone(),
            actual,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bot_wins_every_seed() {
        for seed in 0..100u64 {
            let replay = record(seed).unwrap_or_else(|| panic!("seed {seed}: no replay"));
            assert!(
                replay.expected.won,
                "seed {seed}: bot did not reach the exit"
            );
            assert_eq!(
                replay.expected.turns as usize,
                replay.inputs.len(),
                "seed {seed}"
            );
        }
    }

    #[test]
    fn replays_are_deterministic() {
        for seed in 0..50u64 {
            let a = record(seed).expect("replay");
            let b = record(seed).expect("replay");
            assert_eq!(a, b, "seed {seed}: two recordings differ");
            verify(&a).expect("verifies");
        }
    }

    #[test]
    fn tampered_replay_is_rejected() {
        let mut replay = record(1).expect("replay");
        replay.expected.state_hash = "0000000000000000".into();
        assert!(matches!(verify(&replay), Err(ReplayError::Mismatch { .. })));
    }

    #[test]
    fn waiting_does_not_win() {
        let outcome = run(5, &[Input::Wait; 10]).expect("runs");
        assert!(!outcome.won);
    }
}
