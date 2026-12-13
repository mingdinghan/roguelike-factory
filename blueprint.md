# Rust roguelike software factory blueprint

Dec 11, 2026 · @md

## Summary

Build the factory around one rule: every piece of game work is a ticket, every ticket gets an agent in its own workspace, and nothing merges until independent automated checks say it is safe. The first product is a turn-based roguelike in Rust on Bevy ECS, a simpler target than an RTS: one player, no netcode, and a small simulation that a machine can play thousands of times a night.

Three bets shape the plan:

1. **Make every behaviour reproducible.** A headless Rust core, one seeded random number generator and data-driven content files mean any bug, map or run can be replayed from a seed plus an input script.
2. **Treat assets as code.** Sprites, text, prefab maps and audio each follow a pipeline of spec, generate, automated validation, human review and import, with provenance recorded for every file.
3. **Build validation before volume.** The factory sources agree that faster code generation moves the bottleneck to verification and merge capacity, so harnesses come first and agent concurrency second.

The [Rust Roguelike Tutorial](https://bfnightly.bracketproductions.com/) supplies the starting backlog. Its four sections map onto the first phases, and its builder-chain map generator and raw-file content system are the patterns to copy. The roadmap has five phases and ends with a self-improving factory that generates and validates content and assets continuously. The RTS ambition is deferred, and most of this machinery carries over to it.

## Decisions so far

| Decision | Choice | Consequence |
| --- | --- | --- |
| Game | Turn-based roguelike in Rust | The RTS is deferred; the machinery carries over |
| ECS | Bevy ECS | Explicit system ordering and sorted queries for determinism |
| Renderer | Bevy's own renderer | Only the render crate depends on it; the core stays headless |
| Art style | Sprite tiles | Raws reference tile ids from a generated atlas |
| Assets | Procedural generators written in Rust | Assets are reproducible and can be regenerated in CI; a generative model can be added later |
| Shipping target | Browser, via WebAssembly | See the browser target section |
| Control plane | Rust, built from the Symphony spec | See the factory control plane section |

## What the three sources teach

All three describe the same shift: agents make code cheap, so the scarce resources become human attention, validation capacity and merge throughput. Each article contributes a different layer of the answer, and the roguelike tutorial supplies the game itself.

| Source | Core idea | What this blueprint borrows |
| --- | --- | --- |
| [Uber, Factory Engineering (PortCon, Nov 2026)](https://eng.uber.com/slides/portcon/deck.html) | Think in loops, not phases: run every check in the fastest loop that can answer it. Teams supply the why and the what; the factory owns the how. Queues built for human pace jam at agent pace (the merge queue wait at Monday peak went from 10 minutes to 3.5 hours in a year). The factory also improves itself through paper cuts, learning review rules and its own benchmark. | Loop-based validation stack, spec-driven work, self-healing CI, risk-gated landing, self-improvement loops, outcome metrics paired with guardrails |
| [OpenAI, Symphony (Apr 2026)](https://openai.com/index/open-source-codex-orchestration-symphony/) | Make the issue tracker the control plane: every open task gets an agent in its own workspace, running continuously, with humans reviewing results. Policy lives in a repo file (`WORKFLOW.md`). Tickets form a dependency graph, and agents get objectives and tools instead of rigid state transitions. The product is a spec any coding agent can implement. | Ticket-driven orchestration, per-ticket workspaces, a `WORKFLOW.md` contract, task DAGs with blockers, proof-of-work attached to each ticket |
| [CircleCI, What is a software factory? (Sep 2026)](https://circleci.com/blog/software-factory/) | Faster code creation moves the bottleneck downstream. Validation needs an inner loop (fast, close to the agent) and an outer loop (independent, authoritative). Failures must come back in a form an agent can act on. CircleCI cites a 15% rise in feature-branch activity alongside a roughly 7% fall in throughput on main. | Independent CI that agents cannot bypass, test selection, machine-readable failure reports, provenance and policy gates |
| Herbert Wolverson, Roguelike Tutorial in Rust (bfnightly.bracketproductions.com) | A free, step-by-step build of a Rust roguelike on the author's bracket-lib engine (originally called RLTK) with the Specs ECS. It progresses from entities and maps through combat, items and save/load, then a map-generation section built on chained builders with a visual test harness, then a data-driven game with JSON raw files and spawn tables. | The ticket backlog, the builder-chain generator pattern, snapshot history as test evidence, data-driven raws and spawn tables, and load-time sanity checks |

### Principles adopted

1. **The tracker is the control plane.** Work is dispatched from tickets, not from engineers juggling agent sessions. Symphony reports that people managed three to five interactive sessions comfortably before context switching hurt.
2. **Policy lives in the repo.** `WORKFLOW.md`, `AGENTS.md`, review rules and runbooks are versioned with the game, so changing how the factory works is a pull request.
3. **Fastest loop that can answer.** A lint error is caught in seconds inside the agent session; a balance regression is caught by an overnight match run. Nothing slow runs where something fast would do.
4. **Validation is independent.** Agents run local checks while they work, but the checks that gate merge run in infrastructure the agent does not control.
5. **Objectives over transitions.** Agents receive a goal, tools and context, and can open follow-up tickets themselves.
6. **The factory is a product too.** Friction the agents hit is filed, triaged and fixed by the factory, and its rules are tuned against replayed incidents.
7. **Measure outcomes, with guardrails.** Every speed metric is paired with a quality metric that must not get worse.

## Why a roguelike is an easier first target

A turn-based roguelike suits an agent factory better than an RTS because the world only changes when the player acts, so "tests pass" sits closer to "safe to ship". Procedural generation, balance and visual identity still need their own checks. This section is my own analysis, not drawn from the sources.

| Roguelike property | Consequence for the factory | Factory response |
| --- | --- | --- |
| Turn-based and single player: nothing happens between inputs. | A whole run is reproducible from a seed plus a list of inputs. No timing, threading or network bugs. | Golden replays become the main regression test. |
| Small simulation: a level is a grid with a few dozen entities. | A headless game plays a full run in a fraction of a second. | Autoplay bots run in CI on every PR and in bulk overnight. |
| Procedural generation: every run builds new levels. | A generator change can break only some seeds, so one passing test proves little. | Property tests across many seeds, plus galleries of generated maps for human review. |
| Most behaviour is content: items, monsters and spawn tables are data. | High volume of well-specified work with a checkable structure. | Data-driven raw files with load-time validation, so agents add content without touching the engine. |
| Fun and balance are judgments. | Bots can measure survivability, not enjoyment. | Humans own design intent and the final playtest; agents supply reports and recordings. |
| Visual and audio identity needs assets: glyphs, sprites, text and sound. | Assets are not code, can drift in style, and can carry licence risk. | An asset pipeline with specs, validators, provenance and a human gate. |

Scope for the first factory: single-player, turn-based play on desktop and in the browser. Networking, real-time simulation and lockstep determinism are deferred, but the habits built here (seeded runs, replays, headless simulation, data-driven content) are the ones an RTS factory needs.

## Designing the game to be factory-friendly

The tutorial teaches a working roguelike, but it is a teaching codebase. Agents work best in a repository built for them, so a few structural changes come first, and the tutorial's chapters become the starting backlog.

### The tutorial as a backlog

| Tutorial part | What it covers | How the factory uses it |
| --- | --- | --- |
| [Section 1, Hello Rust](https://bfnightly.bracketproductions.com/chapter_1.html) | Entities and components, walking a map, field of view, monsters, damage, UI, items and inventory, ranged scrolls, saving and loading, deeper levels, difficulty, equipment | The phase 1 backlog: one ticket per topic, with the chapter as the reference spec, translated into Bevy ECS components and systems |
| [Section 2, Stretch goals](https://bfnightly.bracketproductions.com/chapter_15.html) | Wall rendering with bitsets, bloodstains, particles, hunger clock, magic mapping, a REX Paint menu, traps | Polish tickets that run in parallel once a playable slice exists; the REX Paint menu is the first asset-format ticket |
| [Section 3, Generating maps](https://bfnightly.bracketproductions.com/chapter23-prefix.html) | A map test harness with snapshots, then BSP rooms, cellular automata, drunkard's walk, mazes, diffusion-limited aggregation, Voronoi, Wave Function Collapse, prefabs and vaults, combined through builder chaining | One independent ticket per builder, so they parallelise well; each is validated by property tests |
| [Section 4, Making a game](https://bfnightly.bracketproductions.com/chapter_43.html) | Design document, raw files, spawn tables, town, stats, XP, better AI, spatial indexing, vendors, effects, cursed items, spells, ranged combat, logging, systems dispatch | Content-at-scale work: items, mobs and spells become data tickets, and the design document becomes the spec that planner agents break down |

### Structural rules

1. **Headless core crate.** Components, systems, map and the turn loop live in a crate with no rendering dependency, so it builds quickly and runs identically in tests, bots and the browser. The tutorial drives its game from the render loop's tick function and a run-state enum, so this means separating a `step(world, input)` function from drawing. Bevy ECS works as a standalone crate, so the core can own a World and run a Schedule once per turn with no engine, window or renderer.
2. **One seeded RNG.** All randomness flows through a single generator created from a seed. The tutorial's [builder-chaining chapter](https://bfnightly.bracketproductions.com/chapter_36.html) already passes one generator into every builder so that a seed applies to world generation.
3. **Ordered iteration and ordered systems wherever state is affected.** Rust's default hash map order varies between runs. That chapter's Voronoi spawning step collects regions in a hash map and loops over it, so even with a fixed seed the spawns can differ from run to run. Use ordered maps or sorted keys in the core, and let a same-seed test catch regressions. Bevy adds two more sources of variation: systems run in parallel in an unspecified order unless ordered explicitly, and queries do not iterate entities in a stable order. The turn schedule therefore chains its systems explicitly (or runs single-threaded), systems that change state sort by a stable id component first, and CI turns on the schedule's ambiguity detection to flag conflicting systems with no defined order.
4. **Builder-chained map generation.** Keep the tutorial's design: one initial builder, then any number of meta builders, all sharing a build-data struct that records a snapshot history. Each builder does one thing, which is the right size for a ticket and a test. Replace the panics on missing prerequisites with errors, so tests can assert on them.
5. **Data-driven content with strict loading.** Items, mobs and props live in JSON raw files, and the engine spawns entities by composing components from them ([raws chapter](https://bfnightly.bracketproductions.com/chapter_45.html)). A spawn table gives each entry a weight and a depth range ([spawn tables chapter](https://bfnightly.bracketproductions.com/chapter_46.html)). The tutorial's loader only logs warnings for duplicate names and unknown spawn references and itself suggests a panic as the stricter option, so the factory turns both into hard CI errors.
6. **Versioned saves.** Saving uses serde JSON. Add a format version and a save-and-load round-trip test, so any change to the save format is deliberate.
7. **Content passed in, not global.** The tutorial keeps the loaded raws in a global behind a mutex. Passing the content in as a resource lets tests run against small custom content sets.

The tutorial dates from 2019 and uses the bracket-lib engine with the Specs ECS. This blueprint uses Bevy ECS instead, so the tutorial supplies design patterns and a feature backlog rather than code to copy, and agents translate each chapter's components and systems into Bevy equivalents. Bevy ECS can be used as a standalone crate without the full engine. Phase 0 confirms the current release (the documentation pages checked showed 0.19.1 and 0.20.0), pins it, and chooses the renderer. The rules above hold on any stack. The tutorial's site states that its code is MIT-licensed, which should be confirmed before any code is copied into the repo.

### Repository layout

```text
/crates/core      headless game: components, systems, turn loop, RNG
/crates/mapgen    initial and meta builders, snapshots
/crates/content   raws loader and validator
/crates/render    terminal or sprite renderer, headless frame dump
/crates/autoplay  bots, scenario runner, reports
/crates/assets    asset tools: generators, validators, atlas packer
/data/raws        items, mobs, props, spawn tables (JSON)
/data/assets      specs, generated files, provenance records
/factory          WORKFLOW.md, AGENTS.md, review rules, skills, runbooks
```

### Browser target

Yes, use WebAssembly. Browsers run WebAssembly, and Bevy builds for the `wasm32-unknown-unknown` target; there is no other route for Rust in a browser. Bevy's own website builds its examples this way, using `wasm-bindgen` and `wasm-opt`, with feature flags for WebGL2 and WebGPU. The graphics layer underneath, wgpu, targets WebGPU where available and falls back to WebGL2, which lacks some features that a 2D sprite game rarely needs. Start with WebGL2 and add WebGPU later.

Consequences for the factory:

- **Execution is single-threaded by default on the web.** That suits a turn-based core with an explicitly ordered, single-threaded schedule, and the core should never depend on threads.
- **Assets arrive over HTTP, not from disk.** Load the tile atlas and manifest by fetch or embed them, and keep them small. The tutorial met the same constraint and embedded its resources.
- **Bundle size is a tracked metric.** Release builds run through `wasm-opt` and are served compressed, and CI enforces a size budget.
- **Every PR builds the wasm target, and every merge to main publishes a preview build.** Human playtesting happens in the browser. A headless-browser smoke test (the page loads and a first frame renders) can follow later.
- **The headless core stays free of browser-only code,** so its tests run natively and fast. A native desktop build remains useful for development.

## The factory: intake, orchestration and landing

The factory follows Symphony's model: an orchestrator watches the ticket board, and for every eligible ticket it guarantees an agent is running in an isolated workspace until the ticket reaches a handoff state. Humans act at three points only: writing specs, reviewing evidence on risky changes, and judging how the game plays.

### Ticket types

| Ticket type | Example | What proves it is done | Human gate |
| --- | --- | --- | --- |
| Engine feature | A hunger clock or trap system, with the tutorial chapter as reference | Unit tests, a golden replay that exercises it, an autoplay smoke run, a screenshot of the feature in a headless frame | Designer reviews the spec up front and the screenshot at the end |
| Map builder | A cellular automata cave builder | Property tests across many seeds, a gallery of generated maps, generation time within budget | Designer chooses which builders enter the rotation |
| Content entry | A new monster with a depth range, added as a raws entry | Raws validation, autoplay statistics, its assets registered | Green lane when stats stay within designer-set bounds |
| Balance change | Adjust spawn weights or monster stats | Before and after autoplay report: death-depth distribution, kills, item use | Designer approves the report |
| Bug | A failing seed plus an input script | The replay becomes a failing test that passes after the fix | None when all gates are green and risk is low |
| Asset | Sprites and a description for a new monster | Asset validators and a contact sheet of candidates | Art reviewer approves |
| Factory paper cut | A slow or confusing tool, filed by an agent | The captured case replays correctly | Factory team |

### Lifecycle

Tickets move through states that double as the agent's state machine: **Backlog**, **Spec Ready**, **In Progress**, **Validating**, **Human Review**, **Merging**, **Done**. The orchestrator only dispatches tickets in active states whose blockers are finished. Large features start as a planning ticket whose output is a tree of child tickets with dependencies, so independent pieces run in parallel and a dependent piece waits, the pattern OpenAI describes for its React and Vite migration.

### The workflow contract

A single `WORKFLOW.md` in the repo defines how the factory runs. Following the Symphony spec, it holds typed settings plus the prompt template every agent receives:

- **Dispatch settings:** active and terminal ticket states, polling interval, maximum concurrent agents globally and per state, retry backoff, and a stall timeout that kills silent agents.
- **Workspace hooks:** commands that run when a workspace is created (check out the repo, restore the Cargo cache, build the workspace) and before each run.
- **Prompt template:** the ticket fields, the definition of done for that ticket type, the commands for local validation, and what to attach at handoff.
- **Handoff rules:** when to move a ticket to Human Review, what evidence is mandatory (replay file, screenshots or a short capture, autoplay report, state hash), and when to file follow-up tickets.
- **Safety posture:** which tools and credentials agents hold, and which paths (the save format, RNG handling, dependencies and build configuration) always require a human reviewer.

Because the file is versioned and reloaded without restart, tuning the factory is itself a reviewed change. The Symphony spec is language-agnostic, and OpenAI suggests pointing a coding agent at it to build a local implementation. The reference implementation targets Linear as the tracker, so another tracker would need its own adapter. OpenAI also says it does not plan to maintain Symphony as a standalone product, so plan to own the orchestrator.

## Validation stack

Validation is where a game factory differs from a web one: a generator or content change can pass every unit test and still break some seeds, so this is where to build first. It follows Uber's rule that every check runs in the fastest loop that can answer it, and CircleCI's split between fast inner-loop checks and independent outer-loop checks. Agents run the inner loop on their own; every loop from the PR onward runs in infrastructure the agent does not control.

| Loop | Checks | Speed | Where a failure goes |
| --- | --- | --- | --- |
| 1. Inner (in the agent session, before push) | `cargo fmt --check`; `cargo clippy` with warnings as errors; build of the core crate; unit tests for the touched crate; raws validation (schema, duplicate names, unresolved spawn references); generate a few seeds and check level invariants | Seconds to a few minutes | Fixed in place by the agent, with an auto-fix pass for formatting and lint |
| 2. PR (CI after push) | Full workspace tests; schedule ambiguity check (every pair of conflicting systems has an explicit order); seed properties for every builder chain across many seeds (start and exit reachable, no spawns on walls, level connected after culling); same-seed determinism (same seed twice gives an identical map and spawn list, on every operating system); golden replays (a seed plus input script reproduces the recorded state hash); save round trip (save at turn N, load, continue, same final hash); autoplay smoke run (bots play a batch of seeds to a target depth with no panic and no softlock); WASM target build; dependency and licence audit; asset validators | Minutes | Self-healing CI: a fixer agent works from a runbook per failure type, and may not delete tests or overwrite commits |
| 3. Review (AI review) | Severity-ranked comments on changed lines against repo-owned rules: no system time, thread-local RNG or unordered iteration or unsorted entity queries in the core; all randomness through the seeded generator; no `unsafe`; no edits to gate configuration | Minutes | Author agent addresses findings; high severity blocks |
| 4. Approval (risk gate) | Green lane: raws values inside designer-set bounds, text, docs and tooling. Human-only: core crate, RNG handling, save format, dependencies, AI-generated assets | Minutes for the green lane | Human reviewer, with the evidence packet attached |
| 5. Merge (queue and main) | Batched full checks on main; traffic shaping at peak; automatic revert or repair when main goes red | Minutes to hours | Auto-fix or revert, then a ticket |
| 6. Nightly (slow) | Thousands of autoplay seeds across difficulty tiers; death-depth and win-rate statistics; generation failure rate and timing per builder; input fuzzing; contact sheets of generated maps per builder | Hours | New tickets filed automatically; trends reviewed by the designer |

### Rules that make the stack trustworthy

- **Independence.** The checks that gate a merge never run only inside the agent's environment. The agent may run them early, but CI is the authority, as CircleCI argues.
- **Failures an agent can act on.** CI returns structured reports: the failing seed, the builder chain used, the turn where two runs diverged, and a state diff. Because a seed plus an input script reproduces any run, the report doubles as the repro.
- **Pull cheap checks forward.** Uber saw fewer CI runs per PR and a lower CI failure rate after moving fast, likely-to-fail checks into the agent's own session. The same applies to formatting, lint, raws validation and single-seed invariants.
- **Golden replays are curated.** Each fixed bug adds its seed and input script to the suite. A change that deliberately alters behaviour regenerates the affected replays in the same PR, so the diff shows exactly what changed.
- **Sample seeds, do not exhaust them.** PR runs use a fixed seed set plus a rotating random sample whose seeds are printed on failure. Nightly runs go wide. This keeps CI time in check as agent volume grows.
- **No weakening the gates.** Agents may not edit gate configuration, seed sets or golden hashes without a human approver, and the review rules flag any such change as high severity.

## Agent roles and harness

Uber describes moving from many separate single-purpose agents to one factory agent with shared tooling, and OpenAI found that rigid roles box in capable models. The blueprint therefore uses one general builder agent plus a few narrow specialists where independence or cost control matters.

| Role | Job | Key tools | Output |
| --- | --- | --- | --- |
| Planner | Turns an approved design spec or tutorial chapter into a tree of child tickets with blockers | Tracker, codebase search, design doc | Ticket DAG for human approval |
| Builder | Owns one ticket end to end: implement, run the inner loop, open the PR, respond to review and CI | Shell with Cargo, replay runner, headless frame dump, autoplay runner | PR plus evidence packet |
| Fixer | Repairs red CI from a runbook per failure type (flaky test, lint, merge conflict, determinism break, failing seed) | CI logs, seed and replay reproduction tool | Fix pushed to the same PR |
| Reviewer | Reviews changed lines against repo rules and team skills | Read, grep, code search, submit findings; no shell, no write access | Ranked findings |
| Analyst | Runs autoplay batches and writes balance, performance and map-quality reports | Autoplay runner, stats scripts, map gallery | Report attached to the ticket |
| Asset agent | Turns an asset spec into candidates, runs the validators and builds a contact sheet | Generator commands, validators, atlas packer | Candidate set and contact sheet, ready for human review |
| Maintainer | Scheduled cleanup, dependency updates, golden-replay hygiene | Same as Builder | Small PRs on a schedule |
| Triage | Groups agent-filed paper cuts into tickets with evidence | Tracker, run logs | Prioritised factory tickets |

The reviewer's restricted toolset follows Uber's review harness, which gives its agent read and search tools only, a fixed time budget, and one output format. That keeps review cheap and prevents the reviewer from fixing what it is supposed to judge.

### What every agent gets

- **An instructions file** (`AGENTS.md`) describing the crate layout, the determinism rules, and the commands to test, replay a seed and run autoplay.
- **Skills** for repeated procedures: add a raws entry, add a map builder to a chain, add a component and system, run an autoplay batch, regenerate golden replays, generate and validate an asset, read a CI failure, write an evidence packet.
- **A way to see the game.** Headless frame dumps render any turn to an image or text grid, and the tutorial's map snapshot history can be played back as frames, so an agent can look at what a generator produced. OpenAI gave its agents end-to-end tests and browser driving; this is the roguelike equivalent.
- **Narrow credentials.** Tracker, CI and asset-generator access goes through tools the orchestrator exposes, so agents never hold raw tokens, which is how Symphony handles its Linear access.
- **Budgets.** A token and compute budget per ticket, a cap on generation calls per asset ticket, a circuit breaker for runaway sessions, and model choice per task type, ideally informed by a private benchmark built from the project's own merged work, as Uber does with UberBench.
- **Observability.** Every run logs ticket id, session id, tokens, wall time and outcome, so cost and stalls are visible per ticket and per ticket type.

### Pacing the fleet

CircleCI and Uber both show that agent volume overwhelms CI, review and merge capacity before it overwhelms coding capacity. Start with a low concurrency cap, watch CI queue time and review wait, and raise the cap only while those stay flat.

## Model routing

Use a mid-tier model by default and escalate by ticket type, because the validation stack judges the output and the expensive model is only needed where a mistake is costly to find later. This table is a starting hypothesis based on the model tiers and the work involved; it has not been benchmarked on this project.

| Work | Start with | Escalate to | Why |
| --- | --- | --- | --- |
| Content, map builders, spawn tables, asset generators | Claude Sonnet 5.5 | Opus 5.5 after two failed attempts | Well-specified code inside a strong test harness |
| Fixing compile, clippy and test failures | Sonnet 5.5 | Opus 5.5 | The failure output tells the agent what to do |
| Game core: schedule order, `StableId`, RNG forking | Opus 5.5 | Fable 5.2 for design review only | A determinism bug silently breaks every golden replay |
| Orchestrator: polling, backoff, stall detection, workspaces | Opus 5.5 | Fable 5.2 for design review only | Concurrent, long-running code is expensive to debug later |
| Review agent | Opus 5.5 | none | It has to spot what the tests do not cover |
| Triage, log summaries, evidence-packet checks, PR template checks | Haiku 5.5 | Sonnet 5.5 | High volume, shallow reasoning |

Fable 5.2 is the top tier. On Max and Ultra plans it has its own weekly limit ([usage limits](https://support.claude.com/en/articles/11145838)), so reserve it for one-off architecture reviews, not routine tickets.

Put the choice in `WORKFLOW.md` per ticket type or label, for example `model: sonnet` by default and `model: opus` for tickets labeled `core` or `orchestrator`, plus an escalation rule of one step up after two failed attempts. The agent runner interface takes the model as a parameter, so a Codex runner can be compared on identical tickets. Tune the table with the factory's own metrics: pass rate and cost per merged ticket for each model and ticket type.

## Factory control plane

The control plane is the orchestrator from the Symphony model: it watches the ticket board and keeps an agent running in its own workspace for every eligible ticket. My recommendation is to build it in Rust, as a separate binary crate in the same Cargo workspace (for example `factory/orchestrator`), implementing the Symphony spec.

**Why Rust.** The whole repository already uses one toolchain, one CI setup and one set of conventions, and the agents are already working in Rust. The orchestrator can call the replay runner, autoplay harness and asset validators as library code instead of shelling out. The job itself is I/O-bound (poll a tracker, start and supervise agent processes, enforce timeouts), so a plain async runtime is plenty and raw speed does not matter.

**The honest trade-off.** Symphony's reference implementation uses Elixir because it has strong supervision primitives, whereas in Rust you write the retry, backoff and stall handling yourself. A scripting language would be quicker to change. The language is also cheap to switch: OpenAI reports that a coding agent implemented the spec in several languages from the spec alone. Pick the language you will be happy to maintain, and Rust is a sound default here.

**What it must do**, following the spec:

- Poll the tracker on a fixed cadence and dispatch eligible tickets with bounded concurrency, skipping tickets whose blockers are unfinished.
- Give each ticket its own workspace (a clone or worktree), prepared by hooks, and run the agent only inside it.
- Retry failures with exponential backoff and kill agents that go silent past a stall timeout.
- Reconcile every tick, stopping runs whose tickets have become terminal.
- Reload `WORKFLOW.md` without a restart, and recover after a restart from the tracker alone, with no database.

**Tracker.** For a GitHub-hosted repo, GitHub Issues with labels as ticket states is the simplest start. The spec's tracker client needs three operations (fetch candidate tickets, fetch tickets by state, fetch states by id), so an adapter is small. Linear, the reference target, is the alternative.

**Agent runner.** Treat it as an interface and implement it for whichever coding agent you use in headless mode. Symphony's reference talks to the Codex app server over standard input and output; check your agent's headless or SDK mode for the equivalent.

**When to build it.** Not first. The getting-started section below runs the loop by hand until the pain is clear, then builds the orchestrator by handing the spec to a coding agent, and uses it to build itself, as OpenAI did.

## Asset generation pipeline

None of the factory sources covers art, so this pipeline applies their pattern to game assets: a spec goes in, independent validation runs, a human gates what is risky, and provenance is recorded. It is model-agnostic. Any generator, whether procedural code or a generative model, sits behind a command that the asset agent calls. The first version uses procedural generators written in Rust, and a generative model can be added later behind the same commands.

&#91;embedded content: asset pipeline · 7 steps, 2 loops\]

A failed validator sends the candidate back to generation with its report, and a reviewer can send the whole ticket back to its spec.

### Principles

1. **An asset is a spec, a file and a provenance record.** The spec (id, kind, size, palette, style references, tags) is committed with the ticket. The provenance record stores the generator and version, the seed or prompt, the date and the licence terms, so every file in the game can be traced.
2. **The style guide is code.** The palette, tile size, outline and lighting rules, naming conventions and reference sheets live in the repo, where validators and agents both read them. Style drift is the main failure mode of generated art, so it gets machine checks first and a human check second.
3. **Prefer reproducible generators.** Procedural generators written in Rust (palette-constrained sprite builders, noise textures, Wave Function Collapse tiles, the tutorial's builders for prefab layouts) are deterministic and can be regenerated. Output from a generative model is not reproducible, so the committed file is the source of truth and the prompt is only metadata.
4. **Generate several, rank by checks, then ask a person.** The asset agent produces a small batch of candidates, validators drop the failures, an automated score ranks the rest, and a contact sheet goes to a reviewer. Candidates per ticket are capped.
5. **Test assets in the game, not on a blank canvas.** Every candidate is rendered at native size on the game's floor and wall tiles, because a sprite that looks fine alone can vanish against its background.

### Asset kinds

| Asset | How it is generated | Automated checks | Human gate |
| --- | --- | --- | --- |
| Raws entries (items, mobs, props, spawn rows) | The builder agent writes JSON from a spec, following the raws schema | Schema, duplicate names, unresolved references, stat bounds, spawn-table depth ranges | Green lane inside designer-set bounds |
| Text (names, descriptions, flavour, log lines) | An LLM drafts against a tone guide and glossary | Length limits, banned terms, glossary and naming rules, near-duplicate detection, no unresolved placeholders | Sampled review; the first batches are reviewed in full |
| Prefab maps and vaults (ASCII or REX Paint files) | The agent writes layouts as text grids in the tutorial's prefab formats, or a procedural builder makes them | Parses against the glyph legend, connected, entry and exit present, fits its size, spawn glyphs resolve to raws entries | Designer reviews a gallery |
| Glyph and sprite art (tiles, monsters, items, icons) | Procedural sprite generators in Rust (palette-constrained shapes, noise, mirrored symmetry) that write straight to the tile size and palette | Dimensions, allowed palette, transparency, no stray pixels, contrast against floor and wall, near-duplicate check against existing sprites, atlas packing | Art reviewer approves the contact sheet |
| UI frames, fonts and menus (including REX Paint screens) | Hand-authored or generated, then validated | Dimensions, palette, glyph coverage, a headless screenshot of the screen | Art reviewer |
| Audio (effects and music) | Procedural synthesis in Rust, then normalisation | Format, duration limit, loudness, clipping, trimmed silence, file size | A person listens |

The tutorial already treats appearance as data: each raws entry carries a glyph with foreground and background colours, and prefab maps and menus use REX Paint files. Because the game uses sprite tiles from the start, each raws entry's renderable references a tile id from the generated atlas instead of a glyph, so content definitions stay unchanged when the tiles are regenerated or restyled.

### Provenance, licensing and storage

- **Record every origin.** Each file carries its generator, version, seed or prompt, date and licence terms. Files made by a generative model are flagged as such.
- **Settle the policy early.** The legal status of generated assets, and the terms of each model and storefront, vary and change. Decide the policy with proper advice before shipping, and let the provenance records make it enforceable.
- **Build step.** Assets are packed into an atlas and Rust constants are generated from the manifest. The tutorial embeds its resources in the executable because the web build cannot easily read files, and reads from disk when it can; the same approach suits assets.
- **Storage.** Small images stay in the repository. Whether audio needs large-file storage is an open question.

## Self-improving loops

Uber's closing argument is that the factory is a product with its own loops. Four of its mechanisms carry over directly, and they should arrive after the core pipeline is stable.

| Loop | How it works in this factory | Source pattern |
| --- | --- | --- |
| Paper cuts | Agents log friction they hit (a slow build, a misleading error, a tool that truncates output) through a skill. A triage agent groups reports into tickets with evidence and an expected result; the fix is verified by replaying the captured case. Review the fix for the general rule, because agents tend to overfit to the one case. | Uber's paper-cut loop, which captures around 200 reports a week |
| Rules from escaped bugs | Every bug found late (nightly run, playtest, live game) becomes a candidate review rule or lint. A generator agent drafts a small rule edit, an adversary agent tries to weaken it without seeing the incident, and the rule must catch the original offending change when replayed. A person merges the result. | Uber's self-updating review rules, currently in beta there |
| Private benchmark | Mine the project's own merged tickets, rewrite each as a goal without leaking the fix, hide the tests, pin the environment and block git history. Use it to pick the best-value model per ticket type and to check that a change to skills, prompts or rules does not make the factory worse. | Uber's internal benchmark, UberBench |
| Incident to golden replay | Each fixed crash, softlock or gameplay bug adds its seed and input script to the regression suite, so the same failure cannot return unnoticed. | Extension of the PR loop for this domain |

Gate every one of these behind human merge approval at first. The factory's own rules, skills and runbooks are code in the repo, and changes to them go through the same validation and review as game code.

## Metrics and guardrails

Uber pairs each stage's success metric with a guardrail that must not get worse, so a speed gain only counts if quality holds. The same pairing applies here. Baselines are measured during phase 1 and targets are set from them, since this blueprint has no data to justify numbers yet.

| Stage | Success metric | Guardrail |
| --- | --- | --- |
| Plan | Time from approved spec to ticket tree | Share of built features the designer rejects or reworks |
| Build | Landed agent PRs per week, by ticket type | Revert rate; determinism or save-compatibility failures that reach main |
| Verify | Time from PR open to green CI | Flaky-test rate; share of PRs that skip standard checks |
| Review | Share of AI review findings addressed | Defects found later that a review rule should have caught |
| Land | Time from green to merged | Minutes main spends red; rollbacks |
| Game quality | Autoplay balance reports approved on first pass | Softlock and exploit tickets per release; defects found in playtests |
| Cost | Cost per landed ticket, by type | Budget breaches; circuit-breaker trips |
| End to end | Time from design spec to a playable build | Human review wait time, which becomes the constraint if left unwatched |
| Assets | Share of generated assets accepted on first human review | Provenance or licence gaps; style problems found after import |

Uber reports that cycle time beyond the build step is still unsolved even at its scale, so track the end-to-end row from the start and treat human review latency as a first-class bottleneck.

## Phased roadmap

&#91;embedded content: roadmap · 5 phases, 4 gates\]

Phases are not dated. Each gate is an exit criterion, and the next phase starts only when it is met, which keeps validation capacity ahead of agent volume.

## Getting started: the game and the factory together

The game is the factory's first customer. Build the game's walking skeleton by hand first, and let the factory grow in thin layers around it as each pain shows up. Do not build the orchestrator first. Keep the factory game-agnostic: everything for it lives in `/factory`, and game-specific rules live in the game's own files, so the factory can move to its own repo when a second game (the RTS) starts.

1. **Repo and skeleton, by hand.** Create the Cargo workspace with `core`, `render` and `assets`. In `core`, add a Bevy ECS World and Schedule, a seeded RNG resource, a map resource, a player entity and a `step(world, input)` function. *Exit check:* a test moves the player and compares a state hash.
2. **Determinism gate.** Add a same-seed test (two runs, identical map and hash) and a golden replay (seed plus input script, stored hash). *Exit check:* both pass locally and in CI.
3. **CI.** Run `cargo fmt --check`, clippy with warnings as errors, the tests, and a `wasm32-unknown-unknown` build. *Exit check:* a red PR cannot merge.
4. **First pixels in the browser.** The `render` crate draws the map as sprite tiles through Bevy's renderer. Build with `wasm-bindgen` and `wasm-opt`, and publish each main build to a preview URL. *Exit check:* you can walk a player around in a browser.
5. **Procedural tile generator, version 0.** A Rust tool reads a palette file and writes a tile atlas plus a manifest: floor, wall, player and one monster as simple shapes. Validators check tile size, palette and atlas packing. *Exit check:* regenerating gives identical bytes, and the game uses the atlas.
6. **Factory, version 0, run by hand.** Write `AGENTS.md`, a ticket template, a draft `WORKFLOW.md` and an evidence-packet template. File the first tickets in the tracker (field of view, monsters, combat), start one agent session per ticket yourself, and review each PR. *Exit check:* three tickets land through the full path.
7. **Log the friction.** Whenever you babysit something (restarting an agent, reading a CI log, copying a command), file a paper-cut ticket. These become the orchestrator's requirements.
8. **Control plane, version 1.** Build the orchestrator when you spend more time starting and checking on agents than reviewing their work; the Symphony authors saw that point at around three to five interactive sessions. Give the spec to a coding agent, and move the manual steps into `WORKFLOW.md`. *Exit check:* a ticket moved to Todo gets worked and reaches Human Review with nobody starting it.
9. **Continue the roadmap.** Run map builders as parallel tickets, add raws and spawn tables, autoplay bots, and the asset pipeline's validators and contact sheets.

Give agents work that a test can judge before work only a person can judge: generators, content entries and bugs with replays first, look and feel later.

## Risks and open questions

| Risk | Why it matters | Mitigation |
| --- | --- | --- |
| Porting the tutorial to Bevy ECS | The tutorial dates from 2019 and uses Specs and bracket-lib, so its code cannot be reused directly, and Bevy's APIs change between releases | Treat the tutorial as patterns, pin the Bevy version, and upgrade through a ticket with the full suite as the safety net |
| Teaching code is not production code | The tutorial mixes rendering with game logic, relies on a global content store, panics on missing prerequisites and iterates hash maps in generation | The structural rules above, applied in phase 0 before agents multiply the pattern |
| Agents copy the tutorial's flaws | The tutorial is a natural template, so agents may reproduce its shortcuts | Review rules for determinism and ordered iteration; specs that go beyond the tutorial |
| Style drift in generated assets | Sprites from different batches or models can look unrelated | Style guide as code, palette enforcement, in-game contact sheets, a human gate on every generated image |
| Legal and platform status of generated assets | Terms differ by model and storefront and change over time | Provenance records on every file, an explicit policy decided with advice before release |
| Bots do not measure fun | Autoplay shows survivability and balance, not enjoyment | A designer owns intent and playtests every release candidate |
| CI cost as seeds multiply | Many seeds per PR slow the merge loop | Fixed seed set plus a small rotating sample on PRs, wide runs overnight |
| Nondeterminism from parallel systems | Bevy runs systems in parallel with no defined order unless told otherwise, and query iteration order is unstable, so same-seed runs can diverge | Explicit system ordering, sorted queries, ambiguity detection in CI and the same-seed and golden-replay gates |

### Open questions

- Should the browser build use WebGL2 only at first, or also offer WebGPU where available?
- Which tile size and palette define the style guide (for example 16 by 16 pixels)?
- When, if ever, should a generative image or audio model be added behind the same asset commands?
- Which tracker: GitHub Issues for simplicity, or Linear, which Symphony's reference implementation targets?
- The browser is the shipping target; should a native desktop build also ship? The tutorial covers a [web build](https://bfnightly.bracketproductions.com/webbuild.html) that constrains how assets and content files are loaded.

## Sources

Pages opened for this blueprint:

- [The Infinite Improbability of Factory Engineering at Uber](https://eng.uber.com/slides/portcon/deck.html), PortCon, November 2026
- [An open-source spec for Codex orchestration: Symphony](https://openai.com/index/open-source-codex-orchestration-symphony/), OpenAI, April 27, 2026
- [What is a software factory?](https://circleci.com/blog/software-factory/), CircleCI, September 18, 2026
- [Roguelike Tutorial - In Rust: introduction and table of contents](https://bfnightly.bracketproductions.com/), Herbert Wolverson
- [Map Building Test Harness](https://bfnightly.bracketproductions.com/chapter_24.html), tutorial chapter 4.2
- [Layering/Builder Chaining](https://bfnightly.bracketproductions.com/chapter_36.html), tutorial chapter 4.14; read up to its randomisation step, not the closing section
- [Raw Files, Data-Driven Design](https://bfnightly.bracketproductions.com/chapter_45.html), tutorial chapter 5.2
- [Data-Driven Spawn Tables](https://bfnightly.bracketproductions.com/chapter_46.html), tutorial chapter 5.3

Bevy pages consulted for the ECS decision:

- [bevy\_ecs crate documentation](https://docs.rs/crate/bevy_ecs/latest), which describes standalone use
- [Bevy ECS README](https://github.com/bevyengine/bevy/blob/main/crates/bevy_ecs/README.md)
- [Bevy example on nondeterministic system order](https://docs.rs/crate/bevy/latest/source/examples/ecs/nondeterministic_system_order.rs), which states that systems run in parallel in an unspecified order unless ordered
- [bevy\_rand documentation](https://docs.rs/crate/bevy_rand/0.4.0), which notes that query iteration is unstable and that Bevy has other sources of nondeterminism

Pages consulted for the browser target:

- [Bevy website workflow that builds the examples for the web](https://www.github.com/bevyengine/bevy-website/blob/9d81c9d1e8bbe74c0233a4ede33ca79c29dd5c32/.github/workflows/build-wasm-examples.yml), which shows the `wasm32-unknown-unknown`, `wasm-bindgen`, `wasm-opt` and WebGL2 and WebGPU steps
- [wgpu documentation on running on the web](https://docs.rs/crate/wgpu/31.0.1/source/src/documentation/platforms/web.rs), which states that WebGPU is used where available with WebGL2 as the fallback
- [bevy\_pipelines\_ready](https://github.com/rparrett/bevy_pipelines_ready), which notes that execution on the web is single-threaded

Tutorial chapters not listed above are described from the table of contents only. The roguelike analysis, asset pipeline and roadmap are my own proposals built on these sources.
