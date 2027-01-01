// Clicks identify an engine reference, never a mutable list index. Session pins
// only change which rows are shown. They are never serialized to the scene.
use super::*;
use crate::instruments::typed;
use schema_rs::{
    parameters::{self, Descriptor, ParameterEdit, ParameterRef},
    runtime::EngineSession,
};

pub(super) fn editable(d: &Descriptor) -> bool {
    d.writable
        && d.typed_value.is_some()
        && matches!(
            d.kind.as_str(),
            "integer" | "float" | "bool" | "enum" | "color"
        )
}
fn parse(d: &Descriptor, s: &str) -> Result<Value, String> {
    Ok(match d.kind.as_str() {
        "bool" => match s.to_ascii_lowercase().as_str() {
            "on" | "true" => json!(true),
            "off" | "false" => json!(false),
            _ => return Err("Choose on or off.".into()),
        },
        "enum" => json!(
            d.options
                .iter()
                .position(|opt| opt.eq_ignore_ascii_case(s))
                .ok_or("Choose one of the listed options.")?
        ),
        "color" => {
            if !s.starts_with('#')
                || s.len() != 7
                || !s.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)
            {
                return Err("Use a six-digit color such as #72DEC2.".into());
            }
            json!(s)
        }
        "float" | "integer" => {
            let n = s.parse::<f64>().map_err(|_| "Enter a number.")?;
            if !n.is_finite()
                || !(d.min..=d.max).contains(&n)
                || (d.kind == "integer" && n.fract() != 0.)
            {
                return Err(format!("Choose a {} from {} to {}.", d.kind, d.min, d.max));
            }
            json!(n)
        }
        _ => return Err("Unsupported parameter type.".into()),
    })
}
impl Studio {
    pub(super) fn shared_typed_card(
        &self,
    ) -> Option<(schema_rs::surface::Shared, Descriptor, Value)> {
        let st = &self.stagehand;
        if !st.parameters_open || st.pending.is_some() {
            return None;
        }
        self.stagehand_check().ok()?;
        self.check_show_access().ok()?;
        let doc = if st.draft.is_some() {
            self.stagehand_preview_doc()?
        } else {
            &self.doc
        };
        let action = st.control_command.as_ref()?;
        if action["command"] != "surface.shared" {
            return None;
        }
        let spec = surfaces::card_shared(doc, action)?;
        let items = parameters::catalogue(&doc.project);
        let targets = spec.resolve(&items).ok()?;
        if typed::numeric(targets[0]) {
            return None;
        }
        let mut scope = Scope::from_studio(self);
        if let Some(draft) = &st.draft {
            scope = scope.approved(&draft.once)
        }
        for d in &targets {
            scope.stack_access(doc, &d.fixture).ok()?
        }
        for id in doc.definition_owners(&spec).ok()? {
            scope.stack_access(doc, &id).ok()?
        }
        let current = doc.shared_typed_current(&spec).ok()?;
        Some((spec, targets[0].clone(), current))
    }

    pub(crate) fn stagehand_typed_set(&mut self, payload: &str) -> Result<(), String> {
        self.stagehand_validate_context()?;
        let (serial, binding, old, text): (u64, Value, Value, String) =
            serde_json::from_str(payload).map_err(|_| "Invalid shared control")?;
        let (spec, d, current) = self
            .shared_typed_card()
            .ok_or("Refresh the control or check access to all linked lights.")?;
        if self.serial != serial || json!(spec) != binding || current != old {
            return Err("This control changed. Refresh it.".into());
        }
        if d.kind == "color" && text == "@picker" {
            self.begin(
                &format!("publiccolor:stage-shared:{payload}"),
                &spec.name,
                current.as_str().unwrap_or("#ffffff").into(),
            );
            return Ok(());
        }
        let value = parse(&d, &text)?;
        if current == value {
            return Ok(());
        }
        let title = format!("Set {} to {}", spec.name, typed::display(&d, &value));
        let next = self
            .stagehand_preview_doc()
            .unwrap_or(&self.doc)
            .adjust_shared_typed(&spec, value)?;
        self.stagehand_control_update(next, title)
    }

