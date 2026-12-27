//! Fixed input assignments. Only the session accepts edits.
mod profile;
use crate::{engine::Command, inputs::Event, model::Result, runtime::EngineSession};
pub use profile::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Response {
    pub range: [f64; 2],
    pub log: bool,
}
impl Response {
    pub fn map(self, x: f64) -> Result<f64> {
        let [lo, hi] = self.range;
        if !(0. ..=1.).contains(&x)
            || !lo.is_finite()
            || !hi.is_finite()
            || lo >= hi
            || self.log && lo <= 0.
        {
            return Err("Invalid normalized value or response range".into());
        }
        Ok(if x == 0. {
            lo
        } else if x == 1. {
            hi
        } else if self.log {
            ((1. - x) * lo.ln() + x * hi.ln()).exp()
        } else {
            (1. - x) * lo + x * hi
        })
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(tag = "phase", rename_all = "snake_case", deny_unknown_fields)]
pub enum Gesture {
    Start { value: f64 },
    Update { value: f64 },
    End,
    Cancel,
}
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Effect {
    Idle,
    Waiting,
    Unreachable,
    Preview(f64),
    Commit(f64),
}
#[derive(Default)]
pub struct Drag {
    active: Option<Stroke>,
}
struct Stroke {
    response: Response,
    accepted: f64,
    physical: f64,
    engaged: bool,
}
impl Drag {
    pub fn physical(&self) -> Option<f64> {
        self.active.as_ref().map(|s| s.physical)
    }
    pub fn cancel(&mut self) {
        self.active = None;
    }
    pub fn step(&mut self, event: Gesture, response: Response, accepted: f64) -> Result<Effect> {
        if matches!(event, Gesture::Cancel) {
            self.cancel();
            return Ok(Effect::Idle);
        }
        // Snap round-trip error at pickup, so a no-op drag does not author a revision.
        let at_base = |x: f64| (x - accepted).abs() <= 8. * f64::EPSILON * accepted.abs();
        let previous = self.active.take();
        let (value, engaged) = match (event, previous) {
            (Gesture::Start { value }, None) => (value, false),
            (Gesture::Update { .. } | Gesture::End, Some(s)) => {
                let value = if let Gesture::Update { value } = event {
                    value
                } else {
                    s.physical
                };
                if s.accepted != accepted || s.response != response {
                    return Err("Target changed, restart pickup".into());
                }
                if matches!(event, Gesture::End) {
                    return Ok(if s.engaged {
                        let mapped = response.map(value)?;
                        Effect::Commit(if at_base(mapped) { accepted } else { mapped })
                    } else {
                        Effect::Idle
                    });
                }
                let old = response.map(s.physical)?;
                let next = response.map(value)?;
                (
                    value,
                    s.engaged
                        || (old <= accepted && accepted <= next)
                        || (next <= accepted && accepted <= old),
                )
            }
            _ => return Err("Restart gesture after a missing or duplicate start".into()),
        };
        if !accepted.is_finite() {
            return Err("Invalid accepted value".into());
        }
        let mapped = response.map(value)?;
        let [lo, hi] = response.range;
        let reachable = (lo..=hi).contains(&accepted);
        let engaged = reachable && (engaged || at_base(mapped));
        self.active = Some(Stroke {
            response,
            accepted,
            physical: value,
            engaged,
        });
        Ok(if !reachable {
            Effect::Unreachable
        } else if engaged {
            Effect::Preview(mapped)
        } else {
            Effect::Waiting
        })
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Live {
    Pad { index: usize },
    Controller { index: usize, reset: Option<f64> },
}
impl Live {
    pub fn send(&self, host: &mut EngineSession, value: f64) -> Result<()> {
        if !(0. ..=1.).contains(&value) {
            return Err("Expected normalized live input".into());
        }
        let event = match *self {
            Self::Pad { index } => Event::Pad {
                index,
                pressed: value > 0.,
            },
            Self::Controller { index, .. } => Event::Controller { index, value },
        };
        host.command(Command::Input { event }, None).map(|_| ())
    }
    pub fn disconnect(&self, host: &mut EngineSession) -> Result<()> {
        match *self {
            Self::Pad { .. } => self.send(host, 0.),
            Self::Controller { reset: Some(x), .. } => self.send(host, x),
            _ => Ok(()),
        }
    }
}
mod assignments;
#[cfg(test)]
mod tests;
pub use assignments::*;
mod runtime;
pub use runtime::Runtime;
pub(crate) mod macros;
mod midi;
#[cfg(test)]
mod replay;
pub use midi::*;
#[cfg(test)]
mod continuous;
#[cfg(test)]
mod midi_tests;
