//! Public authoring families route to the original kernels. A saved node carries
//! one key, a mode and ordinary typed properties, including component drivers.
use super::Spec;
use crate::{model::Node, scenic::Behavior};
use serde_json::{json, Value};
use std::collections::BTreeMap;
type Props = BTreeMap<String, Value>;
struct Family {
    key: &'static str,
    title: &'static str,
    modes: &'static [&'static str],
    kernels: &'static [&'static str],
    help: &'static str,
}
const GROUPS: &[Family] = &[
    Family {
        key: "Modify.Value.Map",
        title: "Map",
        modes: &[],
        kernels: &["Modify.Value.MapFromTo", "Modify.Value.MapTo"],
        help: "Map a source range (normally 0 to 1) onto Minimum and Maximum.",
    },
    Family {
        key: "Modify.Value.Edge",
        title: "Edge",
        modes: &["Rising", "Falling", "Both"],
        kernels: &["Modify.Value.Edge.Rising", "Modify.Value.Edge.Falling", "Modify.Value.Edge.Both"],
        help: "Send a one-frame pulse when Value crosses Threshold in the selected direction.",
    },
    Family {
        key: "Create.Position",
        title: "Position",
        modes: &["Vector", "XYZ"],
        kernels: &["Create.Position", "Create.Position.XYZ"],
        help: "Set a position in metres using a vector or independent X, Y and Z controls.",
    },
    Family {
        key: "Create.Rotation",
        title: "Rotation",
        modes: &["Vector", "XYZ"],
        kernels: &["Create.Rotation.Constant", "Create.Rotation.XYZ"],
        help: "Set rotation in turns using a vector or independent X, Y and Z controls.",
    },
    Family {
        key: "Create.Color.Flash",
        title: "Flash",
        modes: &["Timed", "BPM", "Beat"],
        kernels: &["Create.Color.Flash.Timed", "Create.Color.Flash.BPM", "Create.Color.Flash.Beat"],
        help: "Flash at an interval, a tempo or a detected audio beat. Shape each flash with Attack and Decay.",
    },
    Family {
        key: "Create.Color.Pixel.Pulse",
        title: "Pixel Pulse",
        modes: &["Continuous", "Cannon", "Manual"],
        kernels: &["Create.Color.Pixel.Pulse", "Create.Color.Pixel.Pulse.Cannon", "Create.Color.Pixel.Pulse.Manual"],
        help: "Run a continuous pulse, launch pulses on trigger edges or position a pulse by hand.",
    },
    Family {
        key: "Create.Color.Pixel.Distance",
        title: "Pixel Distance",
        modes: &["Point", "Axis", "Plane"],
        kernels: &["Create.Color.Pixel.Distance.Point", "Create.Color.Pixel.Distance.Axis", "Create.Color.Pixel.Distance.Plane"],
        help: "Shade each mapped pixel by its distance from a point, a coordinate or a rotated plane.",
    },
];
pub fn alias(key: &str) -> Option<(&'static str, usize)> {
    match key {
        "Create.Position.Group.Center" | "Create.Position.Group.XYZ" => {
            Some((crate::recipes::BOUNDS, 0))
        }
        "Create.Position.Group.Slide" => Some((crate::recipes::BOUNDS, 1)),
        "Create.Position.Group.Random" => Some((crate::recipes::BOUNDS, 2)),
        "Modify.Value.Edge.Both" => None,
        "Create.Value.Controller.Value" => Some(("Create.Value.Control", 0)),
        "Create.Value.Distance" => Some(("Spatial.Distance", 0)),
        "Global.Set.Color" => Some(("Assign.Global.Color", 0)),
        "Create.Value.Expression" => Some(("Script.Value", 0)),
        _ => GROUPS.iter().filter(|g| g.key != key).find_map(|g| {
            g.kernels
                .iter()
                .position(|&k| k == key)
                .map(|i| (g.key, if g.modes.is_empty() { 0 } else { i }))
        }),
    }
}
pub(crate) fn migrate(n: &mut Node) {
    if n.behavior == "Create.Shapes.ResourceMode.Constant" {
        n.properties.remove("");
    }
    let Some((key, mode)) = alias(&n.behavior) else {
        return;
    };
    let p = &mut n.properties;
    match n.behavior.as_str() {
        old if old.starts_with("Create.Position.Group.") => {
            p.insert("Motion".into(), json!(mode));
            let mut xyz = json!([0.5, 0.5, 0.5]);
            for (i, k) in ["X", "Y", "Z"].iter().enumerate() {
                if let Some(v) = p.remove(*k) {
                    xyz[i] = v;
                }
                let new = format!("Coordinates.{k}");
                if let Some(d) = n.drivers.remove(*k) {
                    n.drivers.insert(new.clone(), d);
                }
                if let Some(r) = n.driver_ranges.remove(*k) {
                    n.driver_ranges.insert(new, r);
                }
            }
            p.insert("Coordinates".into(), xyz);
        }
        "Create.Value.Distance" => {
            p.entry("Fixture".into()).or_insert(json!("Fixture"));
            p.insert("Fixture Only".into(), json!(true));
        }
        "Global.Set.Color" => {
            p.insert("Pass Through".into(), json!(true));
        }
        "Create.Value.Expression" => {
            let code = p.remove("Expression").unwrap_or(json!("s"));
            p.insert("Code".into(), code);
            p.insert("Keep Last".into(), json!(true));
            if let Some(driver) = n.drivers.remove("Expression") {
                n.drivers.insert("Code".into(), driver);
            }
            if let Some(range) = n.driver_ranges.remove("Expression") {
                n.driver_ranges.insert("Code".into(), range);
            }
        }
        "Create.Value.Controller.Value" => {
            p.entry("Default".into()).or_insert(json!(0.));
        }
        "Modify.Value.MapTo" | "Modify.Value.MapFromTo" => {}
        old => {
            p.insert("Mode".into(), json!(mode));
            if old.ends_with(".Plane") {
                p.entry("Axis".into()).or_insert(json!(1));
            }
        }
    }
    n.behavior = key.into();
    if let Ok(defaults) = crate::scenic::defaults(key) {
        for (field, value) in defaults {
            p.entry(field).or_insert(value);
        }
    }
}
pub(crate) fn kernel<'a>(key: &'a str, p: &Props) -> &'a str {
    if key == "Modify.Value.Map" {
        return "Modify.Value.MapFromTo";
    }
    if !p.contains_key("Mode") {
        return key;
    }
    if let Some(g) = GROUPS.iter().find(|g| g.key == key) {
        let mode = super::num(p, "Mode", 0.) as usize;
        return g.kernels.get(mode).copied().unwrap_or(g.kernels[0]);
    }
    key
}
// Keep the original mode fields for both evaluation and authoring.
type Controls = BTreeMap<&'static str, Vec<String>>;
static CONTROLS: std::sync::OnceLock<Controls> = std::sync::OnceLock::new();
pub(crate) fn fields(kernel: &str) -> Option<&'static Vec<String>> {
    CONTROLS.get()?.get(kernel)
}
pub(crate) fn install(specs: &mut BTreeMap<String, Spec>) {
    let mut controls = Controls::new();
    for g in GROUPS {
        if !g.modes.is_empty() {
            for &k in g.kernels {
                controls.insert(
                    k,
                    specs
                        .get(k)
                        .unwrap_or(&specs[g.kernels[0]])
                        .defaults
                        .keys()
                        .cloned()
                        .collect(),
                );
            }
        }
        let mut spec = specs[g.kernels[0]].clone();
        for k in &g.kernels[1..] {
            if let Some(other) = specs.get(*k) {
                for (field, v) in &other.defaults {
                    spec.defaults
                        .entry(field.clone())
                        .or_insert_with(|| v.clone());
                }
                spec.types.extend(other.types.clone());
                spec.options.extend(other.options.clone());
                spec.ranges.extend(other.ranges.clone());
            }
        }
        if !g.modes.is_empty() {
            spec.defaults.insert("Mode".into(), json!(0));
            spec.types.insert("Mode".into(), "EnumIndex".into());
            spec.options.insert(
                "Mode".into(),
                g.modes.iter().map(|s| s.to_string()).collect(),
            );
        }
        specs.insert(g.key.into(), spec);
    }
    CONTROLS.set(controls).expect("install once");
    let a = specs.get_mut("Assign.Global.Color").unwrap();
    a.defaults.insert("Pass Through".into(), json!(false));
    a.types.insert("Pass Through".into(), "Boolean".into());
    for (k, f) in [
        ("Modify.Value.Smooth", "Up Speed"),
        ("Modify.Value.SmoothAcceleration", "Up Acceleration"),
    ] {
        specs
            .get_mut(k)
            .unwrap()
            .defaults
            .insert(f.into(), json!(1.));
    }
}
pub(crate) fn catalog(rows: &mut Vec<Behavior>) {
    let specs = super::specs();
    for g in GROUPS {
        let mut row = rows.iter().find(|r| r.key == g.kernels[0]).unwrap().clone();
        let spec = &specs[g.key];
        row.key = g.key;
        row.defaults = spec.defaults.clone();
        let info = &mut row.info;
        info.insert("name".into(), json!(g.title));
        info.insert("description".into(), json!(g.help));
        info.insert("summary".into(), json!(g.help));
        info.insert("parameter_types".into(), json!(spec.types));
        info.insert("options".into(), json!(spec.options));
        let mut words: Vec<_> = g.kernels.iter().chain(g.modes).copied().collect();
        words.push(g.title);
        info.insert("keywords".into(), json!(words));
        if !g.modes.is_empty() {
            let fields: Vec<_> = g.kernels.iter().map(|k| fields(k).unwrap()).collect();
            info.insert("mode_properties".into(), json!(fields));
        }
        rows.retain(|r| !g.kernels.contains(&r.key));
        rows.push(row);
    }
    crate::recipes::decorate(rows);
    rows.retain(|r| {
        alias(r.key).is_none()
            && !matches!(
                r.key,
                "Modify.Color.Flickerize" | "Create.Shapes.ResourceMode.Constant"
            )
    });
    for r in rows {
        let (name, field, help) = match r.key {
            "Assign.Global.Color" => (
                "Set Global Color",
                "Pass Through",
                "Write a color to a global slot. Enable Pass Through to also keep the incoming colors.",
            ),
            "Spatial.Distance" => (
                "Distance",
                "Fixture Only",
                "Measure distance to a fixture or point. Fixture Only requires a reference.",
            ),
            "Script.Value" => (
                "Expression",
                "Keep Last",
                "Evaluate Code as a scalar expression. Keep Last preserves the last result on errors.",
            ),
            "Create.Value.Control" => (
                "Controller",
                "",
                "Read a controller by index, using Default until a value arrives.",
            ),
            "Modify.Color.Clamp" => (
                "Color Clamp",
                "",
                "Limit each RGB channel independently, keeping alpha unchanged.",
            ),
            _ => continue,
        };
        r.info.insert("name".into(), json!(name));
        r.info.insert("summary".into(), json!(help));
        r.info.insert("description".into(), json!(help));
        if !field.is_empty() {
            r.info.entry("parameter_types").or_insert(json!({}))[field] = json!("Boolean");
        }
    }
}
