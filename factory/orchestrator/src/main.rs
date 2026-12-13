//! `factory check [path]` validates a WORKFLOW.md. The polling loop and the GitHub and agent adapters
//! are the next tickets: they implement `Tracker` and `AgentRunner` from the library.

use rf_orchestrator::workflow::Workflow;

fn main() {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("check") => {
            let path = args.next().unwrap_or_else(|| "factory/WORKFLOW.md".into());
            let text = match std::fs::read_to_string(&path) {
                Ok(t) => t,
                Err(e) => {
                    eprintln!("cannot read {path}: {e}");
                    std::process::exit(2);
                }
            };
            match Workflow::parse(&text) {
                Ok(wf) => println!(
                    "{path}: ok ({} concurrent agents, ladder {})",
                    wf.agent.max_concurrent,
                    wf.agent.model_ladder.join(" > ")
                ),
                Err(e) => {
                    eprintln!("{e}");
                    std::process::exit(1);
                }
            }
        }
        _ => {
            eprintln!("usage: factory check [path-to-WORKFLOW.md]");
            std::process::exit(2);
        }
    }
}
