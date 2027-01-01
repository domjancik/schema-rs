//! Public definitions live on owners. Targets carry matching references,
//! never paths or positional IDs. The property remains the only value store.
use crate::{
    engine::Command,
    model::{Node, Project, Result},
    runtime::EngineSession,
    scenic,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
#[path = "parameter_gestures.rs"]
mod gestures;
pub use gestures::Gesture;
use serde_json::{json, Value};
#[path = "parameter_buttons.rs"]
mod buttons;
pub use buttons::info as property_info;
pub use buttons::{button_actions, button_value, validate_button, Button, ButtonAction};
pub(crate) use gestures::Gestures;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParameterRef {
    pub instance: String,
    pub parameter: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Curve {
    Linear,
    Log,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Target {
    LfoFrequency,
    Typed {
        behavior: String,
        key: String,
        default: Value,
    },
    Scalar {
        behavior: String,
        key: String,
        unit: String,
    },
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Definition {
    pub label: String,
    pub min: f64,
    pub max: f64,
    pub default: f64,
    pub curve: Curve,
    pub target: Target,
}
impl Definition {
    pub fn breathing_speed() -> Self {
        Self {
            label: "Breathing speed".into(),
            min: 0.01,
            max: 2.,
            default: 0.25,
            curve: Curve::Log,
            target: Target::LfoFrequency,
        }
    }
    fn validate(&self) -> Result<()> {
        let (behavior, key, unit) = self.target.fields();
        if self.label.trim().is_empty()
            || self.label.len() > 128
            || self.label.chars().any(char::is_control)
            || unit.len() > 32
            || unit.chars().any(char::is_control)
            || !self.min.is_finite()
            || !self.max.is_finite()
            || self.min >= self.max
            || !(self.min..=self.max).contains(&self.default)
            || !(self.max - self.min).is_finite()
            || (self.curve == Curve::Log && (self.min <= 0. || !(self.max / self.min).is_finite()))
        {
            return Err("Invalid parameter label, bounds, curve or default".into());
        }
        if let Target::Typed { default, .. } = &self.target {
            if default.is_null() || behavior.is_empty() || key.is_empty() {
                return Err("Invalid typed definition".into());
            }
            return Ok(());
        }
        let bounds = scalar_bounds(behavior, key).ok_or("Expected a floating-point property")?;
        if behavior == "Create.Value.LFO"
            && key == "Period"
            && matches!(self.target, Target::Scalar { .. })
            && unit != "s"
        {
            return Err("Expose Period in seconds or use LfoFrequency for Hz".into());
        }
        for v in [self.min, self.max] {
            let x = self.target.convert(v).ok_or("Invalid reciprocal range")?;
            if matches!(self.target, Target::LfoFrequency) && x < 0.0001 {
                return Err("Frequency exceeds the oscillator limit".into());
            }
            if x.abs() > 1e9 || bounds.is_some_and(|[a, b]| x < a || x > b) {
                return Err("Parameter exceeds property bounds".into());
            }
        }
        Ok(())
    }
}
// None means unsupported, Some(None) is a float without authored limits.
fn scalar_bounds(behavior: &str, key: &str) -> Option<Option<[f64; 2]>> {
    if crate::recipes::parameter(behavior, key) {
        return Some(None);
    }
    match (behavior, key) {
        ("Create.Position.Bezier" | "Create.Value.Bezier", "Duration") => {
            return Some(Some([0.0001, 1e9]))
        }
        ("Create.Position.Random", "Interval" | "Filter Time") => return Some(Some([0., 1e9])),
        (crate::recipes::BOUNDS, "Speed" | "Padding" | "Speed Audio") => return Some(None),
        _ => {}
    }
    let spec = crate::native::specs().get(behavior)?;
    (spec.types.get(key)?.as_str() == "Float32").then(|| spec.ranges.get(key).copied())
}

/// Suggested authoring limits, not a new value store. Preserve the current base.
pub fn suggest_definition(node: &Node, key: &str) -> Option<Definition> {
    let defaults = scenic::node_defaults(node).ok()?;
    let base = defaults.get(key)?;
    let raw = node.properties.get(key).unwrap_or(base);
    let (kind, _, range) = buttons::info(node, key)?;
    if kind != "float" || scalar_bounds(&node.behavior, key).is_none() {
        let [min, max] = range;
        let d = Definition {
            label: key.into(),
            min,
            max,
            default: raw.as_f64().unwrap_or(0.).clamp(min, max),
            curve: Curve::Linear,
            target: Target::Typed {
                behavior: node.behavior.clone(),
                key: key.into(),
                default: raw.clone(),
            },
        };
        d.validate().ok()?;
        return Some(d);
    }
    let value = scenic::number(raw)?;
    if node.behavior == "Create.Value.LFO" && key == "Period" {
        let mut d = Definition::breathing_speed();
        d.default = d.target.convert(value)?;
        d.min = d.min.min(d.default);
        d.max = d.max.max(d.default);
        d.validate().ok()?;
        return Some(d);
    }
    let bounds = scalar_bounds(&node.behavior, key)?;
    let seconds = matches!(key, "Duration" | "Interval" | "Period" | "Filter Time");
    let [mut min, mut max] = bounds.unwrap_or([value.min(0.), value.max(1.)]);
    if max == 1e9 {
        max = (value * 2.).max(10.).min(max)
    }
    if key == "Period" {
        min = min.max(0.0001);
        max = max.max(10.);
    }
    let d = Definition {
        label: key.trim_start_matches("param.").into(),
        min,
        max,
        default: value,
        curve: Curve::Linear,
        target: Target::Scalar {
            behavior: node.behavior.clone(),
            key: key.into(),
            unit: if seconds { "s" } else { "" }.into(),
        },
    };
    d.validate().ok()?;
    Some(d)
}

impl Target {
    fn fields(&self) -> (&str, &str, &str) {
        match self {
            Self::Typed { behavior, key, .. } => (behavior, key, ""),
            Self::LfoFrequency => ("Create.Value.LFO", "Period", "Hz"),
            Self::Scalar {
                behavior,
                key,
                unit,
            } => (behavior, key, unit),
        }
    }
    // Reciprocal is its own inverse. Do not transform binding response here.
    fn convert(&self, x: f64) -> Option<f64> {
        let y = match self {
            Self::LfoFrequency if x > 0. => x.recip(),
            Self::LfoFrequency => return None,
            Self::Scalar { .. } | Self::Typed { .. } => x,
        };
        y.is_finite().then_some(y)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Instrument {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub parameters: Vec<Exposure>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub anchors: Vec<ParameterRef>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Exposure {
    pub reference: ParameterRef,
    pub definition: Definition,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Descriptor {
    pub kind: String,
    pub options: Vec<String>,
    pub typed_value: Option<Value>,
    pub typed_default: Value,
    pub reference: ParameterRef,
    pub label: String,
    pub unit: String,
    pub min: f64,
    pub max: f64,
    pub default: f64,
    pub curve: Curve,
    pub value: Option<f64>,
    pub writable: bool,
    pub reason: Option<String>,
    pub fixture: String,
    pub layer: usize,
    pub owner: u64,
    pub node: Option<u64>,
    pub key: String,
    pub order: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum ParameterEdit {
    Expose {
        reference: ParameterRef,
        fixture: String,
        layer: usize,
        owner: u64,
        node: u64,
        definition: Definition,
    },
    SetTyped {
        reference: ParameterRef,
        value: Value,
    },
    Set {
        reference: ParameterRef,
        value: f64,
    },
    Rename {
        reference: ParameterRef,
        label: String,
    },
    Reorder {
        reference: ParameterRef,
        order: usize,
    },
    Unexpose {
        reference: ParameterRef,
    },
    Repair {
        reference: ParameterRef,
        node: u64,
    },
}
impl EngineSession {
    pub fn edit_parameter(&mut self, edit: ParameterEdit, expected: u64) -> Result<u64> {
        self.command(Command::Parameter { edit }, Some(expected))
    }
}

fn visit<'a>(node: &'a Node, f: &mut impl FnMut(&'a Node, &'a Instrument)) {
    if let Some(i) = &node.instrument {
        f(node, i)
    }
    for n in node.children.iter().chain(node.drivers.values()) {
        visit(n, f)
    }
}
fn valid_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}
pub(crate) fn validate<'a>(stacks: impl Iterator<Item = &'a crate::model::Stack>) -> Result<()> {
    let mut instances = BTreeSet::new();
    let mut ids = BTreeSet::new();
    let mut anchors = BTreeSet::new();
    for stack in stacks {
        let mut issue = Ok(());
        visit(&stack.root, &mut |_, i| {
            if let Some(first) = i.parameters.first() {
                let instance = &first.reference.instance;
                if !valid_id(instance) || !instances.insert(instance) {
                    issue = Err("Invalid or duplicate instrument instance".into())
                }
                for e in &i.parameters {
                    if &e.reference.instance != instance
                        || !valid_id(&e.reference.parameter)
                        || !ids.insert(&e.reference)
                    {
                        issue = Err("Invalid or duplicate parameter reference".into())
                    }
                    if let Err(e) = e.definition.validate() {
                        issue = Err(e)
                    }
                }
            }
            for r in &i.anchors {
                if !valid_id(&r.instance) || !valid_id(&r.parameter) || !anchors.insert(r) {
                    issue = Err("Invalid or ambiguous parameter anchor".into())
                }
            }
        });
        issue?;
    }
    Ok(())
}
/// Check a current descriptor before offering it to a remote controller.
/// Grant ownership and revision checks still apply at the host.
pub fn remote_writable(project: &Project, d: &Descriptor) -> bool {
    d.writable
        && project
            .content
            .get(&d.fixture)
            .and_then(|layers| layers.get(d.layer))
            .and_then(Option::as_ref)
            .is_some_and(|s| {
                !crate::engine::Engine::local_only_stack(&s.root)
                    && d.node
                        .and_then(|id| s.root.find(id))
                        .and_then(|n| n.instrument.as_ref())
                        .is_some_and(|i| i.anchors.contains(&d.reference))
            })
}
pub fn catalogue(p: &Project) -> Vec<Descriptor> {
    let mut out = vec![];
    for (fixture, layers) in &p.content {
        for (layer, stack) in layers.iter().enumerate() {
            let Some(stack) = stack else { continue };
            out.extend(stack_catalogue(fixture, layer, stack));
        }
    }
    out
}

/// Read only the inspected stack, without walking other fixtures on every UI frame.
pub fn stack_catalogue(
    fixture: &str,
    layer: usize,
    stack: &crate::model::Stack,
) -> Vec<Descriptor> {
    let mut out = Vec::new();
    visit(&stack.root, &mut |owner, i| {
        for (order, e) in i.parameters.iter().enumerate() {
            let d = &e.definition;
            let (behavior, key, unit) = d.target.fields();
            let mut target = None;
            visit(owner, &mut |n, meta| {
                if meta.anchors.contains(&e.reference) {
                    target = Some(n)
                }
            });
            let typed = matches!(d.target, Target::Typed { .. });
            let (kind, options, _) = if typed {
                target
                    .and_then(|n| buttons::info(n, key))
                    .unwrap_or(("missing", vec![], [0., 1.]))
            } else {
                ("float", vec![], [d.min, d.max])
            };
            let raw = target.filter(|n| n.behavior == behavior).and_then(|n| {
                n.properties
                    .get(key)
                    .cloned()
                    .or_else(|| scenic::node_defaults(n).ok()?.get(key).cloned())
            });
            let value = raw
                .as_ref()
                .filter(|_| matches!(kind, "float" | "integer"))
                .and_then(scenic::number)
                .and_then(|v| d.target.convert(v));
            let (typed_value, typed_default) = match &d.target {
                Target::Typed { default, .. } => (raw, default.clone()),
                _ => (value.map(|v| json!(v)), json!(d.default)),
            };
            let reason = match target {
                None => Some("Target missing from owner"),
                Some(n) if n.behavior != behavior => Some("Incompatible target"),
                Some(n)
                    if n.drivers.contains_key(key)
                        || n.drivers.keys().any(|k| k.starts_with(&format!("{key}."))) =>
                {
                    Some("Driven property · edit its upstream source")
                }
                _ if typed_value.is_none() || kind == "missing" => Some("Invalid or missing value"),
                _ => None,
            };
            out.push(Descriptor {
                kind: kind.into(),
                options,
                typed_value,
                typed_default,
                reference: e.reference.clone(),
                label: d.label.clone(),
                unit: unit.into(),
                min: d.min,
                max: d.max,
                default: d.default,
                curve: d.curve,
                value,
                writable: reason.is_none(),
                reason: reason.map(str::to_owned),
                fixture: fixture.to_owned(),
                layer,
                owner: owner.id,
                node: target.map(|n| n.id),
                key: key.into(),
                order,
            });
        }
    });
    out
}

fn mark(n: &mut Node, r: &ParameterRef, def: &Definition) -> Result<()> {
    let (behavior, key, _) = def.target.fields();
    if n.behavior != behavior {
        return Err("Incompatible parameter owner".into());
    }
    let mut defaults = scenic::node_defaults(n)?;
    let v = defaults.remove(key).ok_or("Unknown exposed property")?;
    let raw = n.properties.entry(key.into()).or_insert(v);
    if !matches!(def.target, Target::Typed { .. })
        && scenic::number(raw)
            .and_then(|v| def.target.convert(v))
            .is_none()
    {
        return Err("Expected scalar".into());
    }
    n.instrument
        .get_or_insert_with(Default::default)
        .anchors
        .push(r.clone());
    Ok(())
}
fn clean(node: &mut Node, r: &ParameterRef) {
    if let Some(meta) = &mut node.instrument {
        meta.anchors.retain(|a| a != r);
        if meta.anchors.is_empty() && meta.parameters.is_empty() {
            node.instrument = None
        }
    }
    for n in node.children.iter_mut().chain(node.drivers.values_mut()) {
        clean(n, r)
    }
}
pub(crate) fn forget_property(root: &mut Node, node: u64, key: &str) {
    let mut removed = BTreeSet::new();
    visit(root, &mut |_, meta| {
        for e in &meta.parameters {
            if e.definition.target.fields().1 == key {
                removed.insert(e.reference.clone());
            }
        }
    });
    if let Some(n) = root.find_mut(node) {
        if let Some(meta) = &mut n.instrument {
            meta.anchors.retain(|r| !removed.contains(r));
            if meta.anchors.is_empty() && meta.parameters.is_empty() {
                n.instrument = None
            }
        }
    }
}
fn owner_mut<'a>(p: &'a mut Project, d: &Descriptor) -> Result<&'a mut Node> {
    p.content
        .get_mut(&d.fixture)
        .and_then(|layers| layers.get_mut(d.layer))
        .and_then(Option::as_mut)
        .and_then(|s| s.root.find_mut(d.owner))
        .ok_or_else(|| "Missing instrument owner".into())
}
pub(crate) fn promote(
    owner: &mut Node,
    node: u64,
    reference: ParameterRef,
    definition: Definition,
) -> Result<()> {
    definition.validate()?;
    if !valid_id(&reference.instance) || !valid_id(&reference.parameter) {
        return Err("Invalid parameter reference".into());
    }
    mark(
        owner.find_mut(node).ok_or("Target outside owner")?,
        &reference,
        &definition,
    )?;
    owner
        .instrument
        .get_or_insert_with(Default::default)
        .parameters
        .push(Exposure {
            reference,
            definition,
        });
    Ok(())
}
pub(crate) fn apply(p: &mut Project, edit: ParameterEdit) -> Result<()> {
    use ParameterEdit::*;
    let r = match &edit {
        Expose {
            reference,
            fixture,
            layer,
            owner,
            node,
            definition,
        } => {
            let root = &mut p
                .content
                .get_mut(fixture)
                .and_then(|l| l.get_mut(*layer))
                .and_then(Option::as_mut)
                .ok_or("Unknown stack")?
                .root;
            let n = root.find_mut(*owner).ok_or("Missing parameter owner")?;
            promote(n, *node, reference.clone(), definition.clone())?;
            return validate(p.content.values().flatten().flatten());
        }
        SetTyped { reference, .. }
        | Set { reference, .. }
        | Rename { reference, .. }
        | Reorder { reference, .. }
        | Unexpose { reference }
        | Repair { reference, .. } => reference.clone(),
    };
    let d = catalogue(p)
        .into_iter()
        .find(|d| d.reference == r)
        .ok_or("Unknown public parameter")?;
    let owner = owner_mut(p, &d)?;
    let list = &mut owner
        .instrument
        .as_mut()
        .ok_or("Missing instrument")?
        .parameters;
    let def = &mut list
        .get_mut(d.order)
        .filter(|e| e.reference == r)
        .ok_or("Ambiguous owner")?
        .definition;
    match edit {
        Expose { .. } => unreachable!(),
        Set { .. } | SetTyped { .. } => {
            let value = match edit {
                Set { value, .. } if d.value.is_some() => json!(value),
                Set { .. } => return Err("Expected a numeric control".into()),
                SetTyped { value, .. } => value,
                _ => unreachable!(),
            };
            let native = buttons::native(&d, def, &value)?;
            owner
                .find_mut(d.node.ok_or("Missing node")?)
                .filter(|n| {
                    n.instrument
                        .as_ref()
                        .is_some_and(|i| i.anchors.contains(&r))
                })
                .ok_or("Ambiguous target")?
                .properties
                .insert(d.key, native);
        }
        Rename { label, .. } => {
            def.label = label;
            def.validate()?
        }
        Reorder { order, .. } => {
            if order >= list.len() {
                return Err("Invalid parameter order".into());
            }
            let e = list.remove(d.order);
            list.insert(order, e);
        }
        Unexpose { .. } => {
            list.remove(d.order);
            for stack in p.content.values_mut().flatten().flatten() {
                clean(&mut stack.root, &r)
            }
        }
        Repair { node, .. } => {
            let def = def.clone();
            for stack in p.content.values_mut().flatten().flatten() {
                clean(&mut stack.root, &r)
            }
            let owner = owner_mut(p, &d)?;
            mark(
                owner.find_mut(node).ok_or("Target outside owner")?,
                &r,
                &def,
            )?;
        }
    }
    Ok(())
}

/// Call on an owned copy before inserting it. Drop anchors whose owner was
/// outside the copied branch. The caller supplies portable fresh IDs.
pub fn remap_copy(root: &mut Node, mut fresh: impl FnMut() -> Result<String>) -> Result<()> {
    let mut ids = BTreeMap::new();
    visit(root, &mut |_, i| {
        for e in &i.parameters {
            ids.insert(e.reference.instance.clone(), String::new());
        }
    });
    let mut used = ids.keys().cloned().collect::<BTreeSet<_>>();
    for id in ids.values_mut() {
        *id = fresh()?;
        if !valid_id(id) || !used.insert(id.clone()) {
            return Err("A copy requires a fresh instrument instance".into());
        }
    }
    fn rewrite(n: &mut Node, ids: &BTreeMap<String, String>) {
        crate::bindings::macros::remap(n, ids);
        if let Some(i) = &mut n.instrument {
            for e in &mut i.parameters {
                e.reference.instance = ids[&e.reference.instance].clone()
            }
            i.anchors.retain_mut(|a| {
                if let Some(id) = ids.get(&a.instance) {
                    a.instance = id.clone();
                    true
                } else {
                    false
                }
            });
            if i.anchors.is_empty() && i.parameters.is_empty() {
                n.instrument = None
            }
        }
        for child in n.children.iter_mut().chain(n.drivers.values_mut()) {
            rewrite(child, ids)
        }
    }
    rewrite(root, &ids);
    Ok(())
}

pub(crate) fn timeline_value(p: &Project, d: &Descriptor, v: &Value) -> Result<Value> {
    let def = &p.content[&d.fixture][d.layer]
        .as_ref()
        .and_then(|s| s.root.find(d.owner))
        .and_then(|n| n.instrument.as_ref())
        .and_then(|i| i.parameters.get(d.order))
        .ok_or("Unavailable exposure")?
        .definition;
    buttons::native(d, def, v)
}
