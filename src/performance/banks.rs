//! Performance routing only. The host owns the router and P2 owns gesture state.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    pub pins: BTreeMap<String, String>,
    pub banks: Vec<Bank>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bank {
    pub id: String,
    pub controls: BTreeMap<String, Assignment>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Assignment {
    Fixed(String),
    Selected(BTreeMap<String, String>),
}

impl Plan {
    pub fn validate(&self) -> Result<(), String> {
        let valid = |id: &String| !id.trim().is_empty();
        let mut ids = BTreeSet::new();
        if self.banks.is_empty() || !self.pins.iter().all(|(c, b)| valid(c) && valid(b)) {
            return Err("Provide at least one bank and nonempty pin IDs".into());
        }
        for bank in &self.banks {
            if !valid(&bank.id) || !ids.insert(&bank.id) {
                return Err(format!("Missing or duplicate bank ID '{}'", bank.id));
            }
            for (control, assignment) in &bank.controls {
                let resolved = match assignment {
                    Assignment::Fixed(id) => valid(id),
                    Assignment::Selected(map) => {
                        !map.is_empty() && map.iter().all(|(i, b)| valid(i) && valid(b))
                    }
                };
                if !valid(control) || self.pins.contains_key(control) || !resolved {
                    return Err(format!(
                        "Invalid or pinned control '{}' in bank '{}'",
                        control, bank.id
                    ));
                }
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Edge {
    Down,
    Up,
    Continuous,
}
pub use crate::bindings::Origin;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Output {
    Ring,
    PadLed,
    Motor,
}
#[derive(Debug)]
pub struct Feedback {
    pub epoch: u64,
    pub origin: Origin,
    pub control: String,
    pub output: Output,
    pub normalized: f64,
}

pub struct Router {
    plan: Plan,
    active: usize,
    owner: String,
    selected: Option<String>,
    connected: bool,
    ready: bool,
    epoch: u64,
    last: Option<u64>,
    // A cancelled pad must physically lift before a new press can be accepted.
    down: BTreeSet<String>,
    blocked: BTreeSet<String>,
}

impl Router {
    pub fn new(plan: Plan, owner: &str, epoch: u64) -> Result<Self, String> {
        plan.validate()?;
        if owner.trim().is_empty() {
            return Err("Missing selection owner".into());
        }
        Ok(Self {
            plan,
            active: 0,
            owner: owner.into(),
            selected: None,
            connected: true,
            ready: true,
            epoch,
            last: None,
            down: Default::default(),
            blocked: Default::default(),
        })
    }
    pub fn owner(&self) -> &str {
        &self.owner
    }
    pub fn bank(&self) -> &str {
        &self.plan.banks[self.active].id
    }
    pub fn selected(&self) -> Option<&str> {
        self.selected.as_deref()
    }
    pub fn ready(&self) -> bool {
        self.ready && self.connected
    }
    pub fn epoch(&self) -> u64 {
        self.epoch
    }
    pub fn binding(&self, control: &str) -> Option<&str> {
        if !self.connected {
            return None;
        }
        if let Some(pin) = self.plan.pins.get(control) {
            return Some(pin);
        }
        match self.plan.banks[self.active].controls.get(control)? {
            Assignment::Fixed(id) => Some(id),
            Assignment::Selected(map) => map.get(self.selected.as_ref()?).map(String::as_str),
        }
    }
    fn check(&self, actor: &str) -> Result<(), String> {
        if !self.ready || !self.connected || actor != self.owner {
            Err("Inactive selection owner".into())
        } else {
            Ok(())
        }
    }
    /// Return previous binding IDs to cancel synchronously, including pending pickup.
    fn invalidate(&mut self, mut controls: Vec<String>) -> Vec<String> {
        self.epoch = self.epoch.checked_add(1).expect("device epoch exhausted");
        // A release already in the queue carries the old epoch. Retire every
        // depressed pad (including pinned ones) before rejecting that queue.
        controls.extend(self.down.iter().cloned());
        controls.sort();
        controls.dedup();
        let ids = controls
            .iter()
            .filter_map(|c| self.binding(c).map(str::to_owned))
            .collect();
        for c in &controls {
            if self.down.remove(c) {
                self.blocked.insert(c.clone());
            }
        }
        ids
    }
    pub fn switch(&mut self, actor: &str, bank: &str) -> Result<Vec<String>, String> {
        self.check(actor)?;
        let next = self
            .plan
            .banks
            .iter()
            .position(|b| b.id == bank)
            .ok_or("Unknown bank")?;
        if next == self.active {
            return Ok(vec![]);
        }
        let controls = self.plan.banks[self.active]
            .controls
            .keys()
            .cloned()
            .collect();
        let ids = self.invalidate(controls);
        self.active = next;
        Ok(ids)
    }
    pub fn select(&mut self, actor: &str, instance: Option<&str>) -> Result<Vec<String>, String> {
        self.check(actor)?;
        if self.selected.as_deref() == instance {
            return Ok(vec![]);
        }
        let controls = self.plan.banks[self.active]
            .controls
            .iter()
            .filter(|(_, a)| matches!(a, Assignment::Selected(_)))
            .map(|(c, _)| c.clone())
            .collect();
        let ids = self.invalidate(controls);
        self.selected = instance.map(str::to_owned);
        Ok(ids)
    }
    pub fn recall(&mut self) -> Vec<String> {
        let controls: Vec<_> = self
            .plan
            .pins
            .keys()
            .chain(self.plan.banks[self.active].controls.keys())
            .cloned()
            .collect();
        self.invalidate(controls)
    }
    pub fn disconnect(&mut self) -> Vec<String> {
        if !self.connected {
            return vec![];
        }
        let ids = self.recall();
        self.connected = false;
        self.selected = None;
        ids
    }
    pub fn reconnect(&mut self) {
        if !self.connected {
            self.invalidate(vec![]);
            self.last = None;
            self.connected = true;
        }
    }

    /// Sequence is per physical connection. Stamp epoch at ingress, before queueing.
    fn route(
        &mut self,
        epoch: u64,
        seq: u64,
        origin: Origin,
        control: &str,
        edge: Edge,
    ) -> Option<&str> {
        if !self.ready
            || origin != Origin::Input
            || !self.connected
            || epoch != self.epoch
            || self.last.is_some_and(|s| seq <= s)
        {
            return None;
        }
        self.last = Some(seq);
        match edge {
            Edge::Up => {
                if self.blocked.remove(control) || !self.down.remove(control) {
                    return None;
                }
            }
            Edge::Down => {
                if self.blocked.contains(control) || self.down.contains(control) {
                    return None;
                }
                self.binding(control)?;
                self.down.insert(control.into());
            }
            Edge::Continuous => {}
        }
        self.binding(control)
    }
    /// Only pass an inverse-mapped accepted value. None means unreachable.
    fn feedback(
        &self,
        control: &str,
        capability: Option<Output>,
        normalized: Option<f64>,
    ) -> Option<Feedback> {
        if !self.ready {
            return None;
        }
        self.binding(control)?;
        Some(Feedback {
            epoch: self.epoch,
            origin: Origin::Feedback,
            control: control.into(),
            output: capability?,
            normalized: normalized.filter(|x| (0.0..=1.0).contains(x))?,
        })
    }
}

use crate::runtime::{EngineSession, Published};

impl Router {
    /// Host-only opaque grant identity. The host guarantees uniqueness across issues.
    fn rotate(&mut self, owner: &str) -> Result<Vec<String>, String> {
        if owner.trim().is_empty() {
            return Err("Fresh grant required".into());
        }
        let was_connected = self.connected;
        let ids = self.disconnect();
        self.owner = owner.into();
        self.ready = false;
        if was_connected {
            self.reconnect();
        }
        Ok(ids)
    }
    /// Internal host read. Only scoped projections may be forwarded to clients.
    pub fn refresh(&mut self, actor: &str, host: &EngineSession) -> Result<Published, String> {
        if actor != self.owner || !self.connected {
            return Err("Inactive selection owner".into());
        }
        let state = host.publication();
        self.ready = true;
        Ok(state)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plans {
    pub version: u32,
    pub devices: BTreeMap<String, Plan>,
}
const KEY: &str = "instrument_banks";
impl Plans {
    pub fn validate(&self) -> Result<(), String> {
        if self.version != 1 {
            return Err("Unsupported instrument_banks version".into());
        }
        for (id, plan) in &self.devices {
            if id.trim().is_empty() {
                return Err("Missing logical device ID".into());
            }
            plan.validate()?;
        }
        Ok(())
    }
    pub fn read(p: &crate::model::Project) -> Result<Option<Self>, String> {
        let Some(value) = p.authoring.as_ref().and_then(|a| a.extra.get(KEY)) else {
            return Ok(None);
        };
        let plans: Self = serde_json::from_value(value.clone()).map_err(|e| e.to_string())?;
        plans.validate()?;
        Ok(Some(plans))
    }
    pub fn save(&self, host: &mut EngineSession, expected: u64) -> Result<u64, String> {
        let mut authoring = host.engine.project().authoring.clone();
        self.write_authoring(&mut authoring)?;
        host.command(
            crate::engine::Command::SetAuthoring { authoring },
            Some(expected),
        )
    }
    pub(crate) fn write_authoring(
        &self,
        authoring: &mut Option<crate::model::Authoring>,
    ) -> Result<(), String> {
        self.validate()?;
        if self.devices.is_empty() {
            if let Some(a) = authoring {
                a.extra.remove(KEY);
            }
        } else {
            let a = authoring.get_or_insert_with(|| crate::model::Authoring {
                version: 1,
                palette: None,
                show: None,
                led: None,
                extra: Default::default(),
            });
            a.extra.insert(
                KEY.into(),
                serde_json::to_value(self).map_err(|e| e.to_string())?,
            );
        }
        Ok(())
    }
}
#[path = "device.rs"]
mod device;
pub use device::{Change, Device, Input, Owner};

#[path = "host.rs"]
mod host;
#[cfg(test)]
#[path = "bank_tests.rs"]
mod tests;
pub(crate) use host::Banks;
pub use host::Lease;
