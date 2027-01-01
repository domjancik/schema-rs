//! Numeric controls on the active stack. The displayed value and bounds are
//! always re-resolved on the current proposal before applying a step.
use super::{Doc, Scope, Studio, surfaces};
use schema_rs::{
    parameters::{self, Curve, Descriptor, ParameterEdit, ParameterRef},
    runtime::EngineSession,
};
use serde_json::json;

pub(super) fn display(v: f64) -> String {
    if v != 0. && v.abs() < 0.0001 {
        return format!("{v:.3e}");
    }
    format!("{v:.4}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_owned()
}

pub(super) fn slider_value(d: &Descriptor, t: f64) -> Option<f64> {
    let v = schema_rs::bindings::Response {
        range: [d.min, d.max],
        log: d.curve == Curve::Log,
    }
    .map(t)
    .ok()?;
    Some(if d.kind == "integer" { v.round() } else { v })
}

fn next_value(d: &Descriptor, direction: i8) -> Result<f64, String> {
    if !matches!(direction, -1 | 1) {
        return Err("Choose increase or decrease.".into());
    }
    if !d.writable {
        return Err(d
            .reason
            .clone()
            .unwrap_or_else(|| "Read-only parameter.".into()));
    }
    let v = d.value.ok_or("Numeric parameter unavailable.")?;
    let (lo, hi) = (d.min, d.max);
    if !lo.is_finite() || !hi.is_finite() || lo >= hi || !(lo..=hi).contains(&v) {
        return Err("Check the parameter bounds in Inspector.".into());
    }
    let sign = f64::from(direction);
    let next = match d.kind.as_str() {
        "integer" => v + sign,
        "float" if d.curve == Curve::Linear => v + sign * (hi - lo) / 20.,
        "float" if lo > 0. => (v.ln() + sign * (hi.ln() - lo.ln()) / 20.).exp(),
        _ => return Err("Choose a numeric parameter with a valid range.".into()),
    };
    let next = next.clamp(lo, hi);
    if !next.is_finite() || (next - v) * sign <= 0. {
        return Err("Parameter limit reached.".into());
    }
    Ok(next)
}

fn stepped(base: &Doc, reference: ParameterRef, direction: i8) -> Result<(Doc, String), String> {
    let stack = base.stack().ok_or("Select a stack first.")?;
    let d = parameters::stack_catalogue(&base.fixture, base.layer, stack)
        .into_iter()
        .find(|d| d.reference == reference)
        .ok_or("This control is no longer in the active stack.")?;
    let value = next_value(&d, direction)?;
    // Use the engine's public edit to preserve typed storage, LFO conversion,
    // anchors, and controller bindings without touching the live mixer.
    let mut doc = base.clone();
    let mut host = EngineSession::new(doc.project)?;
    host.edit_parameter(ParameterEdit::Set { reference, value }, 0)?;
    doc.project = host.publication().project;
    let title = format!("Adjust {} to {} {}", d.label, display(value), d.unit);
    Ok((doc, title.trim_end().to_owned()))
}

impl Studio {
    pub(super) fn adjust(&mut self, key: &str) -> Result<(), String> {
        let (reference, direction, serial): (ParameterRef, i8, u64) =
            serde_json::from_str(key).map_err(|_| "Invalid parameter control.")?;
        if serial != self.serial {
            return Err("The preview changed. Choose the control again.".into());
        }
        self.stagehand_check()?;
        self.stagehand_validate_context()?;
        if self.stagehand.pending.is_some() {
            return Err("Wait for the current proposal or cancel it.".into());
        }
        let base = match &self.stagehand.draft {
            Some(draft) if draft.awaiting || !draft.visible => {
                return Err("Show the approved preview before adjusting its values.".into());
            }
            Some(draft) => &draft.doc,
            None => &self.doc,
        };
        let (doc, title) = stepped(base, reference, direction)?;
        self.stagehand_control_draft(doc, title)
    }
}

impl Studio {
    pub(super) fn expose_inline(&mut self, payload: &str) -> Result<(), String> {
        self.stagehand_check()?;
        self.check_show_access()?;
        self.stagehand_validate_context()?;
        let (fixture, layer, node, property, serial): (String, usize, u64, String, u64) =
            serde_json::from_str(payload).map_err(|_| "Invalid property.")?;
        let base = self.stagehand_preview_doc().unwrap_or(&self.doc);
        if !self.stagehand.parameters_open
            || self.stagehand.pending.is_some()
            || self.stagehand.draft.is_some() && self.stagehand_preview_doc().is_none()
            || serial != self.serial
            || (fixture.as_str(), layer, node)
                != (base.fixture.as_str(), base.layer, base.selection)
        {
            return Err("Reopen the block and review its controls.".into());
        }
        Scope::from_studio(self).stack_access(base, &fixture)?;
        let mut action = surfaces::local_command(base, "parameter.expose");
        action["property"] = json!(property);
        let (doc, title) = surfaces::run_command(base, &action)?;
        if doc.project != base.project {
            self.stagehand_control_draft(doc, title)?;
        }
        let cards = super::studio_commands::cards(
            &[action],
            self.stagehand_preview_doc().unwrap_or(&self.doc),
        );
        self.stagehand.present_cards(cards);
        Ok(())
    }

    fn inline_slider(&self, payload: &str) -> Option<Descriptor> {
        let (reference, serial): (ParameterRef, u64) = serde_json::from_str(payload).ok()?;
        let doc = self.stagehand_preview_doc().unwrap_or(&self.doc);
        if self.serial != serial
            || self.stagehand.draft.is_some() && self.stagehand_preview_doc().is_none()
        {
            return None;
        }
        Scope::from_studio(self)
            .stack_access(doc, &doc.fixture)
            .ok()?;
        parameters::stack_catalogue(&doc.fixture, doc.layer, doc.stack()?)
            .into_iter()
            .find(|d| {
                d.reference == reference && d.writable && crate::instruments::typed::numeric(d)
            })
    }
    pub(super) fn group_details(&self, id: u64) -> Option<(usize, bool)> {
        let doc = self.stagehand_preview_doc().unwrap_or(&self.doc);
        let group = doc.show.controls.iter().find(|g| g.id == id)?;
        let first = doc.read_group_brightness(id)?;
        Some((
            group.links.len(),
            group
                .links
                .iter()
                .any(|l| l.value(doc).and_then(|v| v.as_f64()) != Some(first)),
        ))
    }

    /// The slider only addresses the reference returned with the current card.
    /// Input events cannot nominate an arbitrary macro or operator control.
    pub(crate) fn stagehand_level(&self, key: &str) -> Option<f64> {
        let st = &self.stagehand;
        if !st.parameters_open || st.pending.is_some() {
            return None;
        }
        self.stagehand_check().ok()?;
        self.check_show_access().ok()?;
        if let Some(payload) = key.strip_prefix("stagehand:param:") {
            return schema_rs::surface::level(&self.inline_slider(payload)?);
        }
        let action = st.control_command.as_ref()?;
        let scope = Scope::from_studio(self);
        let scope = st
            .draft
            .as_ref()
            .map(|d| scope.approved(&d.once))
            .unwrap_or(scope);
        if key != "stagehand:shared" {
            scope.allow("Lighting").ok()?;
        }
        let doc = match &st.draft {
            Some(d) if d.visible && !d.awaiting && d.revision == self.serial => &d.doc,
            Some(_) => return None,
            None => &self.doc,
        };
        super::deck::binding(doc, action).ok()?;
        match (key, action["command"].as_str()?) {
            ("stagehand:shared", "surface.shared") => {
                let spec = surfaces::card_shared(doc, action)?;
                for owner in doc.definition_owners(&spec).ok()? {
                    scope.stack_access(doc, &owner).ok()?;
                }
                let items = schema_rs::parameters::catalogue(&doc.project);
                let targets = spec.resolve(&items).ok()?;
                for d in &targets {
                    scope.stack_access(doc, &d.fixture).ok()?;
                }
                spec.position(targets[0])
            }
            ("stagehand:master", "dimming.master") if !scope.selected_only => {
                Some(doc.project.dimming.master)
            }
            ("stagehand:group", "control.group") => {
                let id = action["macroId"].as_u64()?;
                let group = doc
                    .show
                    .controls
                    .iter()
                    .find(|g| g.id == id && Some(g.name.as_str()) == action["name"].as_str())?;
                for link in &group.links {
                    scope.stack_access(doc, &link.fixture).ok()?;
                }
                doc.read_group_brightness(id)
            }
            _ => None,
        }
    }

    pub(crate) fn shared_level_doc(&self, value: f64) -> Result<Doc, String> {
        self.stagehand_level("stagehand:shared")
            .ok_or("Refresh this shared control.")?;
        let mut doc = self.stagehand_preview_doc().unwrap_or(&self.doc).clone();
        let spec = surfaces::card_shared(
            &doc,
            self.stagehand
                .control_command
                .as_ref()
                .ok_or("Choose a control.")?,
        )
        .ok_or("Refresh this shared control.")?;
        if spec.definition.is_some() {
            return doc.adjust_definition(&spec, value);
        }
        let edit = spec.edit(value, &schema_rs::parameters::catalogue(&doc.project))?;
        let mut host = schema_rs::runtime::EngineSession::new(doc.project.clone())?;
        host.command(edit, Some(0))?;
        doc.project = host.publication().project;
        Ok(doc)
    }
    pub(crate) fn stagehand_set_level(&mut self, key: &str, value: f64) -> Result<(), String> {
        self.stagehand_check()?;
        self.check_show_access()?;
        self.stagehand_validate_context()?;
        let old = self.stagehand_level(key).ok_or("Reopen this control.")?;
        if key == "stagehand:shared" {
            let doc = self.shared_level_doc(value)?;
            if doc.project == self.stagehand_preview_doc().unwrap_or(&self.doc).project {
                return Ok(());
            }
            return self.stagehand_control_update(doc, "Adjust shared control".into());
        }
        if !(0.0..=1.0).contains(&value) {
            return Err("Brightness must be between 0% and 100%.".into());
        }
        if let Some(payload) = key.strip_prefix("stagehand:param:") {
            let d = self
                .inline_slider(payload)
                .ok_or("Refresh this parameter.")?;
            let next = slider_value(&d, value).ok_or("Parameter out of range.")?;
            if Some(next) == d.value {
                return Ok(());
            }
            return self.set_control(
                &json!([d.reference, next.to_string(), self.serial]).to_string(),
                true,
            );
        }
        let mixed = key == "stagehand:group"
            && self
                .stagehand
                .control_command
                .as_ref()
                .and_then(|a| a["macroId"].as_u64())
                .and_then(|id| self.group_details(id))
                .is_some_and(|(_, mixed)| mixed);
        if old == value && !mixed {
            return Ok(());
        }
        let mut doc = self
            .stagehand
            .draft
            .as_ref()
            .map_or(&self.doc, |d| &d.doc)
            .clone();
        let title = if key == "stagehand:master" {
            doc.set_master(value)?;
            "Master brightness"
        } else {
            let id = self
                .stagehand
                .control_command
                .as_ref()
                .and_then(|a| a["macroId"].as_u64())
                .ok_or("Missing group control")?;
            doc.set_group_brightness(id, value)?;
            "Group brightness"
        };
        self.stagehand_control_update(doc, format!("{title} · {:.1}%", value * 100.))
    }
}

impl Studio {
    /// Coalesce pointer events at render cadence. Only the capture mixer sees
    /// this projection. Parameter keys, approved proposal and undo stay stable.
    pub(crate) fn preview_control_drag(&mut self) {
        let Some(drag) = self.drag.as_ref() else {
            self.restore_control_sample();
            return;
        };
        let slider = drag
            .key
            .strip_prefix("slider:stagehand:")
            .filter(|_| drag.moved);
        let gain = self.surface_gain_position();
        let Some(value) = slider.map(|_| drag.change).or(gain) else {
            return;
        };
        if let Some((revision, previous)) = self.control_sample
            && (self.serial != revision || previous == value)
        {
            return;
        }
        let next = if let Some(key) = slider {
            self.stagehand_sample_doc(&format!("stagehand:{key}"), value)
        } else {
            self.gain_sample_doc(value)
        };
        if let Ok(doc) = next {
            self.send_control_sample(&doc);
            self.control_sample = Some((self.serial, value));
        } else {
            self.restore_control_sample()
        }
    }

    fn send_control_sample(&self, doc: &Doc) {
        self.link.send(crate::Job {
            ack: self.synced,
            extras: doc.extras.clone(),
            debug: self.debug,
            project: Some(doc.playback_project()),
            watch: doc.watch(),
            views: self.view_sources(),
            paused: self.paused,
            black: self.black,
            serial: self.serial,
            ..Default::default()
        });
    }
    pub(crate) fn restore_control_sample(&mut self) {
        if let Some((revision, _)) = self.control_sample.take()
            && revision == self.serial
        {
            self.send_control_sample(self.stagehand_preview_doc().unwrap_or(&self.doc));
        }
    }

    fn stagehand_sample_doc(&self, key: &str, value: f64) -> Result<Doc, String> {
        self.stagehand_level(key).ok_or("Control unavailable")?;
        if !(0.0..=1.0).contains(&value) {
            return Err("Control outside its range".into());
        }
        if key == "stagehand:shared" {
            return self.shared_level_doc(value);
        }
        let mut doc = self.stagehand_preview_doc().unwrap_or(&self.doc).clone();
        if let Some(payload) = key.strip_prefix("stagehand:param:") {
            let d = self.inline_slider(payload).ok_or("Parameter unavailable")?;
            let value = slider_value(&d, value).ok_or("Invalid value")?;
            if d.value != Some(value) {
                let mut host = EngineSession::new(doc.project)?;
                host.edit_parameter(
                    ParameterEdit::Set {
                        reference: d.reference,
                        value,
                    },
                    0,
                )?;
                doc.project = host.publication().project;
            }
        } else if key == "stagehand:master" {
            doc.set_master(value)?;
        } else {
            let id = self
                .stagehand
                .control_command
                .as_ref()
                .and_then(|a| a["macroId"].as_u64())
                .ok_or("Missing group")?;
            doc.set_group_brightness(id, value)?;
        }
        Ok(doc)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use schema_rs::{model::Project, parameters::Definition};

    #[test]
    fn transient_slider_projects_the_approved_draft_without_rewriting_it() {
        let mut s = Studio::new();
        s.stagehand_finish(
            "Dim".into(),
            Scope::from_studio(&s),
            super::super::Plan {
                actions: vec![json!({"op":"studio","command":"dimming.master","value":0.12})],
                reply: "Master".into(),
            },
        )
        .unwrap();
        let history = s.undo.len();
        let turns = s.stagehand.transcript.len();
        let doc = s.stagehand_sample_doc("stagehand:master", 0.64).unwrap();
        assert_eq!(doc.project.dimming.master, 0.64);
        assert_eq!(
            s.stagehand_preview_doc().unwrap().project.dimming.master,
            0.12
        );
        assert_eq!(s.stagehand.transcript.len(), turns);
        assert_eq!(s.undo.len(), history);
        s.stagehand_set_level("stagehand:master", 0.51).unwrap();
        s.stagehand_action("apply").unwrap();
        assert_eq!(s.undo.len(), history + 1);
        assert_eq!(s.doc.project.dimming.master, 0.51);
    }

    fn example() -> (Doc, Descriptor) {
        let p = Project::demo();
        let root = &p.content["fixture-1"][0].as_ref().unwrap().root;
        let edit = ParameterEdit::Expose {
            reference: ParameterRef {
                instance: "wash".into(),
                parameter: "frequency".into(),
            },
            fixture: "fixture-1".into(),
            layer: 0,
            owner: root.id,
            node: root.drivers["Value"].children[0].children[0].id,
            definition: Definition::breathing_speed(),
        };
        let mut engine = EngineSession::new(p).unwrap();
        engine.edit_parameter(edit, 0).unwrap();
        let mut doc = Doc::new(engine.publication().project);
        doc.switch("fixture-1".into(), 0);
        let d = parameters::catalogue(&doc.project).remove(0);
        (doc, d)
    }

    #[test]
    fn steps_refine_the_proposal_without_changing_the_original() {
        let (base, d) = example();
        let saved = base.project.clone();
        let (first, _) = stepped(&base, d.reference.clone(), 1).unwrap();
        let (second, _) = stepped(&first, d.reference.clone(), 1).unwrap();
        let after = parameters::catalogue(&second.project).remove(0);
        assert!(
            (schema_rs::surface::level(&after).unwrap()
                - schema_rs::surface::level(&d).unwrap()
                - 0.1)
                .abs()
                < 1e-5
        );
        assert_eq!(display(0.3258303301407659), "0.3258");
        let expected = d.value.unwrap() * (d.max / d.min).powf(0.1);
        assert!((after.value.unwrap() - expected).abs() < 1e-6);
        assert_eq!(d.reference, after.reference);
        assert_eq!(base.project, saved);
        assert_eq!(second.project.authoring, saved.authoring);
        let mut missing = d.reference;
        missing.instance = "other".into();
        assert!(stepped(&base, missing, 1).is_err());
    }

    #[test]
    fn numeric_limits_and_read_only_controls_are_respected() {
        let (_, mut d) = example();
        d.kind = "integer".into();
        d.min = 0.;
        d.max = 10.;
        d.value = Some(9.);
        assert_eq!(next_value(&d, 1), Ok(10.));
        assert!(next_value(&d, 0).is_err());
        d.value = Some(10.);
        assert!(next_value(&d, 1).is_err());
        d.kind = "float".into();
        d.curve = Curve::Linear;
        d.value = Some(0.1);
        assert_eq!(next_value(&d, -1), Ok(0.));
        d.writable = false;
        assert!(next_value(&d, 1).is_err());
    }
}
