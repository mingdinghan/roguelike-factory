---
# Policy for the factory. The orchestrator reads this file; changes to it go through review like code.
tracker:
  kind: github_issues
  repo: OWNER/REPO            # fill in
  active_states: [spec-ready, in-progress]
  terminal_states: [done, wontfix]

polling:
  interval_ms: 30000

agent:
  max_concurrent: 3
  max_attempts: 4
  stall_timeout_ms: 600000    # no output for 10 minutes counts as stalled
  retry_base_ms: 30000
  retry_cap_ms: 1800000
  default_model: sonnet
  # Cheapest to strongest. After `escalate_after` failed attempts a ticket moves one step up.
  model_ladder: [haiku, sonnet, opus]
  escalate_after: 2
  # First matching label wins.
  model_by_label:
    triage: haiku
    core: opus
    orchestrator: opus
    review: opus

green_lane:
  # Changes touching only these paths may merge after CI without human review.
  paths: ["data/raws/**", "assets/generated/**", "docs/**"]
---
You are working on ticket {{ticket.id}}: {{ticket.title}}.

Read AGENTS.md first. Work only inside this workspace. The ticket lists acceptance criteria; the change is
done when every one is checked by a test or a command and the evidence packet is filled in.

Rules that always apply:
- Run `cargo fmt`, `cargo clippy --workspace --all-targets` and `cargo test` before asking for review.
- Do not edit golden replays or generated assets by hand. If behaviour must change, say so in the evidence packet.
- Do not widen the ticket. File a new ticket for anything else you notice.

Attempt {{attempt}}. Model: {{model}}.
