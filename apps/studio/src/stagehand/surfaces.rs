//! Build a disposable surface proposal without invoking live editor actions.
use super::*;
use crate::instruments::typed;
use schema_rs::{parameters::catalogue, surface, surface_tabs};

fn append_controls(base: &Doc) -> Result<(Doc, String), String> {
    append_for(base, None)
}

fn targets(a: &Value) -> Result<&[Value], String> {
    a["targets"]
        .as_array()
        .filter(|ts| (1..=64).contains(&ts.len()))
        .map(Vec::as_slice)
        .ok_or_else(|| "Choose 1–64 parameters.".into())
}
fn bound(t: &Value, d: &schema_rs::parameters::Descriptor) -> bool {
    t["id"] == d.fixture
        && t["layer"] == d.layer + 1
        && d.node.is_some()
        && d.node == t["node"].as_u64()
        && t["property"] == d.key
        && inline::editable(d)
}
fn resolve_shared(doc: &Doc, a: &Value) -> Result<surface::Shared, String> {
    let items = catalogue(&doc.project);
    let mut refs = Vec::new();
    for t in targets(a)? {
        let d = items
            .iter()
            .find(|d| bound(t, d))
            .ok_or("Choose a writable parameter on each block.")?;
        refs.push(d.reference.clone());
    }
    let mut spec: surface::Shared = serde_json::from_value(
        json!({"name":a["name"].as_str().unwrap_or("").trim(),"targets":refs,"states":a["states"]}),
    )
    .map_err(|e| e.to_string())?;
    spec.resolve(&items)?;
    if spec.targets.len() == 1
        && doc
            .source
            .as_ref()
            .is_some_and(|a| a.extra.contains_key("saved_stacks"))
        && let Some((id, path, key)) =
            schema_rs::saved::linked_parameter(&doc.authored()?, &spec.targets[0])?
    {
        spec.definition = Some([id, path, key]);
    }
    Ok(spec)
}
pub(super) fn share(base: &Doc, a: &Value, scope: &Scope) -> Result<Doc, String> {
    let mut doc = base.clone();
    let existing = catalogue(&base.project);
    for t in targets(a)? {
        scope.stack_access(&doc, t["id"].as_str().ok_or("Choose a fixture.")?)?;
        t["property"].as_str().ok_or("Choose a property.")?;
        if existing.iter().any(|d| bound(t, d)) {
            continue;
        }
        let mut expose = t.clone();
        expose["command"] = json!("parameter.expose");
        doc = run_command(&doc, &expose)?.0;
    }
    let spec = resolve_shared(&doc, a)?;
    for owner in doc.definition_owners(&spec)? {
        scope.stack_access(&doc, &owner)?;
    }
    Ok(append_widgets(
        &doc,
        std::iter::once(spec.targets[0].clone()),
        spec.name.clone(),
        Some(&spec),
    )?
    .0)
}
pub(super) fn find_shared(doc: &Doc, a: &Value) -> Option<surface::Shared> {
    let spec = resolve_shared(doc, a).ok()?;
    card_shared(doc, &json!({"shared":spec}))
}
pub(super) fn card_shared(doc: &Doc, card: &Value) -> Option<surface::Shared> {
    let tabs = surface_tabs::load(doc.source.as_deref()).ok()?;
    tabs.iter()
        .flat_map(|page| page.root.children.iter())
        .filter_map(|n| surface::Shared::from_node(n).ok())
        .find(|spec| json!(spec) == card["shared"])
}

