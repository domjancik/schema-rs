//! Deliberately small offline vocabulary. Unknown requests never trigger a
//! network call or a destructive fallback.
use super::*;

fn pair(target: Value, color: Option<&str>, mut actions: Vec<Value>) -> Plan {
    for side in ["left", "right"] {
        actions
            .push(json!({"op":"addLight","topOf":target,"topSide":side,"follow":true,"as":side}));
    }
    if let Some(color) = color {
        actions.push(json!({"op":"tint","ids":[{"ref":"left"},{"ref":"right"}],"color":color}));
    }
    Plan {
        reply: if actions[0]["op"] == "place" {
            format!(
                "Place a {} with two unpatched spotlights that follow it.",
                actions[0]["kind"].as_str().unwrap_or("module")
            )
        } else {
            "Place two unpatched spotlights across the top. Both follow the selected module.".into()
        },
        actions,
    }
}

pub(super) fn plan(
    prompt: &str,
    doc: &Doc,
    scope: &Scope,
    recent: Option<&history::Effect>,
) -> Result<Plan, String> {
    let lower = prompt.trim().to_lowercase();
    let unsupported = "Local recipes need one clear request. Try “Make these lights blue” or “Amber pulse”. Choose AI for more detailed edits.";
    if lower.contains('?') {
        return Err(unsupported.into());
    }
    if matches!(
        lower.trim_end_matches('.'),
        "group selection" | "group the selection" | "group selected lights"
    ) {
        if lower.trim_end_matches('.').ends_with("lights") && scope.object.is_some() {
            return Err("Select the lights to group first.".into());
        }
        let name = crate::hierarchy::next_group_name(doc);
        let mut actions = vec![json!({"op":"place","kind":"group","name":name,"as":"rig"})];
        for id in scope.object.iter().chain(&scope.fixtures) {
            actions.push(json!({"op":"parent","id":id,"parent":{"ref":"rig"}}));
        }
        if actions.len() == 1 {
            return Err("Select a light or scene object first.".into());
        }
        return Ok(Plan {
            reply: format!("Create {name} and keep the selection in place inside it."),
            actions,
        });
    }
    if matches!(
        lower.as_str(),
        "add a group" | "add group" | "create a group"
    ) {
        let name = crate::hierarchy::next_group_name(doc);
        return Ok(Plan {
            reply: format!(
                "Create {name}. To include the selection, send “Parent to {name}” before applying."
            ),
            actions: vec![json!({"op":"place","kind":"group","name":name})],
        });
    }
    if lower == "clear parent" || lower.starts_with("parent to ") {
        let parent = if let Some(name) = lower.strip_prefix("parent to ") {
            let groups = &doc.project.scene.nodes;
            let mut matches = groups.iter().filter(|(id, n)| {
                n.kind == "group"
                    && n.fixture.is_none()
                    && (id.to_lowercase() == name.trim() || n.name.to_lowercase() == name.trim())
            });
            let (id, _) = matches
                .next()
                .ok_or("Use the name or ID of an existing group.")?;
            if matches.next().is_some() {
                return Err("More than one group matches. Use a unique group ID.".into());
            }
            Some(id)
        } else {
            None
        };
        let actions = scope
            .object
            .iter()
            .chain(&scope.fixtures)
            .map(|id| json!({"op":"parent","id":id,"parent":parent}))
            .collect();
        return Ok(Plan {
            reply: "Change the selection’s parent and keep its world position and orientation."
                .into(),
            actions,
        });
    }
    if let Some(request) = lower.strip_prefix("selected block ") {
        return selected_block(request, doc);
    }
    let words = lower
        .split(|c: char| !c.is_alphanumeric() && c != '#')
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>();
    let has = |keys: &[&str]| keys.iter().any(|k| words.contains(k));
    if let ["light", "on", "top"] | ["parent", "light", "on", "top"] = words.as_slice() {
        if !scope.builder {
            return Err(BUILDER_REQUIRED.into());
        }
        let id = scope
            .object
            .as_ref()
            .ok_or("Select a module in Builder first.")?;
        let follow = words[0] == "parent";
        return Ok(Plan {
            actions: vec![json!({"op":"addLight","topOf":id,"follow":follow})],
            reply: if follow {
                "Place an unpatched spotlight on top and parent it to the module."
            } else {
                "Place an independent unpatched spotlight on top."
            }
            .into(),
        });
    }
    if let ["selected", "finish", key]
    | ["set", "selected", "finish", "to", key]
    | ["make", "selection", key] = words.as_slice()
        && (words[0] != "make"
            || crate::builder::finish::FINISHES
                .iter()
                .any(|f| f.key == *key))
    {
        if !scope.builder {
            return Err(BUILDER_REQUIRED.into());
        }
        let id = scope
            .object
            .as_ref()
            .ok_or("Select a module in Builder first.")?;
        let finish = crate::builder::finish::FINISHES
            .iter()
            .find(|f| f.key == *key)
            .ok_or("Try Selected finish followed by original, chalk, clay, slate or brass.")?;
        return Ok(Plan {
            actions: vec![json!({"op":"object","id":id,"finish":key})],
            reply: format!("Set the selected module’s finish to {}.", finish.label),
        });
    }
    let is_base = has(&["base"]);
    let destination = if is_base {
        words
            .iter()
            .rposition(|s| matches!(*s, "to" | "into"))
            .map(|i| &words[i + 1..])
            .unwrap_or(&words)
    } else {
        &words
    };
    let palette = [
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
    ];
    let mut colors = destination.iter().filter_map(|&word| {
        if crate::base_colors::rgb(word) {
            Some(word)
        } else {
            palette
                .iter()
                .find(|(name, _)| *name == word)
                .map(|(_, value)| *value)
        }
    });
    let color = colors.next();
    if colors.next().is_some() {
        return Err("Specify one destination color.".into());
    }
    if !prompt.ends_with('?')
        && let ["put" | "place" | "add", "two" | "2", rest @ ..] = words.as_slice()
        && has(&["lights", "spotlights"])
    {
        if !scope.builder {
            return Err(BUILDER_REQUIRED.into());
        }
        let rest = if color.is_some() { &rest[1..] } else { rest };
        let [
            "lights" | "spotlights",
            "over" | "on" | "above",
            target @ ..,
        ] = rest
        else {
            return Err(unsupported.into());
        };
        let id = scope
            .object
            .as_ref()
            .ok_or("Select a module in Builder first.")?;
        let node = doc
            .project
            .scene
            .nodes
            .get(id)
            .ok_or("Select a visible module first.")?;
        match target {
            ["top"] | ["it"] | ["this"] | ["this" | "selected", "module"] => {}
            ["this" | "selected", kind] | ["the", "selected", kind] if *kind == node.kind => {}
            _ => return Err("Check the selected module or try “Put two lights on top”.".into()),
        }
        return Ok(pair(json!(id), color, vec![]));
    }
    if !prompt.ends_with('?')
        && has(&["door", "column", "box", "panel", "dome"])
        && has(&["light", "spotlight", "lights", "spotlights"])
    {
        if !scope.builder {
            return Err(BUILDER_REQUIRED.into());
        }
        let rest = match words.as_slice() {
            ["add" | "place" | "create", "a", rest @ ..]
            | ["add" | "place" | "create", rest @ ..] => rest,
            _ => return Err(unsupported.into()),
        };
        let [
            kind @ ("door" | "column" | "box" | "panel" | "dome"),
            "with",
            lamp @ ..,
        ] = rest
        else {
            return Err(unsupported.into());
        };
        let lamp = lamp.strip_prefix(&["a"]).unwrap_or(lamp);
        let lamp = lamp.strip_suffix(&["on", "top"]).unwrap_or(lamp);
        if matches!(lamp, ["two" | "2", "lights" | "spotlights"])
            || (matches!(lamp, ["two" | "2", _, "lights" | "spotlights"]) && color.is_some())
        {
            return Ok(pair(
                json!({"ref":"base"}),
                color,
                vec![json!({"op":"place","kind":kind,"as":"base"})],
            ));
        }
        if !matches!(lamp, ["light" | "spotlight"])
            && !(matches!(lamp, [_, "light" | "spotlight"]) && color.is_some())
        {
            return Err(unsupported.into());
        }
        let mut actions = vec![
            json!({"op":"place","kind":kind,"as":"base"}),
            json!({"op":"addLight","topOf":{"ref":"base"},"follow":true,"as":"spot"}),
        ];
        if let Some(color) = color {
            actions.push(json!({"op":"tint","ids":[{"ref":"spot"}],"color":color}));
        }
        return Ok(Plan {
            actions,
            reply: format!(
                "Place a {kind} with an unpatched spotlight on top. The light follows the {kind}."
            ),
        });
    }
    // A color word alone must never turn an unrecognized target or negation
    // into a whole-rig edit. Keep the local vocabulary deliberately bounded.
    let narrowed = has(&["selected", "selection", "this", "these", "those"]);
    let selected = scope.selected_only || narrowed;
    if has(&["trigger"])
        && has(&["hold"])
        && has(&["attack"])
        && has(&["decay"])
        && words.iter().all(|w| {
            matches!(
                *w,
                "add"
                    | "create"
                    | "an"
                    | "animation"
                    | "from"
                    | "black"
                    | "using"
                    | "a"
                    | "trigger"
                    | "with"
                    | "hold"
                    | "and"
                    | "attack"
                    | "decay"
                    | "on"
                    | "all"
                    | "lights"
                    | "these"
                    | "this"
                    | "those"
                    | "selected"
                    | "selection"
                    | "the"
                    | "to"
                    | "fixtures"
                    | "for"
            )
        })
    {
        return trigger_envelope(doc, scope, selected);
    }
    let ids = if selected {
        json!("selected")
    } else {
        json!("all")
    };
    let placement = matches!(
        words.as_slice(),
        ["add" | "place" | "create", _] | ["add" | "place" | "create", "a", _]
    ) && has(&[
        "door",
        "column",
        "dome",
        "panel",
        "box",
        "spotlight",
        "light",
    ]);
    if !placement {
        if (has(&["it"]) && !has(&["slower", "faster"]))
            || (has(&["create", "add"]) && has(&["light", "spotlight"]))
            || (has(&["slower", "faster"]) && color.is_some())
        {
            return Err(unsupported.into());
        }
        for (i, &word) in words.iter().enumerate() {
            let known = match word {
                "only" | "just" => narrowed,
                "light" | "fixture" | "spotlight" => narrowed || scope.selected_only,
                "lights" | "fixtures" | "spotlights" | "all" | "selected" | "selection"
                | "this" | "these" | "those" | "make" | "change" | "set" | "tint" | "wash"
                | "in" | "the" | "to" | "into" | "on" | "for" | "a" | "an" | "with" | "color"
                | "colour" | "please" | "my" | "of" | "base" => true,
                "layer" | "black" => is_base,
                "1" | "2" | "3" => is_base && i > 0 && words[i - 1] == "layer",
                "create" | "add" | "expand" | "expanding" | "growing" | "sphere" | "outward"
                | "outwards" | "ripple" | "slower" | "faster" | "it" | "pulse" | "chase"
                | "shimmer" | "rainbow" | "fade" | "solid" | "breathe" | "breathing"
                | "pulsing" => !is_base,
                _ => crate::base_colors::rgb(word) || palette.iter().any(|(name, _)| *name == word),
            };
            if !known {
                return Err(unsupported.into());
            }
        }
    }
    let act = if is_base {
        let color = color.ok_or("Choose a destination color for the base.")?;
        let mut op = json!({"op":"color","ids":ids,"color":color});
        if let Some(i) = words.iter().position(|s| matches!(*s, "to" | "into")) {
            let sources = words[..i]
                .iter()
                .filter_map(|w| match *w {
                    "red" => Some("#ff0000"),
                    "green" => Some("#00ff00"),
                    "blue" => Some("#0000ff"),
                    "white" => Some("#ffffff"),
                    "black" => Some("#000000"),
                    "yellow" => Some("#ffff00"),
                    "cyan" => Some("#00ffff"),
                    "magenta" => Some("#ff00ff"),
                    hex if crate::base_colors::rgb(hex) => Some(hex),
                    name => palette
                        .iter()
                        .find(|(key, _)| *key == name)
                        .map(|(_, value)| *value),
                })
                .collect::<Vec<_>>();
            match sources.as_slice() {
                [hex] => op["from"] = json!(hex),
                [] => {}
                _ => return Err("Specify one existing base color or choose a block.".into()),
            }
        }
        if let Some(i) = words.iter().position(|s| *s == "layer") {
            let layer = words
                .get(i + 1)
                .and_then(|n| n.parse::<usize>().ok())
                .ok_or("Choose layer 1, 2 or 3")?;
            op["layer"] = json!(layer);
        }
        op
    } else if placement {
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
        let mut cues = managed::cues(doc);
        let mut paths = spatial::paths(doc);
        if let Some(effect) = recent
            && matches!(
                lower.trim_end_matches('.'),
                "slower" | "faster" | "make it slower" | "make it faster"
            )
        {
            effect.resolve(&mut cues, &mut paths)?;
        }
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
                .retain(|id| !selected || id.as_str().is_some_and(|k| scope.fixtures.contains(k)));
            v
        } else if let Some(path) = paths.first() {
            if selected {
                return Err("Changing a shared emitter’s speed requires Entire scene. Try “Slower” with Entire scene enabled.".into());
            }
            let c = &path["curve"];
            let e = &path["emitter"];
            // A mapped endpoint is editable independently of the constant
            // fallback. A tempo refinement must keep the current endpoint.
            let radius = path["range"].get(1).unwrap_or(&e["Range"]);
            json!({"op":"spatial","name":path["name"],"source":path["id"],"ids":path["ids"],"color":e["Color"],"radius":radius,"radiusFrom":path["range"][0],"intensity":e["Intensity"],"falloff":e["Falloff"],"duration":(c["Duration"].as_f64().unwrap_or(6.)*speed).clamp(0.5,600.),"ping":c["Ping Pong"],"points":[c["P0"],c["P1"],c["P2"],c["P3"]]})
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
        json!({"op":"tint","ids":ids,"color":color})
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
            "Change one existing base color per light. Keep drivers and other layers intact."
        }
        Some("spatial") => "Use one virtual emitter with a growing radius and linked receivers.",
        Some("updateCue") => "Refine the existing animation.",
        _ => "Mix a new effect into layer one and keep the existing stack.",
    };
    Ok(Plan {
        actions: vec![act],
        reply: if selected && !placement {
            format!("Selected lights only. {description}")
        } else {
            description.into()
        },
    })
}

