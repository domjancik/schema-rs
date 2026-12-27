use crate::model::*;
use serde_json::{json, Value};
use std::{
    borrow::Cow,
    collections::{BTreeMap, HashSet},
};
#[derive(Clone, Debug, serde::Serialize)]
pub struct Behavior {
    #[serde(flatten)]
    pub info: serde_json::Map<String, Value>,
    pub key: &'static str,
    pub defaults: BTreeMap<String, Value>,
    pub extension: bool,
}
pub fn catalog() -> &'static [Behavior] {
    static CATALOG: std::sync::OnceLock<Vec<Behavior>> = std::sync::OnceLock::new();
    CATALOG.get_or_init(build_catalog).as_slice()
}
fn build_catalog() -> Vec<Behavior> {
    let metadata: BTreeMap<String, serde_json::Map<String, Value>> =
        serde_json::from_str(include_str!("../web/block-metadata.json"))
            .expect("valid built-in block metadata");
    let entries: Vec<(&str, Value)> = vec![
        (
            "Spatial.System.Fire",
            json!({"Enabled":true,"Cooling":0.35,"Neighbor distance":0.18,"Transport":0.9,"Seed":1,"Emitters":[],"All emitters":false}),
        ),
        (
            "Spatial.System.Sparks",
            json!({"Enabled":true,"Rate":1.0,"Wind":[0.1,0,0],"Gravity":[0,-0.17,0],"Heat system":"","Heat influence":0.6,"Heat radius":0.3,"Sample radius":0.15,"Seed":2,"Emitters":[],"All emitters":false}),
        ),
        (
            "Spatial.Emit.Fuel",
            json!({"System":"","Enabled":true,"Rate":1.0,"Radius":1.2}),
        ),
        (
            "Spatial.Emit.Sparks",
            json!({"System":"","Enabled":true,"Rate":30.0,"Radius":0.08,"Velocity":[0,1.2,0],"Lifetime":2.0}),
        ),
        ("Spatial.Sample.Fire", json!({"System":"","Gain":1.0})),
        ("Spatial.Sample.Sparks", json!({"System":"","Gain":1.0})),
        (
            crate::bindings::macros::SOURCE,
            json!({"Instance":"","Parameter":""}),
        ),
        ("Create.Value", json!({"Value":1.0})),
        (
            "Create.Value.LFO",
            json!({"Period":1.0,"Type":0,"Clock mode":0}),
        ),
        ("Create.Color.Grayscale", json!({"Value":1.0})),
        (
            "Create.Color",
            json!({"Color":"#ffffff","Dim by incoming value":false}),
        ),
        ("Create.Layer.Above", json!({"Layer":0})),
        ("Modify.Value.Invert", json!({})),
        ("Modify.Value.Clamp", json!({"Minimum":0.,"Maximum":1.})),
        ("Modify.Value.MapTo", json!({"Minimum":0.,"Maximum":1.})),
        (
            "Modify.Value.MapFromTo",
            json!({"Source Min":0.,"Source Max":1.,"Minimum":0.,"Maximum":1.}),
        ),
        ("Modify.Value.Steps", json!({"Count":4})),
        (
            "Modify.Value.Integrate",
            json!({"Reset":false,"Wrap/Clamp":false}),
        ),
        ("Modify.SampleAndHold", json!({"Sample":false})),
        ("Combine.Add", json!({})),
        ("Combine.Multiply", json!({})),
        ("Filter.Manual", json!({"Open":true})),
        ("Convert.Value.ToColor", json!({})),
        ("Combine.Merge", json!({})),
        ("Modify.Color.Invert", json!({"Value":0.0})),
        ("Modify.Color.Dim", json!({"Value":1.})),
        ("Create.Position", json!({"Position":[0,0,0]})),
        (
            "Modify.Position.Takeover",
            json!({"Input":"position","Minimum":[-100,-100,-100],"Maximum":[100,100,100],"Attack":0.12,"Release":0.6}),
        ),
        ("Create.Reference.Fixture", json!({"Fixture":"Fixture"})),
        (
            "Create.Value.Distance",
            json!({"Auto/Setup":false,"Fixture":"Fixture"}),
        ),
        (
            "Spatial.Distance",
            json!({"Position":[0,0,0],"Fixture":"","Auto/Setup":false,"Fixture Only":false}),
        ),
        ("Spatial.Axis", json!({"Axis":0,"Minimum":-5.,"Maximum":5.})),
        (
            "Light.Emitter",
            json!({"Type": 0, "Intensity": 1.0, "Range": 10.0, "Falloff": 2.0, "Color": "#ffffff", "Direction": [0, -1, 0], "Angle": 60.0, "Softness": 0.2, "Width": 2.0, "Height": 2.0, "Two Sided": false, "Channel": "default", "Enabled": true}),
        ),
        (
            "Light.Receiver",
            json!({"Channel": "default", "Fixture": "", "Gain": 1.0, "Include Self": false}),
        ),
        ("Create.Position.Current", json!({})),
        ("Create.Position.XYZ", json!({"X": 0.0, "Y": 0.0, "Z": 0.0})),
        (
            "Create.Position.Group.Center",
            json!({"Group": "Dancefloor"}),
        ),
        (
            "Create.Position.Group.XYZ",
            json!({"Group": "Group", "X": 0.5, "Y": 0.5, "Z": 0.5, "Padding": 0.0, "Reverse": false}),
        ),
        (
            "Create.Position.Group.Slide",
            json!({"Speed": 0.5, "Speed Audio": 0.0, "Group": "Group", "Axis": 0, "Reverse": false}),
        ),
        (
            "Create.Position.Group.Random",
            json!({"Group": "Dancefloor", "Speed": 0.5, "Speed Audio": 0.0, "Padding": 1.0, "Continuous": true, "Seed": 0}),
        ),
        (
            "Create.Value.Random",
            json!({"Interval": 1.0, "Filter Time": 1.0, "Pause": false, "Randomness": 0.0, "Seed": 0}),
        ),
        (
            "Modify.Value.RandomizeTrigger",
            json!({"Probability": 0.5, "Seed": 0}),
        ),
        (
            "Create.Position.Random",
            json!({"Minimum": [-1, -1, -1], "Maximum": [1, 1, 1], "Interval": 1.0, "Filter Time": 1.0, "Pause": false, "Randomness": 0.0, "Seed": 0}),
        ),
        (
            "Create.Position.Bezier",
            json!({"P0": [-3, 0, 0], "P1": [-1, 2, -3], "P2": [1, 2, 3], "P3": [3, 0, 0], "Duration": 4.0, "Progress": -1.0, "Loop": true, "Ping Pong": false}),
        ),
        (
            "Create.Value.Bezier",
            json!({"Start": 0.0, "Control1": 0.0, "Control2": 1.0, "End": 1.0, "Duration": 4.0, "Progress": -1.0, "Loop": true, "Ping Pong": false}),
        ),
        ("Script.Value", json!({"Code":"input","Keep Last":false})),
        ("Script.Pixel", json!({"Code":"1.0", "Color":"#ffffff"})),
    ];
    let mut catalog: Vec<Behavior> = entries
        .into_iter()
        .map(|(key, v)| Behavior {
            info: metadata[key].clone(),
            key,
            defaults: v
                .as_object()
                .unwrap()
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
            extension: matches!(
                key,
                "Modify.Color.Dim"
                    | "Spatial.Distance"
                    | "Spatial.Axis"
                    | "Script.Value"
                    | "Script.Pixel"
                    | "Light.Emitter"
                    | "Light.Receiver"
                    | "Create.Position.Random"
                    | "Create.Position.Bezier"
                    | "Create.Value.Bezier"
            ),
        })
        .collect();
    for (key, spec) in crate::native::specs() {
        if key != "Test.Widgets.FilePicker"
            && crate::native::supported(key)
            && !catalog.iter().any(|b| b.key == key)
        {
            let mut info = metadata[key].clone();
            if !spec.ranges.is_empty() {
                info.insert("property_ranges".into(), json!(spec.ranges));
            }
            catalog.push(Behavior {
                key: key.as_str(),
                defaults: spec.defaults.clone(),
                extension: false,
                info,
            });
        }
    }
    crate::native::families::catalog(&mut catalog);
    catalog
}
thread_local! {static PLUGINS: std::cell::RefCell<std::sync::Arc<crate::plugins::Registry>> = std::cell::RefCell::new(std::sync::Arc::new(crate::plugins::Registry::default()));}
pub fn active_plugins() -> std::sync::Arc<crate::plugins::Registry> {
    PLUGINS.with(|p| p.borrow().clone())
}
pub fn with_plugins<T>(
    registry: std::sync::Arc<crate::plugins::Registry>,
    f: impl FnOnce() -> T,
) -> T {
    struct Restore(std::sync::Arc<crate::plugins::Registry>);
    impl Drop for Restore {
        fn drop(&mut self) {
            PLUGINS.with(|p| *p.borrow_mut() = self.0.clone());
        }
    }
    let previous = PLUGINS.with(|p| p.replace(registry));
    let _restore = Restore(previous);
    f()
}
pub fn defaults(key: &str) -> Result<BTreeMap<String, Value>> {
    if key.starts_with("Create.Position.Group.") && key != crate::recipes::BOUNDS {
        let _ = catalog();
        if let Some(d) = crate::recipes::group_defaults(key) {
            return Ok(d);
        }
    }
    if crate::native::selection::legacy(key).is_some()
        || crate::model::family_alias(key).is_some()
        || matches!(
            key,
            "Test.Widgets.FilePicker"
                | "Modify.Color.Flickerize"
                | "Create.Shapes.ResourceMode.Constant"
        )
    {
        return crate::native::specs()
            .get(key)
            .map(|s| s.defaults.clone())
            .ok_or_else(|| format!("Unsupported behavior: {key}"));
    }
    if key == crate::pixel_extension::KEY {
        return Ok(BTreeMap::from([
            ("Operation".into(), json!("")),
            ("Columns".into(), json!(0)),
            ("Audio slot".into(), json!(0)),
        ]));
    }
    if key == "Plugin.Input" {
        return Ok(BTreeMap::new());
    }
    if let Some(defaults) = active_plugins().defaults(key) {
        return Ok(defaults);
    }
    catalog()
        .iter()
        .find(|b| b.key == key)
        .map(|b| b.defaults.clone())
        .ok_or_else(|| format!("Unsupported behavior: {key}"))
}
pub(crate) fn has_effects(key: &str) -> bool {
    active_plugins().has_effects(key)
}

