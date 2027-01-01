//! Client-side UI stacks. No scene evaluator, input devices or session clock.
use crate::model::{Authoring, Node, Result, Stack};
use crate::parameters::ParameterRef;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashSet;

pub mod gains;
mod shared;
pub use shared::{Shared, State as SwitchState};
#[cfg(test)]
#[path = "surface/tests.rs"]
mod tests;

pub const EXAMPLE: &str = include_str!("surface/example.yaml");
pub const KEY: &str = "instrument_surfaces";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    version: u32,
    stack: Stack,
}

pub fn load(source: Option<&Authoring>) -> Result<Option<Stack>> {
    let Some(value) = source.and_then(|a| a.extra.get(KEY)) else {
        return Ok(None);
    };
    let doc: Document = serde_json::from_value(value.clone()).map_err(|e| e.to_string())?;
    if doc.version != 1 {
        return Err("Unsupported surface version".into());
    }
    validate(&doc.stack)?;
    Ok(Some(doc.stack))
}

/// Prepare a SetAuthoring payload from the same revision as the command.
pub fn store(source: Option<&Authoring>, stack: Stack) -> Result<Authoring> {
    validate(&stack)?;
    load(source)?;
    let mut a = source.cloned().unwrap_or_else(|| Authoring {
        version: 1,
        palette: None,
        show: None,
        led: None,
        extra: Default::default(),
    });
    a.extra
        .insert(KEY.into(), json!(Document { version: 1, stack }));
    a.validate()?;
    Ok(a)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    name: String,
    enabled: Option<bool>,
    stack: Value,
}

/// Restricted ScenicScript reader. Use scenic::encode for writing.
pub fn parse(script: &str) -> Result<Stack> {
    if script.len() > 256 * 1024 {
        return Err("Surface exceeds 256 KiB".into());
    }
    let env: Envelope = serde_yaml::from_str(script).map_err(|e| e.to_string())?;
    fn block(v: Value, next: &mut u64, depth: usize) -> Result<Node> {
        if depth > 32 || *next > 1024 {
            return Err("Surface exceeds 32 levels or 1024 nodes".into());
        }
        let map = v
            .as_object()
            .filter(|m| m.len() == 1)
            .ok_or("Expected one UI block")?;
        let (kind, fields) = map.iter().next().unwrap();
        let mut fields = fields.as_object().ok_or("Expected surface fields")?.clone();
        let mut node: Node = serde_json::from_value(json!({"id":*next,"behavior":kind}))
            .map_err(|e| e.to_string())?;
        *next += 1;
        if let Some(children) = fields.remove("in") {
            let Value::Array(children) = children else {
                return Err("Expected ordered UI children".into());
            };
            for child in children {
                node.children.push(block(child, next, depth + 1)?)
            }
        }
        if let Some(level) = fields.remove("Level") {
            node.drivers
                .insert("Level".into(), block(level, next, depth + 1)?);
        }
        node.properties = fields.into_iter().collect();
        Ok(node)
    }
    let stack = Stack {
        name: env.name,
        enabled: env.enabled.unwrap_or(true),
        root: block(env.stack, &mut 1, 0)?,
    };
    validate(&stack)?;
    Ok(stack)
}

pub fn target(value: &Value) -> Result<ParameterRef> {
    let r: ParameterRef = serde_json::from_value(value.clone()).map_err(|e| e.to_string())?;
    if r.instance.trim().is_empty() || r.parameter.trim().is_empty() {
        return Err("Empty surface reference".into());
    }
    Ok(r)
}

fn reference(v: &Value) -> bool {
    target(v).is_ok()
}

/// Apply a package owner's explicit remap, preserving external targets.
pub fn remap_instance(stack: &mut Stack, from: &str, to: &str) -> Result<()> {
    fn visit(node: &mut Node, from: &str, to: &str) {
        if let Some(targets) = node
            .properties
            .get_mut("Shared")
            .and_then(|s| s.get_mut("targets"))
            .and_then(Value::as_array_mut)
        {
            for v in targets {
                if v["instance"] == from {
                    v["instance"] = json!(to)
                }
            }
        }
        for key in ["Target", "X", "Y"] {
            if let Some(v) = node.properties.get_mut(key) {
                if v["instance"] == from {
                    v["instance"] = json!(to)
                }
            }
        }
        for child in node.children.iter_mut().chain(node.drivers.values_mut()) {
            visit(child, from, to)
        }
    }
    validate(stack)?;
    let mut copy = stack.clone();
    visit(&mut copy.root, from, to);
    validate(&copy)?;
    *stack = copy;
    Ok(())
}

