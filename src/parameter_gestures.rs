use super::*;
use crate::{clock::Instant, engine::Engine};
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gesture {
    Begin { value: f64 },
    Update { value: f64 },
    End { value: f64 },
    Cancel,
}

#[derive(Default)]
pub(crate) struct Gestures(
    BTreeMap<ParameterRef, Drag>,
    pub(super) BTreeMap<String, buttons::Press>,
    pub(crate) BTreeMap<ParameterRef, (String, Value)>,
);
pub(crate) struct Drag {
    pub(crate) owner: String,
    revision: u64,
    sequence: u64,
    touched: Instant,
    pub(crate) value: f64,
    native: f64,
    key: String,
    #[cfg(feature = "remote")]
    grant: Option<crate::remote::Grant>,
}
impl Drag {
    fn valid(&self, revision: u64, now: Instant) -> bool {
        #[cfg(feature = "remote")]
        if self.grant.as_ref().is_some_and(|g| !g.valid()) {
            return false;
        }
        self.revision == revision
            && now.saturating_duration_since(self.touched) < Duration::from_secs(2)
    }
}
impl Gestures {
    #[cfg(feature = "remote")]
    pub(crate) fn cancel_widget(&mut self, owner: &str) {
        self.0.retain(|_, d| d.owner != owner)
    }