fn effect_name(node: &Node) -> Result<String> {
    if let Some(value) = node.properties.get("Effect") {
        return value
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| "Effect must be text".into());
    }
    defaults(&node.behavior)?
        .get("Effect")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| "No default effect for this component".into())
}

fn effect_defaults(key: &str, effect: &str) -> Result<BTreeMap<String, Value>> {
    active_plugins()
        .effect_defaults(key, effect)
        .ok_or_else(|| format!("Unknown effect {effect} for {key}"))
}

pub(crate) fn node_defaults(node: &Node) -> Result<BTreeMap<String, Value>> {
    if has_effects(&node.behavior) {
        effect_defaults(&node.behavior, &effect_name(node)?)
    } else {
        let mut d = defaults(&node.behavior)?;
        crate::recipes::parameters(node, &mut d)?;
        Ok(d)
    }
}

pub(crate) fn node_spec(node: &Node) -> Result<Option<Cow<'static, crate::native::Spec>>> {
    let key = &node.behavior;
    if has_effects(key) {
        active_plugins()
            .effect_spec(key, &effect_name(node)?)
            .map(|spec| Some(Cow::Owned(spec)))
            .ok_or_else(|| "Unknown component effect".into())
    } else {
        Ok(crate::native::specs().get(key).map(Cow::Borrowed))
    }
}

