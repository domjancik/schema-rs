//! Read-only presentation of the engine-owned undo/redo timeline.
use crate::{model::Project, session::Session};
use serde_json::{json, Value};

#[derive(serde::Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Control {
    Create {
        name: String,
        expected_revision: u64,
    },
    Remove {
        name: String,
        expected_revision: u64,
    },
    Restore {
        name: String,
        expected_revision: u64,
    },
    Undo {
        expected_revision: u64,
    },
    Redo {
        expected_revision: u64,
    },
}

impl Control {
    pub(crate) fn parts(self) -> (crate::engine::Command, u64) {
        use crate::engine::Command;
        match self {
            Self::Create {
                name,
                expected_revision,
            } => (Command::SaveCheckpoint { name }, expected_revision),
            Self::Remove {
                name,
                expected_revision,
            } => (Command::RemoveCheckpoint { name }, expected_revision),
            Self::Restore {
                name,
                expected_revision,
            } => (Command::RestoreCheckpoint { name }, expected_revision),
            Self::Undo { expected_revision } => (Command::Undo, expected_revision),
            Self::Redo { expected_revision } => (Command::Redo, expected_revision),
        }
    }
}
fn describe(a: &Project, b: &Project) -> String {
    if a.name != b.name {
        return format!("Project: {}", b.name);
    }
    if a.fixtures.len() != b.fixtures.len() {
        return "Add or remove fixtures".into();
    }
    if a.output != b.output {
        return "Output settings".into();
    }
    if a.dimming != b.dimming {
        return "Daily dimming".into();
    }
    if a.map_images != b.map_images {
        return "Map images".into();
    }
    if a.dmx_models != b.dmx_models {
        return "DMX models".into();
    }
    for (old, new) in a.fixtures.iter().zip(&b.fixtures) {
        if old.position != new.position {
            return format!("Move {}", new.name);
        }
        if old != new {
            return format!("Edit {}", new.name);
        }
    }
    for fixture in &b.fixtures {
        if a.content.get(&fixture.id) != b.content.get(&fixture.id) {
            return format!("Edit program · {}", fixture.name);
        }
    }
    if a.director != b.director {
        return "Edit Director".into();
    }
    "Project edit".into()
}
pub fn view(session: &Session) -> Value {
    let mut projects = session.undo.clone();
    let current = projects.len();
    projects.push(session.project.clone());
    projects.extend(session.redo.iter().rev().cloned());
    let entries=projects.iter().enumerate().map(|(i,p)|json!({"offset":i as i32-current as i32,"current":i==current,"label":if i==0{"Initial retained state".into()}else{describe(&projects[i-1],p)},"fixtures":p.fixtures.len()})).collect::<Vec<_>>();
    json!({"revision":session.snapshot.revision,"entries":entries,"checkpoints":session.checkpoints.iter().map(|(name,p)|json!({"name":name,"project":p.name,"fixtures":p.fixtures.len()})).collect::<Vec<_>>()})
}