// This explicit prefix never falls through to a whole-rig recipe. A block
// selection belongs to one fixture even if the fixture group is wider.
fn selected_block(request: &str, doc: &Doc) -> Result<Plan, String> {
    let owner = doc.node().ok_or("Select a block in the stack first")?;
    let fields = request.split_whitespace().collect::<Vec<_>>();
    let number = |text: &str| -> Result<f64, String> {
        let (value, scale) = text.strip_suffix('%').map_or((text, 1.), |v| (v, 0.01));
        value
            .parse::<f64>()
            .ok()
            .filter(|n| n.is_finite())
            .map(|n| n * scale)
            .ok_or_else(|| "Use numeric endpoints or percentages".into())
    };
    let (name,mut action,description)=match fields.as_slice(){
        ["animate",property,from,"to",to,"over",seconds]=>{
            let period=seconds.strip_suffix('s').unwrap_or(seconds).parse::<f64>()
                .map_err(|_|"Use seconds for the cycle duration")?;
            (*property,json!({"action":"animate","wave":"sine","period":period,"range":[number(from)?,number(to)?]}),"Add a repeating sine wave")
        }
        ["range",property,from,"to",to]=>(*property,json!({"action":"range","range":[number(from)?,number(to)?]}),"Adjust the existing driver range"),
        ["detach",property,"driver"]=>(*property,json!({"action":"detach"}),"Remove the complete driver tree and restore the static fallback"),
        _=>return Err("Try “Selected block range Value 20% to 80%” or “Selected block animate Value 20% to 80% over 4s”".into())
    };
    let key = owner
        .properties
        .keys()
        .find(|k| k.eq_ignore_ascii_case(name))
        .ok_or("Choose an existing numeric property on the selected block")?;
    action["op"] = json!("block");
    action["ids"] = json!([doc.fixture]);
    action["node"] = json!(owner.id);
    action["behavior"] = json!(owner.behavior);
    action["property"] = json!(key);
    action["layer"] = json!(doc.layer + 1);
    if let Some(driver) = owner.drivers.get(key) {
        action["driver"] = json!(driver.id);
        action["driverBehavior"] = json!(driver.behavior);
    }
    Ok(Plan {
        actions: vec![action],
        reply: format!(
            "{description} for {key} on {} in {}.",
            owner.behavior, doc.fixture
        ),
    })
}

