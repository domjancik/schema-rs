use super::*;

#[derive(Deserialize)]
struct Path {
    name: String,
    color: String,
    points: [[f64; 3]; 4],
    radius: f64,
    #[serde(rename = "radiusFrom")]
    radius_from: Option<f64>,
    falloff: Option<f64>,
    duration: f64,
    intensity: f64,
    ping: bool,
}

pub(super) fn receives(n: &schema_rs::model::Node, id: &str) -> bool {
    (n.behavior == "Light.Receiver"
        && n.properties.get("Fixture").and_then(Value::as_str) == Some(id))
        || n.children.iter().any(|x| receives(x, id))
        || n.drivers.values().any(|x| receives(x, id))
}

fn plain(n: &Node) -> bool {
    !n.bypassed
        && n.instrument.is_none()
        && n.effect_presets.is_empty()
        && n.vector_ranges.is_empty()
        && n.drivers.is_empty()
        && n.driver_ranges.is_empty()
}

fn radius_driver(id: u64, ping: bool, duration: f64) -> Result<Node, String> {
    serde_json::from_value(json!({
        "id":id,"behavior":"Create.Value.Bezier",
        "properties":{"Start":0.,"Control1":1./3.,"Control2":2./3.,"End":1.,
          "Loop":true,"Ping Pong":ping,"Duration":duration}
    }))
    .map_err(|e| e.to_string())
}

// A group name and an emitter ID identify a path, but do not grant permission
// to discard Studio-authored drivers or branches on that path.
fn check_path(d: &Doc, id: &str) -> Result<(), String> {
    let custom =
        || format!("Custom emitter routing on {id}. Review its path and drivers in Studio first.");
    let stack = d
        .project
        .content
        .get(id)
        .and_then(|ls| ls.first())
        .and_then(Option::as_ref)
        .ok_or_else(custom)?;
    let root = &stack.root;
    let [curve] = root.children.as_slice() else {
        return Err(custom());
    };
    if root.behavior != "Light.Emitter"
        || root.properties.get("Channel").and_then(Value::as_str) != Some(id)
        || root.properties.len() != 6
        || !["Type", "Color", "Intensity", "Falloff", "Range"]
            .iter()
            .all(|k| root.properties.contains_key(*k))
        || root.bypassed
        || root.instrument.is_some()
        || !root.effect_presets.is_empty()
        || !root.vector_ranges.is_empty()
        || curve.behavior != "Create.Position.Bezier"
        || !curve.children.is_empty()
        || !plain(curve)
        || curve.properties.len() != 7
        || !["P0", "P1", "P2", "P3", "Loop", "Duration", "Ping Pong"]
            .iter()
            .all(|k| curve.properties.contains_key(*k))
    {
        return Err(custom());
    }
    if let Some(driver) = root.drivers.get("Range") {
        let ping = curve.properties["Ping Pong"].as_bool().ok_or_else(custom)?;
        let duration = curve.properties["Duration"].as_f64().ok_or_else(custom)?;
        if root.drivers.len() != 1
            || root.driver_ranges.len() != 1
            || !root.driver_ranges.contains_key("Range")
            || *driver != radius_driver(driver.id, ping, duration)?
        {
            return Err(custom());
        }
    } else if !root.drivers.is_empty() || !root.driver_ranges.is_empty() {
        return Err(custom());
    }
    Ok(())
}

