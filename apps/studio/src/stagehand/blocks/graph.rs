//! Graph proposals share Studio's catalog and the candidate document. Never
//! deserialize an arbitrary engine Node, accept caller IDs or dispatch UI text.
use super::*;
use crate::ports::{Channel, Ports};

pub(crate) fn allowed(key: &str) -> bool {
    // Scene actions, scripts, file access, output routes and shared-state
    // emitters are outside the Lighting permission.
    [
        "Create.",
        "Modify.",
        "Combine.",
        "Convert.",
        "Filter.",
        "Pick.",
        "Transition.",
        "Spatial.",
    ]
    .iter()
    .any(|prefix| key.starts_with(prefix))
        && ![
            "Create.Value.System.",
            "Create.Value.Expression",
            "Create.Remote",
            "Spatial.Emit.",
            "Spatial.System.",
        ]
        .iter()
        .any(|prefix| key.starts_with(prefix))
        && scenic::catalog().iter().any(|b| b.key == key)
}

pub(crate) fn target(owner: &Node, key: &str) -> Option<Channel> {
    let val = owner.properties.get(key)?;
    if !crate::drivers::eligible(owner, key, val) || !crate::select_block::active(owner, key) {
        return None;
    }
    Some(if crate::drivers::color_driver(owner, key) {
        Channel::Colors
    } else if crate::drivers::grouped(owner, key) {
        if key == "Rotation"
            || crate::drivers::descriptor(owner, key)
                .and_then(|v| v["kind"].as_str())
                .is_some_and(|kind| kind.eq_ignore_ascii_case("rotation"))
        {
            Channel::Rotation
        } else {
            Channel::Position
        }
    } else {
        Channel::Value
    })
}

pub(super) fn catalog() -> Value {
    let mut data = json!({});
    for b in scenic::catalog().iter().filter(|b| allowed(b.key)) {
        let Ok(n) = scenic::new_node(b.key, 1) else {
            continue;
        };
        let ports = Ports::for_node(&n);
        let defaults = n
            .properties
            .iter()
            .filter(|(k, v)| check_value(&n, k, v).is_ok())
            .collect::<BTreeMap<_, _>>();
        let drivers = n
            .properties
            .keys()
            .filter_map(|k| Some((k, target(&n, k)?.name())))
            .collect::<BTreeMap<_, _>>();
        data[b.key] = json!({"defaults":defaults,"drivers":drivers,"input":ports.input.map(Channel::name),"output":ports.output.name()});
    }
    data
}

pub(super) fn handles(action: &str) -> bool {
    matches!(
        action,
        "createTree"
            | "wrapTree"
            | "insertTree"
            | "connect"
            | "disconnect"
            | "replaceBehavior"
            | "copyTo"
            | "moveTo"
    )
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Tree {
    behavior: String,
    #[serde(default)]
    properties: BTreeMap<String, Value>,
    #[serde(default)]
    inputs: Vec<Tree>,
    #[serde(default)]
    drivers: BTreeMap<String, Tree>,
}

pub(crate) fn check_link(owner: &Node, key: &str, driver: &Node) -> Result<(), String> {
    let channel = target(owner, key).ok_or_else(|| format!("Unavailable driver target {key}"))?;
    let output = Ports::for_node(driver).output;
    if output != channel && output != Channel::Bank {
        return Err(format!("Expected {} driver for {key}", channel.name()));
    }
    Ok(())
}

pub(crate) fn check_input(owner: &Node, child: &Node) -> Result<(), String> {
    let ports = Ports::for_node(owner);
    if ports.input.is_none() || !ports.accepts(Ports::for_node(child).output) {
        return Err(format!(
            "{} cannot take {} as an input",
            owner.behavior, child.behavior
        ));
    }
    Ok(())
}

impl Tree {
    fn build(self, next: &mut u64, depth: usize, budget: &mut usize) -> Result<Node, String> {
        if depth > 20 || *budget == 0 {
            return Err("Limit a new tree to 128 blocks and 20 levels".into());
        }
        *budget -= 1;
        if !allowed(&self.behavior) {
            return Err(format!("Unavailable lighting block {}", self.behavior));
        }
        let mut n = scenic::new_node(&self.behavior, *next)?;
        *next += 1;
        for (k, v) in self.properties {
            check_value(&n, &k, &v)?;
            n.properties.insert(k, v);
        }
        for child in self.inputs {
            let child = child.build(next, depth + 1, budget)?;
            check_input(&n, &child)?;
            n.children.push(child);
        }
        for (key, driver) in self.drivers {
            let driver = driver.build(next, depth + 1, budget)?;
            check_link(&n, &key, &driver)?;
            n.drivers.insert(key, driver);
        }
        Ok(n)
    }
}

fn pin<'a>(d: &'a Doc, v: &Value) -> Result<&'a Node, String> {
    let n = d
        .root()
        .and_then(|r| r.find(v["node"].as_u64()?))
        .filter(|n| v["behavior"] == n.behavior && allowed(&n.behavior))
        .ok_or("Inspect the current lighting block first")?;
    Ok(n)
}

fn free(d: &Doc) -> Result<u64, String> {
    let max = d.root().map(Node::max_id).unwrap_or(0);
    max.checked_add(2049).ok_or("No free block IDs")?;
    Ok(max + 1)
}

fn build(d: &Doc, v: &Value) -> Result<Node, String> {
    let tree: Tree = serde_json::from_value(v["tree"].clone())
        .map_err(|_| "Use a tree with behavior, properties, inputs and drivers")?;
    tree.build(&mut free(d)?, 1, &mut 128)
}

