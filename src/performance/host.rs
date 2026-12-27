//! Session-local routing. No grant, device state or sample is serialized.
use super::*;
use crate::{
    bindings::{Effect, Runtime},
    model::Result,
};
use std::sync::Arc;

#[derive(Clone)]
pub struct Lease {
    epoch: u64,
    valid: Arc<dyn Fn() -> bool + Send + Sync>,
}
impl Lease {
    pub fn new(epoch: u64, valid: impl Fn() -> bool + Send + Sync + 'static) -> Self {
        Self {
            epoch,
            valid: Arc::new(valid),
        }
    }
}

struct Slot {
    device: Device,
    lease: Option<Lease>,
    revoked: bool,
}
impl Slot {
    fn valid(&self) -> bool {
        !self.revoked && self.lease.as_ref().is_none_or(|l| (l.valid)())
    }
}
#[derive(Default)]
pub(crate) struct Banks {
    slots: BTreeMap<String, Slot>,
    runtime: Runtime,
}
impl Banks {
    pub(crate) fn active(&self) -> bool {
        !self.slots.is_empty()
    }
    fn get(&mut self, id: &str) -> Result<&mut Slot> {
        self.slots
            .get_mut(id)
            .filter(|s| s.valid())
            .ok_or_else(|| "Inactive bank device".into())
    }
}
impl EngineSession {
    // P2 can re-enter command() for live input and the final authored edit.
    // Move the registry out only for this synchronous call.
    fn with_banks<T>(&mut self, f: impl FnOnce(&mut Self, &mut Banks) -> Result<T>) -> Result<T> {
        let mut banks = std::mem::take(&mut self.banks);
        let result = f(self, &mut banks);
        self.banks = banks;
        result
    }
    /// Trusted host handoff. Each replacement requires a fresh grant and refresh.
    pub fn open_bank_device(
        &mut self,
        id: &str,
        owner: Owner<'_>,
        lease: Option<Lease>,
    ) -> Result<()> {
        self.service_banks()?;
        if lease
            .as_ref()
            .is_some_and(|l| l.epoch != owner.grant_epoch || !(l.valid)())
        {
            return Err("Invalid bank lease".into());
        }
        let mut device = Device::open(self, id, owner)?;
        self.with_banks(|s, b| {
            if let Some(old) = b.slots.get_mut(id) {
                if old.device.owner().grant_epoch >= owner.grant_epoch {
                    return Err("Fresh bank grant required".into());
                }
                old.device.change(s, &mut b.runtime, Change::Loss)?;
                device.inherit_barriers(&old.device);
            }
            b.slots.insert(
                id.into(),
                Slot {
                    device,
                    lease,
                    revoked: false,
                },
            );
            Ok(())
        })
    }
    pub fn bank_router(&self, id: &str) -> Option<&Router> {
        self.banks
            .slots
            .get(id)
            .filter(|slot| slot.valid())
            .map(|slot| slot.device.router())
    }
    pub fn refresh_bank(&mut self, id: &str, owner: Owner<'_>) -> Result<Published> {
        self.service_banks()?;
        self.with_banks(|s, b| b.get(id)?.device.refresh(owner, s))
    }
    pub fn change_bank(&mut self, id: &str, change: Change<'_>) -> Result<()> {
        self.service_banks()?;
        if matches!(change, Change::Rotate(_)) {
            return Err("Use open_bank_device to replace a lease".into());
        }
        self.with_banks(|s, b| {
            let slot = b
                .slots
                .get_mut(id)
                .filter(|slot| slot.valid())
                .ok_or("Inactive bank device")?;
            slot.device.change(s, &mut b.runtime, change)
        })
    }
    pub fn bank_input(&mut self, id: &str, input: Input<'_>) -> Result<Option<Effect>> {
        self.service_banks()?;
        self.with_banks(|s, b| {
            let Some(slot) = b.slots.get_mut(id).filter(|slot| slot.valid()) else {
                return Ok(None);
            };
            slot.device.dispatch(s, &mut b.runtime, input)
        })
    }
    pub fn bank_feedback(
        &self,
        id: &str,
        control: &str,
        output: Option<Output>,
    ) -> Result<Option<Feedback>> {
        let Some(slot) = self.banks.slots.get(id).filter(|slot| slot.valid()) else {
            return Ok(None);
        };
        slot.device.feedback(self, control, output)
    }
    pub fn bank_state(&self, binding: &str) -> (Option<f64>, Effect) {
        self.banks.runtime.state(binding)
    }
    /// Also callable by a paused host's event pump, without ticking the clock.
    pub fn service_banks(&mut self) -> Result<()> {
        if self
            .banks
            .slots
            .values()
            .all(|slot| slot.revoked || slot.valid())
        {
            return Ok(());
        }
        self.with_banks(|s, b| {
            let mut result = Ok(());
            for slot in b
                .slots
                .values_mut()
                .filter(|slot| !slot.revoked && !slot.valid())
            {
                slot.revoked = true;
                slot.lease = None;
                result = result.and(slot.device.change(s, &mut b.runtime, Change::Loss));
            }
            result
        })
    }
    pub(crate) fn recall_banks(&mut self) -> Result<()> {
        if !self.banks.active() {
            return Ok(());
        }
        self.with_banks(|s, b| {
            let mut result = Ok(());
            for slot in b.slots.values_mut().filter(|slot| slot.valid()) {
                result = result.and(slot.device.change(s, &mut b.runtime, Change::Recall));
            }
            result
        })
    }
}
