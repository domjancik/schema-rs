//! Build a disposable surface proposal without invoking live editor actions.
use super::*;
use crate::instruments::typed;
use schema_rs::{parameters::catalogue, surface, surface_tabs};

fn append_controls(base: &Doc) -> Result<(Doc, String), String> {
    let mut pages = surface_tabs::load(base.source.as_deref())?;
    let mut page = surface::parse(surface::EXAMPLE)?;
    let template = page.root.find(4).ok_or("Missing slider")?.clone();
    page.root.children.clear();
    for d in catalogue(&base.project).iter().filter(|d| {
        d.fixture == base.fixture && d.layer == base.layer && d.writable && typed::numeric(d)
    }) {
        let mut slider = template.clone();
        let target = json!(d.reference);
        let read = slider
            .drivers
            .get_mut("Level")
            .ok_or("Missing slider read")?;
        read.properties.insert("Target".into(), target.clone());
        slider.properties.insert("Target".into(), target);
        page.root.children.push(slider);
    }
    let count = page.root.children.len();
    if count == 0 {
        return Err("Expose a writable number in this stack first".into());
    }
    if let Some(existing) = surface::load(base.source.as_deref())? {
        page.enabled = existing.enabled;
        let max_id = existing.root.max_id();
        max_id
            .checked_add(2 * count as u64 + 3)
            .ok_or("No surface IDs available")?;
        let mut next = max_id + 1;
        page.root.reidentify(&mut next);
    } else {
        let mut next = 1;
        page.root.reidentify(&mut next);
    }
    let name = format!("Stack {} controls", base.layer + 1);
    page.name = name.clone();
    let mut suffix = 2;
    while pages
        .iter()
        .any(|p| p.name.eq_ignore_ascii_case(&page.name))
    {
        page.name = format!("{name} {suffix}");
        suffix += 1;
    }
    let unit = if count == 1 { "slider" } else { "sliders" };
    let title = format!("Add {} · {count} {unit}", page.name);
    pages.push(page);
    let mut doc = base.clone();
    doc.project.authoring = Some(surface_tabs::store(
        base.authored()?.authoring.as_ref(),
        pages,
    )?);
    doc.read_authoring()?;
    Ok((doc, title))
}

#[cfg(test)]
fn expose_selected(base: &Doc, numeric_only: bool) -> Result<(Doc, usize), String> {
    expose_properties(base, numeric_only, None)
}

fn expose_properties(
    base: &Doc,
    numeric_only: bool,
    property: Option<&str>,
) -> Result<(Doc, usize), String> {
    use schema_rs::{
        parameters::{ParameterEdit, ParameterRef, stack_catalogue, suggest_definition},
        runtime::EngineSession,
    };
    if base.fixture == crate::DIR {
        return Err("Select a lighting block first.".into());
    }
    let stack = base.stack().ok_or("Select an active stack.")?;
    let node = base.node().ok_or("Select a current block first.")?;
    let existing = stack_catalogue(&base.fixture, base.layer, stack);
    let instance = match stack
        .root
        .instrument
        .as_ref()
        .and_then(|i| i.parameters.first())
    {
        Some(e) => e.reference.instance.clone(),
        None => crate::storage::new_id()?,
    };
    // Ask the engine to classify each suggested definition. Avoid guessing the
    // difference between integer, enum and floating-point properties from JSON.
    let mut host = EngineSession::new(base.project.clone())?;
    let mut edits = Vec::new();
    let mut revision = 0;
    for (key, _) in crate::select_block::parameters(node) {
        if property.is_some_and(|p| p != key)
            || !crate::select_block::active(node, &key)
            || node.drivers.contains_key(&key)
            || node
                .drivers
                .keys()
                .any(|k| k.starts_with(&format!("{key}.")))
            || existing
                .iter()
                .any(|d| d.node == Some(node.id) && d.key == key)
        {
            continue;
        }
        let Some(definition) = suggest_definition(node, &key) else {
            continue;
        };
        let reference = ParameterRef {
            instance: instance.clone(),
            parameter: crate::storage::new_id()?,
        };
        let edit = ParameterEdit::Expose {
            reference: reference.clone(),
            fixture: base.fixture.clone(),
            layer: base.layer,
            owner: stack.root.id,
            node: node.id,
            definition,
        };
        revision = host.edit_parameter(edit.clone(), revision)?;
        edits.push((reference, edit));
    }
    let mut project = host.publication().project;
    let added = catalogue(&project);
    let total = edits.len();
    edits.retain(|(reference, _)| {
        added.iter().any(|d| {
            d.reference == *reference
                && d.node == Some(node.id)
                && d.fixture == base.fixture
                && d.layer == base.layer
                && d.writable
                && (typed::numeric(d)
                    || (!numeric_only && matches!(d.kind.as_str(), "bool" | "enum" | "color")))
        })
    });
    let count = edits.len();
    if count == 0 {
        return Err(if numeric_only {
            "Select a block with an available numeric property to build sliders."
        } else {
            "No new writable controls on this block. For driven values, select the driver."
        }
        .into());
    }
    // Replay only supported edits, so even materialized defaults from rejected
    // controls never leak into the proposal.
    if count != total {
        let mut accepted = EngineSession::new(base.project.clone())?;
        let mut rev = 0;
        for (_, edit) in edits {
            rev = accepted.edit_parameter(edit, rev)?;
        }
        project = accepted.publication().project;
    }
    let mut doc = base.clone();
    doc.project = project;
    Ok((doc, count))
}

