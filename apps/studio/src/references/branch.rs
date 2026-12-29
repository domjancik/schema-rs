use super::*;
use std::collections::BTreeMap;

// Rewrite only typed fixture and spatial references, never labels or script strings.
fn walk(
    n: &mut Node,
    f: &mut impl FnMut(&str) -> Result<Option<String>, String>,
) -> Result<(), String> {
    for key in ["Fixture", "System", "Heat system", "Emitters"] {
        if key != "Fixture" && spatial(n, key).is_none() {
            continue;
        }
        let Some(value) = n.properties.get_mut(key) else {
            continue;
        };
        let fields = match value {
            Value::Array(items) => items.as_mut_slice(),
            v => std::slice::from_mut(v),
        };
        for field in fields {
            let Some(text) = field.as_str().filter(|s| !s.is_empty()) else {
                continue;
            };
            if key == "Fixture" {
                if let Some(mapped) = f(text)? {
                    *field = json!(mapped)
                }
            } else if let Some((owner, l, id)) = parts(text)
                && let Some(mapped) = f(owner)?
            {
                *field = json!(format!("{mapped}/{l}/{id}"));
            }
        }
    }
    for child in n.children.iter_mut().chain(n.drivers.values_mut()) {
        walk(child, f)?
    }
    Ok(())
}
pub(crate) fn remap_branch(doc: &mut Doc, ids: &BTreeMap<String, String>) -> Result<(), String> {
    let p = &mut doc.project;
    let names: BTreeMap<_, _> = p
        .fixtures
        .iter()
        .filter(|f| ids.contains_key(&f.id))
        .map(|f| (f.name.as_str(), f.id.as_str()))
        .collect();
    let mut remap = |key: &str| {
        let id = if p.fixtures.iter().any(|f| f.id == key) {
            key
        } else {
            names.get(key).copied().unwrap_or(key)
        };
        Ok(ids.get(id).cloned())
    };
    for id in ids.values() {
        for stack in p
            .content
            .get_mut(id)
            .into_iter()
            .flatten()
            .flatten()
            .chain(doc.show.manual.get_mut(id))
        {
            walk(&mut stack.root, &mut remap)?;
        }
    }
    Ok(())
}
pub(crate) fn check_branch_removal(doc: &Doc, removed: &BTreeSet<String>) -> Result<(), String> {
    if removed.is_empty() {
        return Ok(());
    }
    let p = &doc.project;
    let check = |stack: &Stack| {
        walk(&mut stack.root.clone(), &mut |key| {
            if let Some(target) = fixture(p, key)
                && removed.contains(&target.id)
            {
                return Err(format!(
                    "{} still uses {}. Disconnect it first.",
                    stack.name, target.name
                ));
            }
            Ok(None)
        })
    };
    for s in p
        .content
        .iter()
        .filter(|(id, _)| !removed.contains(*id))
        .flat_map(|(_, layers)| layers.iter().flatten())
        .chain(p.director.iter().flatten())
        .chain(
            doc.show
                .manual
                .iter()
                .filter(|(id, _)| !removed.contains(*id))
                .map(|(_, s)| s),
        )
        .chain(
            doc.show
                .original
                .iter()
                .filter(|(id, _)| !removed.contains(*id))
                .filter_map(|(_, s)| s.as_ref()),
        )
    {
        check(s)?;
    }
    for cue in &doc.show.cues {
        for (id, item) in &cue.items {
            if removed.contains(id) {
                continue;
            }
            match item {
                operator::CueTarget::Layers { layers, .. } => {
                    for stack in layers.iter().flatten() {
                        check(stack)?
                    }
                }
                operator::CueTarget::Attributes(stack) => check(stack)?,
            }
        }
    }
    Ok(())
}
