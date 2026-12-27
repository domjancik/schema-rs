//! Transient fixture gain owned by the engine clock.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Control {
    Go {
        expected_revision: u64,
    },
    Back {
        expected_revision: u64,
    },
    Jump {
        index: usize,
        expected_revision: u64,
    },
    Hold {
        held: bool,
    },
    ReleaseShow {
        duration: f64,
    },
    ApplyMacro {
        id: u64,
        value: f64,
        expected_revision: u64,
    },
    SetParameter {
        target: ParameterTarget,
        value: f64,
        expected_revision: u64,
    },
    ReleaseParameters {
        targets: Option<Vec<ParameterTarget>>,
        duration: f64,
    },
    CaptureParameters {
        targets: Option<Vec<ParameterTarget>>,
        name: String,
        expected_revision: u64,
    },
    PromoteParameters {
        targets: Option<Vec<ParameterTarget>>,
        expected_revision: u64,
    },
    SetGain {
        fixture: String,
        gain: f64,
    },
    Release {
        fixtures: Option<Vec<String>>,
        duration: f64,
    },
    Capture {
        fixtures: Option<Vec<String>>,
        name: String,
        expected_revision: u64,
    },
    Promote {
        fixtures: Option<Vec<String>>,
        expected_revision: u64,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ParameterTarget {
    pub fixture: String,
    pub layer: usize,
    pub node: u64,
    pub behavior: String,
    pub key: String,
}

impl ParameterTarget {
    pub(crate) fn path(&self) -> String {
        format!("{}/{}/{}", self.fixture, self.layer, self.node)
    }
}

#[derive(Clone)]
pub(crate) struct Parameter {
    pub(crate) target: ParameterTarget,
    pub(crate) value: f64,
    pub(crate) release: Option<(f64, f64)>,
}

impl Parameter {
    pub(crate) fn active(&self, time: f64) -> bool {
        self.release
            .is_none_or(|(start, duration)| time - start < duration)
    }

    pub(crate) fn sample(&self, time: f64, authored: f64) -> f64 {
        self.release.map_or(self.value, |(start, duration)| {
            self.value + (authored - self.value) * ((time - start) / duration).clamp(0., 1.)
        })
    }
}

pub(crate) type Parameters = BTreeMap<String, BTreeMap<String, Parameter>>;

#[derive(Clone, Copy)]
pub(crate) struct Gain {
    pub(crate) from: f64,
    pub(crate) release: Option<(f64, f64)>,
}

impl Gain {
    pub(crate) fn value(self, time: f64) -> f64 {
        self.release.map_or(self.from, |(start, duration)| {
            self.from + (1. - self.from) * ((time - start) / duration).clamp(0., 1.)
        })
    }

    pub(crate) fn active(self, time: f64) -> bool {
        self.release
            .is_none_or(|(start, duration)| time - start < duration)
    }
}

pub(crate) fn select(
    gains: &BTreeMap<String, Gain>,
    fixtures: Option<Vec<String>>,
) -> crate::model::Result<Vec<String>> {
    if let Some(fixtures) = fixtures {
        let distinct = fixtures.iter().collect::<std::collections::BTreeSet<_>>();
        if fixtures.is_empty()
            || distinct.len() != fixtures.len()
            || !fixtures.iter().all(|fixture| gains.contains_key(fixture))
        {
            return Err("Select distinct fixtures with active gain overrides".into());
        }
        return Ok(fixtures);
    }
    Ok(gains.keys().cloned().collect())
}

#[path = "performance/banks.rs"]
pub mod banks;