fn generate(base: &Doc) -> Result<(Doc, String), String> {
    let stack = base.stack().ok_or("Select a lighting stack first.")?;
    if !schema_rs::parameters::stack_catalogue(&base.fixture, base.layer, stack).is_empty() {
        return append_controls(base);
    }
    let (exposed, count) = expose_properties(base, true, None)?;
    let (doc, title) = append_controls(&exposed)?;
    Ok((doc, format!("Expose {count} · {title}")))
}

/// Resolve an explicit command target in the disposable document. Never fall
/// back to whatever happens to be selected if a requested target is missing.
pub(super) fn run_command(base: &Doc, action: &Value) -> Result<(Doc, String), String> {
    let mut doc = base.clone();
    let cmd = action["command"].as_str().ok_or("Missing command")?;
    doc.fixture = action["id"]
        .as_str()
        .filter(|id| *id != crate::DIR)
        .ok_or("Choose a fixture")?
        .to_owned();
    doc.layer = action["layer"]
        .as_u64()
        .and_then(|v| v.checked_sub(1))
        .and_then(|v| usize::try_from(v).ok())
        .ok_or("Choose a layer starting at 1")?;
    let stack = doc.stack().ok_or("No such stack")?;
    let implicit = cmd == "surface.generate" && action.get("node").is_none();
    let target = if implicit {
        stack.root.id
    } else {
        action["node"].as_u64().ok_or("Choose a block")?
    };
    if stack.root.find(target).is_none() {
        return Err("No such block in this stack".into());
    }
    doc.navigate(target);
    let node = doc.node().ok_or("No such block in this stack")?;
    let property = action
        .get("property")
        .map(|v| v.as_str().ok_or("Choose a property"))
        .transpose()?;
    if let Some(key) = property
        && !crate::select_block::parameters(node)
            .into_iter()
            .any(|(k, _)| k == key)
    {
        return Err("Unknown block property".into());
    }
    match cmd {
        "parameter.show" => Ok((doc, "Show block parameters".into())),
        "parameter.expose" => {
            let (doc, count) = expose_properties(&doc, false, property)?;
            Ok((
                doc,
                format!(
                    "Expose {} on the selected block",
                    control_preview::count(count)
                ),
            ))
        }
        "surface.generate" if implicit => append_controls(&doc),
        "surface.generate" => generate(&doc),
        _ => Err("Unknown control command".into()),
    }
}

pub(super) fn local_command(base: &Doc, command: &str) -> Value {
    json!({"op":"studio","command":command,"id":base.fixture,"layer":base.layer + 1,"node":base.selection})
}

impl Studio {
    pub(super) fn expose_controls(&mut self) -> Result<(), String> {
        self.stagehand_check()?;
        self.stagehand_validate_context()?;
        let scope = Scope::from_studio(self);
        let base = self.stagehand.draft.as_ref().map_or(&self.doc, |d| &d.doc);
        if self.stagehand.pending.is_some()
            || self
                .stagehand
                .draft
                .as_ref()
                .is_some_and(|d| d.awaiting || !d.visible)
            || scope.stack_access(base, &base.fixture).is_err()
        {
            return Err("Review the active preview and stack access first.".into());
        }
        let action = local_command(base, "parameter.expose");
        let (doc, title) = run_command(base, &action)?;
        self.stagehand_control_draft(doc, title)?;
        self.stagehand.control_command = Some(action);
        Ok(())
    }