    fn current_controls(&self) -> Result<Vec<Descriptor>, String> {
        let doc = self.stagehand_preview_doc().unwrap_or(&self.doc);
        let stack = doc.stack().ok_or("Choose a fixture stack.")?;
        Ok(parameters::stack_catalogue(&doc.fixture, doc.layer, stack))
    }
    pub(super) fn pin_control(&mut self, key: &str) -> Result<(), String> {
        let (reference, serial): (ParameterRef, u64) =
            serde_json::from_str(key).map_err(|_| "Invalid pin.")?;
        if serial != self.serial
            || !self
                .current_controls()?
                .iter()
                .any(|d| d.reference == reference && editable(d))
        {
            return Err("Control unavailable. Refresh /parameters.".into());
        }
        let pins = &mut self.stagehand.pins;
        if let Some(i) = pins.iter().position(|p| p == &reference) {
            pins.remove(i);
        } else {
            pins.push(reference);
        }
        Ok(())
    }
    pub(super) fn set_control(&mut self, args: &str, click: bool) -> Result<(), String> {
        self.stagehand_check()?;
        self.stagehand_validate_context()?;
        let st = &self.stagehand;
        if st.pending.is_some() || (st.draft.is_some() && self.stagehand_preview_doc().is_none()) {
            return Err("Finish the request and show the approved draft first.".into());
        }
        let base = self.stagehand_preview_doc().unwrap_or(&self.doc);
        let scope = Scope::from_studio(self);
        scope.stack_access(base, &base.fixture)?;
        let generated = control_preview::new_surface(self, base);
        let controls = self.current_controls()?;
        let mut visible = controls.iter().filter(|d| {
            editable(d)
                && (d.owner == base.selection
                    || d.node == Some(base.selection)
                    || st.pins.contains(&d.reference)
                    || generated.as_ref().is_some_and(|tab| {
                        tab.root
                            .children
                            .iter()
                            .any(|w| w.properties.get("Target") == Some(&json!(d.reference)))
                    }))
        });
        let (d, value) = if click {
            let (reference, value, serial): (ParameterRef, String, u64) =
                serde_json::from_str(args).map_err(|_| "Invalid control.")?;
            if self.serial != serial {
                return Err("Control changed. Choose it again.".into());
            }
            (
                visible
                    .find(|d| d.reference == reference)
                    .ok_or("Control no longer available.")?,
                value,
            )
        } else {
            let (label, text) = args
                .split_once('=')
                .ok_or("Use /set Label = value on a selected or pinned control.")?;
            let mut candidates = visible.filter(|d| d.label.eq_ignore_ascii_case(label.trim()));
            let d = candidates
                .next()
                .ok_or("No matching control. Select a block or use /expose.")?;
            if candidates.next().is_some() {
                return Err("Several controls have this label. Use the inline buttons.".into());
            }
            (d, text.trim().to_owned())
        };
        if d.kind == "color" && value == "@picker" && click {
            self.begin(
                &format!("publiccolor:stage-param:{args}"),
                &d.label,
                typed::current(d).as_str().unwrap_or("#ffffff").into(),
            );
            return Ok(());
        }
        let value = parse(d, &value)?;
        if typed::current(d) == value {
            return Err("That value is already set.".into());
        }
        let reference = d.reference.clone();
        let title = format!("Set {} to {}", d.label, typed::display(d, &value));
        let edit = if typed::numeric(d) {
            ParameterEdit::Set {
                reference,
                value: value.as_f64().ok_or("Number unavailable.")?,
            }
        } else {
            ParameterEdit::SetTyped { reference, value }
        };
        let mut doc = base.clone();
        let mut host = EngineSession::new(doc.project)?;
        host.edit_parameter(edit, 0)?;
        doc.project = host.publication().project;
        self.stagehand_control_draft(doc, title)
    }
}

