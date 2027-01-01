//! The same disposable Doc is used for proposal validation and apply.
//! Never route model strings through arbitrary menu actions.
use super::history::{Change, Kind};
use super::*;
use schema_rs::scene::{Node as Object, Transform};
mod refs;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(super) struct Scope {
    pub lighting: bool,
    pub emitters: bool,
    pub lights: bool,
    pub builder: bool,
    pub scene: bool,
    pub selected_only: bool,
    pub fixtures: BTreeSet<String>,
    pub object: Option<String>,
    // Only a disposable proposal may collect missing categories. Selection,
    // provider availability, output and document checks always remain strict.
    #[serde(skip)]
    pub(super) review: Option<std::cell::RefCell<BTreeSet<&'static str>>>,
}

impl Scope {
    pub fn from_studio(s: &Studio) -> Self {
        let st = &s.stagehand;
        let builder = s.extension_enabled(BUILDER_ID);
        let object = s.hierarchy.selected.clone();
        let fixtures = if object.is_some() {
            BTreeSet::new()
        } else if s.group.is_empty() {
            [s.doc.fixture.clone()].into_iter().collect()
        } else {
            s.group.clone()
        };
        Self {
            lighting: st.lighting,
            emitters: st.emitters,
            lights: st.lights,
            builder,
            scene: st.scene,
            selected_only: st.selected_only,
            fixtures,
            object,
            review: None,
        }
    }
    pub(super) fn approved(&self, categories: &BTreeSet<&str>) -> Self {
        Self {
            lighting: self.lighting || categories.contains("Lighting"),
            lights: self.lights || categories.contains("Lights"),
            emitters: self.emitters || categories.contains("Emitters"),
            scene: self.scene || categories.contains("Scene"),
            review: None,
            ..self.clone()
        }
    }
    pub(super) fn allow(&self, category: &'static str) -> Result<(), String> {
        if match category {
            "Lighting" => self.lighting,
            "Emitters" => self.emitters,
            "Lights" => self.lights,
            "Scene" => self.scene,
            _ => return Err("Unknown editing permission".into()),
        } {
            Ok(())
        } else if let Some(review) = &self.review {
            review.borrow_mut().insert(category);
            Ok(())
        } else {
            Err(format!("Enable {category} to make this change."))
        }
    }
    pub(super) fn selected(&self, id: &str) -> Result<(), String> {
        if self.selected_only && !self.fixtures.contains(id) {
            Err(format!(
                "{id} is outside the selection. Choose Entire scene or select it first."
            ))
        } else {
            Ok(())
        }
    }
    pub(super) fn selected_object(&self, id: &str) -> Result<(), String> {
        if self.selected_only && self.object.as_deref() != Some(id) {
            return Err(format!("{id} is outside the selection."));
        }
        Ok(())
    }
    // Scope follows the owner of the stack, including driver trees. Receivers
    // affected by evaluation are not themselves edits.
    pub(super) fn stack_access(&self, d: &Doc, id: &str) -> Result<(), String> {
        self.selected(id)?;
        let f = d
            .project
            .fixtures
            .iter()
            .find(|f| f.id == id)
            .ok_or("Unknown stack target")?;
        self.allow(stack_permission(f.pixel_positions.is_empty()))
    }
    pub fn targets(&self, d: &Doc) -> Vec<String> {
        d.project
            .fixtures
            .iter()
            .filter(|f| {
                !f.pixel_positions.is_empty()
                    && (!self.selected_only || self.fixtures.contains(&f.id))
            })
            .map(|f| f.id.clone())
            .collect()
    }
    fn creation(&self) -> Result<(), String> {
        if self.selected_only {
            Err("Choose Entire scene before creating new objects.".into())
        } else {
            Ok(())
        }
    }
}
fn req<'a>(v: &'a Value, k: &str) -> Result<&'a str, String> {
    v[k].as_str()
        .filter(|s| !s.trim().is_empty() && s.len() <= 160)
        .ok_or_else(|| format!("Missing or invalid {k}"))
}
fn vector(a: &Value, key: &str, default: [f64; 3]) -> Result<[f64; 3], String> {
    if a[key].is_null() {
        return Ok(default);
    }
    let p: [f64; 3] = serde_json::from_value(a[key].clone())
        .map_err(|_| format!("Expected x, y, z for {key}"))?;
    if p.iter().all(|v| v.abs() <= 10000.) {
        Ok(p)
    } else {
        Err("Position or rotation outside the supported range.".into())
    }
}
fn stack_permission(virtual_fixture: bool) -> &'static str {
    if virtual_fixture {
        "Emitters"
    } else {
        "Lighting"
    }
}
pub(super) fn ids(
    a: &Value,
    scope: &Scope,
    d: &Doc,
    new: &[String],
) -> Result<Vec<String>, String> {
    let ids = match a["ids"].as_str() {
        Some("all") => scope.targets(d),
        Some("selected") => scope.fixtures.iter().cloned().collect(),
        Some("new") => new.to_vec(),
        _ => serde_json::from_value(a["ids"].clone()).map_err(|_| "Choose target lights")?,
    };
    if ids.is_empty() {
        return Err("Choose at least one light.".into());
    }
    let mut seen = BTreeSet::new();
    for id in &ids {
        if a["op"] == "block" {
            scope.stack_access(d, id)?;
            if !seen.insert(id) {
                return Err(format!("Duplicate stack target {id}."));
            }
            continue;
        }
        scope.selected(id)?;
        if !seen.insert(id)
            || !d
                .project
                .fixtures
                .iter()
                .any(|f| &f.id == id && !f.pixel_positions.is_empty())
        {
            return Err(format!("Unknown or duplicate physical light {id}."));
        }
    }
    Ok(ids)
}
fn lift(v: &Value, w: Transform) -> Result<Transform, String> {
    let scale = vector(v, "scale", w.scale)?;
    if !scale.iter().all(|s| (0.001..=1000.).contains(s)) {
        return Err("Expected a positive scale.".into());
    }
    Ok(Transform {
        position: vector(v, "position", w.position)?,
        rotation: vector(v, "rotation", w.rotation)?,
        scale,
    })
}
fn scene_edit(
    d: &mut Doc,
    v: &Value,
    scope: &Scope,
    host: &crate::extensions::Host,
) -> Result<String, String> {
    let op = req(v, "op")?;
    if !scope.builder
        && (v.get("finish").is_some()
            || (op == "place" && v["kind"] != "group")
            || v["parent"]
                .as_str()
                .and_then(|p| d.project.scene.nodes.get(p))
                .is_some_and(|n| n.fixture.is_none() && n.kind != "group"))
    {
        return Err(BUILDER_REQUIRED.into());
    }
    scope.allow("Scene")?;
    if v.get("finish").is_some()
        && !matches!(op, "object" | "place" | "duplicateObject" | "mirrorObject")
    {
        return Err("Set a finish on a Builder module.".into());
    }
    let mut action = v.clone();
    if op == "parent" {
        let target = req(v, "id")?;
        let parent = v["parent"].as_str();
        for (key, value) in [("id", Some(target)), ("parent", parent)] {
            if let Some(id) = value
                && !d.project.scene.nodes.contains_key(id)
                && d.project.fixtures.iter().any(|x| x.id == id)
            {
                action[key] = json!(d.project.ensure_fixture_node(id)?);
            }
        }
    }
    let v = &action;
    let sc = &mut d.project.scene;
    let id = if op == "place" {
        scope.creation()?;
        let kind = req(v, "kind")?;
        if crate::construction::temple_mesh(kind)
            && d.temple_pack.is_none()
            && crate::construction::INSTALLED.is_none()
        {
            return Err(crate::construction::NEED_KIT.into());
        }
        if !matches!(
            kind,
            "column"
                | "short"
                | "tall"
                | "door"
                | "panel"
                | "corner"
                | "lintel"
                | "canopy"
                | "dome"
                | "shell"
                | "box"
                | "open-box"
                | "group"
        ) {
            return Err(format!("Unsupported Builder module {kind}."));
        }
        sc.insert(Object::new(
            v["name"].as_str().unwrap_or(kind),
            kind,
            Transform::default(),
        ))
    } else {
        req(v, "id")?.to_string()
    };
    let target = sc
        .nodes
        .get(&id)
        .ok_or_else(|| format!("No scene object {id}."))?;
    if let Some(f) = &target.fixture {
        scope.selected(f)?;
        scope.allow(
            if d.project
                .fixtures
                .iter()
                .any(|l| l.id == *f && l.pixel_positions.is_empty())
            {
                "Emitters"
            } else {
                "Lights"
            },
        )?;
        if op != "parent" {
            return Err("Edit the fixture directly using its fixture ID.".into());
        }
    } else {
        if !scope.builder && target.kind != "group" {
            return Err(BUILDER_REQUIRED.into());
        }
        scope.selected_object(&id)?;
    }
    if op == "removeObject" {
        sc.remove(&id)?;
        return Ok(id);
    }
    if op == "removeBranch" {
        if crate::hierarchy::branches::branch(d, &id)?
            .iter()
            .any(|k| d.project.scene.nodes[k].fixture.is_some())
        {
            // The resolved fixture diff checks Lights and Emitters separately.
            scope.allow("Lighting")?;
        }
        crate::hierarchy::branches::remove_branch(d, &id)?;
        return Ok(id);
    }
    let id = if matches!(op, "duplicateObject" | "mirrorObject") {
        scope.creation()?;
        let count = d.project.fixtures.len();
        let root = crate::hierarchy::branches::duplicate(d, &id, op == "mirrorObject", host)?;
        if count != d.project.fixtures.len() {
            scope.allow("Lighting")?;
        }
        root
    } else {
        id
    };
    let sc = &mut d.project.scene;
    if op == "parent" || v.get("parent").is_some() {
        let parent = match v.get("parent") {
            Some(Value::Null) => None,
            _ => Some(req(v, "parent")?),
        };
        sc.reparent(&id, parent, true)?;
    }
    if v.get("name").is_some() {
        sc.nodes.get_mut(&id).unwrap().name = req(v, "name")?.to_string();
    }
    if v.get("finish").is_some() {
        crate::builder::finish::set(sc.nodes.get_mut(&id).unwrap(), req(v, "finish")?)?;
    }
    if op != "parent"
        && ["position", "rotation", "scale"]
            .iter()
            .any(|key| v.get(*key).is_some())
    {
        let to = lift(v, sc.world(&id)?)?;
        sc.set_world(&id, to)?;
    }
    Ok(id)
}
fn fixture(d: &mut Doc, v: &Value, scope: &Scope, new: &mut Vec<String>) -> Result<(), String> {
    scope.allow("Lights")?;
    let op = req(v, "op")?;
    if (v.get("topOf").is_some() && op != "addLight")
        || (v.get("follow").is_some() && v.get("topOf").is_none())
    {
        return Err("Choose a module for a new spotlight.".into());
    }
    let id = if op == "addLight" {
        scope.creation()?;
        let id = if v.get("topOf").is_some() {
            if !scope.builder {
                return Err(BUILDER_REQUIRED.into());
            }
            scope.allow("Scene")?;
            if v.get("position").is_some() {
                return Err("Choose topOf or an explicit position.".into());
            }
            let follow = match v.get("follow") {
                Some(value) => value
                    .as_bool()
                    .ok_or("Expected follow to be true or false.")?,
                None => false,
            };
            use crate::builder::TopSide;
            let side = match v.get("topSide") {
                None => TopSide::Center,
                Some(value) => match value.as_str() {
                    Some("left") => TopSide::Left,
                    Some("right") => TopSide::Right,
                    _ => return Err("Choose left or right for topSide.".into()),
                },
            };
            crate::builder::light_at_top(d, req(v, "topOf")?, follow, None, side)?
        } else {
            let pos = vector(v, "position", [0., 3., 0.])?;
            crate::builder::add_spot(d, pos)?
        };
        new.push(id.clone());
        if let Some(from) = v["copyOf"].as_str() {
            scope.allow("Lighting")?;
            if !d
                .project
                .fixtures
                .iter()
                .any(|f| f.id == from && !f.pixel_positions.is_empty() && from != id)
            {
                return Err("Unknown copy source".into());
            }
            let layers = d.project.content.get(from).ok_or("Missing layers")?.clone();
            d.project.content.insert(id.clone(), layers);
            managed::duplicate(d, from, &id)?;
        }
        id
    } else {
        req(v, "id")?.to_owned()
    };
    scope.selected(&id)?;
    if op == "removeLight" {
        return managed::delete(d, &id);
    }
    let f = d
        .project
        .fixtures
        .iter_mut()
        .find(|x| x.id == id && !x.pixel_positions.is_empty())
        .ok_or("Unknown light")?;
    if v.get("name").is_some() {
        f.name = req(v, "name")?.to_owned()
    }
    f.position = vector(v, "position", f.position)?;
    if v.get("aimAt").is_some() {
        let target = vector(v, "aimAt", f.position)?;
        let [x, y, z] = std::array::from_fn(|i| target[i] - f.position[i]);
        let horizontal = x.hypot(z);
        if !horizontal.hypot(y).is_finite() || horizontal.hypot(y) < 1e-6 {
            return Err("Aim at a point away from the light.".into());
        }
        // A supplied angle creates a fixture node, switching the renderer
        // from the legacy -Y axis to the linked spotlight's +Z axis.
        let linked = v.get("angle").is_some() || d.project.scene.fixture_node(&id).is_some();
        let pitch = -y.atan2(horizontal) / std::f64::consts::TAU;
        let yaw = if horizontal < 1e-12 {
            0.
        } else {
            x.atan2(z) / std::f64::consts::TAU
        };
        f.rotation = [pitch - if linked { 0. } else { 0.25 }, yaw, 0.];
    } else {
        f.rotation = vector(v, "rotation", f.rotation)?;
    }
    if op == "addLight" {
        let pose = Transform {
            position: f.position,
            rotation: f.rotation,
            ..Default::default()
        };
        let name = f.name.clone();
        let node = d.project.ensure_fixture_node(&id)?;
        d.project.scene.set_world(&node, pose)?;
        d.project.scene.nodes.get_mut(&node).unwrap().name = name;
    }
    if let Some(angle) = v.get("angle") {
        let angle = angle
            .as_f64()
            .filter(|a| (1.0..=179.).contains(a))
            .ok_or("Expected full beam angle 1–179°")?;
        let node = d.project.ensure_fixture_node(&id)?;
        let data = &mut d.project.scene.nodes.get_mut(&node).unwrap().data;
        if data.is_null() {
            *data = json!({})
        }
        data.as_object_mut()
            .ok_or("Incompatible light metadata")?
            .insert("angle".into(), json!(angle));
    }
    Ok(())
}
/// Match only the complete, unmodified recoloring wrapper. This lets emitter
/// and managed effect edits traverse the original mix under a wash.
pub(super) fn is_tint(root: &Node) -> bool {
    let [mask, paint] = root.children.as_slice() else {
        return false;
    };
    [root, mask, paint].iter().all(|n| {
        !n.bypassed && n.instrument.is_none() && n.drivers.is_empty() && n.effect_presets.is_empty()
    }) && root.behavior == "Combine.Multiply"
        && root.properties.is_empty()
        && mask.behavior == "Modify.Color.Saturation.Set"
        && mask.children.len() == 1
        && mask.properties.len() == 1
        && mask.properties.get("Value").and_then(Value::as_f64) == Some(0.)
        && paint.behavior == "Create.Color"
        && paint.children.is_empty()
        && paint.properties.len() == 1
        && paint.properties.contains_key("Color")
}

