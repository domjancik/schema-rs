//! Drive the real engine clock. Only acknowledged commits enter Studio history.
use super::*;
use schema_rs::parameters::{Gesture, ParameterEdit, ParameterRef};
const OWNER: &str = "studio.surface";
pub(super) struct Stroke {
    revision: u64,
    sequence: u64,
    targets: Vec<ParameterRef>,
}

fn samples(c: &Command) -> Result<Vec<(ParameterRef, f64)>, String> {
    let one = |c: &Command| match c {
        Command::Parameter {
            edit: ParameterEdit::Set { reference, value },
        } if value.is_finite() => Ok((reference.clone(), *value)),
        _ => Err("Expected a numeric parameter".to_owned()),
    };
    match c {
        Command::Batch { commands } if (1..=64).contains(&commands.len()) => {
            let values = commands.iter().map(one).collect::<Result<Vec<_>, _>>()?;
            if values
                .iter()
                .enumerate()
                .any(|(i, (target, _))| values[..i].iter().any(|(other, _)| target == other))
            {
                return Err("Repeated parameter in Surface control".into());
            }
            Ok(values)
        }
        _ => Ok(vec![one(c)?]),
    }
}

impl Mixer {
    pub(super) fn surface_button(&mut self, data: &Value) -> Result<(), String> {
        let id = data["id"].as_u64().ok_or("Missing button ID")?;
        let owner = format!("studio.button.{id}");
        if data["pressed"] != true {
            self.session.cancel_parameter_buttons(&owner);
            return Ok(());
        }
        if self.read.remote_edit {
            return Err("Project changed · press again".into());
        }
        let surface =
            schema_rs::surface::load(self.live.authoring.as_ref())?.ok_or("Surface closed")?;
        let widget = surface.root.find(id).ok_or("Button removed")?;
        let action = schema_rs::surface::button(widget)?;
        let target = serde_json::from_value(
            widget
                .properties
                .get("Target")
                .cloned()
                .ok_or("No target")?,
        )
        .map_err(|e| e.to_string())?;
        let revision =
            self.session
                .parameter_button(&owner, target, &action, true, self.revision)?;
        if revision != self.revision {
            self.revision = revision;
            self.resolve_instrument();
        }
        Ok(())
    }
    pub(super) fn cancel_stroke(&mut self) {
        if self.stroke.take().is_some() {
            self.session.cancel_parameter_gestures(OWNER)
        }
    }
    pub(super) fn play_stroke(&mut self, v: &Value) -> Result<(), String> {
        let phase = v["phase"].as_str().ok_or("Missing gesture phase")?;
        if phase == "cancel" {
            self.cancel_stroke();
            return Ok(());
        }
        if self.read.remote_edit {
            return Err("Controller changed the project. Retry the gesture".into());
        }
        let command: Command =
            serde_json::from_value(v["command"].clone()).map_err(|e| e.to_string())?;
        let values = samples(&command)?;
        if phase == "begin" {
            self.cancel_stroke();
            self.stroke = Some(Stroke {
                revision: self.revision,
                sequence: 0,
                targets: values.iter().map(|(t, _)| t.clone()).collect(),
            });
        }
        let stroke = self.stroke.as_mut().ok_or("Gesture ended")?;
        let revision = stroke.revision;
        if self.revision != revision || !stroke.targets.iter().eq(values.iter().map(|(t, _)| t)) {
            return Err("Target changed during gesture".into());
        }
        stroke.sequence += 1;
        if phase == "end" && values.len() > 1 {
            if !stroke
                .targets
                .iter()
                .all(|r| self.session.parameter_gesture_active(OWNER, r))
            {
                return Err("Surface control lost ownership".into());
            }
            self.cancel_stroke();
            let base = self.session.parameter_catalogue();
            if values.iter().any(|(r, v)| {
                !base
                    .iter()
                    .any(|d| d.reference == *r && d.value == Some(*v))
            }) {
                self.revision = self.session.command(command, Some(revision))?;
            }
        } else {
            for (target, value) in values {
                let g = match phase {
                    "begin" => Gesture::Begin { value },
                    "update" => Gesture::Update { value },
                    "end" => Gesture::End { value },
                    _ => return Err("Unknown gesture".into()),
                };
                self.revision =
                    self.session
                        .parameter_gesture(OWNER, target, stroke.sequence, g, revision)?;
            }
        }
        if phase == "end" {
            self.stroke = None;
            self.resolve_instrument()
        }
        Ok(())
    }
    pub(super) fn resolve_instrument(&mut self) {
        let actual = self.session.publication().project;
        if actual != self.live {
            self.resolve(self.live.clone(), &actual);
            self.live = actual;
            self.read.local_edit = true;
        }
    }
}

