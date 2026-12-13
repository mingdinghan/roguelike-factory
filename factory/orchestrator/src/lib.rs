//! Control-plane logic, following the shape of OpenAI's Symphony spec:
//! the tracker is the source of truth, each ticket gets one agent in its own workspace,
//! `WORKFLOW.md` is policy, blocked tickets wait, failures retry with backoff, silent agents are killed.
//!
//! This crate is deliberately pure. Time comes in as an argument, the tracker and agent runner are
//! traits, and [`plan`] returns a list of actions instead of performing them. That makes every
//! scheduling decision a unit test, and it keeps the first version small enough to review.

pub mod workflow;

use std::collections::BTreeMap;
use workflow::AgentConfig;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ticket {
    pub id: String,
    pub title: String,
    pub state: String,
    pub labels: Vec<String>,
    /// Ids of tickets that must reach a terminal state first.
    pub blocked_by: Vec<String>,
}

/// Everything the planner knows about one ticket it has already started.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunState {
    pub attempt: u32,
    pub last_activity_ms: u64,
}

/// A ticket waiting to be retried.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RetryState {
    pub attempt: u32,
    pub not_before_ms: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub running: BTreeMap<String, RunState>,
    pub retrying: BTreeMap<String, RetryState>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Start {
        ticket_id: String,
        attempt: u32,
        model: String,
    },
    Kill {
        ticket_id: String,
        reason: String,
    },
    GiveUp {
        ticket_id: String,
        attempts: u32,
    },
}

/// Which model should run this ticket on this attempt (1-based).
///
/// The first matching label picks a starting model; each `escalate_after` failed attempts then
/// moves it one step up the ladder, stopping at the top.
pub fn model_for(cfg: &AgentConfig, ticket: &Ticket, attempt: u32) -> String {
    let base = ticket
        .labels
        .iter()
        .find_map(|l| cfg.model_by_label.get(l))
        .unwrap_or(&cfg.default_model);
    let Some(start) = cfg.model_ladder.iter().position(|m| m == base) else {
        return base.clone();
    };
    let failed = attempt.saturating_sub(1);
    let steps = failed.checked_div(cfg.escalate_after).unwrap_or(0) as usize;
    let idx = (start + steps).min(cfg.model_ladder.len() - 1);
    cfg.model_ladder[idx].clone()
}

/// Exponential backoff with a cap. `failures` is how many attempts have failed so far (>= 1).
pub fn backoff_ms(cfg: &AgentConfig, failures: u32) -> u64 {
    let shift = failures.saturating_sub(1).min(20);
    cfg.retry_base_ms
        .saturating_mul(1u64 << shift)
        .min(cfg.retry_cap_ms)
}

fn is_terminal(terminal: &[String], state: &str) -> bool {
    terminal.iter().any(|s| s == state)
}

/// Decide what to do now. Pure: same inputs, same actions, in a stable order.
pub fn plan(
    cfg: &workflow::Workflow,
    tickets: &[Ticket],
    snapshot: &Snapshot,
    now_ms: u64,
) -> Vec<Action> {
    let agent = &cfg.agent;
    let terminal = &cfg.tracker.terminal_states;
    let mut actions = Vec::new();

    // 1. Kill stalled agents.
    for (id, run) in &snapshot.running {
        if now_ms.saturating_sub(run.last_activity_ms) >= agent.stall_timeout_ms {
            actions.push(Action::Kill {
                ticket_id: id.clone(),
                reason: "stalled".into(),
            });
        }
    }

    // 2. Start eligible tickets, lowest id first, until the concurrency cap is reached.
    let mut slots = (agent.max_concurrent as usize).saturating_sub(snapshot.running.len());
    let mut candidates: Vec<&Ticket> = tickets
        .iter()
        .filter(|t| cfg.tracker.active_states.contains(&t.state))
        .filter(|t| !snapshot.running.contains_key(&t.id))
        .collect();
    candidates.sort_by(|a, b| a.id.cmp(&b.id));

    for t in candidates {
        let blocked = t.blocked_by.iter().any(|b| {
            tickets
                .iter()
                .find(|o| &o.id == b)
                .is_none_or(|o| !is_terminal(terminal, &o.state))
        });
        if blocked {
            continue;
        }
        let attempt = match snapshot.retrying.get(&t.id) {
            Some(r) if now_ms < r.not_before_ms => continue,
            Some(r) => r.attempt + 1,
            None => 1,
        };
        if attempt > agent.max_attempts {
            actions.push(Action::GiveUp {
                ticket_id: t.id.clone(),
                attempts: attempt - 1,
            });
            continue;
        }
        if slots == 0 {
            break;
        }
        slots -= 1;
        actions.push(Action::Start {
            ticket_id: t.id.clone(),
            attempt,
            model: model_for(agent, t, attempt),
        });
    }
    actions
}