/// Use the current layer's HSV brightness as a mask, including live crossfades
/// and dimmers. Multiplication keeps the other banks from the first input.
fn tint(d: &mut Doc, v: &Value, targets: &[String]) -> Result<(), String> {
    let color = req(v, "color")?;
    if color.len() != 7
        || !color.starts_with('#')
        || !color[1..].bytes().all(|x| x.is_ascii_hexdigit())
    {
        return Err("Choose a hex color.".into());
    }
    for id in targets {
        let root = &mut d
            .project
            .content
            .get_mut(id)
            .and_then(|ls| ls.first_mut())
            .and_then(Option::as_mut)
            .filter(|s| s.enabled)
            .ok_or_else(|| format!("Enable layer one on {id} to recolor it."))?
            .root;
        if is_tint(root) {
            root.children[1]
                .properties
                .insert("Color".into(), json!(color));
            continue;
        }
        let max = root.max_id();
        max.checked_add(3).ok_or("No free block IDs")?;
        let combined: Node = serde_json::from_value(json!({
            "id":max+3,"behavior":"Combine.Multiply","children":[
                {"id":max+1,"behavior":"Modify.Color.Saturation.Set","properties":{"Value":0.0}},
                {"id":max+2,"behavior":"Create.Color","properties":{"Color":color}}
            ]
        }))
        .map_err(|e| e.to_string())?;
        let old = std::mem::replace(root, combined);
        root.children[0].children.push(old);
    }
    Ok(())
}
fn base_color(d: &mut Doc, v: &Value, targets: &[String]) -> Result<(), String> {
    let layer = match v.get("layer") {
        None => 0,
        Some(value) => {
            value
                .as_u64()
                .filter(|l| (1..=3).contains(l))
                .ok_or("Choose layer 1, 2 or 3")? as usize
                - 1
        }
    };
    let from = v.get("from").map(|_| req(v, "from")).transpose()?;
    let pins = crate::base_colors::resolve(d, targets, layer, from)?;
    crate::base_colors::write(d, &pins, req(v, "color")?)
}