pub(crate) fn switch_effect(node: &mut Node, effect: &str) -> Result<()> {
    if !has_effects(&node.behavior) {
        return Err("Select a source with an effect menu".into());
    }
    let current = effect_name(node)?;
    let mut values = effect_defaults(&node.behavior, effect)?;
    if effect == current {
        return Ok(());
    }
    let saved = node.effect_presets.remove(effect).unwrap_or_default();
    values.extend(saved.properties);
    let mut properties = std::mem::replace(&mut node.properties, values);
    properties.remove("Effect");
    let drivers = std::mem::replace(&mut node.drivers, saved.drivers);
    let vector_ranges = std::mem::replace(&mut node.vector_ranges, saved.vector_ranges);
    let driver_ranges = std::mem::replace(&mut node.driver_ranges, saved.driver_ranges);
    node.effect_presets.insert(
        current,
        EffectPreset {
            properties,
            drivers,
            driver_ranges,
            vector_ranges,
        },
    );
    Ok(())
}

pub fn new_node(key: &str, id: u64) -> Result<Node> {
    let mut node = node_from_key(key, id)?;
    crate::native::selection::migrate(&mut node);
    crate::native::families::migrate(&mut node);
    Ok(node)
}

fn node_from_key(key: &str, id: u64) -> Result<Node> {
    Ok(Node {
        bypassed: false,
        id,
        behavior: key.into(),
        properties: defaults(key)?,
        children: vec![],
        drivers: BTreeMap::new(),
        driver_ranges: Default::default(),
        vector_ranges: Default::default(),
        instrument: None,
        effect_presets: Default::default(),
    })
}
pub fn parse(text: &str) -> Result<Stack> {
    if text.len() > 256 * 1024 {
        return Err("ScenicScript exceeds 256 KiB".into());
    }
    let value: Value = serde_yaml::from_str(text).map_err(|e| format!("YAML: {e}"))?;
    let object = value.as_object().ok_or("Expected a stack envelope")?;
    let name = object
        .get("name")
        .and_then(Value::as_str)
        .ok_or("Missing stack name")?
        .to_owned();
    let mut next = 1;
    let root = parse_node(
        object.get("stack").ok_or("Missing stack declaration")?,
        &mut next,
        0,
        None,
    )?;
    let enabled = object
        .get("enabled")
        .map(|v| v.as_bool().ok_or("enabled must be boolean"))
        .transpose()?
        .unwrap_or(true);
    let stack = Stack {
        name,
        root,
        enabled,
    };
    validate(&stack)?;
    Ok(stack)
}
fn parse_node(v: &Value, next: &mut u64, depth: usize, parent: Option<&str>) -> Result<Node> {
    if depth > 64 || *next > 2048 {
        return Err("Program exceeds 64 levels or 2048 nodes".into());
    }
    if let Some(key) = v.as_str() {
        let node = new_node(crate::model::canonical_behavior(key), *next)?;
        *next += 1;
        return Ok(node);
    }
    let map = v.as_object().ok_or("Block declaration must be a map")?;
    if map.len() != 1 {
        return Err("Block declaration must have exactly one behavior key".into());
    }
    let (key, fields) = map.iter().next().unwrap();
    let key = crate::model::canonical_behavior(key);
    let mut node = node_from_key(key, *next)?;
    *next += 1;
    if fields.is_null() {
        crate::native::selection::migrate(&mut node);
        crate::native::families::migrate(&mut node);
        return Ok(node);
    }
    let fields = fields.as_object().ok_or("Block fields must be a map")?;
    if has_effects(key) {
        if let Some(effect) = fields.get("Effect") {
            node.properties = effect_defaults(key, effect.as_str().ok_or("Effect must be text")?)?;
        }
    }
    for (k, v) in fields {
        if k == "effect presets" && has_effects(key) {
            let presets = v.as_object().ok_or("Effect presets must be a map")?;
            for (mode, values) in presets {
                let mut profile = values
                    .as_object()
                    .ok_or("Effect preset must be a map")?
                    .clone();
                profile.insert("Effect".into(), json!(mode));
                let mut archived = parse_node(&json!({key: profile}), next, depth + 1, None)?;
                if !archived.children.is_empty()
                    || !archived.effect_presets.is_empty()
                    || archived.bypassed
                {
                    return Err("Effect presets may only hold values and property drivers".into());
                }
                archived.properties.remove("Effect");
                node.effect_presets.insert(
                    mode.clone(),
                    EffectPreset {
                        properties: archived.properties,
                        drivers: archived.drivers,
                        driver_ranges: archived.driver_ranges,
                        vector_ranges: archived.vector_ranges,
                    },
                );
            }
            continue;
        }
        if k == "instrument" {
            node.instrument = Some(
                serde_json::from_value(v.clone())
                    .map_err(|e| format!("Invalid instrument: {e}"))?,
            );
            continue;
        }
        if k == "bypassed" {
            node.bypassed = v.as_bool().ok_or("bypassed must be boolean")?;
            continue;
        }
        if k == "vector ranges" {
            node.vector_ranges = serde_json::from_value(v.clone())
                .map_err(|_| "Expected a pair of endpoints per vector axis")?;
            continue;
        }
        if k == "driver ranges" {
            node.driver_ranges = serde_json::from_value(v.clone()).map_err(|_| {
                "driver ranges must map property names to two finite numeric endpoints"
            })?;
            continue;
        }
        if k == "in" {
            for child in v.as_array().ok_or("in must be an ordered sequence")? {
                node.children
                    .push(parse_node(child, next, depth + 1, Some(key))?)
            }
            continue;
        }
        if k == "driver bases" {
            let bases = v.as_object().ok_or("Expected driver bases map")?;
            for (field, base) in bases {
                if !fields.get(field).is_some_and(Value::is_object) {
                    return Err("Missing driver for base".into());
                }
                node.properties.insert(field.clone(), base.clone());
            }
            continue;
        }
        if crate::recipes::parameter(key, k) {
            node.properties.entry(k.clone()).or_insert(json!(0.));
        }
        let known = node.properties.contains_key(k)
            || (v.is_object() && crate::recipes::component(&node.properties, k).is_some())
            || (v.is_object() && crate::native::selection::legacy_driver(parent, k))
            || (key == "Modify.Color.Dim" && k == "Amount")
            || matches!(
                (parent, k.as_str()),
                (Some("Pick.Group"), "Group")
                    | (Some("Pick.Audio.Power"), "Power")
                    | (Some("Pick.BPM"), "BPM")
                    | (Some("Pick.Time"), "Hour" | "Minutes")
            );
        if !known {
            return Err(format!("Unknown property {key}.{k}"));
        }
        if v.is_object() {
            node.drivers
                .insert(k.clone(), parse_node(v, next, depth + 1, None)?);
        } else {
            let value = if k == "Type" && key == "Light.Emitter" {
                match v.as_str() {
                    Some("Point") => json!(0),
                    Some("Plane") => json!(1),
                    Some("Spot") => json!(2),
                    _ => v.clone(),
                }
            } else if k == "Type" && key == "Create.Value.LFO" {
                match v.as_str() {
                    Some("Sawtooth") => json!(0),
                    Some("Triangle") => json!(1),
                    Some("Sine") => json!(2),
                    _ => v.clone(),
                }
            } else if let Some(index) = node_spec(&node)?.and_then(|spec| {
                spec.options.get(k)?.iter().position(|option| {
                    v.as_str()
                        .is_some_and(|label| option.eq_ignore_ascii_case(label))
                })
            }) {
                json!(index)
            } else {
                v.clone()
            };
            node.properties.insert(k.clone(), value);
        }
    }
    node.normalize_dim();
    crate::native::selection::migrate(&mut node);
    crate::native::families::migrate(&mut node);
    Ok(node)
}
pub fn validate(stack: &Stack) -> Result<()> {
    if stack.name.is_empty() || stack.name.len() > 200 || stack.name.chars().any(char::is_control) {
        return Err("Invalid stack name".into());
    }
    fn walk(
        n: &Node,
        depth: usize,
        ids: &mut HashSet<u64>,
        parent: Option<&str>,
        profile: bool,
    ) -> Result<()> {
        if depth > 64
            || ids.len() >= 2048
            || n.id == 0
            || n.id > 1_000_000_000
            || (!profile && !ids.insert(n.id))
        {
            return Err("Invalid depth, node count or duplicate node identity".into());
        }
        let mut defs = node_defaults(n)?;
        for key in n.drivers.keys() {
            if crate::native::selection::legacy_driver(parent, key) {
                defs.entry(key.clone()).or_insert(json!(0.));
            }
        }
        let spec = node_spec(n)?;
        for (k, v) in &n.properties {
            let default = defs
                .get(k)
                .ok_or_else(|| format!("Unknown property {}.{k}", n.behavior))?;
            if default.is_number() {
                let parsed = number(v)
                    .ok_or_else(|| format!("{}.{k} must be a finite number", n.behavior))?;
                if matches!(k.as_str(), "Layer" | "Axis" | "Type" | "Count" | "Shape")
                    && parsed.fract() != 0.
                {
                    return Err(format!("{k} must be an integer"));
                }
                if matches!(k.as_str(), "Layer" | "Axis" | "Type")
                    && crate::native::specs().get(&n.behavior).is_none()
                    && !(0.0..=2.0).contains(&parsed)
                {
                    return Err(format!("{k} must be 0..2"));
                }

                if let Some(spec) = spec.as_deref() {
                    if let Some([min, max]) = spec.ranges.get(k) {
                        if !(*min..=*max).contains(&parsed) {
                            return Err(format!("{k} must be {min}..{max}"));
                        }
                    }
                    if spec
                        .types
                        .get(k)
                        .is_some_and(|kind| kind == "Int32" || kind == "EnumIndex")
                        && parsed.fract() != 0.
                    {
                        return Err(format!("{k} must be an integer"));
                    }
                    if let Some(options) = spec.options.get(k) {
                        if parsed < 0. || parsed >= options.len() as f64 {
                            return Err(format!("Invalid enum value for {k}"));
                        }
                    }
                }
                if !parsed.is_finite() || parsed.abs() > 1e9 {
                    return Err("Number out of range".into());
                }
            } else if default.is_boolean() && !v.is_boolean() {
                return Err(format!("{k} must be boolean"));
            } else if default.is_string() && !v.is_string() {
                return Err(format!("{k} must be text"));
            } else if default.is_array() {
                if matches!(
                    (n.behavior.as_str(), k.as_str()),
                    ("Combine.Select", "Thresholds") | ("Combine.Switch", "Cases")
                ) {
                    if !crate::native::selection::valid_slots(n, k, v) {
                        return Err(format!("Invalid {k} slots"));
                    }
                } else if n.behavior.starts_with("Spatial.System.") && k == "Emitters" {
                    if !v.as_array().is_some_and(|ids| {
                        ids.len() <= 256
                            && ids
                                .iter()
                                .all(|id| id.as_str().is_some_and(|id| id.len() <= 512))
                    }) {
                        return Err("Emitters must be at most 256 block references".into());
                    }
                } else {
                    vector(v)?;
                }
            }
            if is_color_property(n, k, spec.as_deref()) {
                color(v.as_str().ok_or("Expected color")?)?;
            }
            if k == "Code" && v.as_str().unwrap_or("").len() > 4096 {
                return Err("Script exceeds 4096 bytes".into());
            }
            if k == "Period" && number(v).unwrap_or(0.) <= 0. {
                return Err("Period must be positive".into());
            }
            if k == "Count" && number(v).unwrap_or(0.) < 1. {
                return Err("Count must be positive".into());
            }
        }
        if crate::native::selection::supported(&n.behavior) {
            for key in ["Duration", "Release"] {
                if n.properties
                    .get(key)
                    .and_then(number)
                    .is_some_and(|v| v < 0.)
                {
                    return Err(format!("{key} must be nonnegative"));
                }
            }
            if n.behavior == "Create.Value.Counter"
                && super::native::num(&n.properties, "Minimum", 0.)
                    > super::native::num(&n.properties, "Maximum", 15.)
            {
                return Err("Minimum must not exceed Maximum".into());
            }
        }
        crate::spatial::validate_node(n)?;
        crate::position_takeover::validate_node(n)?;
        let property = |key: &str| n.properties.get(key).or_else(|| defs.get(key));
        let scalar = |key: &str| property(key).and_then(number);
        for key in ["Range", "Width", "Height", "Duration"] {
            if (n.behavior == "Light.Emitter" || n.behavior.ends_with("Bezier"))
                && scalar(key).is_some_and(|v| v <= 0.)
            {
                return Err(format!("{key} must be positive"));
            }
        }
        if scalar("Interval").is_some_and(|v| v < 0.001) {
            return Err("Interval must be at least 0.001 seconds".into());
        }
        for key in ["Intensity", "Gain", "Falloff", "Filter Time", "Padding"] {
            if scalar(key).is_some_and(|v| v < 0.) {
                return Err(format!("{key} must be nonnegative"));
            }
        }
        for key in ["Probability", "Randomness", "Softness", "Speed"] {
            if (key != "Speed" || n.behavior != "Create.Audio.Sample")
                && scalar(key).is_some_and(|v| !(0. ..=1.).contains(&v))
            {
                return Err(format!("{key} must be 0..1"));
            }
        }
        if scalar("Angle").is_some_and(|v| v <= 0. || v >= 180.) {
            return Err("Angle must be between 0 and 180 degrees".into());
        }
        if let Some(direction) = property("Direction").filter(|_| n.behavior == "Light.Emitter") {
            if vector(direction)?.iter().map(|v| v * v).sum::<f64>() < 1e-12 {
                return Err("Direction must be nonzero".into());
            }
        }
        if scalar("Seed").is_some_and(|v| v.fract() != 0.) {
            return Err("Seed must be an integer".into());
        }
        if n.drivers.contains_key("Seed") {
            return Err("Seed is a static generator setting, not a driven property".into());
        }
        if n.behavior == crate::native::LOOK_MODIFIER && n.children.len() > 1 {
            return Err("Look Modifier accepts at most one input block".into());
        }
        for (key, ranges) in &n.vector_ranges {
            let axes = crate::recipes::vector_axes(&defs, key)
                .ok_or_else(|| format!("{key} is not a vector"))?;
            if !n.drivers.contains_key(key)
                || axes.len() != ranges.len()
                || ranges.iter().flatten().any(|x| {
                    !x.is_finite() || x.abs() > 1e9 || (axes == "RGBA" && !(0.0..=1.0).contains(x))
                })
            {
                return Err(format!("Expected attached {key} driver with finite endpoints for {axes} (RGBA in 0..1, XYZ within ±1e9)"));
            }
        }
        for (key, range) in &n.driver_ranges {
            if !n.drivers.contains_key(key)
                || defs
                    .get(key)
                    .and_then(|v| crate::recipes::kind(key, v))
                    .is_some_and(|k| k != "value")
                || range
                    .iter()
                    .any(|value| !value.is_finite() || value.abs() > 1e9)
            {
                return Err("Driver ranges require an attached numeric/boolean property driver and finite endpoints within ±1e9".into());
            }
        }
        if !n.effect_presets.is_empty() {
            if !has_effects(&n.behavior) || profile {
                return Err("This component cannot store effect presets".into());
            }
            let active = effect_name(n)?;
            for (mode, saved) in &n.effect_presets {
                if mode == &active || saved.properties.contains_key("Effect") {
                    return Err("Invalid inactive WLED preset".into());
                }
                let mut archived = new_node(&n.behavior, n.id)?;
                archived.properties = saved.properties.clone();
                archived.properties.insert("Effect".into(), json!(mode));
                archived.drivers.clone_from(&saved.drivers);
                archived.vector_ranges.clone_from(&saved.vector_ranges);
                archived.driver_ranges.clone_from(&saved.driver_ranges);
                walk(&archived, depth + 1, ids, parent, true)?;
            }
        }
        for (k, d) in &n.drivers {
            if has_effects(&n.behavior) && matches!(k.as_str(), "Columns" | "Audio slot") {
                return Err(format!("{k} is a static effect setting"));
            }
            if crate::recipes::component(&defs, k).is_none()
                && defs
                    .get(k)
                    .and_then(|v| crate::recipes::kind(k, v))
                    .is_none()
            {
                return Err("This property does not accept a driver".into());
            }
            walk(d, depth + 1, ids, Some(&n.behavior), false)?
        }
        for child in &n.children {
            walk(child, depth + 1, ids, Some(&n.behavior), false)?
        }
        Ok(())
    }
    walk(&stack.root, 0, &mut HashSet::new(), None, false)?;
    crate::parameters::validate(std::iter::once(stack))
}
pub(crate) fn is_color_property(
    node: &Node,
    key: &str,
    spec: Option<&crate::native::Spec>,
) -> bool {
    key == "Color"
        || is_color_driver(&node.behavior, key)
        || spec
            .and_then(|s| s.types.get(key))
            .is_some_and(|t| matches!(t.as_str(), "Color" | "Color4"))
}
pub(crate) fn is_color_driver(behavior: &str, key: &str) -> bool {
    behavior == crate::native::LOOK_MODIFIER && key == "Tint"
}
pub fn number(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str()?.parse().ok())
}
pub fn vector(v: &Value) -> Result<[f64; 3]> {
    let a = v.as_array().ok_or("Expected XYZ array")?;
    if a.len() != 3 {
        return Err("Expected three coordinates".into());
    }
    let mut result = [0.; 3];
    for i in 0..3 {
        result[i] = number(&a[i])
            .filter(|v| v.is_finite() && v.abs() <= 1e9)
            .ok_or("Invalid coordinate")?;
    }
    Ok(result)
}
pub fn color(text: &str) -> Result<[f64; 4]> {
    let s = text
        .strip_prefix('#')
        .ok_or("Color must be #RRGGBB or #RRGGBBAA")?;
    if !matches!(s.len(), 6 | 8) || !s.is_ascii() {
        return Err("Invalid color length".into());
    }
    let mut c = [0., 0., 0., 1.];
    for i in 0..s.len() / 2 {
        c[i] = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).map_err(|_| "Invalid color")? as f64
            / 255.;
    }
    Ok(c)
}
pub fn encode(stack: &Stack) -> Result<String> {
    fn node(n: &Node) -> Value {
        let mut fields = serde_json::Map::new();
        if let Some(instrument) = &n.instrument {
            fields.insert("instrument".into(), json!(instrument));
        }
        if n.bypassed {
            fields.insert("bypassed".into(), json!(true));
        }
        for (k, v) in &n.properties {
            fields.insert(k.clone(), v.clone());
        }
        if !n.vector_ranges.is_empty() {
            fields.insert("vector ranges".into(), json!(n.vector_ranges));
        }
        if !n.driver_ranges.is_empty() {
            fields.insert("driver ranges".into(), json!(n.driver_ranges));
        }
        let mut bases = serde_json::Map::new();
        for (k, d) in &n.drivers {
            if let Some(v) = n.properties.get(k) {
                bases.insert(k.clone(), v.clone());
            }
            fields.insert(k.clone(), node(d));
        }
        if !bases.is_empty() {
            fields.insert("driver bases".into(), Value::Object(bases));
        }
        if !n.effect_presets.is_empty() {
            let presets: serde_json::Map<String, Value> = n
                .effect_presets
                .iter()
                .map(|(mode, preset)| {
                    let mut values: serde_json::Map<String, Value> =
                        preset.properties.clone().into_iter().collect();
                    if !preset.vector_ranges.is_empty() {
                        values.insert("vector ranges".into(), json!(preset.vector_ranges));
                    }
                    if !preset.driver_ranges.is_empty() {
                        values.insert("driver ranges".into(), json!(preset.driver_ranges));
                    }
                    values.extend(
                        preset
                            .drivers
                            .iter()
                            .map(|(key, driver)| (key.clone(), node(driver))),
                    );
                    (mode.clone(), Value::Object(values))
                })
                .collect();
            fields.insert("effect presets".into(), Value::Object(presets));
        }
        if !n.children.is_empty() {
            fields.insert(
                "in".into(),
                Value::Array(n.children.iter().map(node).collect()),
            );
        }
        json!({n.behavior.clone():fields})
    }
    let mut envelope = json!({"name":stack.name,"stack":node(&stack.root)});
    if !stack.enabled {
        envelope["enabled"] = json!(false);
    }
    serde_yaml::to_string(&envelope).map_err(|e| e.to_string())
}