/// Where tickets come from. The first implementation is GitHub Issues; any tracker can implement this.
pub trait Tracker {
    fn fetch_candidates(&self) -> Result<Vec<Ticket>, String>;
}

/// Runs one agent session in an isolated workspace. A Claude runner and a Codex runner both implement this.
pub trait AgentRunner {
    fn start(&mut self, ticket: &Ticket, model: &str, prompt: &str) -> Result<(), String>;
    fn kill(&mut self, ticket_id: &str) -> Result<(), String>;
}

#[cfg(test)]
mod tests {
    use super::*;
    use workflow::Workflow;

    const WORKFLOW: &str = include_str!("../../WORKFLOW.md");

    fn cfg() -> Workflow {
        Workflow::parse(WORKFLOW).expect("shipped WORKFLOW.md parses")
    }

    fn ticket(id: &str, state: &str, labels: &[&str], blocked_by: &[&str]) -> Ticket {
        Ticket {
            id: id.into(),
            title: format!("ticket {id}"),
            state: state.into(),
            labels: labels.iter().map(|s| s.to_string()).collect(),
            blocked_by: blocked_by.iter().map(|s| s.to_string()).collect(),
        }
    }

    #[test]
    fn model_follows_label_then_default() {
        let c = cfg();
        assert_eq!(
            model_for(&c.agent, &ticket("1", "spec-ready", &["core"], &[]), 1),
            "opus"
        );
        assert_eq!(
            model_for(&c.agent, &ticket("2", "spec-ready", &["triage"], &[]), 1),
            "haiku"
        );
        assert_eq!(
            model_for(&c.agent, &ticket("3", "spec-ready", &["content"], &[]), 1),
            "sonnet"
        );
    }

    #[test]
    fn model_escalates_after_failures_and_stops_at_the_top() {
        let c = cfg();
        let t = ticket("1", "spec-ready", &[], &[]);
        assert_eq!(model_for(&c.agent, &t, 1), "sonnet");
        assert_eq!(model_for(&c.agent, &t, 2), "sonnet");
        assert_eq!(model_for(&c.agent, &t, 3), "opus");
        assert_eq!(model_for(&c.agent, &t, 99), "opus");
    }

    #[test]
    fn backoff_doubles_and_caps() {
        let c = cfg();
        assert_eq!(backoff_ms(&c.agent, 1), 30_000);
        assert_eq!(backoff_ms(&c.agent, 2), 60_000);
        assert_eq!(backoff_ms(&c.agent, 3), 120_000);
        assert_eq!(backoff_ms(&c.agent, 40), c.agent.retry_cap_ms);
    }

