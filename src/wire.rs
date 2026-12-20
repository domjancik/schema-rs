//! Shared HTTP and local command envelopes.
use crate::{
    engine::Command,
    model::{DebugFocus, Result, Stack},
    plugins::Registry,
    scenic,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

macro_rules! request {
    ($name:ident { $($field:ident: $ty:ty => $schema:expr),+ $(,)? }) => {
        #[derive(Deserialize, Serialize)]
        #[serde(deny_unknown_fields)]
        pub struct $name { $(pub $field: $ty),+ }

        #[cfg(feature = "native")]
        impl $name {
            /// Schema for agent operations, which require an explicit expected revision on edits.
            pub(crate) fn tool_schema() -> serde_json::Value {
                serde_json::json!({
                    "type":"object",
                    "additionalProperties":false,
                    "properties":{$((stringify!($field)): $schema),+},
                    "required":[$(stringify!($field)),+],
                })
            }
        }
    };
}

request!(CommandRequest {
    command: Command => serde_json::json!({"type":"object","required":["type"],"description":"A Schéma engine command tagged by type. Validated by the engine."}),
    expected_revision: Option<u64> => serde_json::json!({"type":"integer","minimum":0}),
});

request!(ImportRequest {
    fixture: String => serde_json::json!({"type":"string"}),
    layer: usize => serde_json::json!({"type":"integer","minimum":0}),
    yaml: String => serde_json::json!({"type":"string"}),
    expected_revision: Option<u64> => serde_json::json!({"type":"integer","minimum":0}),
});

request!(InspectionRequest {
    targets: Vec<DebugFocus> => serde_json::json!({
        "type":"array","items":{"type":"object","description":"An engine inspection target with fixture ID, layer index and node ID."},
    }),
});

request!(ValidateRequest {
    yaml: String => serde_json::json!({"type":"string"}),
});

impl ImportRequest {
    pub fn into_command(self, plugins: Arc<Registry>) -> Result<CommandRequest> {
        Ok(CommandRequest {
            command: Command::ReplaceLayer {
                fixture: self.fixture,
                layer: self.layer,
                stack: Some(validate_stack(&self.yaml, plugins)?),
            },
            expected_revision: self.expected_revision,
        })
    }
}

pub fn validate_stack(yaml: &str, plugins: Arc<Registry>) -> Result<Stack> {
    scenic::with_plugins(plugins, || scenic::parse(yaml))
}

pub fn catalog(plugins: &Registry) -> Vec<serde_json::Value> {
    let mut rows = scenic::catalog()
        .iter()
        .map(|row| serde_json::to_value(row).expect("catalog row"))
        .collect::<Vec<_>>();
    rows.extend(plugins.catalog());
    rows
}

/// In-process capture hosts never arm physical output, including through batches.
pub fn enforce_capture_only(command: &mut Command) -> Result<()> {
    match command {
        Command::SetOutput { config } if config.enabled => {
            return Err("Physical output is unavailable in capture-only hosts".into());
        }
        Command::ReplaceProject { project } => project.output.enabled = false,
        Command::Batch { commands } => {
            for command in commands {
                enforce_capture_only(command)?;
            }
        }
        _ => {}
    }
    Ok(())
}