impl Studio {
    pub(super) fn fill_control(&mut self, key: &str) -> Result<(), String> {
        let (reference, serial): (ParameterRef, u64) =
            serde_json::from_str(key).map_err(|_| "Invalid control.")?;
        let d = self
            .current_controls()?
            .into_iter()
            .find(|d| d.reference == reference && editable(d) && serial == self.serial)
            .ok_or("Refresh the controls first.")?;
        if !self.stagehand.prompt.is_empty() && !self.stagehand.prompt.starts_with("/set ") {
            return Err("Finish your message before entering a value.".into());
        }
        self.stagehand.set_prompt(format!("/set {} = ", d.label));
        self.stagehand_focus();
        Ok(())
    }
}

#[cfg(test)]
mod pin_tests {
    use super::*;
    #[test]
    fn pinned_controls_are_local_and_revalidate_in_one_preview() {
        let mut s = Studio::new();
        s.write(
            "bundle",
            json!(schema_rs::instrument_package::breathing_demo().unwrap()),
        )
        .unwrap();
        let d = parameters::catalogue(&s.doc.project)
            .into_iter()
            .find(|d| d.writable && typed::numeric(d))
            .unwrap();
        s.doc.switch(d.fixture.clone(), d.layer);
        s.doc.selection = d.owner;
        let before = s.doc.project.clone();
        let pin = format!("pin:{}", json!([d.reference, s.serial]));
        s.stagehand_action(&pin).unwrap();
        assert_eq!(s.doc.project, before);
        assert!(s.stagehand.pins.contains(&d.reference));
        s.stagehand_submit(&format!("/set {} = 0.5", d.label))
            .unwrap();
        assert!(s.stagehand_action(&pin).is_err());
        assert_eq!(s.doc.project, before);
        assert!(
            s.stagehand_submit(&format!("/set {} = NaN", d.label))
                .is_err()
        );
        s.stagehand_action("apply").unwrap();
        assert_ne!(s.doc.project, before);
        s.stagehand_action("undo").unwrap();
        assert_eq!(s.doc.project.content, before.content);
        s.stagehand_restore();
        assert!(s.stagehand.pins.is_empty());
    }
}

#[cfg(test)]
#[test]
fn color_and_switch_survive_exposure_and_undo() {
    let mut s = Studio::new();
    s.doc = Doc::new(Project::demo());
    s.doc.switch("fixture-1".into(), 0);
    let color = s.doc.stack().unwrap().root.children[0].id;
    s.doc.selection = color;
    let before = s.doc.project.clone();
    s.stagehand_submit("/expose").unwrap();
    let items = s.current_controls().unwrap();
    let d = items.iter().find(|d| d.kind == "color").unwrap();
    let stale = format!("typed:{}", json!([d.reference, "#72DEC2", s.serial]));
    s.stagehand_action(&stale).unwrap();
    assert!(s.stagehand_action(&stale).is_err());
    assert_eq!(s.doc.project, before);
    let switch = items.iter().find(|d| d.kind == "bool").unwrap();
    let enabled = switch
        .typed_value
        .as_ref()
        .and_then(Value::as_bool)
        .unwrap();
    s.stagehand_action(&format!(
        "typed:{}",
        json!([
            switch.reference,
            if enabled { "off" } else { "on" },
            s.serial
        ])
    ))
    .unwrap();
    let controls = s.current_controls().unwrap();
    assert_eq!(
        controls
            .iter()
            .find(|v| v.reference == switch.reference)
            .unwrap()
            .typed_value,
        Some(json!(!enabled))
    );
    assert_eq!(
        controls
            .iter()
            .find(|v| v.reference == d.reference)
            .unwrap()
            .typed_value
            .as_ref()
            .and_then(Value::as_str)
            .unwrap()
            .to_ascii_lowercase(),
        "#72dec2"
    );
    s.stagehand_action("apply").unwrap();
    s.stagehand_action("undo").unwrap();
    assert_eq!(s.doc.project.content, before.content);
}