    pub(super) fn generate_controls(&mut self) -> Result<(), String> {
        let base = self.stagehand.draft.as_ref().map_or(&self.doc, |d| &d.doc);
        let action = local_command(base, "surface.generate");
        let (doc, title) = run_command(base, &action)?;
        self.stagehand_control_draft(doc, title)?;
        self.stagehand.control_command = Some(action);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn demo() -> Doc {
        let mut doc = Doc::new(schema_rs::model::Project::demo());
        doc.switch("fixture-1".into(), 0);
        doc
    }

    #[test]
    fn planner_and_local_controls_target_the_same_nested_block() {
        let base = demo();
        let id = base.stack().unwrap().root.drivers["Value"].children[0].children[0].id;
        let mut action =
            json!({"id":base.fixture, "layer":1, "node":id, "command":"parameter.show"});
        let (selected, _) = run_command(&base, &action).unwrap();
        assert_eq!(selected.node().unwrap().id, id);
        assert!(!selected.route.is_empty());
        assert_eq!(selected.project, base.project);
        let local = local_command(&selected, "parameter.expose");
        action["command"] = json!("parameter.expose");
        let (a, _) = run_command(&base, &action).unwrap();
        let (b, _) = run_command(&selected, &local).unwrap();
        let keys = |d: &Doc| {
            catalogue(&d.project)
                .into_iter()
                .map(|d| (d.node, d.key))
                .collect::<Vec<_>>()
        };
        assert!(!keys(&a).is_empty());
        assert_eq!(keys(&a), keys(&b));
        action["node"] = json!(u64::MAX);
        assert!(run_command(&selected, &action).is_err());
        action["layer"] = json!(0);
        assert!(run_command(&selected, &action).is_err());
    }

    #[test]
    fn exposure_preserves_driver_and_rejects_stale_selection() {
        let mut base = demo();
        let root = &base.stack().unwrap().root;
        let owner = root.id;
        let color = root.children[0].id;
        base.selection = owner;
        if let Ok((draft, _)) = expose_selected(&base, false) {
            assert!(!catalogue(&draft.project).iter().any(|d| d.key == "Value"));
        }
        base.selection = color;
        let (draft, _) = expose_selected(&base, false).unwrap();
        let items = catalogue(&draft.project);
        assert!(
            items
                .iter()
                .any(|d| d.kind == "color" && d.node == Some(color))
        );
        assert!(expose_selected(&draft, false).is_err());
        assert!(catalogue(&base.project).is_empty());
        base.selection = u64::MAX;
        assert!(expose_selected(&base, false).is_err());
        assert!(generate(&base).is_err());
    }

    #[test]
    fn generated_surface_exposes_numeric_controls_only_on_the_disposable_copy() {
        let mut base = demo();
        let lfo = base.stack().unwrap().root.drivers["Value"].children[0].children[0].id;
        base.selection = lfo;
        let original = base.project.clone();
        let (draft, _) = generate(&base).unwrap();
        let items = catalogue(&draft.project);
        assert!(items.iter().any(|d| d.key == "Period"));
        assert!(
            items
                .iter()
                .all(|d| typed::numeric(d) && d.node == Some(lfo))
        );
        let pages = surface_tabs::load(draft.source.as_deref()).unwrap();
        assert_eq!(pages.len(), 1);
        assert_eq!(pages[0].root.children.len(), items.len());
        let (again, _) = generate(&draft).unwrap();
        assert_eq!(catalogue(&again.project), items);
        assert_eq!(base.project, original);
        assert!(
            surface_tabs::load(base.source.as_deref())
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn appends_stack_only_controls_without_changing_the_original() {
        let mut s = Studio::new();
        s.write(
            "bundle",
            json!(schema_rs::instrument_package::breathing_demo().unwrap()),
        )
        .unwrap();
        let items = catalogue(&s.doc.project);
        let first = items
            .iter()
            .find(|d| d.writable && typed::numeric(d))
            .unwrap();
        s.doc.switch(first.fixture.clone(), first.layer);
        let before = surface_tabs::load(s.doc.source.as_deref()).unwrap();
        let (draft, _) = append_controls(&s.doc).unwrap();
        let pages = surface_tabs::load(draft.source.as_deref()).unwrap();
        assert_eq!(surface_tabs::load(s.doc.source.as_deref()).unwrap(), before);
        assert_eq!(pages.len(), before.len() + 1);
        assert_eq!(&pages[..before.len()], before.as_slice());
        let sliders = &pages.last().unwrap().root.children;
        let expected: Vec<_> = items
            .iter()
            .filter(|d| {
                d.fixture == first.fixture
                    && d.layer == first.layer
                    && d.writable
                    && typed::numeric(d)
            })
            .map(|d| json!(d.reference))
            .collect();
        assert_eq!(sliders.len(), expected.len());
        for (slider, target) in sliders.iter().zip(expected) {
            assert_eq!(slider.properties["Target"], target);
            assert_eq!(slider.drivers["Level"].properties["Target"], target);
        }
        let (again, _) = append_controls(&draft).unwrap();
        let more = surface_tabs::load(again.source.as_deref()).unwrap();
        assert_eq!(&more[..pages.len()], pages.as_slice());
        assert_ne!(more.last().unwrap().name, pages.last().unwrap().name);
    }

    #[test]
    fn does_not_fall_back_to_another_stack() {
        let mut s = Studio::new();
        s.doc.fixture.clear();
        assert!(append_controls(&s.doc).is_err());
    }
}