fn append_for(base: &Doc, node: Option<u64>) -> Result<(Doc, String), String> {
    let refs = catalogue(&base.project)
        .into_iter()
        .filter(|d| {
            d.fixture == base.fixture
                && d.layer == base.layer
                && inline::editable(d)
                && (node.is_none() || d.node == node)
        })
        .map(|d| d.reference);
    append_sliders(base, refs, format!("Stack {} controls", base.layer + 1))
}
pub(super) fn append_gain(
    base: &Doc,
    reference: schema_rs::parameters::ParameterRef,
    label: &str,
) -> Result<(Doc, String), String> {
    append_sliders(
        base,
        std::iter::once(reference),
        label.chars().take(60).collect(),
    )
}
fn append_sliders(
    base: &Doc,
    refs: impl Iterator<Item = schema_rs::parameters::ParameterRef>,
    name: String,
) -> Result<(Doc, String), String> {
    append_widgets(base, refs, name, None)
}
fn append_widgets(
    base: &Doc,
    refs: impl Iterator<Item = schema_rs::parameters::ParameterRef>,
    name: String,
    shared: Option<&surface::Shared>,
) -> Result<(Doc, String), String> {
    let mut pages = surface_tabs::load(base.source.as_deref())?;
    let mut page = surface::parse(surface::EXAMPLE)?;
    let template = page.root.find(4).ok_or("Missing slider")?.clone();
    page.root.children.clear();
    let items = catalogue(&base.project);
    for reference in refs {
        let mut slider = template.clone();
        let target = json!(reference);
        let read = slider
            .drivers
            .get_mut("Level")
            .ok_or("Missing slider read")?;
        read.properties.insert("Target".into(), target.clone());
        slider.properties.insert("Target".into(), target);
        let mut binding = shared.cloned();
        if binding.is_none()
            && let Some(d) = items.iter().find(|d| d.reference == reference)
        {
            let definition = if base
                .source
                .as_ref()
                .is_some_and(|a| a.extra.contains_key("saved_stacks"))
            {
                schema_rs::saved::linked_parameter(&base.authored()?, &reference)?
                    .map(|(id, path, key)| [id, path, key])
            } else {
                None
            };
            if !typed::numeric(d) || definition.is_some() {
                binding = Some(surface::Shared {
                    definition,
                    targets: vec![reference],
                    states: None,
                    name: d.label.chars().take(60).collect(),
                });
            }
        }
        if let Some(s) = binding {
            s.resolve(&items)?;
            slider.properties.insert("Shared".into(), json!(s));
            surface::Shared::from_node(&slider)?;
        }
        page.root.children.push(slider);
    }
    let count = page.root.children.len();
    if count == 0 {
        return Err("Expose a writable parameter in this stack first".into());
    }
    // Compare the generated layout and bindings independently of allocated IDs.
    // A hand-edited page with other settings is never overwritten.
    let mut template = page.root.clone();
    template.reidentify(&mut 1);
    for existing in &pages {
        let mut root = existing.root.clone();
        root.reidentify(&mut 1);
        if root == template {
            return Ok((base.clone(), format!("Show {}", existing.name)));
        }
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

    page.name = name.clone();
    let mut suffix = 2;
    while pages
        .iter()
        .any(|p| p.name.eq_ignore_ascii_case(&page.name))
    {
        page.name = format!("{name} {suffix}");
        suffix += 1;
    }
    let unit = if count == 1 { "control" } else { "controls" };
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

fn expose_properties(base: &Doc, property: Option<&str>) -> Result<(Doc, usize), String> {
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
                && inline::editable(d)
        })
    });
    let count = edits.len();
    if count == 0 {
        if existing.iter().any(|d| {
            d.node == Some(node.id)
                && property.is_none_or(|key| key == d.key)
                && inline::editable(d)
        }) {
            return Ok((base.clone(), 0));
        }
        return Err(
            "No new writable controls on this block. For driven values, select the driver.".into(),
        );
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
    let node = base.node().ok_or("Select a current block first.")?.id;
    if schema_rs::parameters::stack_catalogue(&base.fixture, base.layer, stack)
        .iter()
        .any(|d| d.node == Some(node) && inline::editable(d))
    {
        return append_for(base, Some(node));
    }
    let (exposed, count) = expose_properties(base, None)?;
    let (doc, title) = append_for(&exposed, Some(node))?;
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
            let (doc, count) = expose_properties(&doc, property)?;
            if count == 0 {
                return Ok((doc, "Show existing controls".into()));
            }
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
        self.preview_controls(action)
    }

    pub(super) fn generate_controls(&mut self) -> Result<(), String> {
        let base = self.stagehand.draft.as_ref().map_or(&self.doc, |d| &d.doc);
        let mut action = local_command(base, "surface.generate");
        // At an instrument root /generate addresses the public stack interface.
        if base.stack().is_some_and(|stack| {
            stack.root.id == base.selection
                && schema_rs::parameters::stack_catalogue(&base.fixture, base.layer, stack)
                    .iter()
                    .any(inline::editable)
        }) {
            action.as_object_mut().unwrap().remove("node");
        }
        self.preview_controls(action)
    }

    fn preview_controls(&mut self, action: Value) -> Result<(), String> {
        let base = self.stagehand.draft.as_ref().map_or(&self.doc, |d| &d.doc);
        let (doc, title) = run_command(base, &action)?;
        if doc.source != base.source || doc.project != base.project {
            self.stagehand_control_draft(doc, title)?;
        }
        self.stagehand.parameters_open = true;
        let base = self.stagehand_preview_doc().unwrap_or(&self.doc);
        let cards = studio_commands::cards(&[action], base);
        self.stagehand.present_cards(cards);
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
    fn explicit_generation_uses_the_requested_node_and_reuses_each_tab() {
        let mut doc = demo();
        let stack = schema_rs::scenic::parse(
            "name: Two dims
stack:
  Modify.Color.Dim:
    Value: 0.6
    in:
      - Modify.Color.Dim:
          Value: 0.4
          in:
            - Create.Color: {Color: '#00ff00'}
",
        )
        .unwrap();
        let ids = [stack.root.id, stack.root.children[0].id];
        doc.project.content.get_mut(&doc.fixture).unwrap()[0] = Some(stack);
        let request =
            |id| json!({"command":"surface.generate","id":"fixture-1","layer":1,"node":id});
        for id in ids {
            doc = run_command(&doc, &request(id)).unwrap().0;
        }
        let tabs = surface_tabs::load(doc.source.as_deref()).unwrap();
        assert_eq!(tabs.len(), 2);
        let controls = catalogue(&doc.project);
        for (id, tab) in ids.into_iter().zip(&tabs) {
            let target = controls
                .iter()
                .find(|d| d.node == Some(id) && d.key == "Value")
                .unwrap();
            assert_eq!(tab.root.children.len(), 1);
            assert_eq!(
                tab.root.children[0].properties["Target"],
                json!(target.reference)
            );
        }
        let again = run_command(&doc, &request(ids[0])).unwrap().0;
        assert_eq!(again.project, doc.project);
        assert_eq!(again.source, doc.source);
        let mut expose = request(ids[0]);
        expose["command"] = json!("parameter.expose");
        expose["property"] = json!("Value");
        assert_eq!(run_command(&again, &expose).unwrap().0.project, doc.project);
    }

    #[test]
    fn color_elsewhere_does_not_block_numeric_generation() {
        let mut doc = demo();
        let root = &doc.stack().unwrap().root;
        let color = root.children[0].id;
        let lfo = root.drivers["Value"].children[0].children[0].id;
        doc.navigate(color);
        let (mut exposed, _) = expose_properties(&doc, None).unwrap();
        exposed.navigate(lfo);
        let (generated, _) = generate(&exposed).unwrap();
        let controls = catalogue(&generated.project);
        assert!(
            controls
                .iter()
                .any(|d| d.node == Some(color) && d.kind == "color")
        );
        assert!(
            controls
                .iter()
                .any(|d| d.node == Some(lfo) && d.key == "Period")
        );
        exposed.navigate(color);
        let (color_surface, _) = generate(&exposed).unwrap();
        let tabs = surface_tabs::load(color_surface.source.as_deref()).unwrap();
        let descriptors = catalogue(&color_surface.project);
        let kinds = tabs
            .last()
            .unwrap()
            .root
            .children
            .iter()
            .map(|widget| {
                let spec = surface::Shared::from_node(widget).unwrap();
                spec.resolve(&descriptors).unwrap()[0].kind.as_str()
            })
            .collect::<Vec<_>>();
        assert!(kinds.contains(&"color") && kinds.contains(&"bool"));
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
        if let Ok((draft, _)) = expose_properties(&base, None) {
            assert!(!catalogue(&draft.project).iter().any(|d| d.key == "Value"));
        }
        base.selection = color;
        let (draft, _) = expose_properties(&base, None).unwrap();
        let items = catalogue(&draft.project);
        assert!(
            items
                .iter()
                .any(|d| d.kind == "color" && d.node == Some(color))
        );
        let (again, count) = expose_properties(&draft, None).unwrap();
        assert_eq!(count, 0);
        assert_eq!(again.project, draft.project);
        assert!(catalogue(&base.project).is_empty());
        base.selection = u64::MAX;
        assert!(expose_properties(&base, None).is_err());
        assert!(generate(&base).is_err());
    }

    #[test]
    fn generated_surface_exposes_typed_controls_only_on_the_disposable_copy() {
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
                .all(|d| inline::editable(d) && d.node == Some(lfo))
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
        assert_eq!(more, pages);
    }

    #[test]
    fn does_not_fall_back_to_another_stack() {
        let mut s = Studio::new();
        s.doc.fixture.clear();
        assert!(append_controls(&s.doc).is_err());
    }
}