#[cfg(test)]
pub(super) fn candidate(
    original: &Doc,
    actions: &[Value],
    scope: &Scope,
) -> Result<(Doc, Vec<Change>), String> {
    candidate_with(original, actions, scope, &Default::default())
}
pub(super) fn candidate_with(
    original: &Doc,
    actions: &[Value],
    scope: &Scope,
    host: &crate::extensions::Host,
) -> Result<(Doc, Vec<Change>), String> {
    candidate_checked(original, actions, scope, host).map_err(|e| e.message)
}

#[derive(Debug, serde::Serialize)]
pub(super) struct ValidationIssue {
    pub code: &'static str,
    pub action_index: Option<usize>,
    pub field: Option<&'static str>,
    pub message: String,
    pub retryable: bool,
}

// Mirrors MAX_ACTIONS in the hosted planner. All segments share this one
// disposable candidate and reference table. No intermediate commit.
const MAX_DRAFT_ACTIONS: usize = 8 * 64;
#[cfg(test)]
mod batching;

pub(super) fn candidate_checked(
    original: &Doc,
    actions: &[Value],
    scope: &Scope,
    host: &crate::extensions::Host,
) -> Result<(Doc, Vec<Change>), ValidationIssue> {
    let mut code = "action_count";
    let mut action_index = None;
    let mut field = Some("actions");
    let result: Result<_, String> = (|| {
        if !(1..=MAX_DRAFT_ACTIONS).contains(&actions.len()) {
            return Err(format!("A draft needs 1–{MAX_DRAFT_ACTIONS} actions."));
        }
        code = "protected_output";
        field = None;
        if original.project.output.enabled {
            return Err("Disable output before previewing a draft.".into());
        }
        code = "extension";
        let mut d = original.clone();
        if actions.iter().any(|a| {
            matches!(
                a["op"].as_str(),
                Some(
                    "cue"
                        | "removeCue"
                        | "updateCue"
                        | "copyStack"
                        | "addLight"
                        | "removeLight"
                        | "removeSources"
                        | "duplicateObject"
                        | "mirrorObject"
                        | "removeBranch"
                        | "spatial"
                )
            )
        }) {
            d.project.scene.extension("schema.effects", 1)?;
        }
        d.project.scene.extension(KEY, 1)?;
        let mut new = vec![];
        let mut refs = refs::DraftRefs::default();
        for (index, action) in actions.iter().enumerate() {
            action_index = Some(index);
            code = "reference";
            field = None;
            let resolved = refs.resolve(action)?;
            let a = resolved.as_ref();
            code = "invalid_action";
            field = Some("aimAt");
            if a.get("aimAt").is_some()
                && (!matches!(a["op"].as_str(), Some("light" | "addLight"))
                    || a.get("rotation").is_some())
            {
                return Err("Use aimAt only on a light, without rotation.".into());
            }
            field = Some("topSide");
            if a.get("topSide").is_some() && (a["op"] != "addLight" || a.get("topOf").is_none()) {
                return Err("Use topSide only for a new light on a module.".into());
            }
            field = Some("op");
            let op = req(a, "op")?;
            field = None;
            let before = d.project.clone();
            match op {
                "studio" => {
                    field = Some("command");
                    studio_commands::execute(&mut d, a, scope, &new)?;
                    field = None;
                }
                "place" | "object" | "parent" | "removeObject" | "duplicateObject"
                | "mirrorObject" | "removeBranch" => {
                    let id = scene_edit(&mut d, a, scope, host)?;
                    refs.declare(a, id, None)?;
                }
                "addLight" | "light" | "removeLight" => {
                    fixture(&mut d, a, scope, &mut new)?;
                    if a.get("as").is_some() {
                        let id = new.last().ok_or("Missing new light")?;
                        let node = d
                            .project
                            .scene
                            .fixture_node(id)
                            .ok_or("Missing new light node")?;
                        refs.declare(a, node.to_owned(), Some(id.clone()))?;
                    }
                }
                "removeSources" => {
                    scope.allow("Emitters")?;
                    spatial::remove(&mut d, a)?
                }
                "tint" | "color" | "block" | "cue" | "copyStack" | "spatial" | "updateCue"
                | "removeCue" => {
                    if op != "block" {
                        scope.allow("Lighting")?;
                    }
                    let targets = ids(a, scope, &d, &new)?;
                    if a["op"] == "tint" {
                        tint(&mut d, a, &targets)?
                    } else if a["op"] == "color" {
                        base_color(&mut d, a, &targets)?
                    } else {
                        let mut v = a.clone();
                        v["ids"] = json!(targets);
                        if v["op"] == "spatial" {
                            scope.allow("Emitters")?;
                            if v["source"].as_str().is_none_or(|s| s == "new") {
                                scope.creation()?
                            }
                        }
                        if matches!(v["op"].as_str(), Some("cue" | "spatial"))
                            && v["additive"] != false
                        {
                            v["additive"] = json!(true)
                        }
                        cue::effect(&mut d, &v, &new)?;
                    }
                }
                _ => {
                    field = Some("op");
                    return Err("The proposed command isn't supported. No changes applied.".into());
                }
            }
            code = "scene";
            d.project.sync_scene(&before)?;
            refs.retire_removed(&d);
            // Validate *resolved* child poses and secondary changes such as receiver unlinking.
            code = "audit";
            audit(&before, &d.project, scope)?;
        }
        action_index = None;
        code = "project";
        d.reconcile_pose(original)?;
        crate::saved::maintain(original, &mut d)?;
        d.validate()?;
        let impact = control_preview::impact(original, &d, scope)?;
        if impact.is_empty() && !studio_commands::can_present(actions) {
            code = "unchanged";
            return Err("This proposal leaves the project unchanged.".into());
        }
        Ok((d, impact))
    })();
    result.map_err(|message| ValidationIssue {
        code,
        action_index,
        field,
        message,
        retryable: code == "reference" || (code == "invalid_action" && field.is_some()),
    })
}

