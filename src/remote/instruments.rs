use super::*;
use crate::{
    engine::Command,
    parameters::{button_actions, catalogue, Button, Gesture, ParameterEdit},
};

#[derive(serde::Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Request {
    SetTyped {
        expected_revision: u64,
        target: ParameterRef,
        sequence: u64,
        value: Value,
    },
    Press {
        expected_revision: u64,
        target: ParameterRef,
        sequence: u64,
        button: Button,
    },
    Heartbeat {
        expected_revision: u64,
        target: ParameterRef,
        sequence: u64,
        press_sequence: u64,
    },
    Release {
        expected_revision: u64,
        target: ParameterRef,
        sequence: u64,
        press_sequence: u64,
    },
    Set {
        expected_revision: u64,
        target: ParameterRef,
        value: f64,
    },
    Reset {
        expected_revision: u64,
        target: ParameterRef,
    },
    Begin {
        expected_revision: u64,
        target: ParameterRef,
        sequence: u64,
        value: f64,
    },
    Update {
        expected_revision: u64,
        target: ParameterRef,
        sequence: u64,
        value: f64,
    },
    End {
        expected_revision: u64,
        target: ParameterRef,
        sequence: u64,
        value: f64,
    },
    Cancel {
        expected_revision: u64,
        target: ParameterRef,
        sequence: u64,
    },
}
impl Request {
    pub(super) fn target(&self) -> &ParameterRef {
        match self {
            Self::SetTyped { target, .. }
            | Self::Press { target, .. }
            | Self::Heartbeat { target, .. }
            | Self::Release { target, .. }
            | Self::Set { target, .. }
            | Self::Reset { target, .. }
            | Self::Begin { target, .. }
            | Self::Update { target, .. }
            | Self::End { target, .. }
            | Self::Cancel { target, .. } => target,
        }
    }
}

