use super::*;
use crate::{
    model::{Authoring, Project},
    parameters::{catalogue, Curve, ParameterEdit, ParameterRef},
};
use std::collections::BTreeSet;

const KEY: &str = "instrument_bindings";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Property {
    pub fixture: String,
    pub layer: usize,
    pub node: u64,
    pub behavior: String,
    pub key: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Target {
    Public(ParameterRef),
    Button {
        reference: ParameterRef,
        button: crate::parameters::Button,
    },
    Private(Property),
    Live(Live),
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Binding {
    pub id: String,
    pub source: Source,
    pub target: Target,
    pub range: Option<[f64; 2]>,
    pub log: Option<bool>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    version: u8,
    bindings: Vec<Binding>,
}

fn validate(p: &Project, list: &[Binding]) -> Result<()> {
    let registry = profile::read(p.authoring.as_ref())?;
    let mut ids = BTreeSet::new();
    for b in list {
        if b.id.trim().is_empty() || b.id.len() > 128 || !ids.insert(&b.id) {
            return Err("Missing or duplicate binding ID".into());
        }
        let profile = profile::bundled()
            .iter()
            .chain(&registry.custom)
            .find(|c| c.id == b.source.device)
            .ok_or("Unknown device profile")?;
        let control = profile
            .controls
            .iter()
            .find(|c| c.id == b.source.control)
            .ok_or("Unknown device control")?;
        if let Some(range) = b.range {
            Response {
                range,
                log: b.log.unwrap_or(false),
            }
            .map(0.)?;
        }
        match (&b.target, control.message) {
            (Target::Button { .. }, Message::Note(_)) if b.range.is_none() && b.log.is_none() => (),
            (Target::Button { .. }, _) => {
                return Err("Button requires Note without a response range".into())
            }
            (Target::Live(Live::Pad { index }), Message::Note(_)) if *index <= 65535 => (),
            (
                Target::Live(Live::Controller { index, reset }),
                Message::Absolute(_) | Message::Axis,
            ) if *index <= 65535 && reset.is_none_or(|v| (0. ..=1.).contains(&v)) => (),
            (Target::Live(_), _) | (_, Message::Note(_)) => {
                return Err(
                    "Use a live pad for momentary input and continuous controls for scalar edits"
                        .into(),
                )
            }
            _ => (),
        }
        if matches!(b.target, Target::Live(_)) && (b.range.is_some() || b.log.is_some()) {
            return Err("Live signals use normalized values".into());
        }
    }
    Ok(())
}

pub fn assignments(p: &Project) -> Result<Vec<Binding>> {
    let Some(raw) = p.authoring.as_ref().and_then(|a| a.extra.get(KEY)) else {
        return Ok(vec![]);
    };
    let doc: Document = serde_json::from_value(raw.clone()).map_err(|e| e.to_string())?;
    if doc.version != 1 {
        return Err("Unsupported binding version".into());
    }
    validate(p, &doc.bindings)?;
    Ok(doc.bindings)
}

pub fn store(p: &Project, bindings: Vec<Binding>) -> Result<Command> {
    validate(p, &bindings)?;
    let mut a = p.authoring.clone().unwrap_or_else(|| Authoring {
        version: 1,
        palette: None,
        show: None,
        led: None,
        extra: Default::default(),
    });
    if bindings.is_empty() {
        a.extra.remove(KEY);
    } else {
        a.extra.insert(
            KEY.into(),
            serde_json::to_value(Document {
                version: 1,
                bindings,
            })
            .map_err(|e| e.to_string())?,
        );
    }
    Ok(Command::SetAuthoring { authoring: Some(a) })
}

pub fn by_source<'a>(list: &'a [Binding], source: &'a Source) -> impl Iterator<Item = &'a Binding> {
    list.iter().filter(move |b| &b.source == source)
}
pub fn by_target<'a>(list: &'a [Binding], target: &'a Target) -> impl Iterator<Item = &'a Binding> {
    list.iter().filter(move |b| &b.target == target)
}

/// Learn, replace or repair one assignment. Never match by position or label.
pub fn assign(p: &Project, b: Binding) -> Result<Command> {
    if let Target::Button { reference, button } = &b.target {
        crate::parameters::validate_button(p, reference, button)?;
    } else if !matches!(b.target, Target::Live(_)) {
        b.read(p)?;
    }
    let mut list = assignments(p)?;
    if let Some(slot) = list.iter_mut().find(|a| a.id == b.id) {
        *slot = b;
    } else {
        list.push(b);
    }
    store(p, list)
}
pub fn unbind(p: &Project, id: &str) -> Result<Command> {
    let mut list = assignments(p)?;
    let index = list
        .iter()
        .position(|b| b.id == id)
        .ok_or("Unknown assignment")?;
    list.remove(index);
    store(p, list)
}

/// Promote all assignments of this exact private endpoint in the same undo transaction.
/// Overrides are in the old units and must be deliberately re-authored after promotion.
pub fn promote(p: &Project, property: &Property, edit: ParameterEdit) -> Result<Command> {
    let ParameterEdit::Expose {
        reference,
        fixture,
        layer,
        node,
        definition,
        ..
    } = &edit
    else {
        return Err("Expected an exposure".into());
    };
    let (behavior, key) = match &definition.target {
        crate::parameters::Target::LfoFrequency => ("Create.Value.LFO", "Period"),
        crate::parameters::Target::Scalar { behavior, key, .. }
        | crate::parameters::Target::Typed { behavior, key, .. } => {
            (behavior.as_str(), key.as_str())
        }
    };
    if fixture != &property.fixture
        || *layer != property.layer
        || *node != property.node
        || behavior != property.behavior
        || key != property.key
    {
        return Err("Exposure must refer to the bound property".into());
    }
    let mut list = assignments(p)?;
    for b in &mut list {
        if b.target == Target::Private(property.clone()) {
            b.read(p)?;
            b.target = Target::Public(reference.clone());
            if matches!(definition.target, crate::parameters::Target::LfoFrequency) {
                b.range = None;
                b.log = None;
            }
        }
    }
    Ok(Command::Batch {
        commands: vec![Command::Parameter { edit }, store(p, list)?],
    })
}

impl Binding {
    pub fn read(&self, p: &Project) -> Result<(Response, f64)> {
        let (bounds, log, value) = match &self.target {
            Target::Public(reference) => {
                let d = catalogue(p)
                    .into_iter()
                    .find(|d| &d.reference == reference)
                    .ok_or("Missing public parameter, repair assignment")?;
                if !d.writable {
                    return Err(d.reason.unwrap_or_else(|| "Read-only parameter".into()));
                }
                (
                    [d.min, d.max],
                    d.curve == Curve::Log,
                    d.value.ok_or("Missing parameter value")?,
                )
            }
            Target::Private(t) => {
                let n = p
                    .content
                    .get(&t.fixture)
                    .and_then(|v| v.get(t.layer))
                    .and_then(Option::as_ref)
                    .and_then(|s| s.root.find(t.node))
                    .filter(|n| n.behavior == t.behavior)
                    .ok_or("Missing private target, repair assignment")?;
                if n.drivers.contains_key(&t.key) {
                    return Err("Driven property, bind its upstream scalar".into());
                }
                let spec = crate::native::specs()
                    .get(&t.behavior)
                    .ok_or("Unknown property")?;
                if spec.types.get(&t.key).map(String::as_str) != Some("Float32") {
                    return Err("Expected a floating-point property".into());
                }
                let value = n
                    .properties
                    .get(&t.key)
                    .or_else(|| spec.defaults.get(&t.key))
                    .and_then(|v| v.as_f64())
                    .ok_or("Missing scalar value")?;
                let range = spec
                    .ranges
                    .get(&t.key)
                    .copied()
                    .or(self.range)
                    .ok_or("Specify a private range")?;
                (range, false, value)
            }
            Target::Button { .. } | Target::Live(_) => {
                return Err("Live input has no authored value".into())
            }
        };
        let response = Response {
            range: self.range.unwrap_or(bounds),
            log: self.log.unwrap_or(log),
        };
        response.map(0.)?;
        if response.range[0] < bounds[0] || response.range[1] > bounds[1] {
            return Err("Binding exceeds target bounds".into());
        }
        Ok((response, value))
    }

    pub(super) fn edit(&self, value: f64) -> Result<Command> {
        Ok(match &self.target {
            Target::Public(reference) => Command::Parameter {
                edit: ParameterEdit::Set {
                    reference: reference.clone(),
                    value,
                },
            },
            Target::Private(t) => Command::SetProperty {
                fixture: t.fixture.clone(),
                layer: t.layer,
                node: t.node,
                key: t.key.clone(),
                value: serde_json::json!(value),
            },
            Target::Button { .. } | Target::Live(_) => {
                return Err("Live input has no authored edit".into())
            }
        })
    }
}

/// Explicit migration only. Retain the indexed scene and route its matching profile control.
/// An ambiguous legacy input, unknown number or occupied assignment is never guessed.
pub fn migrate_index(p: &Project, profile: &Profile, signal: Live, id: String) -> Result<Command> {
    let index = match signal {
        Live::Pad { index } | Live::Controller { index, .. } => index,
    };
    let source = profile.legacy(index)?;
    let list = assignments(p)?;
    for binding in list {
        let same_input = match (&binding.target, &signal) {
            (Target::Live(Live::Pad { index: a }), Live::Pad { index: b })
            | (
                Target::Live(Live::Controller { index: a, .. }),
                Live::Controller { index: b, .. },
            ) => a == b,
            _ => false,
        };
        if binding.id == id || binding.source == source || same_input {
            return Err("Existing route conflicts with migration, inspect assignments".into());
        }
    }
    assign(
        p,
        Binding {
            id,
            source,
            target: Target::Live(signal),
            range: None,
            log: None,
        },
    )
}