// Only unwrap the binary sums built by Stagehand. Custom Studio routing must
// never be silently discarded or replaced with a dangling source reference.
fn detach(n: &mut schema_rs::model::Node, id: &str) -> Result<bool, String> {
    if !receives(n, id) {
        return Ok(false);
    }
    if edits::is_tint(n) {
        return detach(&mut n.children[0].children[0], id);
    }
    if n.behavior == "Light.Receiver"
        && n.properties.get("Fixture").and_then(Value::as_str) == Some(id)
        && n.properties.get("Channel").and_then(Value::as_str) == Some(id)
        && n.properties.get("Gain").and_then(Value::as_f64) == Some(1.)
        && n.properties.len() == 3
        && n.children.is_empty()
        && plain(n)
    {
        return Ok(true);
    }
    if n.behavior != "Combine.Add" || n.children.len() != 2 || !plain(n) || !n.properties.is_empty()
    {
        return Err(format!(
            "Custom routing uses {id}. Disconnect it in Studio first."
        ));
    }
    let left = detach(&mut n.children[0], id)?;
    let right = detach(&mut n.children[1], id)?;
    if left && right {
        return Ok(true);
    }
    if left || right {
        *n = n.children.remove(usize::from(left));
    }
    Ok(false)
}
fn unlink(d: &mut Doc, id: &str, keep: &[String]) -> Result<(), String> {
    for (key, layers) in &mut d.project.content {
        if keep.contains(key) {
            continue;
        }
        for slot in layers {
            if let Some(s) = slot
                && detach(&mut s.root, id)?
            {
                *slot = None;
            }
        }
    }
    Ok(())
}
fn check_source_removal(d: &Doc, id: &str) -> Result<(), String> {
    check_path(d, id)?;
    if d.project.content[id].iter().skip(1).any(Option::is_some) {
        return Err(format!("Check custom layers on {id} in Studio first."));
    }
    Ok(())
}

// Inspect only the branches deletion would touch. Reuse detach on a scratch
// node so custom gains, drivers and unrelated authored branches stay intact.
fn removal_routing(d: &Doc, id: &str, name: &str) -> Result<(), String> {
    check_source_removal(d, id)?;
    let linked = || format!("Another stack still uses {id}. Disconnect it first.");
    if d.project
        .director
        .iter()
        .flatten()
        .any(|s| references(&s.root, id, name))
    {
        return Err(linked());
    }
    for (key, layers) in &d.project.content {
        if key == id {
            continue;
        }
        for s in layers.iter().flatten() {
            if !references(&s.root, id, name) && !receives(&s.root, id) {
                continue;
            }
            let mut copy = s.root.clone();
            if !detach(&mut copy, id)? && references(&copy, id, name) {
                return Err(linked());
            }
        }
    }
    Ok(())
}

