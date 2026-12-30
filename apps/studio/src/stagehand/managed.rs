//! Authored links from named Stagehand effects to individual layer-one branches.
//! Node ids are local to one stack. Never remove a branch on id alone: verify
//! its generated shape and preserve any unrelated Studio edits.
use super::*;

const KEY: &str = "schema.effects";

#[derive(Serialize, Deserialize, Clone)]
struct Link {
    root: u64,
    phase: f64,
    cue: Cue,
}
type Links = BTreeMap<String, Link>;

pub(super) fn readable(data: &Value) -> bool {
    // A later writer may have added fields without incrementing the schema.
    // Never decode and then replace a row if that would discard those fields.
    data.as_object().is_some_and(|fixtures| {
        fixtures.values().all(|rows| {
            Links::deserialize(rows).is_ok_and(|links| {
                links.keys().all(|k| {
                    rows[k].as_object().is_some_and(|v| v.len() == 3)
                        && rows[k]["cue"].as_object().is_some_and(|v| v.len() == 7)
                })
            })
        })
    })
}

fn links(d: &Doc, id: &str) -> Links {
    d.project
        .scene
        .extension(KEY, 1)
        .ok()
        .flatten()
        .and_then(|rows| rows.get(id))
        .and_then(|value| serde_json::from_value(value.clone()).ok())
        .unwrap_or_default()
}
fn store(d: &mut Doc, id: &str, rows: Links) -> Result<(), String> {
    if rows.is_empty() {
        clear(d, id);
        return Ok(());
    }
    d.project
        .scene
        .extension_mut(KEY, 1)?
        .as_object_mut()
        .ok_or("Invalid Stagehand metadata")?
        .insert(id.to_owned(), json!(rows));
    Ok(())
}
pub(super) fn clear(d: &mut Doc, id: &str) {
    if let Some(rows) = d
        .project
        .scene
        .extensions
        .get_mut(KEY)
        .and_then(Value::as_object_mut)
    {
        rows.remove(id);
    }
}
pub(super) fn register(
    d: &mut Doc,
    id: &str,
    name: &str,
    root: u64,
    phase: f64,
    cue: &Cue,
) -> Result<(), String> {
    if name.trim().is_empty() || name.chars().count() > 120 {
        return Err("Choose a short effect name".into());
    }
    let mut rows = links(d, id);
    if rows.contains_key(name) {
        return Err(format!(
            "An effect named {name} exists on {id}. Edit it or choose another name."
        ));
    }
    rows.insert(
        name.to_owned(),
        Link {
            root,
            phase,
            cue: cue.clone(),
        },
    );
    store(d, id, rows)
}

