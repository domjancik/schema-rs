//! Transient performance overrides. Resolve again against each active Fade branch.
//! Source nodes and drivers still evaluate on the engine clock.
use crate::model::{Node, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
#[derive(Clone, Serialize, Deserialize)]
pub struct Trim {
    pub layer: usize,
    pub behavior: String,
    pub field: String,
    pub value: Value,
    pub display: Value,
    #[serde(default)]
    pub path: Option<Vec<Value>>,
}
pub type Trims = BTreeMap<String, BTreeMap<String, Vec<Trim>>>;
pub(crate) type Bound<'a> = Vec<(u64, &'a Trim)>;
#[derive(Deserialize)]
struct Change {
    #[serde(default)]
    ids: Option<Vec<String>>,
    #[serde(default)]
    key: Option<String>,
    #[serde(default)]
    set: Trims,
}
pub(crate) fn adjust(live: &mut Trims, raw: Value) -> Result<()> {
    let change: Change = serde_json::from_value(raw).map_err(|e| e.to_string())?;
    if change.set.is_empty() {
        live.retain(|id, fields| {
            if change.ids.as_ref().is_none_or(|v| v.contains(id)) {
                if let Some(key) = &change.key {
                    fields.remove(key);
                } else {
                    return false;
                }
            }
            !fields.is_empty()
        })
    } else {
        for (id, fields) in change.set {
            live.entry(id).or_default().extend(fields);
        }
    }
    Ok(())
}
fn locate<'a>(n: &'a Node, trim: &Trim) -> Option<&'a Node> {
    if let Some(path) = &trim.path {
        let mut target = n;
        for p in path {
            target = if let Some(i) = p.as_u64() {
                target.children.get(usize::try_from(i).ok()?)?
            } else {
                target.drivers.get(p.as_str()?)?
            }
        }
        return (target.behavior == trim.behavior).then_some(target);
    }
    if n.behavior == trim.behavior {
        return Some(n);
    }
    n.children.iter().find_map(|ch| locate(ch, trim))
}
fn branch<'a>(root: &Node, trim: &'a Trim, out: &mut Bound<'a>) {
    if root.behavior == "Transition.Fade" && root.children.len() == 2 {
        for child in &root.children {
            branch(child, trim, out)
        }
    } else if let Some(node) = locate(root, trim) {
        out.push((node.id, trim));
    }
}
pub(crate) fn bind<'a>(map: &'a Trims, id: &str, layer: usize, root: &Node) -> Bound<'a> {
    let mut out = vec![];
    if let Some(fields) = map.get(id) {
        for t in fields.values().flatten().filter(|t| t.layer == layer) {
            branch(root, t, &mut out)
        }
    }
    out
}
pub(crate) fn apply(bound: &Bound, n: &Node, props: &mut BTreeMap<String, Value>) {
    for (_, t) in bound.iter().filter(|(id, _)| *id == n.id) {
        if let Some(k) = t.field.strip_prefix("prop:") {
            if props.contains_key(k) {
                props.insert(k.into(), t.value.clone());
            }
        } else if let Some((i, k)) = t
            .field
            .strip_prefix("component:")
            .and_then(|x| x.split_once(":prop:"))
        {
            if let Some(v) = i
                .parse::<usize>()
                .ok()
                .and_then(|i| props.get_mut(k)?.get_mut(i))
            {
                *v = t.value.clone();
            }
        }
    }
}
pub(crate) fn range(bound: &[(u64, &Trim)], n: &Node, k: &str) -> Option<[f64; 2]> {
    let mut range = n.driver_ranges.get(k).copied();
    for (_, t) in bound.iter().filter(|(id, _)| *id == n.id) {
        if let Some((part, _)) = t
            .field
            .split_once(':')
            .filter(|(part, key)| *key == k && matches!(*part, "min" | "max"))
        {
            let Some(value) = t.value.as_f64() else {
                return n.driver_ranges.get(k).copied();
            };
            range.get_or_insert([0., 1.])[usize::from(part == "max")] = value;
        }
    }
    range
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{engine::Engine, model::Project, performance::Control, scenic};
    use serde_json::json;

    #[test]
    fn temporary_driver_endpoints_preserve_the_latch_and_authored_range() {
        let mut p = Project::demo();
        p.content.get_mut("fixture-1").unwrap()[0] = Some(scenic::parse(
            "name: Range\nstack:\n  Create.Value:\n    driver ranges: {Value: [0, 4]}\n    Value:\n      Create.Value: {Value: 0.25}\n",
        ).unwrap());
        let mut e = Engine::new(p.clone()).unwrap();
        e.tick(0.);
        adjust(&mut e.trims, json!({"set":{"fixture-1":{"level":[
            {"layer":0,"behavior":"Create.Value","field":"max:Value","value":12,"display":12,"path":[]}
        ]}}})).unwrap();
        e.tick(0.);
        assert_eq!(e.snapshot().fixtures[0].result.value, Some(1.));
        e.tick(0.);
        assert_eq!(e.snapshot().fixtures[0].result.value, Some(3.));
        adjust(&mut e.trims, json!({"ids":["fixture-1"],"key":"level"})).unwrap();
        e.tick(0.);
        assert_eq!(e.snapshot().fixtures[0].result.value, Some(3.));
        e.tick(0.);
        assert_eq!(e.snapshot().fixtures[0].result.value, Some(1.));
        assert_eq!(e.project(), &p);
    }

    #[test]
    fn trim_follows_both_fade_branches_and_show_progress_is_namespaced() {
        let mut p = Project::demo();
        let stack = |value| {
            scenic::parse(&format!(
                "name: Level\nstack:\n  Create.Value: {{Value: {value}}}\n"
            ))
            .unwrap()
        };
        p.content.get_mut("fixture-1").unwrap()[0] = Some(stack(0.1));
        p.content.get_mut("fixture-2").unwrap()[0] = Some(stack(0.2));
        p.authoring = Some(
            serde_json::from_value(json!({"version":1,"show":{"cues":[
                {"name":"Level","items":{"fixture-1":stack(0.9)},"fade":1.0}
            ]}}))
            .unwrap(),
        );
        let mut e = Engine::new(p.clone()).unwrap();
        e.control_performance(Control::Go {
            expected_revision: e.revision(),
        })
        .unwrap();
        adjust(&mut e.trims, json!({"set":{"fixture-1":{"level":[
            {"layer":0,"behavior":"Create.Value","field":"prop:Value","value":0.5,"display":0.5,"path":[]}
        ]}}})).unwrap();
        e.tick(0.25);
        let frame = e.snapshot();
        let first = &frame.fixtures[0];
        assert_eq!(first.result.value, Some(0.5));
        assert_eq!(frame.fixtures[1].result.value, Some(0.2));
        assert!(first.nodes.contains_key("0/1"));
        let traces: Vec<_> = first
            .nodes
            .iter()
            .filter(|(k, _)| k.starts_with("show/"))
            .collect();
        assert_eq!(traces.len(), 1);
        assert!(traces[0].1.progress.is_some());
        assert_eq!(e.project(), &p);
    }
}
