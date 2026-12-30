use super::*;
use crate::edit::Slot;
mod graph;
#[cfg(test)]
mod graph_tests;
pub(super) fn catalog() -> Value {
    graph::catalog()
}

// Never dispatch arbitrary UI strings. Operate on the candidate Doc so the
// normal validation, preview and undo path covers every targeted lamp.
fn check_value(node: &Node, key: &str, value: &Value) -> Result<(), String> {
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
    Ok(())
}

pub(super) fn scalar(n: &Node, key: &str) -> bool {
    n.properties.get(key).is_some_and(Value::is_number)
        && crate::drivers::eligible(n, key, &n.properties[key])
        && crate::select_block::active(n, key)
        && !n.behavior.starts_with("Light.")
        && !n.behavior.starts_with("Script.")
}

fn driver(d: &mut Doc, v: &Value, action: &str) -> Result<(), String> {
    let property = v["property"].as_str().ok_or("Choose a numeric property")?;
    let owner = d.node().ok_or("Select a block")?;
    if !scalar(owner, property) {
        return Err(format!(
            "{property} is not an available numeric driver target"
        ));
    }
    if action == "animate" {
        if owner.drivers.contains_key(property) {
            return Err(format!(
                "{property} already has a driver. Inspect it before editing."
            ));
        }
        let period = v["period"]
            .as_f64()
            .filter(|p| (0.05..=3600.).contains(p))
            .ok_or("Choose a period between 0.05 and 3600 seconds")?;
        let shape = match v["wave"].as_str() {
            Some("sine") => 2,
            Some("triangle") => 1,
            Some("sawtooth") => 0,
            _ => return Err("Choose sine, triangle or sawtooth".into()),
        };
        let mut wave = scenic::new_node("Create.Value.LFO", 1)?;
        wave.properties.insert("Period".into(), json!(period));
        wave.properties.insert("Type".into(), json!(shape));
        wave.properties.insert("Clock mode".into(), json!(0));
        d.insert_driver(property, wave)?;
    } else {
        let current = owner
            .drivers
            .get(property)
            .ok_or("Property has no driver")?;
        if v["driver"] != current.id || v["driverBehavior"] != current.behavior {
            return Err(format!("Driver on {property} changed. Inspect it again."));
        }
        if action == "detach" {
            return d.detach_driver(property);
        }
    }
    let range: [f64; 2] =
        serde_json::from_value(v["range"].clone()).map_err(|_| "Choose two numeric endpoints")?;
    if range.iter().any(|x| !x.is_finite() || x.abs() > 1e6) {
        return Err("Driver endpoints exceed the allowed range".into());
    }
    let command = Command::SetDriverRange {
        fixture: d.fixture.clone(),
        layer: d.layer,
        node: d.selection,
        key: property.into(),
        range,
    };
    schema_rs::engine::edit_parameter(&mut d.project, command)
}
fn ordinary(n: &Node, id: u64) -> bool {
    n.id == id || n.children.iter().any(|c| ordinary(c, id))
}
fn structural(n: &Node, in_stack: bool) -> bool {
    in_stack && !n.behavior.starts_with("Light.")
}
fn accepts_color(n: &Node) -> bool {
    n.behavior == "Combine.Add"
}

// Describe the same typed edits accepted below. Command IDs are documentation,
// never dispatch targets. The stack and engine still validate the whole proposal.
pub(super) fn describe(n: &Node, in_stack: bool, root: bool) -> Value {
    let mut edits = json!({"bypass":true});
    if graph::allowed(&n.behavior) {
        edits["graph"] = json!(true);
    }
    let set: Vec<_> = n
        .properties
        .iter()
        .filter(|(k, v)| check_value(n, k, v).is_ok())
        .map(|(k, _)| k)
        .collect();
    if !set.is_empty() {
        edits["set"] = json!(set);
    }
    for key in n.properties.keys().filter(|k| scalar(n, k)) {
        if let Some(driver) = n.drivers.get(key) {
            edits["rangeOrDetach"][key] =
                json!({"driver":driver.id,"driverBehavior":driver.behavior});
        } else {
            edits["animate"][key] = json!(true);
        }
    }
    if structural(n, in_stack) {
        edits["wrap"] = json!(true);
        if !root || n.children.len() <= 1 {
            edits["remove"] = json!(true);
        }
        if !root {
            edits["move"] = json!(true);
        }
        edits["duplicate"] = json!(true);
        if accepts_color(n) {
            edits["insertColor"] = json!({"maxIndex":n.children.len()});
        }
    }
    edits
}
pub(super) fn apply(d: &mut Doc, v: &Value, ids: &[String]) -> Result<(), String> {
    let layer = v["layer"]
        .as_u64()
        .filter(|l| (1..=3).contains(l))
        .ok_or("Choose layer 1, 2 or 3")? as usize
        - 1;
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
        if graph::handles(action) {
            graph::apply(d, v, action)?;
            if let Some(stack) = d.stack() {
                scenic::validate(stack)?;
            }
            continue;
        }
        let id = v["node"].as_u64().ok_or("Choose a block")?;
        d.selection = id;
        let root = d.root().ok_or("Empty layer")?;
        let n = root
            .find(id)
            .filter(|n| v["behavior"] == n.behavior)
            .ok_or_else(|| format!("Block changed on {key}. Inspect it again."))?;
        if !matches!(action, "set" | "bypass" | "animate" | "range" | "detach")
            && !structural(n, ordinary(root, id))
        {
            return Err("Edit driver or receiver routing in Studio.".into());
        }
        let mut next = root.max_id().checked_add(1).ok_or("No free block IDs")?;
        next.checked_add(2048).ok_or("No free block IDs")?;
        match action {
            "set" => {
                let prop = v["property"].as_str().ok_or("Choose a property")?;
                check_value(n, prop, &v["value"])?;
                d.write_parameter(prop, v["value"].clone())?;
            }
            "animate" | "range" | "detach" => driver(d, v, action)?,
            "bypass" => {
                d.root_mut().unwrap().find_mut(id).unwrap().bypassed =
                    v["value"].as_bool().ok_or("Choose on or off")?
            }
            "remove" => {
                d.detach(id, true)?;
            }
            "insertColor" => {
                if !accepts_color(n) {
                    return Err("Choose a Combine.Add block".into());
                }
                let index = v["index"]
                    .as_u64()
                    .filter(|i| *i <= n.children.len() as u64)
                    .ok_or("Choose an existing input position or append")?
                    as usize;
                let mut color = scenic::new_node("Create.Color", next)?;
                check_value(&color, "Color", &v["value"])?;
                color.properties.insert("Color".into(), v["value"].clone());
                d.insert(
                    color,
                    Slot {
                        owner: id,
                        index,
                        wrap: false,
                    },
                )?;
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