pub fn validate(stack: &Stack) -> Result<()> {
    fn walk(n: &Node, depth: usize, driver: bool, ids: &mut HashSet<u64>) -> Result<()> {
        if depth > 32
            || ids.len() >= 1024
            || n.id == 0
            || n.id > u32::MAX as u64
            || !ids.insert(n.id)
        {
            return Err("Invalid surface depth, size or node ID".into());
        }
        let kind = n.behavior.as_str();
        if (depth == 0) != (kind == "Surface")
            || driver != (kind == "Read")
            || n.instrument.is_some()
            || n.bypassed
            || !n.driver_ranges.is_empty()
            || !n.vector_ranges.is_empty()
            || !n.effect_presets.is_empty()
        {
            return Err(format!("Unsupported surface context for {kind}"));
        }
        let props = &n.properties;
        let valid = match kind {
            "Surface" | "Row" | "Column" => {
                props.is_empty() && !n.children.is_empty() && n.drivers.is_empty()
            }
            "Slider" if props.contains_key("Shared") => {
                props.len() == 2 && Shared::from_node(n).is_ok()
            }
            "Slider" | "Read" => props.len() == 1 && props.get("Target").is_some_and(reference),
            "Button" => {
                props.len() == 2 && props.get("Target").is_some_and(reference) && button(n).is_ok()
            }
            "XY Pad" => {
                props.len() == 2
                    && ["X", "Y"]
                        .iter()
                        .all(|k| props.get(*k).is_some_and(reference))
                    && props["X"] != props["Y"]
            }
            _ => false,
        };
        if !valid
            || (!props.is_empty() && !n.children.is_empty())
            || (driver && !n.drivers.is_empty())
        {
            return Err(format!("Invalid surface block or targets for {kind}"));
        }
        for child in &n.children {
            walk(child, depth + 1, false, ids)?
        }
        for (key, d) in &n.drivers {
            if key != "Level" {
                return Err("Only Level may be driven".into());
            }
            walk(d, depth + 1, true, ids)?
        }
        Ok(())
    }
    walk(&stack.root, 0, false, &mut HashSet::new())
}

pub struct Widget<'a> {
    pub node: &'a Node,
    /// Left, top, width, height in client units.
    pub bounds: [f32; 4],
    /// None means a missing visual source.
    pub level: Option<f64>,
}
impl Widget<'_> {
    pub fn position(&self, [px, py]: [f32; 2]) -> [f64; 2] {
        let [x, y, w, h] = self.bounds;
        [
            ((px - x) / w).clamp(0., 1.) as f64,
            (1. - (py - y) / h).clamp(0., 1.) as f64,
        ]
    }
}

/// Read normalized display levels only. Input mapping belongs to bindings.
pub fn layout(
    stack: &Stack,
    [w, h]: [f32; 2],
    read: impl Fn(&Value) -> Option<f64>,
) -> Result<Vec<Widget<'_>>> {
    validate(stack)?;
    if ![w, h].iter().all(|n| n.is_finite() && *n > 0.) {
        return Err("Invalid surface viewport".into());
    }
    let mut widgets = Vec::new();
    if !stack.enabled {
        return Ok(widgets);
    }
    let mut work = vec![(&stack.root, [0., 0., w, h])];
    while let Some((node, bounds)) = work.pop() {
        if node.children.is_empty() {
            let level = match node.drivers.get("Level") {
                Some(d) => read(&d.properties["Target"])
                    .filter(|v| v.is_finite())
                    .map(|v| v.clamp(0., 1.)),
                None => Some(1.),
            };
            widgets.push(Widget {
                node,
                bounds,
                level,
            });
        } else {
            let axis = usize::from(node.behavior != "Row");
            let step = bounds[axis + 2] / node.children.len() as f32;
            for (i, c) in node.children.iter().enumerate().rev() {
                let mut cell = bounds;
                cell[axis] += i as f32 * step;
                cell[axis + 2] = step;
                work.push((c, cell))
            }
        }
    }
    Ok(widgets)
}

use crate::{
    bindings::{Control, Profile, Response},
    engine::Command,
    parameters::{Curve, Descriptor, ParameterEdit},
};

pub fn descriptor<'a>(items: &'a [Descriptor], value: &Value) -> Option<&'a Descriptor> {
    let r = target(value).ok()?;
    items.iter().find(|d| d.reference == r)
}

