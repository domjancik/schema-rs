//! Structured Studio commands use the ordinary disposable document. No
//! provider-supplied string is dispatched as a menu action or slash command.
use super::*;
use history::{Change, Kind};

#[cfg(test)]
mod tests;

fn global(scope: &Scope) -> Result<(), String> {
    if scope.selected_only {
        return Err(
            "Choose Entire scene for a Look or master. For selected lights use a group control."
                .into(),
        );
    }
    scope.allow("Lighting")
}

pub(super) fn execute(d: &mut Doc, a: &Value, scope: &Scope, new: &[String]) -> Result<(), String> {
    let command = a["command"]
        .as_str()
        .filter(|c| registry::supports(c))
        .ok_or("Choose a registered Studio command.")?;
    if command.starts_with("saved.") {
        return saved_stacks::execute(d, a, scope);
    }
    let name = || {
        a["name"]
            .as_str()
            .map(str::trim)
            .filter(|s| {
                !s.is_empty() && s.chars().count() <= 60 && !s.chars().any(char::is_control)
            })
            .ok_or("Use a name of 1–60 characters.")
    };
    let level = || {
        a["value"]
            .as_f64()
            .filter(|x| (0.0..=1.).contains(x))
            .ok_or("Use brightness from 0 to 1.")
    };
    match command {
        "look.capture" | "dimming.master" => {
            global(scope)?;
            if a.get("ids").is_some() || a.get("id").is_some() {
                return Err("This command applies to the entire scene. Omit fixture IDs.".into());
            }
            if command == "look.capture" {
                let ids = d
                    .project
                    .fixtures
                    .iter()
                    .filter(|f| d.project.content.contains_key(&f.id))
                    .map(|f| f.id.clone())
                    .collect::<Vec<_>>();
                d.capture_look(name()?, &ids)?;
            } else {
                d.set_master(level()?)?;
            }
        }
        "control.group" => {
            scope.allow("Lighting")?;
            let ids = edits::ids(a, scope, d, new)?;
            d.group_brightness(name()?, &ids, level()?)?;
        }
        "surface.shared" => {
            name()?;
            *d = surfaces::share(d, a, scope)?;
        }
        "parameter.expose" | "parameter.show" | "surface.generate" => {
            scope.stack_access(d, a["id"].as_str().ok_or("Choose a fixture.")?)?;
            *d = surfaces::run_command(d, a)?.0;
        }
        _ => return Err("Unavailable Studio command.".into()),
    }
    Ok(())
}

pub(super) fn can_present(actions: &[Value]) -> bool {
    !actions.is_empty()
        && actions.iter().all(|a| {
            a["op"] == "studio"
                && matches!(
                    a["command"].as_str(),
                    Some(
                        "parameter.show"
                            | "parameter.expose"
                            | "surface.generate"
                            | "surface.shared"
                            | "dimming.master"
                            | "control.group"
                    )
                )
        })
}

// Bind only targets from the checked document. Provider-supplied IDs must
// never select a macro. Retain the last presentation of each distinct target.
pub(super) fn cards(actions: &[Value], doc: &Doc) -> Vec<Value> {
    actions
        .iter()
        .filter_map(|a| {
            if a["op"] != "studio" {
                return None;
            }
            Some(match a["command"].as_str()? {
                "dimming.master" => json!({"command":"dimming.master"}),
                "surface.shared"=>{let shared=surfaces::find_shared(doc,a)?;json!({"command":"surface.shared","name":shared.name,"shared":shared})}
                "control.group" => {
                    let name = a["name"].as_str()?.trim();
                    let c = doc.show.controls.iter().find(|c| c.name == name)?;
                    json!({"command":"control.group","macroId":c.id,"name":c.name,"members":c.links.iter().map(|l|&l.fixture).collect::<Vec<_>>()})
                }
                cmd @ ("parameter.show" | "parameter.expose" | "surface.generate") => {
                    let fixture = a["id"].as_str()?;
                    let layer = usize::try_from(a["layer"].as_u64()?.checked_sub(1)?).ok()?;
                    let stack = doc.project.content.get(fixture)?.get(layer)?.as_ref()?;
                    let node = a["node"].as_u64().unwrap_or(stack.root.id);
                    let behavior=&stack.root.find(node)?.behavior;
                    json!({"command":cmd,"id":fixture,"layer":layer+1,"node":node,"behavior":behavior,"stackWide":a.get("node").is_none()})
                }
                _ => return None,
            })
        })
        .collect()
}

pub(super) fn same_card(a: &Value, b: &Value) -> bool {
    match a["command"].as_str() {
        Some("surface.shared") => a["shared"] == b["shared"],
        Some("control.group") => a["macroId"] == b["macroId"],
        Some("dimming.master") => a["command"] == b["command"],
        _ => a["id"] == b["id"] && a["layer"] == b["layer"] && a["node"] == b["node"],
    }
}

