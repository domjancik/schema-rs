//! Host-owned, atomically replaced startup selection. Recovery never writes this file.
use crate::{
    model::{Result, Snapshot},
    session::Session,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    sync::Arc,
};

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Control {
    Publish {
        name: String,
        expected_revision: u64,
        expected_generation: u64,
    },
    Rollback {
        expected_generation: u64,
    },
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Baseline {
    name: String,
    source_revision: u64,
    session: Session,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Selection {
    version: u32,
    generation: u64,
    current: Option<Baseline>,
    previous: Option<Baseline>,
}

fn path(root: &Path) -> Result<PathBuf> {
    crate::project_library::guarded(root, ".session/startup.json")
}

fn read(root: &Path) -> Result<Selection> {
    let file = match fs::File::open(path(root)?) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Selection {
                version: 1,
                generation: 0,
                current: None,
                previous: None,
            });
        }
        Err(error) => return Err(error.to_string()),
    };
    let mut bytes = Vec::new();
    file.take(crate::migrations::MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    let selection: Selection = serde_json::from_value(crate::migrations::parse(&bytes)?)
        .map_err(|error| error.to_string())?;
    if selection.version != 1 || selection.generation == u64::MAX {
        return Err("Invalid startup selection version or generation".into());
    }
    Ok(selection)
}

pub fn load(root: &Path) -> Result<Option<Session>> {
    let Some(mut baseline) = read(root)?.current else {
        return Ok(None);
    };
    baseline.session.disarm_output();
    baseline.session.validate()?;
    Ok(Some(baseline.session))
}

impl Selection {
    fn status(&self) -> Value {
        let summary = |baseline: &Baseline| json!({"name":baseline.name,"source_revision":baseline.source_revision});
        json!({
            "version": self.version,
            "generation": self.generation,
            "current": self.current.as_ref().map(summary),
            "previous": self.previous.as_ref().map(summary),
        })
    }
}

pub fn status(root: &Path) -> Result<Value> {
    Ok(read(root)?.status())
}

pub fn apply(root: &Path, control: Control, session: Option<Session>) -> Result<Value> {
    let mut selection = read(root)?;
    let expected = match &control {
        Control::Publish {
            expected_generation,
            ..
        }
        | Control::Rollback {
            expected_generation,
        } => *expected_generation,
    };
    if selection.generation != expected {
        return Err("Revision conflict: refreshed startup selection required".into());
    }
    match control {
        Control::Publish {
            name,
            expected_revision,
            ..
        } => {
            let mut session = session.ok_or("Authored checkpoint required")?;
            if session.snapshot.revision != expected_revision {
                return Err("Revision conflict: refreshed authored revision required".into());
            }
            let project = session
                .checkpoints
                .get(&name)
                .cloned()
                .ok_or("Checkpoint not found")?;
            let mut bundle = crate::bundle::Bundle::from_session(&session);
            bundle.collect(root)?;
            let mut inputs = crate::inputs::Inputs::default();
            crate::bundle::merge_assets(&mut inputs, &bundle.assets)?;
            session.inputs = Arc::new(inputs);
            session.resources = Arc::new(bundle.resources);
            session.project = project;
            session.snapshot = Snapshot {
                revision: expected_revision,
                ..Snapshot::default()
            };
            session.states.clear();
            session.undo.clear();
            session.redo.clear();
            session.disarm_output();
            session.validate()?;
            selection.previous = selection.current.take();
            selection.current = Some(Baseline {
                name,
                source_revision: expected_revision,
                session,
            });
        }
        Control::Rollback { .. } => {
            if selection.current.is_none() && selection.previous.is_none() {
                return Err("No startup selection to roll back".into());
            }
            std::mem::swap(&mut selection.current, &mut selection.previous);
        }
    }
    selection.generation = selection
        .generation
        .checked_add(1)
        .filter(|v| *v < u64::MAX)
        .ok_or("Startup selection generation exhausted")?;
    let bytes = serde_json::to_vec(&selection).map_err(|error| error.to_string())?;
    if bytes.len() > crate::migrations::MAX_BYTES {
        return Err("Startup selection exceeds 64 MiB".into());
    }
    let path = path(root)?;
    fs::create_dir_all(path.parent().ok_or("Startup directory unavailable")?)
        .map_err(|error| error.to_string())?;
    crate::project::write(path, &bytes)?;
    Ok(selection.status())
}
