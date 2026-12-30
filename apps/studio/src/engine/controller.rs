//! Synthetic controller shares the same engine routes as MIDI. Never dispatch
//! the same packet to both fixed bindings and a bank.
use super::*;
use schema_rs::{
    bindings::{Effect, Gesture, Origin, Runtime},
    performance::banks::{Change, Input, Owner, Plans},
};
#[derive(Default)]
pub(super) struct Controller {
    fixed: Runtime,
    active: Option<Active>,
    epoch: u64,
    seq: u64,
}
struct Active {
    device: String,
    binding: String,
    control: String,
    bank: Option<u64>,
    revision: u64,
}
impl Controller {
    fn dispatch(&mut self, s: &mut EngineSession, g: Gesture) -> Result<Effect, String> {
        let a = self.active.as_ref().ok_or("Control released")?;
        if let Some(epoch) = a.bank {
            self.seq += 1;
            s.bank_input(
                &a.device,
                Input {
                    epoch,
                    grant_epoch: self.epoch,
                    sequence: self.seq,
                    origin: Origin::Input,
                    control: &a.control,
                    gesture: g,
                    expected: a.revision,
                },
            )?
            .ok_or_else(|| "Stale controller route".to_owned())
        } else {
            self.fixed.gesture(s, &a.binding, g, a.revision)
        }
    }
    pub(super) fn before_project(
        &mut self,
        session: &mut EngineSession,
        current: &Project,
        next: &Project,
    ) -> Result<(), String> {
        self.cancel(session);
        if current.authoring == next.authoring {
            return Ok(());
        }
        let profile = schema_rs::bindings::active_profile;
        let previous = profile(current.authoring.as_ref())?;
        if previous != profile(next.authoring.as_ref())? {
            if session.bank_router(&previous.id).is_some() {
                session.change_bank(&previous.id, Change::Loss)?;
            }
            self.fixed.disconnect(session, &previous.id)?;
        }
        Ok(())
    }
    pub(super) fn cancel(&mut self, s: &mut EngineSession) {
        if self.active.is_some() {
            let _ = self.dispatch(s, Gesture::Cancel);
            self.active = None
        }
    }
}
impl Mixer {
    pub(super) fn controller_sample(&mut self, v: &Value) -> Result<(), String> {
        let c = &mut self.controller;
        let phase = v["phase"].as_str().ok_or("Invalid packet")?;
        let value = v["value"].as_f64().unwrap_or(0.);
        if phase == "cancel" {
            c.cancel(&mut self.session);
            return Ok(());
        }
        let requested = v["device"].as_str().ok_or("Missing controller source")?;
        if phase != "begin"
            && !c.active.as_ref().is_some_and(|a| {
                a.device == requested && v["binding"] == a.binding && v["control"] == a.control
            })
        {
            return Err("Controller gesture changed".into());
        }
        if phase == "begin" {
            c.cancel(&mut self.session);
            if self.read.remote_edit {
                return Err("Controller changed the project. Restart pickup".into());
            }
            let profile = schema_rs::bindings::active_profile(self.live.authoring.as_ref())?;
            if profile.id != requested {
                return Err("Controller profile changed".into());
            }
            let control = v["control"].as_str().ok_or("Missing control")?.to_owned();
            let binding = v["binding"].as_str().ok_or("Missing binding")?.to_owned();
            // The persisted source owns routing, even when the picker changes
            // between pointer samples. Never infer a device from a control ID.
            let device = schema_rs::bindings::assignments(&self.live)?
                .into_iter()
                .find(|b| {
                    b.id == binding && b.source.control == control && b.source.device == requested
                })
                .ok_or("Assignment changed")?
                .source
                .device;
            let mut bank = None;
            if let Some(plan) =
                Plans::read(&self.live)?.and_then(|p| p.devices.get(&device).cloned())
            {
                c.epoch += 1;
                let owner = Owner {
                    name: "studio",
                    grant_epoch: c.epoch,
                };
                let s = &mut self.session;
                s.open_bank_device(&device, owner, None)?;
                s.refresh_bank(&device, owner)?;
                if let Some(id) = v["bank"]
                    .as_str()
                    .filter(|id| plan.banks.iter().any(|b| b.id == *id))
                {
                    s.change_bank(&device, Change::Bank(owner, id))?;
                }
                s.change_bank(&device, Change::Select(owner, v["instance"].as_str()))?;
                let r = s.bank_router(&device).ok_or("Missing bank")?;
                if r.binding(&control) != Some(binding.as_str()) {
                    return Err("Assignment changed".into());
                }
                bank = Some(r.epoch());
            }
            c.active = Some(Active {
                device,
                binding,
                control,
                bank,
                revision: self.revision,
            });
        }
        let effect = c.dispatch(
            &mut self.session,
            match phase {
                "begin" => Gesture::Start { value },
                "update" => Gesture::Update { value },
                "end" => Gesture::End,
                _ => return Err("Invalid packet".into()),
            },
        )?;
        if phase == "begin" && self.session.studio_revision() != self.revision {
            self.revision = self.session.studio_revision();
            if let Some(active) = &mut c.active {
                active.revision = self.revision
            }
            self.resolve_instrument();
            return Ok(());
        }
        if phase == "end" {
            c.active = None;
            self.revision = self.session.studio_revision();
            if matches!(effect, Effect::Commit(_)) {
                self.resolve_instrument()
            }
        }
        Ok(())
    }
}
