//! Transient draft owned by the native evaluation thread.
use crate::{
    engine::{Command, Engine},
    model::Snapshot,
};
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

const TTL: Duration = Duration::from_secs(15);

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Control {
    Start {
        expected_revision: u64,
    },
    Update {
        lease: String,
        expected_revision: u64,
        seq: u64,
        command: Box<Command>,
    },
    Keepalive {
        lease: String,
    },
    Cancel {
        lease: String,
    },
    Commit {
        lease: String,
        expected_revision: u64,
        seq: u64,
    },
    Capture {
        lease: String,
        expected_revision: u64,
        seq: u64,
        name: String,
        targets: Option<Vec<Target>>,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Target {
    fixture: String,
    layer: usize,
}

#[derive(Serialize)]
pub(crate) struct Status {
    version: u8,
    revision: u64,
    active: bool,
    expires_in_ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    lease: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    seq: Option<u64>,
}

pub(crate) type Reply = Result<Status, (StatusCode, String)>;

struct Lease {
    token: String,
    base: u64,
    generation: u64,
    expires: Instant,
    seq: u64,
    draft: Engine,
    owner: Option<crate::remote::Grant>,
}

#[derive(Default)]
pub(crate) struct Preview {
    lease: Option<Lease>,
}

fn err(status: StatusCode, text: impl Into<String>) -> (StatusCode, String) {
    (status, text.into())
}

pub(crate) fn editable(command: &Command, depth: usize) -> bool {
    if depth >= 8 {
        return false;
    }
    match command {
        Command::SetProperty { fixture, .. }
        | Command::SetWledEffect { fixture, .. }
        | Command::SetNodeBypassed { fixture, .. }
        | Command::SetDriver { fixture, .. }
        | Command::SetDriverRange { fixture, .. }
        | Command::ClearDriverRange { fixture, .. }
        | Command::AddInput { fixture, .. }
        | Command::WrapNode { fixture, .. }
        | Command::MoveNode { fixture, .. }
        | Command::DeleteNode { fixture, .. }
        | Command::ReplaceChildren { fixture, .. }
        | Command::SetLayerEnabled { fixture, .. }
        | Command::ReplaceLayer { fixture, .. }
        | Command::SetDimmer { fixture, .. } => fixture != "__director",
        Command::ApplyContent { entries } => {
            entries.iter().all(|entry| entry.fixture != "__director")
        }
        Command::Batch { commands } => {
            commands.len() <= 512 && commands.iter().all(|child| editable(child, depth + 1))
        }
        _ => false,
    }
}

impl Preview {
    pub(crate) fn active(&mut self, engine: &Engine, now: Instant) -> bool {
        self.reconcile(engine, now);
        self.lease.is_some()
    }
    pub(crate) fn clear(&mut self) {
        self.lease = None;
    }

    fn reconcile(&mut self, engine: &Engine, now: Instant) {
        if self.lease.as_ref().is_some_and(|lease| {
            now >= lease.expires
                || lease.owner.as_ref().is_some_and(|g| !g.valid())
                || engine.revision() != lease.base
                || engine.plugins().state.generation != lease.generation
        }) {
            self.clear();
        }
    }

    fn status(&self, engine: &Engine, now: Instant, owner: bool) -> Status {
        let lease = self.lease.as_ref();
        Status {
            version: 1,
            revision: engine.revision(),
            active: lease.is_some(),
            expires_in_ms: lease.map_or(0, |lease| {
                lease.expires.saturating_duration_since(now).as_millis() as u64
            }),
            lease: lease.filter(|_| owner).map(|lease| lease.token.clone()),
            seq: lease.filter(|_| owner).map(|lease| lease.seq),
        }
    }

    pub(crate) fn performance(
        &mut self,
        engine: &mut Engine,
        control: Option<crate::performance::Control>,
    ) -> Result<serde_json::Value, String> {
        use crate::performance::Control;
        match control {
      None=>Ok(engine.performance_status()),
      Some(Control::Capture{..}|Control::Promote{..}|Control::CaptureParameters{..}|Control::PromoteParameters{..}|Control::ApplyMacro{..}) if self.active(engine,Instant::now())=>Err("Revision conflict: close the installation preview before changing authored performance data".into()),
      Some(c)=>engine.control_performance(c)
    }
    }
    pub(crate) fn paired(
        &mut self,
        engine: &mut Engine,
        now: Instant,
        control: Option<Control>,
        grant: &crate::remote::Grant,
    ) -> Reply {
        self.reconcile(engine, now);
        let start = matches!(control, Some(Control::Start { .. }));
        if control.is_some()
            && !start
            && !self
                .lease
                .as_ref()
                .and_then(|l| l.owner.as_ref())
                .is_some_and(|g| g.same(grant))
        {
            return Err(err(StatusCode::FORBIDDEN, "Preview owner required"));
        }
        let status = self.control(engine, now, control)?;
        if start {
            if let Some(lease) = self.lease.as_mut() {
                lease.owner = Some(grant.clone());
            }
        }
        Ok(status)
    }
    pub(crate) fn control(
        &mut self,
        engine: &mut Engine,
        now: Instant,
        request: Option<Control>,
    ) -> Reply {
        self.reconcile(engine, now);
        let Some(request) = request else {
            return Ok(self.status(engine, now, false));
        };
        if let Control::Start { expected_revision } = request {
            if expected_revision != engine.revision() || self.lease.is_some() {
                return Err(err(
                    StatusCode::CONFLICT,
                    "Revision changed or preview already leased",
                ));
            }
            let mut bytes = [0_u8; 32];
            getrandom::fill(&mut bytes)
                .map_err(|_| err(StatusCode::SERVICE_UNAVAILABLE, "Lease unavailable"))?;
            let token = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
            self.lease = Some(Lease {
                token,
                base: engine.revision(),
                generation: engine.plugins().state.generation,
                expires: now + TTL,
                seq: 0,
                draft: engine.fork_installation_preview(),
                owner: None,
            });
            return Ok(self.status(engine, now, true));
        }
        let token = match &request {
            Control::Update { lease, .. }
            | Control::Keepalive { lease }
            | Control::Cancel { lease }
            | Control::Commit { lease, .. }
            | Control::Capture { lease, .. } => lease,
            Control::Start { .. } => unreachable!(),
        };
        let lease = self
            .lease
            .as_mut()
            .ok_or_else(|| err(StatusCode::CONFLICT, "Preview expired or its base changed"))?;
        if token != &lease.token {
            return Err(err(StatusCode::FORBIDDEN, "Preview lease does not match"));
        }
        match request {
            Control::Update {
                expected_revision,
                seq,
                command,
                ..
            } => {
                if expected_revision != lease.base || Some(seq) != lease.seq.checked_add(1) {
                    return Err(err(
                        StatusCode::CONFLICT,
                        "Preview base or next sequence does not match",
                    ));
                }
                if !editable(&command, 0) {
                    return Err(err(
                        StatusCode::UNPROCESSABLE_ENTITY,
                        "Command is unavailable in preview",
                    ));
                }
                if lease.owner.is_some() {
                    lease.draft.remote_edit(*command, true)
                } else {
                    lease.draft.update_installation_preview(*command)
                }
                .map_err(|e| err(StatusCode::UNPROCESSABLE_ENTITY, e))?;
                lease.seq = seq;
                lease.expires = now + TTL;
            }
            Control::Keepalive { .. } => lease.expires = now + TTL,
            Control::Cancel { .. } => self.clear(),
            Control::Commit {
                expected_revision,
                seq,
                ..
            } => {
                if expected_revision != lease.base || seq != lease.seq {
                    return Err(err(
                        StatusCode::CONFLICT,
                        "Preview base or last sequence does not match",
                    ));
                }
                let draft = self.lease.take().expect("authorized lease").draft;
                engine
                    .commit_installation_preview(draft)
                    .map_err(|e| err(StatusCode::CONFLICT, e))?;
            }
            Control::Capture {
                expected_revision,
                seq,
                name,
                targets,
                ..
            } => {
                if expected_revision != lease.base || seq != lease.seq {
                    return Err(err(
                        StatusCode::CONFLICT,
                        "Preview base or last sequence does not match",
                    ));
                }
                let draft = lease.draft.project();
                let project = if let Some(targets) = targets {
                    if targets.is_empty() || targets.len() > 512 {
                        return Err(err(
                            StatusCode::UNPROCESSABLE_ENTITY,
                            "Select 1 to 512 layers",
                        ));
                    }
                    let mut project = engine.project().clone();
                    let mut seen = std::collections::BTreeSet::new();
                    for Target { fixture, layer } in targets {
                        if layer >= crate::model::MAX_LAYERS
                            || !seen.insert((fixture.clone(), layer))
                        {
                            return Err(err(
                                StatusCode::UNPROCESSABLE_ENTITY,
                                "Invalid or duplicate layer",
                            ));
                        }
                        let source = draft.content.get(&fixture).ok_or_else(|| {
                            err(StatusCode::UNPROCESSABLE_ENTITY, "Unknown fixture")
                        })?;
                        let target = project.content.entry(fixture).or_default();
                        target.resize_with(target.len().max(layer + 1), || None);
                        target[layer] = source.get(layer).cloned().flatten();
                    }
                    project
                } else {
                    draft.clone()
                };
                engine
                    .capture_checkpoint(name, project)
                    .map_err(|e| err(StatusCode::UNPROCESSABLE_ENTITY, e))?;
                lease.base = engine.revision();
                lease.expires = now + TTL;
            }
            Control::Start { .. } => unreachable!(),
        }
        let mut status = self.status(engine, now, true);
        status.lease = None;
        Ok(status)
    }

    pub(crate) fn evaluate(
        &mut self,
        engine: &Engine,
        now: Instant,
        dt: f64,
        live: &Snapshot,
    ) -> Option<(Instant, Snapshot)> {
        self.reconcile(engine, now);
        let lease = self.lease.as_mut()?;
        lease.draft.tick_installation_preview(engine, dt);
        if lease.seq == 0
            || live.blackout
            || live.channel_test.is_some()
            || live.debug_focus.is_some()
        {
            return None;
        }
        Some((lease.expires, lease.draft.snapshot()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Project;

    #[test]
    fn expiry_and_revision_changes_discard_draft_before_commit() {
        let mut engine = Engine::new(Project::demo()).unwrap();
        let mut preview = Preview::default();
        let now = Instant::now();
        let start = || {
            Some(Control::Start {
                expected_revision: 0,
            })
        };
        let acquired = preview.control(&mut engine, now, start()).unwrap();
        let token = acquired.lease.unwrap();
        let update = |token: String| {
            Some(Control::Update {
                lease: token,
                expected_revision: 0,
                seq: 1,
                command: Box::new(Command::SetDimmer {
                    fixture: "fixture-1".into(),
                    value: 0.25,
                }),
            })
        };
        preview
            .control(&mut engine, now, update(token.clone()))
            .unwrap();
        preview
            .control(
                &mut engine,
                now + Duration::from_secs(10),
                Some(Control::Keepalive {
                    lease: token.clone(),
                }),
            )
            .unwrap();
        assert!(
            preview
                .control(&mut engine, now + TTL, None)
                .unwrap()
                .active
        );
        assert!(
            !preview
                .control(&mut engine, now + TTL + Duration::from_secs(10), None)
                .unwrap()
                .active
        );
        let later = now + TTL + Duration::from_secs(11);
        assert_eq!(
            preview
                .control(
                    &mut engine,
                    later,
                    Some(Control::Commit {
                        lease: token,
                        expected_revision: 0,
                        seq: 1,
                    })
                )
                .err()
                .unwrap()
                .0,
            StatusCode::CONFLICT
        );
        assert_eq!(engine.project().fixtures[0].dimmer, 1.);
        let acquired = preview.control(&mut engine, later, start()).unwrap();
        preview
            .control(&mut engine, later, update(acquired.lease.unwrap()))
            .unwrap();
        engine
            .apply(Command::SetDimmer {
                fixture: "fixture-1".into(),
                value: 0.5,
            })
            .unwrap();
        assert!(preview
            .evaluate(&engine, later, 0., &engine.snapshot())
            .is_none());
        assert!(!preview.control(&mut engine, later, None).unwrap().active);
        assert_eq!(engine.project().fixtures[0].dimmer, 0.5);
        assert_eq!(engine.checkpoint().undo.len(), 1);
    }
}