fn insert(d: &mut Doc, parent: &Value, v: &Value, node: Node) -> Result<(), String> {
    if d.root().is_none() && parent.is_null() {
        return d.set_root(Some(node));
    }
    let parent = pin(d, parent)?;
    check_input(parent, &node)?;
    let index = v["index"]
        .as_u64()
        .filter(|i| *i <= parent.children.len() as u64)
        .ok_or("Choose a valid input index")?;
    d.insert(
        node,
        Slot {
            owner: parent.id,
            index: index as usize,
            wrap: false,
        },
    )
}

pub(crate) fn transferable(n: &Node) -> bool {
    allowed(&n.behavior)
        && n.effect_presets.is_empty()
        && n.instrument.is_none()
        && n.children
            .iter()
            .chain(n.drivers.values())
            .all(transferable)
}

fn driver(d: &mut Doc, v: &Value, connect: bool) -> Result<(), String> {
    let property = v["property"].as_str().ok_or("Choose a driver property")?;
    let owner = pin(d, v)?;
    let current = owner.drivers.get(property);
    if let Some(n) = current {
        if v["driver"] != n.id || v["driverBehavior"] != n.behavior || !transferable(n) {
            return Err("Inspect the existing driver before replacing or disconnecting it".into());
        }
    } else if !connect || v.get("driver").is_some() || v.get("driverBehavior").is_some() {
        return Err("Expected an existing driver".into());
    }
    if connect {
        let next = if let Some(from) = v.get("from") {
            if v.get("tree").is_some() {
                return Err("Choose a source or a new tree".into());
            }
            let mut other = d.clone();
            other.switch(d.fixture.clone(), layer(&from["layer"])?);
            let mut copy = pin(&other, from)?.clone();
            if !transferable(&copy) {
                return Err("Cannot copy a protected branch".into());
            }
            copy.reidentify(&mut free(d)?);
            copy
        } else {
            build(d, v)?
        };
        check_link(owner, property, &next)?;
        // SetDriver replaces in place. Detaching first discards the owner's
        // mapping and can recycle the old ID, defeating stale driver checks.
        return d.driver_command(property, Some(next));
    }
    d.detach_driver(property)?;
    if let Some(value) = v.get("value") {
        check_value(d.node().ok_or("Owner unavailable")?, property, value)?;
        d.write_parameter(property, value.clone())?;
    }
    Ok(())
}

fn layer(v: &Value) -> Result<usize, String> {
    Ok(v.as_u64()
        .filter(|n| (1..=3).contains(n))
        .ok_or("Choose layer 1, 2 or 3")? as usize
        - 1)
}

pub(crate) fn compatible_parent(root: &Node, id: u64, new: &Node) -> Result<(), String> {
    for c in &root.children {
        if c.id == id {
            return check_input(root, new);
        }
        compatible_parent(c, id, new)?;
    }
    for (k, c) in &root.drivers {
        if c.id == id {
            return check_link(root, k, new);
        }
        compatible_parent(c, id, new)?;
    }
    Ok(())
}

pub(crate) fn apply(d: &mut Doc, v: &Value, action: &str) -> Result<(), String> {
    if action == "createTree" {
        if d.root().is_some() {
            return Err("Choose an empty layer or wrap the existing branch".into());
        }
        return d.set_root(Some(build(d, v)?));
    }
    let id = pin(d, v)?.id;
    d.selection = id;
    match action {
        "connect" | "disconnect" => driver(d, v, action == "connect"),
        "insertTree" => insert(d, v, v, build(d, v)?),
        "moveTo" | "copyTo" => {
            let dest = layer(&v["toLayer"])?;
            if dest == d.layer || !transferable(pin(d, v)?) {
                return Err("Choose another layer and an unprotected branch".into());
            }
            let mut node = if action == "moveTo" {
                d.detach(id, false)?
            } else {
                pin(d, v)?.clone()
            };
            d.switch(d.fixture.clone(), dest);
            if d.layer != dest {
                return Err("Layer unavailable".into());
            }
            node.reidentify(&mut free(d)?);
            insert(d, &v["destination"], v, node)
        }
        "wrapTree" | "replaceBehavior" => {
            let mut node = build(d, v)?;
            let old = pin(d, v)?;
            if action == "wrapTree" {
                check_input(&node, old)?;
                let index = match v.get("index") {
                    Some(i) => i
                        .as_u64()
                        .filter(|i| *i <= node.children.len() as u64)
                        .ok_or("Choose a valid wrapping index")?
                        as usize,
                    None => 0,
                };
                node.children.insert(index, old.clone());
            } else {
                if !node.children.is_empty()
                    || !node.drivers.is_empty()
                    || old.instrument.is_some()
                    || !old.effect_presets.is_empty()
                {
                    return Err("Replacement keeps existing inputs and drivers. Supply only behavior and properties.".into());
                }
                for child in &old.children {
                    check_input(&node, child)?;
                }
                for (k, driver) in &old.drivers {
                    check_link(&node, k, driver)?;
                }
                for (k, val) in &old.properties {
                    if v["tree"]["properties"].get(k).is_none()
                        && check_value(&node, k, val).is_ok()
                    {
                        node.properties.insert(k.clone(), val.clone());
                    }
                }
                node.id = old.id;
                node.bypassed = old.bypassed;
                node.children = old.children.clone();
                node.drivers = old.drivers.clone();
                node.driver_ranges = old.driver_ranges.clone();
                node.vector_ranges = old.vector_ranges.clone();
            }
            compatible_parent(d.root().ok_or("Missing layer")?, id, &node)?;
            *d.selected().ok_or("Block unavailable")? = node;
            Ok(())
        }
        _ => Err("Unknown graph operation".into()),
    }
}
