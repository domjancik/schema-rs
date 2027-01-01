//! Local operator sliders. Keep these out of parameter discovery and remote
//! grants. The caller checks desk locks and submits once at the reviewed revision.
use crate::{
    engine::Command,
    model::{Project, Result},
    parameters::{Curve, Descriptor, ParameterRef},
};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

// '@' is outside the instrument ID alphabet. Existing clients retain the
// ordinary Target object and treat it as an unavailable parameter.
const INSTANCE: &str = "@gain";

pub fn master() -> ParameterRef {
    ParameterRef {
        instance: INSTANCE.into(),
        parameter: "master".into(),
    }
}

pub fn group(id: u64) -> ParameterRef {
    ParameterRef {
        instance: INSTANCE.into(),
        parameter: format!("group.{id}"),
    }
}

pub fn is_gain(r: &ParameterRef) -> bool {
    r.instance == INSTANCE
}

fn row(reference: ParameterRef, label: String, value: Option<f64>, order: usize) -> Descriptor {
    Descriptor {
        reference,
        label,
        value,
        order,
        kind: "float".into(),
        options: vec![],
        typed_value: value.map(Value::from),
        typed_default: json!(1.0),
        min: 0.,
        max: 1.,
        default: 1.,
        curve: Curve::Linear,
        writable: true,
        reason: None,
        unit: String::new(),
        fixture: String::new(),
        layer: 0,
        owner: 0,
        node: None,
        key: String::new(),
    }
}

fn controls(p: &Project) -> BTreeMap<u64, Option<&Value>> {
    let mut out = BTreeMap::new();
    if let Some(list) = p
        .authoring
        .as_ref()
        .and_then(|a| a.show.as_ref())
        .and_then(|s| s.get("controls"))
        .and_then(Value::as_array)
    {
        for c in list {
            if let Some(id) = c["id"].as_u64() {
                out.entry(id).and_modify(|v| *v = None).or_insert(Some(c));
            }
        }
    }
    out
}

// Only links to physical L1 gains qualify. A normal macro may also drive
// arbitrary properties, ranges or non-physical helper fixtures.
fn inspect(p: &Project, c: &Value) -> Option<Option<f64>> {
    let links = c["links"].as_array()?;
    if !(1..=512).contains(&links.len()) {
        return None;
    }
    let mut seen = BTreeSet::new();
    let mut first = None;
    let mut mixed = false;
    for l in links {
        let id = l["fixture"].as_str()?;
        let b = l["bounds"].as_array()?;
        if !seen.insert(id)
            || l["layer"].as_u64()? != 0
            || l["behavior"] != "Modify.Look"
            || l["field"] != "prop:Gain"
            || b.len() != 2
            || b[0].as_f64()? != 0.
            || b[1].as_f64()? != 1.
            || !p
                .fixtures
                .iter()
                .any(|f| f.id == id && !f.pixel_positions.is_empty())
        {
            return None;
        }
        let stack = p.content.get(id)?.first()?.as_ref()?;
        let mut n = &stack.root;
        let target = l["node"].as_u64()?;
        // Other named gains can wrap this one. Never follow arbitrary branches,
        // drivers or an outgoing fade to find a numeric ID.
        loop {
            if n.behavior != "Modify.Look" || n.bypassed || n.children.len() != 1 {
                return None;
            }
            if n.id == target {
                break;
            }
            n = &n.children[0];
        }
        if n.drivers.contains_key("Gain") {
            return None;
        }
        let gain = n
            .properties
            .get("Gain")
            .cloned()
            .or_else(|| crate::scenic::node_defaults(n).ok()?.remove("Gain"))?
            .as_f64()?;
        if !(0.0..=1.).contains(&gain) {
            return None;
        }
        mixed |= *first.get_or_insert(gain) != gain;
    }
    Some(if mixed { None } else { first })
}

/// Append to the local Surface list only. A mixed group has no single value.
pub fn catalogue(p: &Project) -> Vec<Descriptor> {
    let mut rows = vec![row(
        master(),
        "Project master".into(),
        Some(p.dimming.master),
        0,
    )];
    for (id, control) in controls(p) {
        let Some(c) = control else { continue };
        if let Some(level) = inspect(p, c) {
            rows.push(row(
                group(id),
                c["name"].as_str().unwrap_or("Group").into(),
                level,
                rows.len(),
            ));
        }
    }
    rows
}