    // An independent button or knob commit leaves other held controls down.
    // Structural edits and recalls continue to invalidate the previous revision.
    pub(crate) fn advance_buttons(&mut self, previous: u64, current: u64) {
        for p in self.1.values_mut().filter(|p| p.revision == previous) {
            p.revision = current;
        }
    }
    pub(crate) fn prune(&mut self, revision: u64) {
        let now = Instant::now();
        self.1.retain(|_, p| p.valid(revision));
        self.0.retain(|_, d| d.valid(revision, now));
    }
    pub(crate) fn property(&self, node: &Node, props: &mut BTreeMap<String, serde_json::Value>) {
        if self.0.is_empty() && self.1.is_empty() && self.2.is_empty() {
            return;
        }
        if let Some(i) = &node.instrument {
            for anchor in &i.anchors {
                if let Some((key, value)) = self.2.get(anchor) {
                    props.insert(key.clone(), value.clone());
                }
                for p in self.1.values().filter(|p| &p.reference == anchor) {
                    if let Some(v) = &p.native {
                        props.insert(p.key.clone(), v.clone());
                    }
                }
                if let Some(d) = self.0.get(anchor) {
                    props.insert(d.key.clone(), serde_json::json!(d.native));
                }
            }
        }
    }
    pub(crate) fn value(&self, r: &ParameterRef) -> Option<f64> {
        self.0.get(r).map(|d| d.value).or_else(|| {
            self.1
                .values()
                .find(|p| &p.reference == r && p.native.is_some())?
                .value
                .as_f64()
        })
    }
}
impl EngineSession {
    pub fn parameter_gesture(
        &mut self,
        owner: &str,
        target: ParameterRef,
        sequence: u64,
        gesture: Gesture,
        expected: u64,
    ) -> Result<u64> {
        if owner.trim().is_empty() || owner.starts_with('@') {
            return Err("Invalid gesture owner".into());
        }
        self.engine.gesture(
            owner,
            target,
            sequence,
            gesture,
            expected,
            #[cfg(feature = "remote")]
            None,
        )
    }
    pub fn cancel_parameter_gestures(&mut self, owner: &str) {
        if !owner.starts_with('@') {
            self.engine.gestures.0.retain(|_, d| d.owner != owner)
        }
    }
    pub fn parameter_gesture_active(&self, owner: &str, target: &ParameterRef) -> bool {
        self.engine.drag(target).is_some_and(|d| d.owner == owner)
    }
    pub fn parameter_catalogue(&self) -> Vec<Descriptor> {
        let mut list = catalogue(self.engine.project());
        for d in &mut list {
            if let Some(active) = self.engine.drag(&d.reference) {
                d.value = Some(active.value);
                d.typed_value = Some(json!(active.value));
            } else if let Some(v) = self
                .engine
                .held_value(&d.reference)
                .or_else(|| self.engine.timeline_value(&d.reference))
            {
                d.typed_value = Some(v.clone());
                if d.value.is_some() {
                    d.value = v.as_f64()
                }
            }
        }
        list
    }
}
impl Engine {
    pub(crate) fn drag(&self, target: &ParameterRef) -> Option<&Drag> {
        self.gestures
            .0
            .get(target)
            .filter(|d| d.valid(self.revision(), Instant::now()))
    }
    pub(crate) fn check_gesture_write(&self, cmd: &Command) -> Result<()> {
        match cmd {
            Command::Parameter {
                edit:
                    ParameterEdit::Set { reference, .. } | ParameterEdit::SetTyped { reference, .. },
            } if self.drag(reference).is_some() || self.held(reference) => {
                Err("Parameter in use".into())
            }
            Command::Batch { commands } => commands
                .iter()
                .try_for_each(|c| self.check_gesture_write(c)),
            _ => Ok(()),
        }
    }
    pub(crate) fn gesture(
        &mut self,
        owner: &str,
        target: ParameterRef,
        sequence: u64,
        event: Gesture,
        expected: u64,
        #[cfg(feature = "remote")] grant: Option<crate::remote::Grant>,
    ) -> Result<u64> {
        if expected != self.revision() {
            return Err("Revision conflict".into());
        }
        self.gestures.prune(expected);
        if self.held(&target) {
            return Err("Parameter held".into());
        }
        let active = self.gestures.0.get(&target);
        match (active, event) {
            (None, Gesture::Begin { .. }) if sequence > 0 && self.gestures.0.len() < 256 => {}
            (Some(_), Gesture::Begin { .. }) => return Err("Parameter in use".into()),
            (Some(d), _) if d.owner == owner && sequence > d.sequence => {}
            _ => return Err("Inactive, competing or stale gesture".into()),
        }
        let value = match event {
            Gesture::Cancel => {
                self.gestures.0.remove(&target);
                return Ok(expected);
            }
            Gesture::Begin { value } | Gesture::Update { value } | Gesture::End { value } => value,
        };
        let d = catalogue(self.project())
            .into_iter()
            .find(|d| d.reference == target)
            .ok_or("Missing parameter")?;
        #[cfg(feature = "remote")]
        if grant.is_some() && !remote_writable(self.project(), &d) {
            return Err("Local operator required".into());
        }
        if d.value.is_none() || !d.writable || !(d.min..=d.max).contains(&value) {
            return Err("Invalid parameter edit".into());
        }
        let value = if d.kind == "integer" {
            value.round()
        } else {
            value
        };
        if matches!(event, Gesture::End { .. }) {
            self.gestures.0.remove(&target);
            if d.value == Some(value) {
                return Ok(expected);
            }
            let cmd = Command::Parameter {
                edit: ParameterEdit::Set {
                    reference: target,
                    value,
                },
            };
            #[cfg(feature = "remote")]
            if grant.is_some() {
                self.remote_edit(cmd, false)?;
                return Ok(self.revision());
            }
            self.apply(cmd)?;
            return Ok(self.revision());
        }
        let root = &self.project().content[&d.fixture][d.layer]
            .as_ref()
            .ok_or("Missing stack")?
            .root;

        let def = &root
            .find(d.owner)
            .and_then(|n| n.instrument.as_ref())
            .and_then(|i| i.parameters.get(d.order))
            .ok_or("Missing exposure")?
            .definition;
        let native = def.target.convert(value).ok_or("Invalid scalar")?;
        self.gestures.0.insert(
            target,
            Drag {
                owner: owner.to_owned(),
                revision: expected,
                sequence,
                touched: Instant::now(),
                value,
                native,
                key: d.key,
                #[cfg(feature = "remote")]
                grant,
            },
        );
        Ok(expected)
    }
}
