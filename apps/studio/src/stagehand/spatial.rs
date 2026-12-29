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
        && n.children.is_empty()
        && n.drivers.is_empty()
        && n.instrument.is_none()
        && !n.bypassed
    {
        return Ok(true);
    }
    if n.behavior != "Combine.Add"
        || n.children.len() != 2
        || !n.drivers.is_empty()
        || !n.properties.is_empty()
        || n.bypassed
        || n.instrument.is_some()
        || !n.effect_presets.is_empty()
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
        let ls = d.project.content.get(&id).ok_or("Missing emitter")?;
        if ls.iter().skip(1).any(Option::is_some)
            || !ls.first().and_then(Option::as_ref).is_some_and(|s| {
                s.root.behavior == "Light.Emitter"
                    && s.root.properties.get("Channel").and_then(Value::as_str) == Some(&id)
            })
        {
            return Err(format!("Check custom layers on {id} in Studio first."));
        }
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
        if root.root.behavior != "Light.Emitter"
            || !root
                .root
                .children
                .first()
                .is_some_and(|c| c.behavior == "Create.Position.Bezier")
        {
            return Err("Source path has been edited in Studio".into());
        }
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
        let driver = serde_json::from_value(json!({
            "id":id,"behavior":"Create.Value.Bezier",
            "properties":{"Start":0.,"Control1":1./3.,"Control2":2./3.,"End":1.,
              "Loop":true,"Ping Pong":p.ping,"Duration":p.duration}
        }))
        .map_err(|e| e.to_string())?;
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