/// Resolve against the authored project including Show. Never fall back to a name.
pub fn command(p: &Project, target: &ParameterRef, value: f64) -> Result<Command> {
    if !is_gain(target) || !(0.0..=1.).contains(&value) {
        return Err("Expected a Surface gain and brightness between 0 and 1".into());
    }
    if target == &master() {
        let mut timeline = p.dimming.clone();
        timeline.master = value;
        timeline.validate()?;
        return Ok(Command::SetDimming { timeline });
    }
    let id = target
        .parameter
        .strip_prefix("group.")
        .and_then(|s| s.parse::<u64>().ok())
        .filter(|id| group(*id) == *target)
        .ok_or("Invalid group reference")?;
    controls(p)
        .get(&id)
        .copied()
        .flatten()
        .and_then(|c| inspect(p, c))
        .ok_or("Missing, ambiguous or stale brightness group")?;
    crate::show::project_macro(p, id, value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{runtime::EngineSession, surface};

    fn fixture() -> Project {
        let mut p = Project::demo();
        let mut links = vec![];
        for f in p.fixtures.iter().take(2) {
            let layers = p.content.get_mut(&f.id).unwrap();
            let root = &mut layers[0].as_mut().unwrap().root;
            let id = root.max_id() + 1;
            let mut n = crate::scenic::new_node("Modify.Look", id).unwrap();
            n.properties.insert("Gain".into(), json!(0.25));
            let previous = std::mem::replace(root, n);
            root.children.push(previous);
            links.push(json!({"fixture":f.id,"layer":0,"node":id,"behavior":"Modify.Look","field":"prop:Gain","bounds":[0,1],"home":0.25}));
        }
        assert_eq!(links.len(), 2);
        let mut a = surface::store(None, surface::parse(surface::EXAMPLE).unwrap()).unwrap();
        a.show = Some(
            serde_json::from_value(json!({"controls":[{"id":7,"name":"Front","links":links}]}))
                .unwrap(),
        );
        p.authoring = Some(a);
        p
    }

    #[test]
    fn saved_sliders_follow_ids_and_reject_ambiguity() {
        let mut p = fixture();
        let stack = surface::parse(
            "name: Gains\nstack:\n  Surface:\n    in:\n      - Row:\n          in:\n            - Slider: {Target: {instance: '@gain', parameter: master}}\n            - Slider: {Target: {instance: '@gain', parameter: group.7}}\n",
        ).unwrap();
        p.authoring = Some(surface::store(p.authoring.as_ref(), stack.clone()).unwrap());
        let mut p: Project = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
        assert_eq!(surface::load(p.authoring.as_ref()).unwrap(), Some(stack));
        let controls = |p: &mut Project| {
            let show = p.authoring.as_mut().unwrap().show.as_mut().unwrap();
            show.get_mut("controls").unwrap()[0]["name"] = json!("Renamed");
        };
        controls(&mut p);
        assert_eq!(catalogue(&p)[1].label, "Renamed");
        assert!(command(&p, &group(7), 0.6).is_ok());
        let show = p.authoring.as_mut().unwrap().show.as_mut().unwrap();
        let list = show.get_mut("controls").unwrap().as_array_mut().unwrap();
        list.push(list[0].clone());
        assert_eq!(catalogue(&p).len(), 1);
        assert!(command(&p, &group(7), 0.6).is_err());
    }

    #[test]
    fn group_transaction() {
        let mut p = fixture();
        assert_eq!(catalogue(&p)[1].value, Some(0.25));
        let id = p.fixtures[1].id.clone();
        p.content.get_mut(&id).unwrap()[0]
            .as_mut()
            .unwrap()
            .root
            .properties
            .insert("Gain".into(), json!(0.75));
        assert_eq!(catalogue(&p)[1].value, None);
        let mut s = EngineSession::new(p.clone()).unwrap();
        let rev = s
            .command(command(&p, &group(7), 0.5).unwrap(), Some(0))
            .unwrap();
        assert_eq!(catalogue(s.engine.project())[1].value, Some(0.5));
        assert!(s
            .command(command(&p, &master(), 0.1).unwrap(), Some(0))
            .is_err());
        s.command(Command::Undo, Some(rev)).unwrap();
        assert_eq!(s.engine.project(), &p);
    }

    #[test]
    fn master_and_permissions() {
        let mut p = fixture();
        for d in catalogue(&p) {
            assert!(!crate::parameters::remote_writable(&p, &d));
            assert_eq!(surface::target(&json!(d.reference)).unwrap(), d.reference);
        }
        let Command::SetDimming { timeline } = command(&p, &master(), 0.3).unwrap() else {
            panic!()
        };
        p.dimming.master = 0.3;
        assert_eq!(timeline, p.dimming);
        assert!(command(&p, &master(), f64::NAN).is_err());
        p.authoring
            .as_mut()
            .unwrap()
            .show
            .as_mut()
            .unwrap()
            .get_mut("controls")
            .unwrap()[0]["links"][1]["field"] = json!("prop:Tint");
        assert_eq!(catalogue(&p).len(), 1);
        assert!(command(&p, &group(7), 0.5).is_err());
    }
}