/// Inverse of the parameter's own response, independent of any controller.
pub fn level(d: &Descriptor) -> Option<f64> {
    let value = d.value?;
    let f = |v: f64| if d.curve == Curve::Log { v.ln() } else { v };
    let t = (f(value) - f(d.min)) / (f(d.max) - f(d.min));
    t.is_finite().then_some(t.clamp(0., 1.))
}

pub fn button(n: &Node) -> Result<crate::parameters::Button> {
    use crate::parameters::{Button, ButtonAction};
    if n.behavior != "Button" {
        return Err("Expected button".into());
    }
    let action = n.properties.get("Action").ok_or("Missing action")?;
    if action == "reset" {
        Ok(Button {
            action: ButtonAction::Reset,
            component: None,
        })
    } else {
        serde_json::from_value(action.clone()).map_err(|e| e.to_string())
    }
}
/// A client submits the resulting command once, at its starting revision.
pub fn edit(node: &Node, [x, y]: [f64; 2], items: &[Descriptor]) -> Result<Command> {
    let set = |key: &str, t: Option<f64>| {
        let d = node
            .properties
            .get(key)
            .and_then(|v| descriptor(items, v))
            .ok_or("Missing surface target")?;
        if !d.writable {
            return Err(d.reason.clone().unwrap_or_else(|| "Read only".into()));
        }
        if d.value.is_none() {
            return Err("Expected numeric surface target".into());
        }
        let value = match t {
            Some(t) => Response {
                range: [d.min, d.max],
                log: d.curve == Curve::Log,
            }
            .map(t)?,
            None => d.default,
        };
        Ok(Command::Parameter {
            edit: ParameterEdit::Set {
                reference: d.reference.clone(),
                value: if d.kind == "integer" {
                    value.round()
                } else {
                    value
                },
            },
        })
    };
    match node.behavior.as_str() {
        "Slider" if node.properties.contains_key("Shared") => {
            Shared::from_node(node)?.edit(x, items)
        }
        "Slider" => set("Target", Some(x)),
        "Button" => {
            let b = button(node)?;
            if matches!(b.action, crate::parameters::ButtonAction::Hold { .. }) {
                return Err("Use parameter_button for holds".into());
            }
            let d = node
                .properties
                .get("Target")
                .and_then(|v| descriptor(items, v))
                .ok_or("Missing button target")?;
            let value = crate::parameters::button_value(d, &b)?;
            Ok(Command::Parameter {
                edit: ParameterEdit::SetTyped {
                    reference: d.reference.clone(),
                    value,
                },
            })
        }
        "XY Pad" => Ok(Command::Batch {
            commands: vec![set("X", Some(x))?, set("Y", Some(y))?],
        }),
        _ => Err("Unknown surface interaction".into()),
    }
}

pub struct Cell<'a> {
    pub control: &'a Control,
    pub bounds: [f32; 4],
}

/// Project a borrowed device profile without decoding or inventing messages.
pub fn replica(profile: &Profile, [w, h]: [f32; 2]) -> Result<Vec<Cell<'_>>> {
    profile.validate()?;
    let extent = profile.extent.map(f32::from);
    if profile.controls.is_empty() || ![w, h].iter().all(|v| v.is_finite() && *v > 0.) {
        return Err("Invalid controller viewport or profile".into());
    }
    let (dx, dy) = (w / extent[0], h / extent[1]);
    Ok(profile
        .controls
        .iter()
        .map(|control| Cell {
            control,
            bounds: [
                f32::from(control.xy[0]) * dx,
                f32::from(control.xy[1]) * dy,
                dx * f32::from(control.size[0]),
                dy * f32::from(control.size[1]),
            ],
        })
        .collect())
}

/// Rebuild display descriptors without accepting private paths from a controller.
pub fn snapshot_descriptors(snapshot: &Value) -> Result<Vec<Descriptor>> {
    snapshot
        .get("parameters")
        .and_then(Value::as_array)
        .ok_or("Missing parameter rows")?
        .iter()
        .map(|row| {
            let mut r = row.clone();
            let fields = r.as_object_mut().ok_or("Invalid parameter row")?;
            for (k, v) in [
                ("fixture", json!("")),
                ("layer", json!(0)),
                ("owner", json!(0)),
                ("node", Value::Null),
                ("key", json!("")),
            ] {
                fields.insert(k.into(), v);
            }
            serde_json::from_value(r).map_err(|e| e.to_string())
        })
        .collect()
}
