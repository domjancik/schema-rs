//! Host-local adapter. No client can choose an origin, grant identity or epoch.
use super::*;
use crate::bindings::{assignments, Effect, Gesture, Live, Runtime, Target};

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Owner<'a> {
    pub name: &'a str,
    pub grant_epoch: u64,
}

pub struct Device {
    grant_epoch: u64,
    id: String,
    router: Router,
    checked_revision: u64,
}

pub struct Input<'a> {
    pub grant_epoch: u64,
    pub epoch: u64,
    pub sequence: u64,
    pub origin: Origin,
    pub control: &'a str,
    pub gesture: Gesture,
    pub expected: u64,
}

pub enum Change<'a> {
    Bank(Owner<'a>, &'a str),
    Select(Owner<'a>, Option<&'a str>),
    Rotate(Owner<'a>),
    Recall,
    Loss,
    Reconnect,
}

impl Device {
    pub fn open(host: &EngineSession, device: &str, owner: Owner<'_>) -> Result<Self, String> {
        let plan = Plans::read(host.engine.project())?
            .and_then(|mut plans| plans.devices.remove(device))
            .ok_or("Missing bank plan")?;
        let mut router = Router::new(plan, owner.name, 0)?;
        router.ready = false;
        Ok(Self {
            grant_epoch: owner.grant_epoch,
            id: device.into(),
            router,
            checked_revision: host.engine.revision(),
        })
    }
    pub fn router(&self) -> &Router {
        &self.router
    }
    pub fn owner(&self) -> Owner<'_> {
        Owner {
            name: self.router.owner(),
            grant_epoch: self.grant_epoch,
        }
    }
    pub fn refresh(&mut self, actor: Owner<'_>, host: &EngineSession) -> Result<Published, String> {
        if actor != self.owner() {
            return Err("Stale owner grant".into());
        }
        self.router.refresh(actor.name, host)
    }
    /// Always attempt every release, including after a failed live reset.
    pub fn change(
        &mut self,
        host: &mut EngineSession,
        runtime: &mut Runtime,
        change: Change<'_>,
    ) -> Result<(), String> {
        let ids = match change {
            Change::Bank(actor, _) | Change::Select(actor, _) if actor != self.owner() => {
                return Err("Stale owner grant".into())
            }
            Change::Bank(actor, bank) => self.router.switch(actor.name, bank)?,
            Change::Select(actor, instance) => self.router.select(actor.name, instance)?,
            Change::Rotate(owner) => {
                if owner.grant_epoch <= self.grant_epoch {
                    return Err("Fresh grant required".into());
                }
                let ids = self.router.rotate(owner.name)?;
                self.grant_epoch = owner.grant_epoch;
                ids
            }
            Change::Recall => self.router.recall(),
            Change::Loss => {
                self.router.ready = false;
                self.router.disconnect()
            }
            Change::Reconnect => {
                self.router.reconnect();
                vec![]
            }
        };
        let mut result = Ok(());
        for id in ids {
            result = result.and(runtime.invalidate(host, &id));
        }
        result
    }

    fn resolve(
        &self,
        project: &crate::model::Project,
        control: &str,
        id: &str,
    ) -> Result<crate::bindings::Binding, String> {
        let binding = assignments(project)?
            .into_iter()
            .find(|b| b.id == id && b.source.device == self.id && b.source.control == control)
            .ok_or("Missing or reassigned bank binding")?;
        let r = &self.router;
        if matches!(
            r.plan.banks[r.active].controls.get(control),
            Some(Assignment::Selected(_))
        ) && !matches!(&binding.target,Target::Public(reference)|Target::Button{reference,..} if Some(&reference.instance)==r.selected.as_ref())
        {
            return Err("Binding no longer belongs to selected instance".into());
        }
        Ok(binding)
    }

    /// Capture only, based on accepted state. Never echo a physical sample or a preview.
    pub fn feedback(
        &self,
        host: &EngineSession,
        control: &str,
        capability: Option<Output>,
    ) -> Result<Option<Feedback>, String> {
        let r = &self.router;
        let (true, Some(output), Some(id)) = (r.ready(), capability, r.binding(control)) else {
            return Ok(None);
        };
        let project = host.engine.project();
        if host.engine.revision() != self.checked_revision
            && Plans::read(project)?
                .as_ref()
                .and_then(|p| p.devices.get(&self.id))
                != Some(&r.plan)
        {
            return Err("Bank plan changed, reopen device".into());
        }
        let binding = self.resolve(project, control, id)?;
        let normalized = match (&binding.target, output) {
            (Target::Live(Live::Pad { index }), Output::PadLed) => {
                if host.engine.host().pads.get(index) == Some(&true) {
                    1.
                } else {
                    0.
                }
            }
            (Target::Button { reference, .. }, Output::PadLed) => {
                f64::from(host.engine.held(reference))
            }
            (Target::Button { .. }, _) | (Target::Live(_), _) | (_, Output::PadLed) => {
                return Ok(None)
            }
            _ => {
                let (response, base) = binding.read(project)?;
                let value = match &binding.target {
                    Target::Public(target) => host.engine.gestures.value(target).unwrap_or(base),
                    _ => base,
                };
                let [lo, hi] = response.range;
                if !(lo..=hi).contains(&value) {
                    return Ok(None);
                }
                if response.log {
                    (value.ln() - lo.ln()) / (hi.ln() - lo.ln())
                } else {
                    (value - lo) / (hi - lo)
                }
            }
        };
        Ok(r.feedback(control, Some(output), Some(normalized)))
    }

    pub fn dispatch(
        &mut self,
        host: &mut EngineSession,
        runtime: &mut Runtime,
        input: Input<'_>,
    ) -> Result<Option<Effect>, String> {
        let r = &self.router;
        if input.grant_epoch != self.grant_epoch
            || input.origin != Origin::Input
            || input.epoch != r.epoch
            || !r.connected
            || !r.ready
            || r.last.is_some_and(|s| input.sequence <= s)
        {
            return Ok(None);
        }
        let project = host.engine.project();
        if host.engine.revision() != self.checked_revision
            && Plans::read(project)?
                .as_ref()
                .and_then(|p| p.devices.get(&self.id))
                != Some(&r.plan)
        {
            self.change(host, runtime, Change::Loss)?;
            return Err("Bank plan changed, reopen device".into());
        }
        self.checked_revision = host.engine.revision();
        // P2 retains the binding and checks the starting revision for the stroke.
        let edge = if matches!(input.gesture, Gesture::Start { .. }) {
            let Some(id) = r.binding(input.control) else {
                return Ok(None);
            };
            let binding = match self.resolve(project, input.control, id) {
                Ok(b) => b,
                Err(e) => {
                    runtime.invalidate(host, id)?;
                    return Err(e);
                }
            };
            if matches!(
                binding.target,
                Target::Live(Live::Pad { .. }) | Target::Button { .. }
            ) {
                Edge::Down
            } else {
                Edge::Continuous
            }
        } else if r.down.contains(input.control) || r.blocked.contains(input.control) {
            if matches!(input.gesture, Gesture::Update { .. }) {
                return Ok(None);
            }
            Edge::Up
        } else {
            Edge::Continuous
        };
        let Some(id) = self.router.route(
            input.epoch,
            input.sequence,
            input.origin,
            input.control,
            edge,
        ) else {
            return Ok(None);
        };
        runtime
            .gesture(host, id, input.gesture, input.expected)
            .map(Some)
    }
}
impl Device {
    pub(super) fn inherit_barriers(&mut self, old: &Self) {
        self.router.blocked.clone_from(&old.router.blocked);
        self.router.active = self
            .router
            .plan
            .banks
            .iter()
            .position(|bank| bank.id == old.router.bank())
            .unwrap_or(0);
    }
}
