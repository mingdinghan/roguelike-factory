//! `WORKFLOW.md`: YAML front matter (policy) followed by a prompt template.

use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Workflow {
    pub tracker: TrackerConfig,
    pub polling: PollingConfig,
    pub agent: AgentConfig,
    pub green_lane: GreenLane,
    #[serde(skip)]
    pub prompt_template: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrackerConfig {
    pub kind: String,
    pub repo: String,
    pub active_states: Vec<String>,
    pub terminal_states: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PollingConfig {
    pub interval_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AgentConfig {
    pub max_concurrent: u32,
    pub max_attempts: u32,
    pub stall_timeout_ms: u64,
    pub retry_base_ms: u64,
    pub retry_cap_ms: u64,
    pub default_model: String,
    pub model_ladder: Vec<String>,
    pub escalate_after: u32,
    pub model_by_label: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GreenLane {
    pub paths: Vec<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum WorkflowError {
    MissingFrontMatter,
    Yaml(String),
    Invalid(String),
}

impl std::fmt::Display for WorkflowError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WorkflowError::MissingFrontMatter => {
                write!(f, "WORKFLOW.md must start with a --- front matter block")
            }
            WorkflowError::Yaml(e) => write!(f, "WORKFLOW.md front matter: {e}"),
            WorkflowError::Invalid(e) => write!(f, "WORKFLOW.md: {e}"),
        }
    }
}

impl std::error::Error for WorkflowError {}

impl Workflow {
    pub fn parse(text: &str) -> Result<Workflow, WorkflowError> {
        let rest = text
            .strip_prefix("---\n")
            .ok_or(WorkflowError::MissingFrontMatter)?;
        let (front, body) = rest
            .split_once("\n---\n")
            .ok_or(WorkflowError::MissingFrontMatter)?;
        let mut wf: Workflow =
            serde_yaml_ng::from_str(front).map_err(|e| WorkflowError::Yaml(e.to_string()))?;
        wf.prompt_template = body.trim_start_matches('\n').to_string();
        wf.validate()?;
        Ok(wf)
    }

    fn validate(&self) -> Result<(), WorkflowError> {
        let bad = |m: &str| Err(WorkflowError::Invalid(m.to_string()));
        let a = &self.agent;
        if a.max_concurrent == 0 {
            return bad("agent.max_concurrent must be at least 1");
        }
        if a.max_attempts == 0 {
            return bad("agent.max_attempts must be at least 1");
        }
        if a.retry_base_ms == 0 || a.retry_cap_ms < a.retry_base_ms {
            return bad("agent.retry_cap_ms must be >= agent.retry_base_ms, and both positive");
        }
        if a.model_ladder.is_empty() {
            return bad("agent.model_ladder must not be empty");
        }
        let on_ladder = |m: &String| a.model_ladder.contains(m);
        if !on_ladder(&a.default_model) {
            return bad("agent.default_model must be on agent.model_ladder");
        }
        if let Some((label, _)) = a.model_by_label.iter().find(|(_, m)| !on_ladder(m)) {
            return Err(WorkflowError::Invalid(format!(
                "model_by_label.{label} is not on agent.model_ladder"
            )));
        }
        if self
            .tracker
            .active_states
            .iter()
            .any(|s| self.tracker.terminal_states.contains(s))
        {
            return bad("a state cannot be both active and terminal");
        }
        Ok(())
    }

    /// Fill the prompt template. Unknown `{{placeholders}}` are left in place so mistakes are visible.
    pub fn render_prompt(&self, ticket_id: &str, title: &str, attempt: u32, model: &str) -> String {
        self.prompt_template
            .replace("{{ticket.id}}", ticket_id)
            .replace("{{ticket.title}}", title)
            .replace("{{attempt}}", &attempt.to_string())
            .replace("{{model}}", model)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHIPPED: &str = include_str!("../../WORKFLOW.md");

    #[test]
    fn shipped_file_parses_and_has_a_prompt() {
        let wf = Workflow::parse(SHIPPED).expect("parses");
        assert_eq!(wf.agent.max_concurrent, 3);
        assert!(wf.prompt_template.contains("{{ticket.id}}"));
    }

    #[test]
    fn prompt_fills_known_placeholders() {
        let wf = Workflow::parse(SHIPPED).expect("parses");
        let p = wf.render_prompt("12", "Add rats", 2, "opus");
        assert!(p.contains("ticket 12: Add rats"));
        assert!(p.contains("Attempt 2. Model: opus."));
        assert!(!p.contains("{{"));
    }

    #[test]
    fn missing_front_matter_is_an_error() {
        assert_eq!(
            Workflow::parse("just text").unwrap_err(),
            WorkflowError::MissingFrontMatter
        );
    }

    #[test]
    fn unknown_key_is_an_error() {
        let text = SHIPPED.replacen("polling:", "pollng_typo: 1\npolling:", 1);
        assert!(matches!(
            Workflow::parse(&text),
            Err(WorkflowError::Yaml(_))
        ));
    }

    #[test]
    fn model_off_the_ladder_is_an_error() {
        let text = SHIPPED.replace("default_model: sonnet", "default_model: gpt-x");
        assert!(matches!(
            Workflow::parse(&text),
            Err(WorkflowError::Invalid(_))
        ));
    }

    #[test]
    fn zero_concurrency_is_an_error() {
        let text = SHIPPED.replace("max_concurrent: 3", "max_concurrent: 0");
        assert!(matches!(
            Workflow::parse(&text),
            Err(WorkflowError::Invalid(_))
        ));
    }
}
