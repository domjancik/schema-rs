//! Transient, opt-in position control. Ownership and smoothing never survive a restart.
use crate::{clock::Instant, model::Result};
use std::{collections::BTreeMap, time::Duration};
type V = [f64; 3];
const TTL: Duration = Duration::from_secs(2);

#[derive(Clone, Debug)]
pub struct Lease {
    pub owner: String,
    pub position: V,
    expires: Instant,
}
#[derive(Clone, Default)]
pub struct Registry(BTreeMap<String, Lease>);

fn identifier(s: &str, max: usize) -> bool {
    !s.is_empty()
        && s.len() <= max
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
}
pub fn validate(name: &str, owner: &str, position: Option<V>) -> Result<()> {
    if !identifier(name, 96)
        || !identifier(owner, 64)
        || position.is_some_and(|p| p.iter().any(|v| !v.is_finite() || v.abs() > 1e6))
    {
        return Err("Invalid position takeover input".into());
    }
    Ok(())
}
impl Registry {
    pub fn active_at(&self, name: &str, now: Instant) -> Option<&Lease> {
        self.0.get(name).filter(|l| l.expires > now)
    }
    pub fn update_at(
        &mut self,
        name: &str,
        owner: &str,
        position: Option<V>,
        now: Instant,
    ) -> Result<()> {
        validate(name, owner, position)?;
        if self.active_at(name, now).is_some_and(|l| l.owner != owner) {
            return if position.is_none() {
                Ok(())
            } else {
                Err("Position control is held by another controller".into())
            };
        }
        self.0.retain(|_, l| l.expires > now);
        if let Some(position) = position {
            if self.0.len() >= 32 && !self.0.contains_key(name) {
                return Err("Position takeover exceeds 32 active controls".into());
            }
            self.0.insert(
                name.into(),
                Lease {
                    owner: owner.into(),
                    position,
                    expires: now + TTL,
                },
            );
        } else {
            self.0.remove(name);
        }
        Ok(())
    }
}

#[derive(Clone, Default)]
pub struct Follower {
    name: String,
    last: Option<(Instant, V)>,
    live: bool,
    returning: Option<(Instant, V)>,
    status: Option<Status>,
}
#[derive(Clone, Debug, serde::Serialize)]
pub struct Status {
    pub input: String,
    pub phase: String,
    pub owner: Option<String>,
    pub automatic_position: V,
    pub position: V,
}
pub struct Sample {
    pub position: V,
    pub phase: &'static str,
}
impl Follower {
    pub fn status(&self) -> Option<&Status> {
        self.status.as_ref()
    }
    pub fn sample_at(
        &mut self,
        name: &str,
        automatic: V,
        lease: Option<&Lease>,
        attack: f64,
        release: f64,
        now: Instant,
    ) -> Sample {
        if self.name != name {
            *self = Self {
                name: name.into(),
                ..Self::default()
            };
        }
        let (last_time, previous) = self.last.unwrap_or((now, automatic));
        let (position, phase) = if let Some(lease) = lease {
            self.returning = None;
            let dt = now.saturating_duration_since(last_time).as_secs_f64();
            let amount = if attack <= 0. {
                1.
            } else {
                1. - (-dt / attack).exp()
            };
            (
                std::array::from_fn(|i| previous[i] + (lease.position[i] - previous[i]) * amount),
                "live",
            )
        } else {
            if self.live {
                self.returning = Some((now, previous));
            }
            if let Some((start, from)) = self.returning {
                let t = if release <= 0. {
                    1.
                } else {
                    (now.saturating_duration_since(start).as_secs_f64() / release).clamp(0., 1.)
                };
                if t >= 1. {
                    self.returning = None;
                    (automatic, "automatic")
                } else {
                    let amount = t * t * (3. - 2. * t);
                    (
                        std::array::from_fn(|i| from[i] + (automatic[i] - from[i]) * amount),
                        "returning",
                    )
                }
            } else {
                (automatic, "automatic")
            }
        };
        self.live = lease.is_some();
        self.last = Some((now, position));
        self.status = Some(Status {
            input: name.into(),
            phase: phase.into(),
            owner: lease.map(|l| l.owner.clone()),
            automatic_position: automatic,
            position,
        });
        Sample { position, phase }
    }
}

pub(crate) fn validate_node(node: &crate::model::Node) -> Result<()> {
    if node.behavior != "Modify.Position.Takeover" {
        return Ok(());
    }
    let mut p = crate::scenic::node_defaults(node)?;
    p.extend(node.properties.clone());
    if !p["Input"].as_str().is_some_and(|s| identifier(s, 96)) {
        return Err("Position takeover requires an input identifier".into());
    }
    let min = crate::scenic::vector(&p["Minimum"])?;
    let max = crate::scenic::vector(&p["Maximum"])?;
    if (0..3).any(|i| min[i] > max[i] || min[i].abs() > 1e6 || max[i].abs() > 1e6)
        || ["Attack", "Release"].iter().any(|k| {
            !p[*k]
                .as_f64()
                .is_some_and(|v| v.is_finite() && (0. ..=10.).contains(&v))
        })
    {
        return Err("Invalid takeover bounds or smoothing time".into());
    }
    Ok(())
}
