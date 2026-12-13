# Instructions for coding agents

This repository is a Rust roguelike and the factory that builds it. Read this file, then the ticket.

## Layout
- `crates/core` headless game rules on Bevy ECS. No rendering, I/O or wall clock.
- `crates/mapgen` builder-chain map generation with snapshots.
- `crates/content` JSON raws (`data/raws`) with strict validation and spawn tables.
- `crates/assets` procedural sprite generators, atlas, manifest, validators. Output is `assets/generated`.
- `crates/autoplay` bot and golden replays (`crates/autoplay/tests/golden`).
- `crates/render` Bevy sprite front end. It only calls `Game::step`.
- `factory/` the control plane and `WORKFLOW.md` policy.

## Determinism rules (a violation fails CI)
1. All randomness comes from `rf_core::Rng`. Fork it for sub-tasks; never use `rand` or thread-local state.
2. No `HashMap`/`HashSet` anywhere (clippy denies them). Use `Vec`, `BTreeMap` or sorted keys.
3. No `Instant::now` or `SystemTime::now`. Time is an input.
4. Entities are ordered by `StableId`, never by query order.
5. Systems run in one chained, single-threaded schedule with ambiguity detection set to error.
6. Behaviour is pinned by golden replays. Do not edit them by hand.

## Before asking for review
```
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test
cargo run -q -p rf-assets --bin gen_assets -- assets/generated   # must leave no git diff unless the ticket changes assets
cargo run -q -p rf-orchestrator --bin factory -- check            # if you touched factory/WORKFLOW.md
```
Then fill in the evidence packet in the PR description (`docs/EVIDENCE.md`).

## Boundaries
- Stay inside the ticket. File a new ticket for anything else.
- Changing golden replays, `WORKFLOW.md`, CI or the determinism rules needs human review.
- If a test is wrong, say so in the evidence packet and fix it in its own commit. Never weaken a test to make a change pass.