impl Studio {
    pub(crate) fn send_surface_button(&mut self, id: u64, pressed: bool) {
        self.link.send(Job {
            ack: self.synced,
            serial: self.serial,
            watch: self.doc.watch(),
            views: self.view_sources(),
            debug: self.debug,
            paused: self.paused,
            black: self.black,
            performance: vec![json!({"action":"surface-button","id":id,"pressed":pressed})],
            ..Job::default()
        })
    }
    fn send_stroke(&mut self, phase: &str, command: Option<&Command>) {
        self.link.send(Job {
            ack: self.synced,
            serial: self.serial,
            watch: self.doc.watch(),
            views: self.view_sources(),
            debug: self.debug,
            paused: self.paused,
            black: self.black,
            performance: vec![json!({"action":"instrument","phase":phase,"command":command})],
            ..Job::default()
        })
    }
    pub(crate) fn cancel_play(&mut self) {
        self.tools.surface.pending = None;
        if self.tools.surface.stroke.take().is_some() {
            self.send_stroke("cancel", None)
        }
    }
    pub(crate) fn play_public(&mut self, id: &str, value: f64, end: bool) -> Result<(), String> {
        let reference = self
            .public_descriptor(id)
            .ok_or("Parameter unavailable")?
            .reference;
        self.play_sample(
            Command::Parameter {
                edit: ParameterEdit::Set { reference, value },
            },
            end,
        )
    }
    pub(crate) fn play_sample(&mut self, c: Command, end: bool) -> Result<(), String> {
        if self.preview
            || self.node.previewing()
            || self.desk.open && self.desk.locked
            || self
                .tools
                .surface
                .stroke
                .as_ref()
                .is_some_and(|s| s.2 != self.serial)
        {
            self.cancel_play();
            return Err("Play parameters in an unlocked local project".into());
        }
        self.tools.surface.pending = None;
        if let Some((_, sent, _)) = &self.tools.surface.stroke {
            if !end && self.time - *sent < 0.016 {
                self.tools.surface.pending = Some(c);
                return Ok(());
            }
        } else {
            self.send_stroke("begin", Some(&c));
            self.tools.surface.stroke = Some((c.clone(), self.time, self.serial));
            if !end {
                return Ok(());
            }
        }
        if end {
            self.send_stroke("end", Some(&c));
            self.tools.surface.stroke = None;
        } else {
            self.send_stroke("update", Some(&c));
            self.tools.surface.stroke = Some((c, self.time, self.serial));
        }
        Ok(())
    }
    pub(super) fn instrument_heartbeat(&mut self) {
        self.check_definition_focus();
        self.preview_control_drag();
        if let Some((c, t, serial)) = &self.tools.surface.stroke {
            if self.drag.is_none() || *serial != self.serial {
                self.cancel_play()
            } else if self.time - *t >= 0.5
                || self.time - *t >= 0.016 && self.tools.surface.pending.is_some()
            {
                let latest = self
                    .tools
                    .surface
                    .pending
                    .take()
                    .unwrap_or_else(|| c.clone());
                let _ = self.play_sample(latest, false);
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn job(phase: &str, targets: &[ParameterRef], value: f64) -> Job {
        let mut commands: Vec<_> = targets
            .iter()
            .map(|r| Command::Parameter {
                edit: ParameterEdit::Set {
                    reference: r.clone(),
                    value,
                },
            })
            .collect();
        let command = if commands.len() == 1 {
            commands.pop().unwrap()
        } else {
            Command::Batch { commands }
        };
        Job {
            performance: vec![json!({"action":"instrument","phase":phase,"command":command})],
            ..Default::default()
        }
    }
    #[test]
    fn instrument_frames_change_before_release_and_xy_is_atomic() {
        let p = schema_rs::instrument_package::breathing_demo()
            .unwrap()
            .project;
        let mut baseline = Mixer::new(p.clone());
        let mut m = Mixer::new(p.clone());
        let refs: Vec<_> = schema_rs::parameters::catalogue(&p)
            .into_iter()
            .filter(|d| d.reference.parameter == "speed")
            .map(|d| d.reference)
            .collect();
        assert_eq!(refs.len(), 2);
        for targets in [&refs[..1], &refs[..]] {
            m.frame(Some(job("begin", targets, 0.7)), 0.);
            let r = m.frame(Some(job("end", targets, 0.25)), 0.);
            assert!(r.message.is_empty() && r.sync == 0 && !r.local_edit);
            assert_eq!(m.revision, 0);
            baseline.frame(None, 0.);
            baseline.frame(None, 0.);
        }
        let mut diff = false;
        for i in 0..60 {
            let value = [0.5, 0.8, 1.2][i / 20];
            let r = m.frame(
                Some(job(
                    if i == 0 { "begin" } else { "update" },
                    &refs[..1],
                    value,
                )),
                0.,
            );
            assert!(r.message.is_empty(), "{}", r.message);
            let other = baseline.frame(None, 0.);
            diff |= r.channels != other.channels;
            assert_eq!(
                r.parameters
                    .iter()
                    .find(|d| d.reference == refs[0])
                    .unwrap()
                    .value,
                Some(value)
            );
            assert_eq!(r.sync, 0);
            assert_eq!(m.live, p);
            assert_eq!(m.revision, 0);
        }
        assert!(diff);
        m.frame(Some(job("cancel", &refs[..1], 0.)), 0.);
        assert_eq!(
            m.session
                .parameter_catalogue()
                .iter()
                .find(|d| d.reference == refs[0])
                .unwrap()
                .value,
            Some(0.25)
        );
        m.frame(Some(job("begin", &refs, 0.7)), 0.);
        assert!(m.session.parameter_gesture_active(OWNER, &refs[1]));
        m.session.cancel_parameter_gestures(OWNER);
        m.frame(Some(job("end", &refs, 1.2)), 0.);
        assert_eq!(m.live, p);
        m.frame(Some(job("begin", &refs, 0.7)), 0.);
        let r = m.frame(Some(job("end", &refs, 1.2)), 0.);
        assert!(r.message.is_empty(), "{}", r.message);
        assert_eq!(r.sync, 1);
        assert!(r.local_edit);
        assert_eq!(m.revision, 1);
        m.session.command(Command::Undo, Some(1)).unwrap();
        assert_eq!(m.session.publication().project, p);
    }
}
