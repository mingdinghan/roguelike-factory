# Rogue-like Game Factory

A turn-based roguelike in Rust on Bevy ECS, plus the software factory that builds it. The blueprint doc explains why; this file says what is here and what to do first.

## What is here

| Path | Purpose | Status |
| --- | --- | --- |
| `crates/core` | Headless deterministic game: PCG32 RNG, map, ECS schedule, state hash | tests pass |
| `crates/mapgen` | Builder-chain dungeon generator with per-stage snapshots | tests pass |
| `crates/content` | JSON raws, strict validation, weighted spawn tables | tests pass |
| `crates/assets` | Procedural 16x16 sprites, atlas PNG, manifest, validators, `gen_assets` binary | tests pass |
| `crates/autoplay` | Bot, replay runner, three golden replays | tests pass |
| `crates/render` | Bevy sprite front end (walk to the exit with arrow keys or WASD) | type-checks and lints on desktop; never run, not built for wasm |
| `factory/WORKFLOW.md` | Factory policy: states, concurrency, model routing, green lane | parsed by the orchestrator tests |
| `factory/orchestrator` | Planner: which tickets start, with which model, when to retry, kill or give up. `Tracker` and `AgentRunner` are traits | logic tested; no GitHub or agent adapter yet |
| `AGENTS.md`, `docs/EVIDENCE.md`, `.github/` | Agent instructions, evidence packet, ticket template, CI | CI file never run |

## First steps

1. `cargo test` runs everything except the renderer. All of it should pass.
2. `cargo run -p rf-assets --bin gen_assets -- assets/generated` and look at `assets/generated/atlas.png`.
3. `cargo run -p rf-render` to walk a character through a generated dungeon. Needs a Rust toolchain that satisfies Bevy's declared minimum (`rust-version` in Bevy's `Cargo.toml`; it was 1.97.1 for Bevy 0.20.1) and X11 or Wayland libraries.
4. Put this in a git repository on GitHub, fill in `tracker.repo` in `factory/WORKFLOW.md`, and run `cargo run -p rf-orchestrator --bin factory -- check`.
5. Use the ticket template to write the first three tickets by hand, run each through an agent yourself, and fill in the evidence packet. Do this before building the polling loop, so you learn what a good ticket looks like.
6. Then build the adapters: a GitHub Issues `Tracker`, and an `AgentRunner` for the agent you chose.
7. Add the wasm build (`rustup target add wasm32-unknown-unknown`, then `cargo check -p rf-render --target wasm32-unknown-unknown --no-default-features`) and a bundling step with `wasm-bindgen`.

## Things to know

- `output_is_pinned` in `crates/core/src/rng.rs` pins this implementation's own output for seed 42. It was recorded from the code, not compared with an outside PCG32 implementation. It protects against accidental change, not against a wrong algorithm.
- Golden replays are accepted with `UPDATE_GOLDEN=1 cargo test -p rf-autoplay --test golden`. Humans do this, not agents.
- `rustfmt`, `clippy` and `cargo test` were run with Rust 1.97.0. Bevy asked for 1.97.1, so the renderer was checked with `--ignore-rust-version`.
