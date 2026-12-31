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
        "parameter.expose" | "parameter.show" | "surface.generate" => {
            scope.stack_access(d, a["id"].as_str().ok_or("Choose a fixture.")?)?;
            *d = surfaces::run_command(d, a)?.0;
        }
        _ => return Err("Unavailable Studio command.".into()),
    }
    Ok(())
}

pub(super) fn can_present(actions: &[Value]) -> bool {
    matches!(actions, [a] if a["op"] == "studio"
        && matches!(a["command"].as_str(),Some("parameter.show" | "dimming.master" | "control.group")))
}

pub(super) fn card(actions: &[Value], doc: &Doc) -> Option<Value> {
    let a = actions
        .iter()
        .rev()
        .find(|a| a["op"] == "studio" && a["command"] != "look.capture")?;
    let mut card = a.clone();
    if a["command"] == "control.group" {
        // Only the ID allocated by Studio can bind the card.
        let name = a["name"].as_str()?.trim();
        card["macroId"] = json!(doc.show.controls.iter().find(|c| c.name == name)?.id);
    }
    Some(card)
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
