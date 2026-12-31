//! Numeric controls on the active stack. The displayed value and bounds are
//! always re-resolved on the current proposal before applying a step.
use super::{Doc, Studio};
use schema_rs::{
    parameters::{self, Curve, Descriptor, ParameterEdit, ParameterRef},
    runtime::EngineSession,
};

pub(super) fn display(v: f64) -> String {
    if v != 0. && v.abs() < 0.0001 {
        return format!("{v:.3e}");
    }
    format!("{v:.4}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_owned()
}

pub(super) fn fraction(d: &Descriptor, value: f64) -> f32 {
    if d.max <= d.min {
        return 0.;
    }
    let fraction = if d.curve == Curve::Log && d.min > 0. && value > 0. {
        (value.ln() - d.min.ln()) / (d.max.ln() - d.min.ln())
    } else {
        (value - d.min) / (d.max - d.min)
    };
    fraction.clamp(0., 1.) as f32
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
    /// The slider only addresses the reference returned with the current card.
    /// Input events cannot nominate an arbitrary macro or operator control.
    pub(crate) fn stagehand_level(&self, key: &str) -> Option<f64> {
        let st = &self.stagehand;
        if !st.parameters_open || st.pending.is_some() {
            return None;
        }
        let action = st.control_command.as_ref()?;
        let doc = match &st.draft {
            Some(d) if d.visible && !d.awaiting && d.revision == self.serial => &d.doc,
            Some(_) => return None,
            None => &self.doc,
        };
        match (key, action["command"].as_str()?) {
            ("stagehand:master", "dimming.master") => Some(doc.project.dimming.master),
            ("stagehand:group", "control.group") => {
                doc.read_group_brightness(action["macroId"].as_u64()?)
            }
            _ => None,
        }
    }

    pub(crate) fn stagehand_set_level(&mut self, key: &str, value: f64) -> Result<(), String> {
        self.stagehand_check()?;
        self.check_show_access()?;
        self.stagehand_validate_context()?;
        let old = self
            .stagehand_level(key)
            .ok_or("Reopen this brightness control.")?;
        if !(0.0..=1.0).contains(&value) {
            return Err("Brightness must be between 0% and 100%.".into());
        }
        if old == value {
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

#[cfg(test)]
mod tests {
    use super::*;

    use schema_rs::{model::Project, parameters::Definition};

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
            (fraction(&after, after.value.unwrap()) - fraction(&d, d.value.unwrap()) - 0.1).abs()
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