    #[test]
    fn starts_lowest_ids_up_to_the_cap() {
        let c = cfg();
        let tickets: Vec<_> = ["5", "2", "9", "1", "7"]
            .iter()
            .map(|id| ticket(id, "spec-ready", &[], &[]))
            .collect();
        let actions = plan(&c, &tickets, &Snapshot::default(), 0);
        let started: Vec<_> = actions
            .iter()
            .filter_map(|a| match a {
                Action::Start { ticket_id, .. } => Some(ticket_id.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(started, ["1", "2", "5"]); // max_concurrent is 3
    }

    #[test]
    fn running_tickets_use_up_slots_and_are_not_restarted() {
        let c = cfg();
        let tickets = vec![
            ticket("1", "in-progress", &[], &[]),
            ticket("2", "spec-ready", &[], &[]),
            ticket("3", "spec-ready", &[], &[]),
        ];
        let mut snap = Snapshot::default();
        snap.running.insert(
            "1".into(),
            RunState {
                attempt: 1,
                last_activity_ms: 0,
            },
        );
        let actions = plan(&c, &tickets, &snap, 1000);
        assert_eq!(actions.len(), 2);
        assert!(
            actions
                .iter()
                .all(|a| !matches!(a, Action::Start { ticket_id, .. } if ticket_id == "1"))
        );
    }

    #[test]
    fn blocked_tickets_wait_for_terminal_blockers() {
        let c = cfg();
        let tickets = vec![
            ticket("1", "in-progress", &[], &[]),
            ticket("2", "spec-ready", &[], &["1"]),
        ];
        let mut snap = Snapshot::default();
        snap.running.insert(
            "1".into(),
            RunState {
                attempt: 1,
                last_activity_ms: 0,
            },
        );
        assert!(plan(&c, &tickets, &snap, 0).is_empty());

        let tickets = vec![
            ticket("1", "done", &[], &[]),
            ticket("2", "spec-ready", &[], &["1"]),
        ];
        let actions = plan(&c, &tickets, &Snapshot::default(), 0);
        assert!(matches!(&actions[0], Action::Start { ticket_id, .. } if ticket_id == "2"));
    }

    #[test]
    fn a_missing_blocker_blocks() {
        let c = cfg();
        let tickets = vec![ticket("2", "spec-ready", &[], &["404"])];
        assert!(plan(&c, &tickets, &Snapshot::default(), 0).is_empty());
    }

    #[test]
    fn stalled_agents_are_killed() {
        let c = cfg();
        let mut snap = Snapshot::default();
        snap.running.insert(
            "1".into(),
            RunState {
                attempt: 1,
                last_activity_ms: 0,
            },
        );
        let tickets = vec![ticket("1", "in-progress", &[], &[])];
        assert!(plan(&c, &tickets, &snap, c.agent.stall_timeout_ms - 1).is_empty());
        let actions = plan(&c, &tickets, &snap, c.agent.stall_timeout_ms);
        assert_eq!(
            actions,
            vec![Action::Kill {
                ticket_id: "1".into(),
                reason: "stalled".into()
            }]
        );
    }

    #[test]
    fn retries_wait_for_backoff_then_escalate_and_finally_give_up() {
        let c = cfg();
        let tickets = vec![ticket("1", "spec-ready", &[], &[])];

        let mut snap = Snapshot::default();
        snap.retrying.insert(
            "1".into(),
            RetryState {
                attempt: 1,
                not_before_ms: 5000,
            },
        );
        assert!(plan(&c, &tickets, &snap, 4999).is_empty());
        assert_eq!(
            plan(&c, &tickets, &snap, 5000),
            vec![Action::Start {
                ticket_id: "1".into(),
                attempt: 2,
                model: "sonnet".into()
            }]
        );

        snap.retrying.insert(
            "1".into(),
            RetryState {
                attempt: 2,
                not_before_ms: 0,
            },
        );
        assert_eq!(
            plan(&c, &tickets, &snap, 1),
            vec![Action::Start {
                ticket_id: "1".into(),
                attempt: 3,
                model: "opus".into()
            }]
        );

        snap.retrying.insert(
            "1".into(),
            RetryState {
                attempt: c.agent.max_attempts,
                not_before_ms: 0,
            },
        );
        assert_eq!(
            plan(&c, &tickets, &snap, 1),
            vec![Action::GiveUp {
                ticket_id: "1".into(),
                attempts: c.agent.max_attempts
            }]
        );
    }

    #[test]
    fn terminal_and_unknown_states_are_ignored() {
        let c = cfg();
        let tickets = vec![
            ticket("1", "done", &[], &[]),
            ticket("2", "backlog", &[], &[]),
        ];
        assert!(plan(&c, &tickets, &Snapshot::default(), 0).is_empty());
    }

    #[test]
    fn planning_is_deterministic() {
        let c = cfg();
        let tickets: Vec<_> = (1..=8)
            .map(|i| ticket(&i.to_string(), "spec-ready", &[], &[]))
            .collect();
        assert_eq!(
            plan(&c, &tickets, &Snapshot::default(), 7),
            plan(&c, &tickets, &Snapshot::default(), 7)
        );
    }
}