pub(super) fn inspect_sources(d: &Doc, scope: &Scope) -> Vec<Value> {
    let mut sources = paths(d);
    for source in &mut sources {
        let id = source["id"].as_str().unwrap();
        let receivers = source["ids"].as_array().unwrap();
        let outside: Vec<_> = std::iter::once(id)
            .chain(receivers.iter().filter_map(Value::as_str))
            .filter(|key| scope.selected_only && !scope.fixtures.contains(*key))
            .collect();
        let mut approval = Vec::new();
        if !scope.emitters {
            approval.push("Emitters");
        }
        if !scope.lighting && !receivers.is_empty() {
            approval.push("Lighting");
        }
        let issue = removal_routing(d, id, source["name"].as_str().unwrap()).err();
        let review =
            json!({"outsideSelection":outside,"needsApproval":approval,"routingIssue":issue});
        source["removal"] = review;
    }
    sources
}
pub(super) fn remove(d: &mut Doc, v: &Value) -> Result<(), String> {
    let ids: Vec<String> =
        serde_json::from_value(v["sources"].clone()).map_err(|e| e.to_string())?;
    if ids.is_empty() {
        return Err("Choose sources to delete".into());
    }
    for id in ids {
        let f = d
            .project
            .fixtures
            .iter()
            .find(|f| f.id == id && managed(f))
            .ok_or("Unknown Stagehand source")?;
        let name = f.name.clone();
        check_source_removal(d, &id)?;
        unlink(d, &id, &[])?;
        if d.project
            .director
            .iter()
            .flatten()
            .any(|s| references(&s.root, &id, &name))
            || d.project.content.iter().any(|(key, layers)| {
                key != &id
                    && layers
                        .iter()
                        .flatten()
                        .any(|s| references(&s.root, &id, &name))
            })
        {
            return Err(format!(
                "Another stack still uses {id}. Disconnect it first."
            ));
        }
        d.project.fixtures.retain(|f| f.id != id);
        d.project.content.remove(&id);
        if d.fixture == id {
            let lamp = d
                .project
                .fixtures
                .iter()
                .find(|f| !f.pixel_positions.is_empty())
                .ok_or("No remaining lamp")?;
            d.switch(lamp.id.clone(), 0);
        }
    }
    Ok(())
}
pub(super) fn source(
    d: &mut Doc,
    effect: &Value,
    ids: &[String],
) -> Result<(String, bool), String> {
    let p: Path = serde_json::from_value(effect.clone()).map_err(|e| e.to_string())?;
    if p.name.trim().is_empty()
        || p.name.len() > 120
        || !(0.1..=200.).contains(&p.radius)
        || p.radius_from.is_some_and(|r| !(0.0..=200.).contains(&r))
        || p.falloff.is_some_and(|x| !(0.0..=10.).contains(&x))
        || !(0.5..=600.).contains(&p.duration)
        || !(0.0..=1.).contains(&p.intensity)
        || !p.points.iter().flatten().all(|x| x.abs() <= 250.)
        || !p.color.starts_with('#')
        || p.color.len() != 7
        || !p.color[1..].bytes().all(|c| c.is_ascii_hexdigit())
    {
        return Err("Invalid moving light parameters".into());
    }
    let reuse = effect["source"].as_str().filter(|s| *s != "new");
    let key = if let Some(id) = reuse {
        check_path(d, id)?;
        let f = d
            .project
            .fixtures
            .iter_mut()
            .find(|f| f.id == id && managed(f))
            .ok_or("Unknown virtual source")?;
        f.name = p.name.clone();
        unlink(d, id, ids)?;
        id.to_owned()
    } else {
        let n = (1..=10000)
            .find(|n| {
                !d.project
                    .fixtures
                    .iter()
                    .any(|f| f.id == format!("motion-{n}"))
            })
            .ok_or("No free source ID")?;
        let id = format!("motion-{n}");
        let f=serde_json::from_value(json!({"id":id,"name":p.name,"position":[0.,0.,0.],"rotation":[0.,0.,0.],"groups":["Stagehand paths"],"pixel_positions":[],"model":"dimmer","universe":0,"address":1,"dimmer":1.})).map_err(|e|e.to_string())?;
        d.project.fixtures.push(f);
        id
    };
    let layers:Vec<Option<Stack>>=serde_json::from_value(json!([{"name":p.name,"root":{"id":1,"behavior":"Light.Emitter",
        "properties":{"Type":0,"Color":p.color,"Intensity":p.intensity,"Falloff":p.falloff.unwrap_or(1.),"Range":p.radius,"Channel":key},
        "children":[{"id":2,"behavior":"Create.Position.Bezier","properties":{
            "P0":p.points[0],"P1":p.points[1],"P2":p.points[2],"P3":p.points[3],
            "Loop":true,"Duration":p.duration,"Ping Pong":p.ping
        }}]}},null,null])).map_err(|e|e.to_string())?;
    if reuse.is_some() {
        let root = d
            .project
            .content
            .get_mut(&key)
            .and_then(|ls| ls.first_mut())
            .and_then(Option::as_mut)
            .ok_or("Missing emitter")?;
        let update = layers.into_iter().flatten().next().ok_or("Missing path")?;
        root.name = update.name;
        root.root.properties.extend(update.root.properties);
        root.root.children[0]
            .properties
            .extend(update.root.children[0].properties.clone());
    } else {
        d.project.content.insert(key.clone(), layers);
    }
    let root = &mut d.project.content.get_mut(&key).unwrap()[0]
        .as_mut()
        .unwrap()
        .root;
    if let Some(from) = p.radius_from {
        let id = root
            .drivers
            .get("Range")
            .map(|n| n.id)
            .unwrap_or(root.max_id().checked_add(1).ok_or("No free driver ID")?);
        let driver = radius_driver(id, p.ping, p.duration)?;
        root.drivers.insert("Range".into(), driver);
        root.driver_ranges.insert("Range".into(), [from, p.radius]);
    } else if root
        .drivers
        .get("Range")
        .is_some_and(|n| n.behavior == "Create.Value.Bezier")
    {
        root.drivers.remove("Range");
        root.driver_ranges.remove("Range");
    }
    Ok((key, reuse.is_some()))
}
fn managed(f: &schema_rs::model::Fixture) -> bool {
    f.pixel_positions.is_empty()
        && f.id.starts_with("motion-")
        && f.groups
            .iter()
            .any(|g| g == "Stagehand paths" || g == "Commander paths")
}
pub(super) fn references(n: &schema_rs::model::Node, id: &str, name: &str) -> bool {
    n.properties
        .values()
        .filter_map(Value::as_str)
        .any(|s| s == id || s == name)
        || n.children
            .iter()
            .chain(n.drivers.values())
            .any(|x| references(x, id, name))
}
pub(super) fn paths(d: &Doc) -> Vec<Value> {
    d.project.fixtures.iter().filter(|f|managed(f)).filter_map(|f|{
        let root=&d.project.content.get(&f.id)?.first()?.as_ref()?.root;
        let curve=root.children.first()?;
        if root.behavior!="Light.Emitter"||curve.behavior!="Create.Position.Bezier"{return None}
        let ids:Vec<_>=d.project.fixtures.iter().filter(|l|d.project.content.get(&l.id).is_some_and(|ls|ls.iter().flatten().any(|s|receives(&s.root,&f.id)))).map(|l|&l.id).collect();
        Some(json!({"id":f.id,"name":f.name,"ids":ids,"emitter":root.properties,"curve":curve.properties,
           "range":root.driver_ranges.get("Range")}))
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bloom(source: &str, intensity: f64) -> Value {
        json!({"op":"spatial","name":"Bloom","source":source,"ids":"all",
            "color":"#ffd580","radiusFrom":0.1,"radius":9.,"duration":6.,"falloff":1.,
            "points":[[0.,2.,0.],[0.,2.,0.],[0.,2.,0.],[0.,2.,0.]],
            "intensity":intensity,"ping":true})
    }

    fn scope() -> Scope {
        Scope::from_studio(&Studio::new())
    }

    #[test]
    fn virtual_stack_edits_preserve_custom_driver_and_all_receivers() {
        let mut project = seed();
        let lamp = project
            .fixtures
            .iter()
            .find(|f| !f.pixel_positions.is_empty())
            .unwrap()
            .clone();
        let mut i = 0;
        while project
            .fixtures
            .iter()
            .filter(|f| !f.pixel_positions.is_empty())
            .count()
            < 18
        {
            i += 1;
            let mut extra = lamp.clone();
            extra.id = format!("regression-{i}");
            extra.name = format!("Extra {i}");
            extra.universe = 100 + i;
            project.fixtures.push(extra);
        }
        let mut scope = scope();
        let (mut base, _) =
            edits::candidate(&Doc::new(project), &[bloom("new", 1.)], &scope).unwrap();
        let source = "motion-1";
        let root = &mut base.project.content.get_mut(source).unwrap()[0]
            .as_mut()
            .unwrap()
            .root;
        root.drivers
            .get_mut("Range")
            .unwrap()
            .properties
            .insert("Control1".into(), json!(0.2));
        assert!(check_path(&base, source).is_err());
        assert_eq!(paths(&base)[0]["ids"].as_array().unwrap().len(), 18);
        scope.lighting = false;
        scope.emitters = true;
        scope.selected_only = true;
        scope.fixtures = BTreeSet::from([source.into()]);
        let data = provider::context(&base, "Dim", &scope, &[], false);
        let tree = data["trees"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["id"] == source)
            .unwrap();
        let owner = &tree["nodes"][0];
        assert!(
            owner["edits"]["set"]
                .as_array()
                .unwrap()
                .contains(&json!("Intensity"))
        );
        assert!(
            !owner["edits"]["set"]
                .as_array()
                .unwrap()
                .contains(&json!("Range"))
        );
        let mut action = json!({"op":"block","ids":[source],"layer":1,"node":1,
          "behavior":"Light.Emitter","action":"set","property":"Intensity","value":0.25});
        let (edited, changes) = edits::candidate(&base, &[action.clone()], &scope).unwrap();
        assert_eq!(changes.len(), 1);
        let mut expected = base.project.content.clone();
        expected.get_mut(source).unwrap()[0]
            .as_mut()
            .unwrap()
            .root
            .properties
            .insert("Intensity".into(), json!(0.25));
        assert_eq!(edited.project.content, expected);
        let mut studio = Studio::new();
        studio.doc = base.clone();
        studio.doc.switch(source.into(), 0);
        studio.stagehand.lighting = false;
        studio.stagehand.emitters = true;
        studio.stagehand.selected_only = true;
        studio
            .stagehand_finish(
                "Dim the source".into(),
                Scope::from_studio(&studio),
                Plan {
                    actions: vec![action.clone()],
                    reply: "Adjust intensity".into(),
                },
            )
            .unwrap();
        assert_eq!(studio.doc.project, base.project);
        assert_eq!(
            studio.stagehand_preview_doc().unwrap().project.content,
            expected
        );
        studio.stagehand_action("apply").unwrap();
        assert_eq!(studio.doc.project.content, expected);
        studio.stagehand_action("undo").unwrap();
        assert_eq!(studio.doc.project, base.project);
        assert_eq!(data["context"]["stackTargets"], json!([source]));
        assert_eq!(data["context"]["lightingTargets"], json!([]));
        assert!(data["editorCommands"]["keyinsert"].is_string());
        let mut driver = action.clone();
        driver["node"] = json!(3);
        driver["behavior"] = json!("Create.Value.Bezier");
        driver["property"] = json!("Duration");
        driver["value"] = json!(4.0);
        assert!(edits::candidate(&base, &[driver], &scope).is_ok());
        action["property"] = json!("Range");
        assert!(edits::candidate(&base, &[action.clone()], &scope).is_err());
        action["property"] = json!("Falloff");
        action["ids"] = json!("selected");
        assert!(edits::candidate(&base, &[action.clone()], &scope).is_ok());
        scope.emitters = false;
        scope.lighting = true;
        let denied = provider::context(&base, "Dim", &scope, &[], false);
        assert_eq!(denied["context"]["stackTargets"], json!([]));
        assert!(denied["trees"][0]["nodes"][0]["edits"].is_null());
        assert!(edits::candidate(&base, &[action.clone()], &scope).is_err());
        scope.emitters = true;
        scope.fixtures = BTreeSet::from([lamp.id]);
        action["ids"] = json!([source]);
        assert!(edits::candidate(&base, &[action], &scope).is_err());
    }

    #[test]
    fn remove_five_muted_helpers_retarget_mute_and_restore_the_same_bloom() {
        let original = Doc::new(seed());
        let permissions = scope();
        let mut setup = vec![bloom("new", 0.8)];
        setup.extend((0..5).map(|_| bloom("new", 0.)));
        let (six, _) = edits::candidate(&original, &setup, &permissions).unwrap();
        let sources = paths(&six);
        assert_eq!(sources.len(), 6);
        let mut limited = permissions.clone();
        limited.selected_only = true;
        limited.fixtures = BTreeSet::from(["motion-1".into()]);
        limited.emitters = false;
        limited.lighting = false;
        let inspected = inspect_sources(&six, &limited);
        let first = inspected.iter().find(|s| s["id"] == "motion-1").unwrap();
        assert_eq!(
            first["removal"]["needsApproval"],
            json!(["Emitters", "Lighting"])
        );
        assert_eq!(first["removal"]["outsideSelection"], first["ids"]);
        assert!(first["removal"]["routingIssue"].is_null());
        assert_eq!(paths(&six), sources);
        let extras: Vec<_> = sources
            .iter()
            .filter(|v| v["emitter"]["Intensity"] == 0.)
            .map(|v| v["id"].clone())
            .collect();
        assert_eq!(extras.len(), 5);
        let remove = json!({"op":"removeSources","sources":extras});
        let (one, _) = edits::candidate(&six, &[remove], &permissions).unwrap();
        assert_eq!(paths(&one).len(), 1);
        assert_eq!(
            one.project.fixtures.len(),
            original.project.fixtures.len() + 1
        );
        let survivor = &paths(&one)[0];
        assert_eq!(survivor["id"], "motion-1");
        assert_eq!(survivor["range"], json!([0.1, 9.]));
        for id in extras {
            let key = id.as_str().unwrap();
            assert!(!one.project.content.contains_key(key));
            assert!(
                !one.project
                    .content
                    .values()
                    .flatten()
                    .flatten()
                    .any(|s| receives(&s.root, key))
            );
        }
        let keep = &original.project.fixtures[1].id;
        let mut change = bloom("motion-1", 0.);
        change["ids"] = json!([keep]);
        let (muted, _) = edits::candidate(&one, &[change.clone()], &permissions).unwrap();
        assert_eq!(paths(&muted)[0]["ids"], json!([keep]));
        assert_eq!(paths(&muted)[0]["emitter"]["Intensity"], 0.);
        for (id, stacks) in &original.project.content {
            if id != keep {
                assert_eq!(&muted.project.content[id], stacks);
            }
        }
        change["intensity"] = json!(0.8);
        let (restored, _) = edits::candidate(&muted, &[change], &permissions).unwrap();
        assert_eq!(
            restored.project.content["motion-1"],
            one.project.content["motion-1"]
        );
        assert_eq!(restored.project.content[keep], one.project.content[keep]);
        assert_eq!(paths(&restored).len(), 1);
        assert!(!restored.project.output.enabled);
    }

    #[test]
    fn custom_driver_and_receiver_edits_reject_the_entire_batch() {
        let original = Doc::new(seed());
        let permissions = scope();
        let (two, _) = edits::candidate(
            &original,
            &[bloom("new", 0.8), bloom("new", 0.)],
            &permissions,
        )
        .unwrap();
        for driver in [true, false] {
            let mut edited = two.clone();
            if driver {
                let emitter = &mut edited.project.content.get_mut("motion-2").unwrap()[0]
                    .as_mut()
                    .unwrap()
                    .root;
                emitter
                    .drivers
                    .get_mut("Range")
                    .unwrap()
                    .properties
                    .insert("Control1".into(), json!(0.85));
            } else {
                let id = edited.project.fixtures[0].id.clone();
                let root = &mut edited.project.content.get_mut(&id).unwrap()[0]
                    .as_mut()
                    .unwrap()
                    .root;
                root.children[1]
                    .properties
                    .insert("Gain".into(), json!(0.55));
            }
            let before = edited.project.clone();
            let inspected = inspect_sources(&edited, &permissions);
            assert!(
                inspected
                    .iter()
                    .any(|s| s["removal"]["routingIssue"].is_string())
            );
            assert_eq!(edited.project, before);
            let deletion = json!({"op":"removeSources","sources":["motion-1","motion-2"]});
            assert!(edits::candidate(&edited, &[deletion], &permissions).is_err());
            let mut change = bloom("motion-2", 0.5);
            change["ids"] = json!([edited.project.fixtures[1].id]);
            assert!(edits::candidate(&edited, &[change], &permissions).is_err());
            assert_eq!(edited.project, before);
        }
    }
}
