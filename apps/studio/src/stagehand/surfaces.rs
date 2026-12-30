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

fn expose_selected(base: &Doc, numeric_only: bool) -> Result<(Doc, usize), String> {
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
        if !crate::select_block::active(node, &key)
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
    let (exposed, count) = expose_selected(base, true)?;
    let (doc, title) = append_controls(&exposed)?;
    Ok((doc, format!("Expose {count} · {title}")))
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
            || !scope.lighting
            || (scope.selected_only && !scope.fixtures.contains(&base.fixture))
        {
            return Err("Review the active preview and Lighting access first.".into());
        }
        let (doc, count) = expose_selected(base, false)?;
        let unit = if count == 1 { "control" } else { "controls" };
        self.stagehand_control_draft(doc, format!("Expose {count} {unit} on the selected block"))
    }

    pub(super) fn generate_controls(&mut self) -> Result<(), String> {
        let base = self.stagehand.draft.as_ref().map_or(&self.doc, |d| &d.doc);
        let (doc, title) = generate(base)?;
        self.stagehand_control_draft(doc, title)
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