#[test]
fn structured_feedback_preserves_legacy_message_and_scope() {
    let studio = crate::Studio::new();
    let scope = Scope::from_studio(&studio);
    let host = Default::default();
    let actions = [json!({"op":"unknown"})];
    let issue = candidate_checked(&studio.doc, &actions, &scope, &host)
        .err()
        .unwrap();
    assert_eq!(issue.code, "invalid_action");
    assert_eq!(issue.action_index, Some(0));
    assert_eq!(issue.field, Some("op"));
    assert!(issue.retryable);
    assert_eq!(
        candidate(&studio.doc, &actions, &scope).err().unwrap(),
        issue.message
    );
    let count = candidate_checked(&studio.doc, &[], &scope, &host)
        .err()
        .unwrap();
    assert_eq!(count.action_index, None);
    assert!(!count.retryable);
}

pub(super) fn audit(a: &Project, b: &Project, scope: &Scope) -> Result<Vec<Change>, String> {
    if a.output != b.output || a.dmx_models != b.dmx_models || a.director != b.director {
        return Err("Output and Director edits are protected.".into());
    }
    let mut changes = vec![];
    studio_commands::audit_master(a, b, scope, &mut changes)?;
    for id in a
        .fixtures
        .iter()
        .chain(&b.fixtures)
        .map(|f| &f.id)
        .collect::<BTreeSet<_>>()
    {
        let old = a.fixtures.iter().find(|x| &x.id == id);
        let new = b.fixtures.iter().find(|x| &x.id == id);
        let f = new.or(old).unwrap();
        let emitter = f.pixel_positions.is_empty();
        let layers = a.content.get(id) != b.content.get(id);
        // Local scale need not change the fixture pose. Compare raw angle
        // metadata as well (explicit defaults and sub-f32 changes matter).
        let linked = |p: &Project| {
            p.scene.fixture_node(id).map(|key| {
                let n = &p.scene.nodes[key];
                (n.local, n.data.get("angle").cloned())
            })
        };
        let pose = linked(a) != linked(b);
        if old == new && !layers && !pose {
            continue;
        }
        let action = if old.is_none() {
            "Add"
        } else if new.is_none() {
            "Delete"
        } else {
            "Edit"
        };
        scope.selected(id)?;
        if old != new || pose {
            scope.allow(if emitter { "Emitters" } else { "Lights" })?
        }
        if layers && old.is_some() && new.is_some() {
            scope.allow(stack_permission(emitter))?
        }
        changes.push(Change {
            kind: if emitter { Kind::Emitter } else { Kind::Light },
            id: id.clone(),
            label: format!("{action} {} · {id}", f.name),
        })
    }
    for id in a
        .scene
        .nodes
        .keys()
        .chain(b.scene.nodes.keys())
        .collect::<BTreeSet<_>>()
    {
        let old = a.scene.nodes.get(id);
        let new = b.scene.nodes.get(id);
        let node = new.or(old).unwrap();
        if let Some(fixture) = &node.fixture {
            if old.and_then(|n| n.parent.as_ref()) != new.and_then(|n| n.parent.as_ref()) {
                scope.allow("Scene")?;
                scope.selected(fixture)?;
                let emitter = a
                    .fixtures
                    .iter()
                    .chain(&b.fixtures)
                    .any(|f| &f.id == fixture && f.pixel_positions.is_empty());
                scope.allow(if emitter { "Emitters" } else { "Lights" })?;
                changes.push(Change {
                    kind: if emitter { Kind::Emitter } else { Kind::Light },
                    id: fixture.clone(),
                    label: format!("Change parent · {fixture}"),
                });
            }
            continue;
        }
        if old == new && a.scene.world(id)? == b.scene.world(id)? {
            continue;
        }
        if !scope.builder && node.kind != "group" {
            return Err(BUILDER_REQUIRED.into());
        }
        scope.allow("Scene")?;
        scope.selected_object(id)?;
        let action = if old.is_none() {
            "Place"
        } else if new.is_none() {
            "Delete"
        } else {
            "Edit"
        };
        changes.push(Change {
            kind: Kind::Object,
            id: id.clone(),
            label: format!("{action} {} · {id}", node.name),
        })
    }
    Ok(changes)
}
