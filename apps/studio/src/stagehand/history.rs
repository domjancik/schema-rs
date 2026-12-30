//! Historical targets describe an applied edit. They are never live links or
//! an authority to edit. Local follow-ups re-resolve the current effect.
use super::*;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Change {
    pub kind: Kind,
    pub id: String,
    pub label: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Kind {
    Light,
    Emitter,
    Object,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Applied {
    pub transaction: String,
    pub changes: Vec<Change>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effect: Option<Effect>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) enum Effect {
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
    pub fn changed(before: &Doc, after: &Doc) -> Option<Self> {
        let mut changed = Vec::new();
        let old = managed::cues(before);
        for cue in managed::cues(after) {
            let mut ids = members(&cue);
            for same in old
                .iter()
                .filter(|v| v["name"] == cue["name"] && v["cue"] == cue["cue"])
            {
                for id in members(same) {
                    ids.remove(&id);
                }
            }
            if !ids.is_empty() {
                changed.push(Self::Cue {
                    name: cue["name"].as_str()?.to_owned(),
                    ids,
                });
            }
        }
        let old = spatial::paths(before);
        for path in spatial::paths(after) {
            if !old.contains(&path) {
                changed.push(Self::Source {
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
