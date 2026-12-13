# Evidence packet (copy into the PR description)

**Ticket:** #
**Model and attempt:** (from the prompt)

## What changed
One or two sentences.

## Acceptance criteria
| Criterion (from the ticket) | How it was checked | Result |
| --- | --- | --- |
| | command or test name | pass / fail |

## Commands run
```
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test
```
Paste the last line of each.

## Behaviour changes
- Golden replays changed? yes / no. If yes, which seeds and why.
- Generated assets changed? yes / no. If yes, which sprites (see `pixel_hash` in the manifest diff).

## Not done / follow-ups
Tickets filed for anything noticed but left out.