impl Stagehand {
    pub(super) fn present_cards(&mut self, requested: Vec<Value>) {
        for mut card in requested {
            card["handle"] = json!(self.next_card);
            self.next_card += 1;
            if let Some(prev) = self.cards.iter_mut().find(|prev| same_card(prev, &card)) {
                card["pin"] = json!(prev["pin"] == true);
                card["collapse"] = json!(prev["collapse"] == true);
                *prev = card.clone();
            } else {
                self.cards.push(card.clone());
            }
            self.control_command = Some(card);
            self.parameters_open = true;
        }
    }
    pub(super) fn close_cards(&mut self) {
        self.control_command = None;
        self.cards.clear();
        self.parameters_open = false;
    }
}

impl Studio {
    pub(super) fn select_control_card(&mut self, index: usize) -> Result<(), String> {
        self.stagehand_validate_context()?;
        if self.stagehand.pending.is_some()
            || self
                .stagehand
                .draft
                .as_ref()
                .is_some_and(|d| d.awaiting || !d.visible)
        {
            return Err("Show the approved preview first.".into());
        }
        let card = self
            .stagehand
            .cards
            .get(index)
            .ok_or("Control unavailable.")?
            .clone();
        deck::binding(self.stagehand_preview_doc().unwrap_or(&self.doc), &card)?;
        if let Some(id) = card["id"].as_str() {
            let base = self.stagehand_preview_doc().unwrap_or(&self.doc);
            Scope::from_studio(self).stack_access(base, id)?;
            // Switching cards only navigates. Never replay the original command.
            let mut nav = card.clone();
            nav["command"] = json!("parameter.show");
            let (resolved, _) = surfaces::run_command(base, &nav)?;
            let target = self
                .stagehand
                .draft
                .as_mut()
                .map_or(&mut self.doc, |d| &mut d.doc);
            target.fixture = resolved.fixture;
            target.layer = resolved.layer;
            target.selection = resolved.selection;
            target.route = resolved.route;
        }
        self.stagehand.control_command = Some(card);
        self.stagehand_reveal();
        Ok(())
    }
}

/// Check the actual resulting state again at approval and Apply. A Look
/// records snapshots, so capturing it never grants editing access to emitters.
pub(super) fn audit(
    original: &Doc,
    next: &Doc,
    scope: &Scope,
    changes: &mut Vec<Change>,
) -> Result<(), String> {
    let old = &original.show;
    let new = &next.show;
    if old == new {
        return Ok(());
    }
    if !new.cues.starts_with(&old.cues) || !new.controls.starts_with(&old.controls) {
        return Err("A proposal cannot overwrite saved Looks or their controls.".into());
    }
    for (index, cue) in new.cues.iter().enumerate().skip(old.cues.len()) {
        global(scope)?;
        if !cue.all_layers()
            || cue.items.is_empty()
            || cue
                .items
                .keys()
                .any(|id| !next.project.content.contains_key(id))
        {
            return Err("A captured Look has missing targets.".into());
        }
        changes.push(Change {
            kind: Kind::Object,
            id: format!("look:{index}"),
            label: format!("Capture Look · {} · {} fixtures", cue.name, cue.items.len()),
        });
    }
    for control in new.controls.iter().skip(old.controls.len()) {
        scope.allow("Lighting")?;
        for link in &control.links {
            scope.stack_access(next, &link.fixture)?;
        }
        if next.read_group_brightness(control.id).is_none() {
            return Err("A group brightness control is no longer linked.".into());
        }
        changes.push(Change {
            kind: Kind::Object,
            id: format!("control:{}", control.id),
            label: format!(
                "Group brightness · {} · {} links",
                control.name,
                control.links.len()
            ),
        });
    }
    Ok(())
}

pub(super) fn audit_master(
    a: &Project,
    b: &Project,
    scope: &Scope,
    changes: &mut Vec<Change>,
) -> Result<(), String> {
    if a.dimming != b.dimming {
        global(scope)?;
        let mut expected = a.dimming.clone();
        expected.master = b.dimming.master;
        if expected != b.dimming {
            return Err("The dimming timeline is protected.".into());
        }
        b.dimming.validate()?;
        changes.push(Change {
            kind: Kind::Object,
            id: "dimming.master".into(),
            label: format!("Master brightness · {}%", b.dimming.master * 100.),
        });
    }
    Ok(())
}

impl Studio {
    pub(super) fn check_show_access(&self) -> Result<(), String> {
        if self.desk.locked
            || self.desk.play_requested
            || self.rig.performance["show"]["active"] == true
        {
            return Err("Unlock and release playback before editing Looks or controls.".into());
        }
        Ok(())
    }
}
