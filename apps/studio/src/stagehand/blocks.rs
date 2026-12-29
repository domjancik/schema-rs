use super::*;
use crate::edit::Slot;

// Never dispatch arbitrary UI strings. Operate on the candidate Doc so the
// normal validation, preview and undo path covers every targeted lamp.
fn assign(node: &mut Node, key: &str, value: &Value) -> Result<(), String> {
    if node.drivers.contains_key(key) {
        return Err(format!("{key} is driven. Edit its driver instead."));
    }
    let old = node
        .properties
        .get(key)
        .ok_or("Property no longer exists")?;
    let allowed = match (old, value) {
        (Value::Number(_), Value::Number(_)) => value.as_f64().is_some_and(|x| x.abs() <= 1e6),
        (Value::Bool(_), Value::Bool(_)) => true,
        (Value::String(a), Value::String(b)) => {
            a.starts_with('#')
                && b.starts_with('#')
                && b.len() == 7
                && b[1..].bytes().all(|x| x.is_ascii_hexdigit())
        }
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len()
                && a.len() <= 4
                && a.iter().all(Value::is_number)
                && b.iter().all(|x| x.as_f64().is_some_and(|n| n.abs() <= 1e6))
        }
        _ => false,
    };
    if !allowed {
        return Err("Unsupported property type or value".into());
    }
    node.properties.insert(key.to_owned(), value.clone());
    Ok(())
}
fn ordinary(n: &Node, id: u64) -> bool {
    n.id == id || n.children.iter().any(|c| ordinary(c, id))
}
pub(super) fn apply(d: &mut Doc, v: &Value, ids: &[String]) -> Result<(), String> {
    let layer = v["layer"]
        .as_u64()
        .filter(|l| (1..=3).contains(l))
        .ok_or("Choose layer 1, 2 or 3")? as usize
        - 1;
    let id = v["node"].as_u64().ok_or("Choose a block")?;
    let action = v["action"].as_str().ok_or("Missing block action")?;
    let saved = (d.fixture.clone(), d.layer, d.route.clone(), d.selection);
    for (index, key) in ids.iter().enumerate() {
        if ids[..index].contains(key)
            || !d
                .project
                .fixtures
                .iter()
                .any(|f| f.id == *key && !f.pixel_positions.is_empty())
        {
            return Err("Invalid lamp target".into());
        }
        d.switch(key.clone(), layer);
        if d.layer != layer {
            return Err("Layer unavailable".into());
        }
        let root = d.root().ok_or("Empty layer")?;
        let n = root
            .find(id)
            .filter(|n| v["behavior"] == n.behavior)
            .ok_or_else(|| format!("Block changed on {key}. Inspect it again."))?;
        if !matches!(action, "set" | "bypass")
            && (!ordinary(root, id) || n.behavior.starts_with("Light."))
        {
            return Err("Edit driver or receiver routing in Studio.".into());
        }
        let mut next = root.max_id().checked_add(1).ok_or("No free block IDs")?;
        next.checked_add(2048).ok_or("No free block IDs")?;
        match action {
            "set" => {
                let prop = v["property"].as_str().ok_or("Choose a property")?;
                assign(
                    d.root_mut().unwrap().find_mut(id).unwrap(),
                    prop,
                    &v["value"],
                )?;
            }
            "bypass" => {
                d.root_mut().unwrap().find_mut(id).unwrap().bypassed =
                    v["value"].as_bool().ok_or("Choose on or off")?
            }
            "remove" => {
                d.detach(id, true)?;
            }
            "wrap" => {
                let kind = v["modifier"].as_str().ok_or("Choose modifier")?;
                let value = v["value"]
                    .as_f64()
                    .filter(|x| (0.0..=1.0).contains(x))
                    .ok_or("Use a value from 0 to 1")?;
                if !matches!(kind, "Modify.Color.Dim" | "Modify.Color.Hue.Rotate") {
                    return Err("Unsupported color modifier".into());
                }
                let node = serde_json::from_value(
                    json!({"id":next,"behavior":kind,"properties":{"Value":value}}),
                )
                .map_err(|e| e.to_string())?;
                d.insert(
                    node,
                    Slot {
                        owner: id,
                        index: 0,
                        wrap: true,
                    },
                )?;
            }
            "move" | "duplicate" => {
                let owner = v["parent"]
                    .as_u64()
                    .filter(|p| ordinary(root, *p))
                    .ok_or("Choose a destination block")?;
                let index = v["index"]
                    .as_u64()
                    .filter(|i| *i <= root.find(owner).unwrap().children.len() as u64)
                    .ok_or("Choose a valid input")? as usize;
                let slot = Slot {
                    owner,
                    index,
                    wrap: false,
                };
                if action == "move" {
                    d.move_to(id, false, slot)?
                } else {
                    let mut copy = n.clone();
                    copy.reidentify(&mut next);
                    d.insert(copy, slot)?;
                }
            }
            _ => return Err("Unsupported Studio block command".into()),
        }
    }
    (d.fixture, d.layer, d.route, d.selection) = saved;
    d.repair();
    Ok(())
}
