//! Portable Stagehand definitions shared by Studio hosts.
use schema_studio_extensions::{BOTH, Manifest};
pub const MANIFEST: Manifest = Manifest {
    id: "schema.stagehand",
    title: "Stagehand",
    command: "stagehand",
    version: env!("CARGO_PKG_VERSION"),
    api: (1, 1),
    schema: 1,
    requires: &[],
    platforms: BOTH,
};

pub mod privacy;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Change {
    pub kind: Kind,
    pub id: String,
    pub label: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Light,
    Emitter,
    Object,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Applied {
    pub transaction: String,
    pub changes: Vec<Change>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effect: Option<Effect>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Effect {
    Cue {
        name: String,
        ids: BTreeSet<String>,
    },
    Source {
        id: String,
        receivers: BTreeSet<String>,
    },
}

fn members(v: &Value) -> BTreeSet<String> {
    v["ids"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| x.as_str().map(str::to_owned))
        .collect()
}

impl Effect {
    // Grouping by cue parameters may split one group into two. Count only
    // newly added or modified members, never the unchanged remainder.
    pub fn changed(
        old_cues: &[Value],
        cues: Vec<Value>,
        old_paths: &[Value],
        paths: Vec<Value>,
    ) -> Option<Effect> {
        let mut changed = Vec::new();

        for cue in cues {
            let mut ids = members(&cue);
            for same in old_cues
                .iter()
                .filter(|v| v["name"] == cue["name"] && v["cue"] == cue["cue"])
            {
                for id in members(same) {
                    ids.remove(&id);
                }
            }
            if !ids.is_empty() {
                changed.push(Effect::Cue {
                    name: cue["name"].as_str()?.to_owned(),
                    ids,
                });
            }
        }

        for path in paths {
            if !old_paths.contains(&path) {
                changed.push(Effect::Source {
                    id: path["id"].as_str()?.to_owned(),
                    receivers: members(&path),
                });
            }
        }
        if changed.len() == 1 {
            changed.pop()
        } else {
            None
        }
    }

    pub fn resolve(&self, cues: &mut Vec<Value>, paths: &mut Vec<Value>) -> Result<(), String> {
        match self {
            Self::Cue { name, ids } => {
                paths.clear();
                cues.retain(|v| {
                    v["name"] == *name && !ids.is_empty() && members(v).is_superset(ids)
                });
                for cue in cues.iter_mut() {
                    cue["ids"]
                        .as_array_mut()
                        .unwrap()
                        .retain(|id| id.as_str().is_some_and(|key| ids.contains(key)));
                }
            }
            Self::Source { id, receivers } => {
                cues.clear();
                paths.retain(|v| v["id"] == *id && members(v) == *receivers);
            }
        }
        if cues.len() + paths.len() != 1 {
            return Err(
                "The previous effect or its targets changed. Select the effect again.".into(),
            );
        }
        Ok(())
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Turn {
    pub prompt: String,
    pub reply: String,
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub applied: Option<Applied>,
}
impl Turn {
    pub fn pending(&self) -> bool {
        matches!(self.status.as_str(), "Draft" | "Draft answer")
    }

    pub fn publishable(&self) -> bool {
        !self.pending() && self.status != "Discarded"
    }
}

pub fn readable(data: &Value) -> bool {
    data.as_object().is_some_and(|obj| {
        obj.len() == 2
            && data["version"] == MANIFEST.schema
            && data
                .get("messages")
                .is_some_and(|v| Vec::<Turn>::deserialize(v).is_ok())
    })
}
#[test]
fn preserves_unknown_records_by_declining_them() {
    let mut v =
        serde_json::json!({"version":1,"messages":[{"prompt":"hi","reply":"ok","status":"Draft"}]});
    assert!(readable(&v));
    assert!(!Turn::deserialize(&v["messages"][0]).unwrap().publishable());
    v["messages"][0]["future"] = true.into();
    assert!(!readable(&v));
}

#[test]
fn refinement_only_targets_the_changed_part_of_a_split_cue() {
    use serde_json::json;
    let old = json!({"name":"fade","cue":1,"ids":["A","B"]});
    let a = json!({"name":"fade","cue":1,"ids":["A"]});
    let b = json!({"name":"fade","cue":2,"ids":["B"]});
    let mut cues = vec![a, b.clone()];
    let effect = Effect::changed(&[old], cues.clone(), &[], vec![]).unwrap();
    effect.resolve(&mut cues, &mut vec![]).unwrap();
    assert_eq!(cues, vec![b]);
}
