use serde::Deserialize;
use std::sync::OnceLock;

#[derive(Deserialize)]
struct Command {
    command: String,
    slash: Option<String>,
}

fn commands() -> &'static [Command] {
    static COMMANDS: OnceLock<Vec<Command>> = OnceLock::new();
    COMMANDS.get_or_init(|| {
        serde_json::from_str(include_str!("../../release/cloud/commands.json"))
            .expect("invalid built-in Studio command registry")
    })
}

pub(super) fn supports(command: &str) -> bool {
    commands().iter().any(|entry| entry.command == command)
}

pub(super) fn slash(command: &str) -> Option<String> {
    commands()
        .iter()
        .find(|entry| entry.command == command)?
        .slash
        .clone()
}
