//! Deliberately small offline vocabulary. Unknown requests never trigger a
//! network call or a destructive fallback.
use super::*;

pub(super) fn plan(prompt: &str, doc: &Doc, scope: &Scope) -> Result<Plan, String> {
    let lower = prompt.to_lowercase();
    let words = lower
        .split(|c: char| !c.is_alphanumeric() && c != '#')
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>();
    let has = |keys: &[&str]| keys.iter().any(|k| words.contains(k));
    let color = words
        .iter()
        .find(|s| {
            s.len() == 7 && s.starts_with('#') && s[1..].bytes().all(|b| b.is_ascii_hexdigit())
        })
        .copied()
        .or_else(|| {
            [
                ("red", "#ff303b"),
                ("amber", "#ff9b28"),
                ("warm", "#ffae69"),
                ("orange", "#ff8127"),
                ("gold", "#ffbd31"),
                ("yellow", "#ffe448"),
                ("green", "#34ff78"),
                ("mint", "#66ffbc"),
                ("cyan", "#20eeff"),
                ("teal", "#19d3c2"),
                ("blue", "#366cff"),
                ("violet", "#8b56ff"),
                ("purple", "#a550ff"),
                ("pink", "#ff65ae"),
                ("magenta", "#ff249e"),
                ("white", "#ffffff"),
            ]
            .into_iter()
            .find(|(name, _)| words.contains(name))
            .map(|(_, value)| value)
        });
    let ids = if has(&["selected", "selection", "this"]) {
        json!("selected")
    } else {
        json!("all")
    };
    let unsupported = "Local recipes support solid colors, pulses, chases, expanding spheres, adding lights and speed changes. Choose AI for more detailed edits.";
    if prompt.ends_with('?')
        || has(&[
            "not", "never", "avoid", "except", "delete", "remove", "without", "don't", "replace",
            "only", "and", "then", "if",
        ])
    {
        return Err(unsupported.into());
    }
    let act = if has(&["add", "create", "place"])
        && has(&[
            "column",
            "door",
            "dome",
            "panel",
            "box",
            "spotlight",
            "light",
        ]) {
        if has(&["spotlight", "light"]) {
            json!({"op":"addLight","position":[0,3,0]})
        } else if !scope.builder {
            return Err(BUILDER_REQUIRED.into());
        } else {
            let kind = words
                .iter()
                .find(|w| matches!(**w, "column" | "door" | "dome" | "panel" | "box"))
                .unwrap();
            json!({"op":"place","kind":kind,"position":[0,0,0]})
        }
    } else if has(&[
        "expand",
        "expanding",
        "sphere",
        "outward",
        "outwards",
        "ripple",
    ]) {
        json!({"op":"spatial","ids":ids,"source":"new","name":"Expanding sphere","color":color.unwrap_or("#61d9ff"),"radiusFrom":0.1,"radius":10.0,"duration":6.0,"falloff":1.0,"intensity":0.95,"points":[[0,2,0],[0,2,0],[0,2,0],[0,2,0]],"ping":false})
    } else if has(&["slower", "faster"]) {
        let speed = if has(&["slower"]) { 1.5 } else { 2. / 3. };
        let selected = scope.targets(doc);
        let mut cues = managed::cues(doc);
        let paths = spatial::paths(doc);
        if paths.len() + cues.len() > 1 {
            return Err("More than one effect. Choose AI and name the effect to refine.".into());
        }
        if let Some(mut v) = cues.pop() {
            v["op"] = json!("updateCue");
            v["cue"]["period"] =
                json!((v["cue"]["period"].as_f64().unwrap_or(3.) * speed).clamp(0.5, 120.));
            v["ids"]
                .as_array_mut()
                .unwrap()
                .retain(|id| selected.iter().any(|k| id == k));
            v
        } else if let Some(path) = paths.first() {
            let c = &path["curve"];
            let e = &path["emitter"];
            json!({"op":"spatial","name":path["name"],"source":path["id"],"ids":path["ids"],"color":e["Color"],"radius":e["Range"],"radiusFrom":path["range"][0],"intensity":e["Intensity"],"falloff":e["Falloff"],"duration":(c["Duration"].as_f64().unwrap_or(6.)*speed).clamp(0.5,600.),"ping":c["Ping Pong"],"points":[c["P0"],c["P1"],c["P2"],c["P3"]]})
        } else {
            return Err(
                "Add an animated effect first or use AI to edit existing driver blocks.".into(),
            );
        }
    } else if let Some(kind) = ["pulse", "chase", "shimmer", "rainbow", "fade", "solid"]
        .into_iter()
        .find(|s| words.contains(s) || (*s == "pulse" && has(&["breathe", "breathing", "pulsing"])))
    {
        let title = format!("Stagehand {kind}");
        let prior = managed::cues(doc).iter().any(|c| c["name"] == title);
        json!({"op":if prior{"updateCue"}else{"cue"},"name":title,"ids":ids,"additive":true,
   "cue":{"effect":kind,"period":3.,"color":color.unwrap_or("#ff9841"),"second":"#5c51fc","level":0.85,"minimum":0.04,"spread":if kind=="chase"{1.}else{0.}}})
    } else if let Some(color) = color {
        json!({"op":if has(&["base"]) { "color" } else { "tint" },"ids":ids,"color":color})
    } else {
        return Err(unsupported.into());
    };
    let description = match act["op"].as_str() {
        Some("place") => "Place one module at the origin.",
        Some("addLight") => "Add one unpatched spotlight.",
        Some("tint") => {
            "Recolor layer one after mixing. Preserve the original stack, animated brightness and dimming."
        }
        Some("color") => {
            "Change the base color on layer one. Existing drivers and other layers stay intact."
        }
        Some("spatial") => "Use one virtual emitter with a growing radius and linked receivers.",
        Some("updateCue") => "Refine the existing animation.",
        _ => "Mix a new effect into layer one and keep the existing stack.",
    };
    Ok(Plan {
        actions: vec![act],
        reply: description.into(),
    })
}