fn first<'a>(d: &'a Doc, id: &str) -> Option<&'a Stack> {
    d.project.content.get(id)?.first()?.as_ref()
}
fn branch_mut(root: &mut Node, id: u64) -> Result<&mut Node, String> {
    if edits::is_tint(root) {
        let inner = &mut root.children[0].children[0];
        if inner.id == id {
            return Err("Remove the wash first to delete its only source.".into());
        }
        return branch_mut(inner, id);
    }
    if root.id == id {
        return Ok(root);
    }
    if root.behavior != "Combine.Add"
        || root.children.len() != 2
        || !root.properties.is_empty()
        || !root.drivers.is_empty()
        || root.instrument.is_some()
        || root.bypassed
        || !root.effect_presets.is_empty()
    {
        return Err("This effect has custom routing. Edit it in Studio.".into());
    }
    let side = usize::from(root.children[0].find(id).is_none());
    if root.children[side].id == id {
        return Ok(root);
    }
    branch_mut(&mut root.children[side], id)
}
fn generated(cue: &Cue, phase: f64) -> Result<Node, String> {
    let stack: Stack = serde_json::from_value(cue.stack(phase)?).map_err(|e| e.to_string())?;
    Ok(stack.root)
}
// The caller has verified the original generated branch. Match ordered inputs
// and named drivers before treating a refinement as a parameter-only edit.
// On mismatch the caller assigns fresh IDs to the entire replacement.
fn retain_ids(next: &mut Node, old: &Node) -> bool {
    next.id = old.id;
    next.behavior == old.behavior
        && next.children.len() == old.children.len()
        && next.drivers.len() == old.drivers.len()
        && next
            .children
            .iter_mut()
            .zip(&old.children)
            .all(|(a, b)| retain_ids(a, b))
        && next.drivers.iter_mut().all(|(key, node)| {
            old.drivers
                .get(key)
                .is_some_and(|prior| retain_ids(node, prior))
        })
}
fn check(stack: &Stack, link: &Link) -> Result<(), String> {
    // JSON.stringify serializes integral floats (including -0.0) as integers.
    // serde_json::Number distinguishes these variants, while the engine treats
    // them as the same scalar. Canonicalize only the generated numeric fields.
    fn normalize(node: &mut Node) {
        for field in node.properties.values_mut() {
            if let Some(n) = field.as_f64() {
                *field = json!(n);
            }
        }
        for n in node.children.iter_mut().chain(node.drivers.values_mut()) {
            normalize(n);
        }
    }
    let mut original = generated(&link.cue, link.phase)?;
    let mut actual = stack
        .root
        .find(link.root)
        .ok_or("Effect no longer present")?
        .clone();
    original.reidentify(&mut 1);
    actual.reidentify(&mut 1);
    normalize(&mut original);
    normalize(&mut actual);
    if actual != original {
        return Err("This effect has manual edits. Review it in Studio.".into());
    }
    Ok(())
}
/// Classic named effects used the same generated graph. A matching ID alone
/// must never let a stale recipe take ownership of an arbitrary driver.
pub(super) fn classic_link(stack: &Stack, raw: &Value) -> bool {
    let Ok(link) = serde_json::from_value::<Link>(raw.clone()) else {
        return false;
    };
    if raw.as_object().is_none_or(|o| o.len() != 3)
        || raw["cue"].as_object().is_none_or(|o| o.len() != 7)
        || check(stack, &link).is_err()
    {
        return false;
    }
    let mut root = stack.root.clone();
    root.id == link.root || branch_mut(&mut root, link.root).is_ok()
}
pub(super) fn edit(d: &mut Doc, v: &Value, ids: &[String]) -> Result<(), String> {
    let is_lamp = |id: &str| {
        d.project
            .fixtures
            .iter()
            .any(|f| f.id == id && !f.pixel_positions.is_empty())
    };
    if ids
        .iter()
        .enumerate()
        .any(|(i, id)| !is_lamp(id) || ids[..i].contains(id))
    {
        return Err("Choose valid lamps".into());
    }
    if v["op"] == "copyStack" {
        let from = v["from"]
            .as_str()
            .filter(|id| is_lamp(id))
            .ok_or("Unknown source lamp")?;
        let stack = first(d, from)
            .ok_or("The source lamp has no layer one stack")?
            .clone();
        let rows = links(d, from);
        for id in ids {
            if id == from {
                continue;
            }
            let slot = d
                .project
                .content
                .get_mut(id)
                .and_then(|ls| ls.first_mut())
                .ok_or("No layer one")?;
            *slot = Some(stack.clone());
            store(d, id, rows.clone())?;
        }
        return Ok(());
    }
    let name = v["name"].as_str().ok_or("Select a named effect")?;
    let update = if v["op"] == "updateCue" {
        Some(serde_json::from_value::<Cue>(v["cue"].clone()).map_err(|e| e.to_string())?)
    } else {
        None
    };
    for (i, id) in ids.iter().enumerate() {
        let mut rows = links(d, id);
        let link = rows
            .get_mut(name)
            .ok_or_else(|| format!("No effect called {name} on {id}"))?;
        let slot = d
            .project
            .content
            .get_mut(id)
            .and_then(|ls| ls.first_mut())
            .ok_or("Missing layer")?;
        let s = slot.as_mut().ok_or("Missing stack")?;
        check(s, link)?;
        if let Some(cue) = &update {
            let phase = if cue.spread == link.cue.spread {
                link.phase
            } else {
                -(i as f64) * cue.spread / ids.len() as f64
            };
            let mut root = generated(cue, phase)?;
            let prior = s.root.find(link.root).ok_or("Missing effect")?;
            if !retain_ids(&mut root, prior) {
                let max = s.root.max_id();
                max.checked_add(32).ok_or("No free block IDs")?;
                root.reidentify(&mut (max + 1));
                root.id = link.root;
            }
            *s.root.find_mut(link.root).ok_or("Missing effect")? = root;
            link.phase = phase;
            link.cue = cue.clone();
        } else {
            if s.root.id == link.root {
                *slot = None
            } else {
                let parent = branch_mut(&mut s.root, link.root)?;
                let keep = usize::from(parent.children[0].id == link.root);
                *parent = parent.children.remove(keep);
            }
            rows.remove(name);
        }
        store(d, id, rows)?;
    }
    Ok(())
}

pub(super) fn cues(d: &Doc) -> Vec<Value> {
    let mut groups: Vec<Value> = Vec::new();
    for f in d
        .project
        .fixtures
        .iter()
        .filter(|f| !f.pixel_positions.is_empty())
    {
        let Some(stack) = first(d, &f.id) else {
            continue;
        };
        for (name, link) in links(d, &f.id) {
            if stack.root.find(link.root).is_none() {
                continue;
            }
            let cue = json!(link.cue);
            if let Some(group) = groups
                .iter_mut()
                .find(|g| g["name"] == name && g["cue"] == cue)
            {
                group["ids"].as_array_mut().unwrap().push(json!(f.id));
            } else {
                groups.push(json!({"name":name,"cue":cue,"ids":[f.id]}))
            }
        }
    }
    groups
}
pub(super) fn duplicate(d: &mut Doc, from: &str, to: &str) -> Result<(), String> {
    if let Some(recipe) = d.led.get(from).cloned() {
        d.led.insert(to.to_owned(), recipe);
    }
    let rows = links(d, from);
    store(d, to, rows)
}
pub(super) fn delete(d: &mut Doc, id: &str) -> Result<(), String> {
    let lamp = d
        .project
        .fixtures
        .iter()
        .find(|f| f.id == id)
        .ok_or("Unknown lamp")?;
    let used = d
        .project
        .content
        .iter()
        .filter(|(key, _)| key.as_str() != id)
        .flat_map(|(_, layers)| layers.iter())
        .chain(d.project.director.iter())
        .flatten()
        .any(|s| spatial::references(&s.root, id, &lamp.name));
    if used {
        return Err(format!(
            "Another stack uses {id}. Disconnect it in Studio first."
        ));
    }
    crate::references::check_branch_removal(d, &BTreeSet::from([id.to_owned()]))?;
    crate::hierarchy::branches::remove_lamp(d, id)?;
    clear(d, id);
    Ok(())
}
