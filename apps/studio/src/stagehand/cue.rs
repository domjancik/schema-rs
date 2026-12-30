use super::*;
#[derive(Deserialize, Serialize, Clone, PartialEq)]
pub(super) struct Cue {
    effect: String,
    color: String,
    second: String,
    period: f64,
    level: f64,
    minimum: f64,
    pub(super) spread: f64,
}

impl Cue {
    pub(super) fn stack(&self, phase: f64) -> Result<Value, String> {
        for c in [&self.color, &self.second] {
            if !c.starts_with('#') || c.len() != 7 || !c[1..].bytes().all(|x| x.is_ascii_hexdigit())
            {
                return Err("Expected a six-digit hex color".into());
            }
        }
        if !(0.5..=120.).contains(&self.period)
            || !(0.0..=1.).contains(&self.level)
            || !(0.0..=self.level).contains(&self.minimum)
            || !(-1.0..=1.).contains(&self.spread)
        {
            return Err("Cue parameters out of range".into());
        }
        let node = |id: u32, behavior: &str, properties: Value, children: Vec<Value>| {
            json!({
                "id":id,"behavior":behavior,"properties":properties,"children":children,"drivers":{}
            })
        };
        let clock = node(
            4,
            "Create.Value.LFO",
            json!({"Period":self.period,"Type":0,"Clock mode":0}),
            vec![],
        );
        let shifted = node(
            5,
            "Combine.Add",
            json!({}),
            vec![
                clock,
                node(6, "Create.Value", json!({"Value":phase}), vec![]),
            ],
        );
        let shape = if self.effect == "rainbow" { 0 } else { 3 };
        let wave = node(
            7,
            "Modify.Value.Wave",
            json!({"Shape":shape}),
            vec![shifted],
        );
        let mut color = node(2, "Create.Color", json!({"Color":self.color}), vec![]);
        let mut driver = None;
        match self.effect.as_str() {
            "pulse" | "chase" | "shimmer" => {
                let motion = if self.effect == "shimmer" {
                    node(
                        9,
                        "Create.Value.Random",
                        json!({"Interval":self.period,"Filter Time":self.period*0.65,"Randomness":0.3}),
                        vec![],
                    )
                } else {
                    wave
                };
                driver = Some(node(
                    8,
                    "Modify.Value.MapTo",
                    json!({"Minimum":self.minimum,"Maximum":self.level}),
                    vec![motion],
                ));
            }
            "fade" => {
                let other = node(3, "Create.Color", json!({"Color":self.second}), vec![]);
                color = node(
                    10,
                    "Combine.Crossfade",
                    json!({"Fader":0.,"Shape":0}),
                    vec![color, other],
                );
                color["drivers"]["Fader"] = wave;
            }
            "rainbow" => {
                color = node(
                    10,
                    "Modify.Color.Hue.Rotate",
                    json!({"Value":0.}),
                    vec![color],
                );
                color["drivers"]["Value"] = wave;
            }
            "solid" => {}
            _ => return Err("Unsupported light effect".into()),
        }
        let mut root = node(
            1,
            "Modify.Color.Dim",
            json!({"Value":self.level}),
            vec![color],
        );
        if let Some(driver) = driver {
            root["drivers"]["Value"] = driver
        }
        Ok(json!({"name":format!("Stagehand · {}",self.effect),"root":root}))
    }
}

pub(super) fn effect(d: &mut Doc, v: &Value, new_lamps: &[String]) -> Result<(), String> {
    if v["op"] == "removeSources" {
        return spatial::remove(d, v);
    }
    let ids: Vec<String> = match v["ids"].as_str() {
        Some("all") => d
            .project
            .fixtures
            .iter()
            .filter(|f| !f.pixel_positions.is_empty())
            .map(|f| f.id.clone())
            .collect(),
        Some("new") => new_lamps.to_vec(),
        _ => serde_json::from_value(v["ids"].clone()).map_err(|e| e.to_string())?,
    };
    if ids.is_empty() || ids.len() > d.project.fixtures.len() {
        return Err("Choose lamps".into());
    }
    if v["op"] == "block" {
        return blocks::apply(d, v, &ids);
    }
    if matches!(
        v["op"].as_str(),
        Some("removeCue" | "updateCue" | "copyStack")
    ) {
        return managed::edit(d, v, &ids);
    }
    let mut source = None;
    let mut updating = false;
    let mut cue = None;
    if v["op"] == "spatial" {
        let (key, reused) = spatial::source(d, v, &ids)?;
        updating = reused;
        source = Some(key)
    } else {
        cue = Some(serde_json::from_value::<Cue>(v["cue"].clone()).map_err(|e| e.to_string())?)
    }
    for (i, key) in ids.iter().enumerate() {
        if ids[..i].contains(key)
            || !d
                .project
                .fixtures
                .iter()
                .any(|f| f.id == *key && !f.pixel_positions.is_empty())
        {
            return Err("Invalid lamp selection".into());
        }
        if updating
            && d.project.content.get(key).is_some_and(|ls| {
                ls.iter()
                    .flatten()
                    .any(|s| spatial::receives(&s.root, source.as_ref().unwrap()))
            })
        {
            continue;
        }
        let phase = cue
            .as_ref()
            .map(|c| -(i as f64) * c.spread / ids.len() as f64)
            .unwrap_or_default();
        let raw = if let Some(c) = &cue {
            c.stack(phase)?
        } else {
            json!({"name":"Spatial receiver","root":{"id":1,"behavior":"Light.Receiver","properties":{"Fixture":source,"Channel":source,"Gain":1.}}})
        };
        let mut stack: Stack = serde_json::from_value(raw).map_err(|e| e.to_string())?;
        let name = v["name"].as_str().filter(|_| cue.is_some());
        if let Some(name) = name {
            stack.name = name.to_owned();
        }
        let layers = d.project.content.entry(key.clone()).or_default();
        if layers.is_empty() {
            layers.push(None)
        }
        let root;
        if (updating || v["additive"] == true)
            && let Some(base) = &mut layers[0]
        {
            let max = base.root.max_id();
            max.checked_add(32).ok_or("No free block IDs")?;
            let mut next = max + 1;
            stack.root.reidentify(&mut next);
            root = stack.root.id;
            let sum = serde_json::from_value(json!({"id":next,"behavior":"Combine.Add"}))
                .map_err(|e| e.to_string())?;
            let old = std::mem::replace(&mut base.root, sum);
            base.root.children = vec![old, stack.root];
        } else {
            root = stack.root.id;
            layers[0] = Some(stack);
            managed::clear(d, key);
        }
        if let (Some(name), Some(cue)) = (name, &cue) {
            managed::register(d, key, name, root, phase, cue)?;
        }
    }
    if updating {
        return Ok(());
    }
    let focus = if ids.contains(&d.fixture) {
        d.fixture.clone()
    } else {
        ids[0].clone()
    };
    d.switch(focus, 0);
    Ok(())
}