pub(crate) fn execute(
    engine: &mut Engine,
    grant: Option<&Grant>,
    edit: Option<Request>,
) -> Result<Value, (StatusCode, String)> {
    if let Some(g) = grant {
        g.check_scope(engine)?;
    }
    let scope = grant.and_then(|g| g.targets.as_deref());
    let surface = scope.and_then(Assignment::surface);
    if surface.is_some() && edit.is_some() {
        return Err((StatusCode::FORBIDDEN, "Approved widgets only".into()));
    }
    let assigned = |r: &ParameterRef| scope.is_none_or(|a| a.targets.contains(r));
    let conflict = |s: &str| (StatusCode::CONFLICT, s.to_owned());
    if let Some(edit) = edit {
        if !assigned(edit.target()) {
            return Err((StatusCode::FORBIDDEN, "Target not assigned".into()));
        }
        let reference = edit.target().clone();
        use self::Request::*;
        let (expected, seq) = match &edit {
            Set {
                expected_revision, ..
            }
            | Reset {
                expected_revision, ..
            } => (*expected_revision, None),
            SetTyped {
                expected_revision,
                sequence,
                ..
            }
            | Press {
                expected_revision,
                sequence,
                ..
            }
            | Heartbeat {
                expected_revision,
                sequence,
                ..
            }
            | Release {
                expected_revision,
                sequence,
                ..
            }
            | Begin {
                expected_revision,
                sequence,
                ..
            }
            | Update {
                expected_revision,
                sequence,
                ..
            }
            | End {
                expected_revision,
                sequence,
                ..
            }
            | Cancel {
                expected_revision,
                sequence,
                ..
            } => (*expected_revision, Some(*sequence)),
        };
        // Release and renewal only affect a verified live press. An independent
        // edit can advance the project while the client still holds its button.
        let lease_edge = matches!(edit, Heartbeat { .. } | Release { .. });
        if expected > engine.revision() || (!lease_edge && expected != engine.revision()) {
            return Err(conflict("Expected current revision"));
        }
        if let (Some(sequence), Some(g)) = (seq, grant) {
            if sequence <= g.sequence.load(Ordering::Acquire) || sequence > 9_007_199_254_740_991 {
                return Err(conflict("Stale gesture sequence"));
            }
            g.sequence.store(sequence, Ordering::Release);
        }
        let owner = grant
            .map(|g| format!("@grant-{}", g.epoch))
            .unwrap_or_else(|| "@offline".into());
        let rejected = |error: String| {
            failure(if scope.is_some() {
                "Instrument edit rejected".into()
            } else {
                error
            })
        };
        match edit {
            Press {
                sequence, button, ..
            } => {
                let g = grant.ok_or_else(|| conflict("Live grant required"))?;
                engine
                    .button_edge(
                        &owner,
                        reference,
                        &button,
                        true,
                        expected,
                        Some((g.clone(), sequence)),
                    )
                    .map_err(|_| conflict("Press rejected"))?;
            }
            Heartbeat { press_sequence, .. } | Release { press_sequence, .. } => {
                let g = grant.ok_or_else(|| conflict("Live grant required"))?;
                engine
                    .remote_button_edge(
                        &owner,
                        &reference,
                        g,
                        press_sequence,
                        matches!(edit, Release { .. }),
                    )
                    .map_err(|_| conflict("Inactive press"))?;
            }
            Set { .. } | SetTyped { .. } | Reset { .. } => {
                if engine.drag(&reference).is_some() || engine.held(&reference) {
                    return Err(conflict("Parameter in use"));
                }
                let d = catalogue(engine.project())
                    .into_iter()
                    .find(|d| d.reference == reference)
                    .ok_or_else(|| (StatusCode::NOT_FOUND, "Target missing".into()))?;
                if !d.writable
                    || grant.is_some() && !crate::parameters::remote_writable(engine.project(), &d)
                {
                    return Err(conflict("Read only"));
                }
                let edit = match edit {
                    Set { value, .. } => ParameterEdit::Set { reference, value },
                    SetTyped { value, .. } => ParameterEdit::SetTyped { reference, value },
                    Reset { .. } => ParameterEdit::SetTyped {
                        reference,
                        value: d.typed_default,
                    },
                    _ => unreachable!(),
                };
                engine
                    .remote_edit(Command::Parameter { edit }, false)
                    .map_err(rejected)?;
            }
            _ => {
                let event = match edit {
                    Begin { value, .. } => Gesture::Begin { value },
                    Update { value, .. } => Gesture::Update { value },
                    End { value, .. } => Gesture::End { value },
                    Cancel { .. } => Gesture::Cancel,
                    _ => unreachable!(),
                };
                engine
                    .gesture(
                        &owner,
                        reference,
                        seq.unwrap(),
                        event,
                        expected,
                        grant.cloned(),
                    )
                    .map_err(|_| conflict("Gesture rejected. Refresh before retrying"))?;
            }
        }
    }
    let mut parameters = vec![];
    let mut actions = vec![];
    for mut d in catalogue(engine.project()) {
        if !assigned(&d.reference) {
            continue;
        }
        if grant.is_some()
            && d.writable
            && !crate::parameters::remote_writable(engine.project(), &d)
        {
            d.writable = false;
            d.reason = Some("Local operator required".into());
        }
        let drag = engine.drag(&d.reference);
        let held = engine.held_value(&d.reference);
        let active = drag.is_some() || held.is_some();
        let typed_value = drag
            .map(|a| json!(a.value))
            .or_else(|| held.cloned())
            .or_else(|| engine.timeline_value(&d.reference).cloned())
            .or_else(|| d.typed_value.clone());
        let value = d.value.and_then(|_| typed_value.as_ref()?.as_f64());
        if d.writable && !active {
            actions.push(json!({"action":"reset","target":d.reference}));
        }
        parameters.push(json!({"reference":d.reference,"label":d.label,"unit":d.unit,
            "kind":d.kind,"options":d.options,"typed_value":typed_value,"typed_default":d.typed_default,"typed_authored":d.typed_value,
            "button_actions":button_actions(&d,false),"component_actions":button_actions(&d,true),
            "min":d.min,"max":d.max,"default":d.default,"curve":d.curve,"value":value,
            "authored":d.value,"active":active,"writable":d.writable,"reason":d.reason,"order":d.order}));
    }
    let mut result =
        json!({"revision":engine.revision(),"parameters":parameters,"actions":actions});
    result["scope"] = json!("parameter");
    if let Some(stack) = scope.and_then(Assignment::public_layout) {
        result["scope"] = json!("surface");
        result["surface"] = json!(stack);
        if let Some(tabs) = scope
            .and_then(|s| s.approval.as_ref())
            .and_then(|a| a.tabs.as_ref())
        {
            result["surface_tabs"] = json!(tabs);
        }
        result["actions"] = json!([]);
        for row in result["parameters"].as_array_mut().unwrap() {
            row["button_actions"] = json!([]);
            row["component_actions"] = json!([]);
        }
    } else if let Some(instance) = scope.and_then(Assignment::instance) {
        result["scope"] = json!("instrument");
        result["instance"] = json!(instance);
    }
    if let Some(g) = grant {
        result["next_sequence"] = json!(g.sequence.load(Ordering::Acquire) + 1)
    }
    Ok(result)
}
