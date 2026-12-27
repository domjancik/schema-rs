//! Authoring contract shared by portable and native clients. Recipe roots
//! are ordinary editable nodes, not a second executable graph format.
use crate::{
    model::{Node, Result},
    scenic::{self, Behavior},
};
use serde_json::{json, Value};
use std::{collections::BTreeMap, sync::OnceLock};
type Props = BTreeMap<String, Value>;
pub const BOUNDS: &str = "Create.Position.Group.Bounds";
pub fn parameter(behavior: &str, key: &str) -> bool {
    matches!(behavior, "Script.Value" | "Script.Pixel") && key.starts_with("param.")
}
pub(crate) fn parameters(node: &Node, defs: &mut Props) -> Result<()> {
    if !matches!(node.behavior.as_str(), "Script.Value" | "Script.Pixel") {
        return Ok(());
    }
    let mut count = 0;
    for (key, v) in &node.properties {
        let Some(name) = key.strip_prefix("param.") else {
            continue;
        };
        count += 1;
        if count > 32
            || name.len() > 40
            || !name.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
            || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            || matches!(
                name,
                "input"
                    | "t"
                    | "s"
                    | "x"
                    | "y"
                    | "z"
                    | "pixel"
                    | "u"
                    | "index"
                    | "count"
                    | "params"
                    | "if"
                    | "else"
                    | "true"
                    | "false"
                    | "let"
                    | "const"
                    | "fn"
                    | "return"
                    | "this"
                    | "for"
                    | "in"
                    | "loop"
                    | "while"
                    | "switch"
                    | "break"
                    | "continue"
                    | "throw"
                    | "try"
                    | "catch"
                    | "import"
                    | "export"
                    | "as"
                    | "private"
                    | "do"
                    | "until"
            )
            || !v.is_number()
        {
            return Err(format!(
                "Invalid expression parameter {key} (maximum 32 numeric variables)"
            ));
        }
        defs.insert(key.clone(), json!(0.0));
    }
    Ok(())
}
pub(crate) fn bind(scope: &mut rhai::Scope<'_>, p: &Props) {
    for (key, v) in p {
        if let Some(name) = key.strip_prefix("param.") {
            scope.push(name.to_owned(), v.as_f64().unwrap_or(0.));
        }
    }
}
pub fn kind(key: &str, value: &Value) -> Option<&'static str> {
    if matches!(key, "Color" | "Tint" | "Default") && value.as_array().is_some_and(|a| a.len() == 4)
    {
        Some("color")
    } else if value.is_number() || value.is_boolean() {
        Some("value")
    } else if value
        .as_array()
        .is_some_and(|v| v.len() == 3 && v.iter().all(Value::is_number))
        && !matches!(key, "Cases" | "Thresholds" | "Emitters")
    {
        Some(if key == "Rotation" {
            "rotation"
        } else {
            "position"
        })
    } else if matches!(key, "Color" | "Tint" | "Default")
        && value.as_str().is_some_and(|s| scenic::color(s).is_ok())
    {
        Some("color")
    } else {
        None
    }
}
pub(crate) fn vector_axes(defs: &Props, key: &str) -> Option<&'static str> {
    let axes = axes(kind(key, defs.get(key)?)?);
    (!axes.is_empty()).then_some(axes)
}
fn axes(kind: &str) -> &'static str {
    match kind {
        "position" | "rotation" => "XYZ",
        "color" => "RGBA",
        _ => "",
    }
}
pub(crate) fn component<'a>(defs: &Props, path: &'a str) -> Option<(&'a str, usize)> {
    let (base, axis) = path.rsplit_once('.')?;
    if axis.len() != 1 {
        return None;
    }
    let k = kind(base, defs.get(base)?)?;
    Some((base, axes(k).find(axis)?))
}
pub(crate) fn apply_components(props: &mut Props, driven: &Props) {
    for (path, value) in driven {
        let Some((key, i)) = component(props, path) else {
            continue;
        };
        let Some(v) = value.as_f64() else { continue };
        let base = props.get_mut(key).unwrap();
        if let Some(a) = base.as_array_mut() {
            a[i] = json!(if a.len() == 4 { v.clamp(0., 1.) } else { v });
        } else if let Ok(mut c) = color(base) {
            c[i] = v.clamp(0., 1.);
            *base = json!(c);
        }
    }
}
pub(crate) fn color(v: &Value) -> Result<[f64; 4]> {
    if let Some(s) = v.as_str() {
        return scenic::color(s);
    }
    serde_json::from_value(v.clone()).map_err(|_| "Invalid driver color".into())
}
#[derive(serde::Serialize)]
struct Control {
    parameter: String,
    node: u64,
    definition: crate::parameters::Definition,
}
fn controls(id: &str) -> Vec<Control> {
    use crate::parameters::{Curve, Definition, Target};
    let speed = |node, default| Control {
        parameter: "speed".into(),
        node,
        definition: Definition {
            default,
            ..Definition::breathing_speed()
        },
    };
    let scalar = |parameter: &str,
                  node,
                  label: &str,
                  behavior: &str,
                  key: &str,
                  unit: &str,
                  min,
                  max,
                  default| Control {
        parameter: parameter.into(),
        node,
        definition: Definition {
            label: label.into(),
            min,
            max,
            default,
            curve: Curve::Linear,
            target: Target::Scalar {
                behavior: behavior.into(),
                key: key.into(),
                unit: unit.into(),
            },
        },
    };
    let duration = |node| {
        scalar(
            "duration",
            node,
            "Travel time",
            "Create.Position.Bezier",
            "Duration",
            "s",
            0.1,
            30.,
            4.,
        )
    };
    let interval = || {
        scalar(
            "interval",
            2,
            "Wander interval",
            "Create.Position.Random",
            "Interval",
            "s",
            0.1,
            20.,
            2.,
        )
    };
    match id {
        "group.sweep" => vec![speed(2, 0.25)],
        "group.bounce" => vec![speed(3, 0.5), interval()],
        "group.random" => vec![interval()],
        "group.path" | "coordinates.path" => vec![duration(2)],
        "value.oscillate" => vec![speed(1, 0.25)],
        "value.expression" => vec![
            scalar(
                "rate",
                1,
                "Rate",
                "Script.Value",
                "param.rate",
                "rad/s",
                0.,
                10.,
                2.,
            ),
            Control {
                parameter: "modulation".into(),
                node: 2,
                definition: Definition {
                    label: "Gain modulation".into(),
                    default: 1. / 6.,
                    ..Definition::breathing_speed()
                },
            },
        ],
        _ => vec![],
    }
}
fn entry(id: &str, title: &str, description: &str, output: &str, root: Value) -> Value {
    json!({"id":id,"title":title,"description":description,"output":output,"root":root,"controls":controls(id)})
}
fn node(id: u64, key: &str, p: Value) -> Value {
    json!({"id":id,"behavior":key,"properties":p,"children":[],"drivers":{}})
}
fn build() -> Vec<Value> {
    let mut random = node(1, BOUNDS, json!({"Group":""}));
    random["drivers"]["Coordinates"] = node(
        2,
        "Create.Position.Random",
        json!({"Minimum":[0,0,0],"Maximum":[1,1,1],"Interval":2.,"Filter Time":1.}),
    );
    let mut sweep = node(1, BOUNDS, json!({"Group":""}));
    sweep["drivers"]["Coordinates.X"] = node(
        2,
        "Create.Value.LFO",
        json!({"Period":4.,"Type":0,"Clock mode":1}),
    );
    let mut bounce = random.clone();
    bounce["drivers"]["Coordinates.Y"] = node(
        3,
        "Create.Value.LFO",
        json!({"Period":2.,"Type":2,"Clock mode":1}),
    );
    let mut path = node(1, BOUNDS, json!({"Group":""}));
    path["drivers"]["Coordinates"] = node(
        2,
        "Create.Position.Bezier",
        json!({"P0":[0,0,0],"P1":[0,1,0],"P2":[1,1,1],"P3":[1,0,1],"Duration":4.}),
    );
    let mut audio = node(1, BOUNDS, json!({"Group":""}));
    audio["drivers"]["Coordinates.Y"] = node(2, "Create.Value.Audio.Level", json!({}));
    let mut expression = node(
        1,
        "Script.Value",
        json!({"Code":"(0.5 + 0.5 * sin(t * rate)) * gain","param.rate":2.0,"param.gain":1.0}),
    );
    expression["drivers"]["param.gain"] =
        node(2, "Create.Value.LFO", json!({"Period":6.,"Type":2}));
    vec![
        entry(
            "coordinates.random",
            "Random coordinates",
            "Move inside the unit cube.",
            "position",
            random["drivers"]["Coordinates"].clone(),
        ),
        entry(
            "coordinates.path",
            "Normalized path",
            "Sweep through the unit cube.",
            "position",
            path["drivers"]["Coordinates"].clone(),
        ),
        entry(
            "group.random",
            "Move randomly within a group",
            "Choose a group or use the complete layout.",
            "position",
            random,
        ),
        entry(
            "group.sweep",
            "Sweep across a group",
            "Drive X with a continuous ramp.",
            "position",
            sweep,
        ),
        entry(
            "group.bounce",
            "Wander with oscillating height",
            "Override Y on a random XYZ driver.",
            "position",
            bounce,
        ),
        entry(
            "group.path",
            "Follow a curved path",
            "Map a normalized Bézier curve into the group.",
            "position",
            path,
        ),
        entry(
            "group.audio",
            "Move to audio",
            "Drive height from audio slot zero.",
            "position",
            audio,
        ),
        entry(
            "group.center",
            "Group center",
            "Use the midpoint of the layout bounds.",
            "position",
            node(1, BOUNDS, json!({"Group":""})),
        ),
        entry(
            "group.coordinates",
            "Group coordinates",
            "Set each normalized axis by hand.",
            "position",
            node(1, BOUNDS, json!({"Coordinates":[0.5,0.5,0.5]})),
        ),
        entry(
            "position.random",
            "Random position",
            "Generate independent coordinates between two limits.",
            "position",
            node(1, "Create.Position.Random", json!({})),
        ),
        entry(
            "position.curve",
            "Bézier path",
            "Animate a position through four points.",
            "position",
            node(1, "Create.Position.Bezier", json!({})),
        ),
        entry(
            "rotation.follow",
            "Aim at a fixture",
            "Select a target fixture.",
            "rotation",
            node(1, "Create.Rotation.Follow", json!({})),
        ),
        entry(
            "rotation.xyz",
            "Independent axes",
            "Drive rotation in turns.",
            "rotation",
            node(1, "Create.Rotation", json!({"Mode":1})),
        ),
        entry(
            "color.global",
            "Global color",
            "Read a shared color slot.",
            "color",
            node(1, "Create.Color.Global", json!({})),
        ),
        entry(
            "color.gray",
            "Grayscale",
            "Drive grayscale brightness.",
            "color",
            node(1, "Create.Color.Grayscale", json!({})),
        ),
        entry(
            "value.oscillate",
            "Oscillate",
            "Smooth sine oscillator.",
            "value",
            node(
                1,
                "Create.Value.LFO",
                json!({"Type":2,"Clock mode":1,"Period":4.}),
            ),
        ),
        entry(
            "value.random",
            "Random value",
            "Generate a changing scalar.",
            "value",
            node(1, "Create.Value.Random", json!({})),
        ),
        entry(
            "value.curve",
            "Bézier value",
            "Animate a scalar between endpoints.",
            "value",
            node(1, "Create.Value.Bezier", json!({})),
        ),
        entry(
            "value.audio",
            "Audio level",
            "Use the level of audio slot zero.",
            "value",
            node(1, "Create.Value.Audio.Level", json!({})),
        ),
        entry(
            "value.expression",
            "Expression with controls",
            "Edit rate and drive gain independently.",
            "value",
            expression,
        ),
    ]
}
fn list() -> &'static [Value] {
    static LIST: OnceLock<Vec<Value>> = OnceLock::new();
    LIST.get_or_init(build)
}
pub fn registry() -> Value {
    json!({"version":1,"recipes":list()})
}
pub fn instantiate(id: &str) -> Result<Node> {
    let v = list()
        .iter()
        .find(|r| r["id"] == id)
        .ok_or("Unknown recipe")?;
    serde_json::from_value(v["root"].clone()).map_err(|e| e.to_string())
}
/// Resolve local numeric IDs once, before insertion renumbers the recipe tree.
pub fn instantiate_promoted(id: &str, instance: &str) -> Result<Node> {
    let mut root = instantiate(id)?;
    for c in controls(id) {
        crate::parameters::promote(
            &mut root,
            c.node,
            crate::parameters::ParameterRef {
                instance: instance.into(),
                parameter: c.parameter,
            },
            c.definition,
        )?;
    }
    Ok(root)
}
pub fn suggestions(kind: &str) -> Vec<&'static str> {
    list()
        .iter()
        .filter(|r| r["output"] == kind)
        .filter_map(|r| r["id"].as_str())
        .collect()
}
pub fn targets(defs: &Props) -> Value {
    let mut result = json!({});
    for (key, v) in defs {
        if key == "Seed" {
            continue;
        }
        let Some(k) = kind(key, v) else { continue };
        let components: Vec<_> = axes(k).chars().map(|a| format!("{key}.{a}")).collect();
        for path in &components {
            result[path] =
                json!({"kind":"value","components":[],"suggestions":suggestions("value")});
        }
        let mut ranked = suggestions(k);
        if key == "Coordinates" {
            ranked.retain(|id| id.starts_with("coordinates."));
        } else {
            ranked.retain(|id| !id.starts_with("coordinates."));
        }
        result[key] = json!({"kind":k,"components":components,"suggestions":ranked});
        if !axes(k).is_empty() {
            result[key]["vector_axes"] = json!(axes(k));
        }
    }
    result
}
static LEGACY: OnceLock<BTreeMap<&'static str, Props>> = OnceLock::new();
pub(crate) fn group_defaults(key: &str) -> Option<Props> {
    LEGACY.get()?.get(key).cloned()
}
pub(crate) fn decorate(rows: &mut Vec<Behavior>) {
    LEGACY.get_or_init(|| {
        rows.iter()
            .filter(|r| r.key.starts_with("Create.Position.Group."))
            .map(|r| (r.key, r.defaults.clone()))
            .collect()
    });
    let mut bounds = rows
        .iter()
        .find(|r| r.key == "Create.Position.Group.XYZ")
        .unwrap()
        .clone();
    bounds.key = BOUNDS;
    bounds.defaults=serde_json::from_value(json!({"Group":"","Coordinates":[0.5,0.5,0.5],"Padding":0.0,"Reverse":false,"Motion":0,"Speed":0.5,"Speed Audio":0.0,"Axis":0,"Continuous":true,"Seed":0})).unwrap();
    bounds.info.insert("name".into(), json!("Group Bounds"));
    bounds.info.insert(
        "summary".into(),
        json!("Map normalized coordinates to a group’s layout bounds."),
    );
    bounds.info.insert("description".into(),json!("Drive all three coordinates or override individual axes. An empty group uses all fixtures."));
    bounds.info.insert(
        "options".into(),
        json!({"Motion":["Coordinates","Slide","Random"],"Axis":["X","Y","Z"]}),
    );
    bounds.info.insert("parameter_types".into(),json!({"Group":"String","Coordinates":"Vector3","Padding":"Float32","Reverse":"Boolean","Motion":"EnumIndex","Speed":"Float32","Speed Audio":"Float32","Axis":"EnumIndex","Continuous":"Boolean","Seed":"Int32"}));
    rows.retain(|r| !r.key.starts_with("Create.Position.Group."));
    rows.push(bounds);
    for r in rows {
        r.info.insert("driver_targets".into(), targets(&r.defaults));
        if matches!(r.key, "Script.Value" | "Script.Pixel") {
            r.info.insert("parameter_prefix".into(), json!("param."));
            r.info.insert(
                "parameter_target".into(),
                json!({"kind":"value","components":[],"suggestions":suggestions("value")}),
            );
        }
    }
}
