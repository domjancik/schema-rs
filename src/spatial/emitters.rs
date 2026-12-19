//! Typed, composable contributions carried by ordinary result banks.
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Payload {
    Fuel {
        rate: f64,
        radius: f64,
    },
    Sparks {
        rate: f64,
        radius: f64,
        velocity: [f64; 3],
        lifetime: f64,
    },
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Emitter {
    pub key: String,
    pub system: String,
    pub fixture: String,
    pub position: [f64; 3],
    pub follows_fixture: bool,
    pub payload: Payload,
}
impl Emitter {
    pub(crate) fn validate(&self) -> Result<(), String> {
        let (rate, radius, velocity, life) = match self.payload {
            Payload::Fuel { rate, radius } => (rate, radius, [0.; 3], 1.),
            Payload::Sparks {
                rate,
                radius,
                velocity,
                lifetime,
            } => (rate, radius, velocity, lifetime),
        };
        if self.key.len() > 512
            || self.system.len() > 512
            || self.fixture.len() > 100
            || self
                .position
                .iter()
                .any(|v| !v.is_finite() || v.abs() > 1e6)
            || !rate.is_finite()
            || !(0. ..=10000.).contains(&rate)
            || !radius.is_finite()
            || !(0. ..=1000.).contains(&radius)
            || radius == 0.
            || velocity.iter().any(|v| !v.is_finite() || v.abs() > 1000.)
            || !life.is_finite()
            || !(0. ..=60.).contains(&life)
            || life == 0.
        {
            return Err("Invalid typed spatial emitter".into());
        }
        Ok(())
    }
}
