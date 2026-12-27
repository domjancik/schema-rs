//! A driver reads the accepted public base once through a lazy, frame-local catalogue.
use crate::{
    model::{Node, Project, Result},
    parameters::{catalogue, ParameterRef},
};
use std::{
    cell::OnceCell,
    collections::{BTreeMap, BTreeSet},
};
pub(crate) const SOURCE: &str = "Create.Value.Parameter";

pub(crate) struct Sources<'a> {
    pub(crate) gestures: &'a crate::parameters::Gestures,
    project: &'a Project,
    values: OnceCell<BTreeMap<ParameterRef, f64>>,
}
impl<'a> Sources<'a> {
    pub(crate) fn new(project: &'a Project, gestures: &'a crate::parameters::Gestures) -> Self {
        Self {
            gestures,
            project,
            values: OnceCell::new(),
        }
    }
    pub(crate) fn value(&self, n: &Node) -> Option<f64> {
        let key = reference(n)?;
        if let Some(value) = self.gestures.value(&key) {
            return Some(value);
        }
        self.values
            .get_or_init(|| {
                catalogue(self.project)
                    .into_iter()
                    .filter_map(|d| Some((d.reference, d.value?)))
                    .collect()
            })
            .get(&key)
            .copied()
    }
}
fn reference(n: &Node) -> Option<ParameterRef> {
    if n.behavior != SOURCE {
        return None;
    }
    Some(ParameterRef {
        instance: n.properties.get("Instance")?.as_str()?.to_owned(),
        parameter: n.properties.get("Parameter")?.as_str()?.to_owned(),
    })
}

pub(crate) fn remap(n: &mut Node, ids: &BTreeMap<String, String>) {
    if let Some(new) = reference(n).and_then(|r| ids.get(&r.instance)) {
        n.properties
            .insert("Instance".into(), serde_json::json!(new));
    }
}

fn collect(n: &Node, out: &mut BTreeSet<ParameterRef>) {
    if let Some(key) = reference(n) {
        out.insert(key);
    }
    for child in n.children.iter().chain(n.drivers.values()) {
        collect(child, out)
    }
}
/// Topologically remove sinks. A remaining edge implies a cycle.
/// Never follow references recursively on an untrusted project.
pub(crate) fn validate(p: &Project) -> Result<()> {
    let mut dependents: BTreeMap<ParameterRef, Vec<ParameterRef>> = BTreeMap::new();
    let mut counts = BTreeMap::new();
    for d in catalogue(p) {
        let Some(driver) = d.node.and_then(|id| {
            p.content[&d.fixture][d.layer]
                .as_ref()?
                .root
                .find(id)?
                .drivers
                .get(&d.key)
        }) else {
            continue;
        };
        let mut refs = BTreeSet::new();
        collect(driver, &mut refs);
        for r in &refs {
            dependents
                .entry(r.clone())
                .or_default()
                .push(d.reference.clone());
        }
        counts.insert(d.reference, refs.len());
    }
    let mut ready: Vec<_> = dependents
        .keys()
        .filter(|r| counts.get(*r).copied().unwrap_or(0) == 0)
        .cloned()
        .collect();
    while let Some(key) = ready.pop() {
        for target in dependents.remove(&key).unwrap_or_default() {
            let count = counts.get_mut(&target).expect("driver was indexed");
            *count -= 1;
            if *count == 0 {
                ready.push(target);
            }
        }
    }
    if let Some((r, _)) = dependents.first_key_value() {
        return Err(format!(
            "Circular macro dependency · disconnect the parameter driver involving {} / {}",
            r.instance, r.parameter
        ));
    }
    Ok(())
}
