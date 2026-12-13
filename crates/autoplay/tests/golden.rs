//! Golden replays: recorded behaviour that must not change by accident.
//!
//! To accept an intentional change, run `UPDATE_GOLDEN=1 cargo test -p rf-autoplay --test golden`
//! and include the changed files in the PR. A reviewer must approve it; agents may not.

use rf_autoplay::{Replay, record, verify};
use std::path::PathBuf;

const SEEDS: [u64; 3] = [1, 42, 2026];

fn path(seed: u64) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden")
        .join(format!("seed_{seed}.json"))
}

#[test]
fn golden_replays_still_match() {
    let update = std::env::var_os("UPDATE_GOLDEN").is_some();
    for seed in SEEDS {
        let p = path(seed);
        if update {
            let replay = record(seed).expect("replay");
            let json = serde_json::to_string_pretty(&replay).expect("json");
            std::fs::write(&p, json + "\n").expect("write golden");
            continue;
        }
        let text = std::fs::read_to_string(&p).unwrap_or_else(|e| {
            panic!(
                "missing golden {}: {e}. Run with UPDATE_GOLDEN=1.",
                p.display()
            )
        });
        let replay: Replay = serde_json::from_str(&text).expect("parse golden");
        if let Err(e) = verify(&replay) {
            panic!("golden replay for seed {seed} changed: {e:?}");
        }
    }
}