fn trigger_envelope(doc: &Doc, scope: &Scope, selected: bool) -> Result<Plan, String> {
    let targets = scope.targets(doc);
    let mut actions = vec![];
    for id in targets
        .iter()
        .filter(|id| !selected || scope.fixtures.contains(*id))
    {
        let stack = doc
            .project
            .content
            .get(id)
            .and_then(|layers| layers.first())
            .and_then(Option::as_ref);
        let mut tree = json!({"behavior":"Modify.Color.Dim","drivers":{"Value":{
            "behavior":"Modify.Value.AttackDecay","properties":{"Attack":0.12,"Decay":0.46},"inputs":[{
                "behavior":"Modify.Value.Hold","properties":{"Time":0.32},"inputs":[{
                    "behavior":"Create.Value.Trigger","properties":{"Interval":2.8,"Randomness":0.35}
                }]
            }]
        }}});
        let action = if let Some(s) = stack {
            json!({"op":"block","ids":[id],"layer":1,"node":s.root.id,"behavior":s.root.behavior,"action":"wrapTree","tree":tree})
        } else {
            tree["inputs"] = json!([{"behavior":"Create.Color","properties":{"Color":"#ffae69"}}]);
            json!({"op":"block","ids":[id],"layer":1,"action":"createTree","tree":tree})
        };
        actions.push(action);
    }
    if actions.is_empty() {
        return Err("Select at least one physical light.".into());
    }
    Ok(Plan {
        reply: format!(
            "Use Trigger, Hold and Attack/Decay on {} {}. Fade layer one from black. Empty layers start warm. Other layers stay intact.",
            actions.len(),
            if actions.len() == 1 {
                "light"
            } else {
                "lights"
            }
        ),
        actions,
    })
}
