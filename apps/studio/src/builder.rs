//! Native construction controls. Only the current tool and selection live here.
//! Object changes always go through the Studio document and its history.
use crate::*;
use schema_rs::model::{Fixture, FixtureModel};
use schema_rs::scene::{Node as SceneNode, Transform};
mod copies;
pub(crate) use copies::duplicate;
mod panel;
pub(crate) use panel::transform_icon;
mod stage;
#[cfg(test)]
mod tests;

const KIT: [(&str, &str); 14] = [
    ("column", "Column"),
    ("short", "Short"),
    ("tall", "Tall"),
    ("door", "Door"),
    ("panel", "Panel"),
    ("corner", "Corner"),
    ("lintel", "Lintel"),
    ("canopy", "Canopy"),
    ("dome", "Dome"),
    ("shell", "Shell"),
    ("box", "Box"),
    ("open-box", "Open box"),
    ("group", "Group"),
    ("fixture", "Spotlight"),
];

// Metres, before instance scaling. Matches the face ranges of the Temple kit.
pub(crate) fn size(kind: &str) -> V {
    match kind {
        "column" => v(1.2, 2.4, 1.2),
        "short" => v(1.2, 1.8, 1.2),
        "tall" => v(1.2, 3., 1.2),
        "panel" => v(1.2, 2.4, 0.02),
        "corner" => v(1.22, 2.4, 1.2),
        "lintel" => v(1.2, 0.58, 0.02),
        "canopy" => v(1.2, 0.035, 1.2),
        "door" => v(1.2, 2.4, 0.05),
        "dome" | "shell" => v(2.4, 1.2, 2.4),
        "fixture" | "group" => V::splat(0.24),
        _ => V::splat(1.2),
    }
}
fn dims(node: &SceneNode) -> V {
    serde_json::from_value::<[f32; 3]>(node.data["size"].clone())
        .ok()
        .map(V::from_array)
        .unwrap_or_else(|| size(&node.kind))
        .max(V::splat(0.02))
}
fn f3(a: [f64; 3]) -> V {
    V::from_array(a.map(|x| x as f32))
}
fn d3(a: V) -> [f64; 3] {
    a.to_array().map(f64::from)
}
fn linked<'a>(p: &'a Project, id: &str) -> Option<&'a str> {
    p.scene.fixture_node(id)
}
pub(crate) fn angle(p: &Project, fixture: &str) -> f32 {
    linked(p, fixture)
        .and_then(|id| p.scene.nodes[id].data["angle"].as_f64())
        .filter(|v| v.is_finite())
        .unwrap_or(35.)
        .clamp(1., 179.) as f32
}

pub(crate) fn add_spot(doc: &mut Doc, position: [f64; 3]) -> Result<String, String> {
    if doc.project.fixtures.len() >= 512 {
        return Err("Limit of 512 fixtures".into());
    }
    let mut n = doc.project.fixtures.len() + 1;
    while doc
        .project
        .fixtures
        .iter()
        .any(|f| f.id == format!("spot-{n}") || f.name == format!("Spotlight {n:02}"))
    {
        n += 1;
    }
    let id = format!("spot-{n}");
    let f = Fixture {
        id: id.clone(),
        name: format!("Spotlight {n:02}"),
        position,
        rotation: [0.25, 0., 0.],
        marker_color: None,
        groups: vec![],
        dimmer: 1.,
        model: FixtureModel::Rgb,
        dmx_model: None,
        setup_channel: Default::default(),
        output: crate::map_add::NO_OUTPUT.to_owned(),
        universe: 0,
        address: 1,
        pixel_positions: vec![[0.; 3]],
        pixel_reverse: false,
    };
    let program = operator::basic(position)?;
    doc.project.output.enabled = false;
    doc.project.fixtures.push(f);
    doc.project
        .content
        .insert(id.clone(), vec![Some(program), None, None]);
    doc.show.managed.insert(id.clone());
    doc.switch(id.clone(), 0);
    let node = doc.project.ensure_fixture_node(&id)?;
    doc.project
        .scene
        .nodes
        .get_mut(&node)
        .ok_or("Missing spotlight node")?
        .data = json!({"angle":35});
    Ok(id)
}
fn set_angle(doc: &mut Doc, target: &Target, value: f64) -> Result<(), String> {
    if !matches!(target, Target::Light(_)) || !(1.0..=179.).contains(&value) {
        return Err("Choose a spotlight angle from 1 to 179 degrees".into());
    }
    let id = target.ensure(&mut doc.project)?;
    let node = doc
        .project
        .scene
        .nodes
        .get_mut(&id)
        .ok_or("Select a spotlight")?;
    if !node.data.is_object() && !node.data.is_null() {
        return Err("Unsupported fixture metadata".into());
    }
    node.data["angle"] = json!(value);
    Ok(())
}

#[derive(Clone, Debug, PartialEq)]
enum Target {
    Object(String),
    Light(String),
}
impl Target {
    fn resolve<'a>(&'a self, p: &'a Project) -> Option<&'a str> {
        match self {
            Self::Object(k) => p.scene.nodes.contains_key(k).then_some(k.as_str()),
            Self::Light(id) => linked(p, id),
        }
    }
    fn ensure(&self, p: &mut Project) -> Result<String, String> {
        match self {
            Self::Object(k) => p
                .scene
                .nodes
                .contains_key(k)
                .then(|| k.clone())
                .ok_or_else(|| "Object no longer exists".into()),
            Self::Light(id) => p.ensure_fixture_node(id),
        }
    }
    fn key(&self) -> String {
        match self {
            Self::Light(id) => format!("light:{id}"),
            Self::Object(id) => format!("object:{id}"),
        }
    }
    fn parse(value: &str) -> Result<Self, String> {
        match value.split_once(':') {
            Some(("light", id)) => Ok(Self::Light(id.into())),
            Some(("object", id)) => Ok(Self::Object(id.into())),
            _ => Err("Unknown scene object".into()),
        }
    }
    fn label<'a>(&self, p: &'a Project) -> Option<&'a str> {
        match self {
            Self::Light(id) => p
                .fixtures
                .iter()
                .find(|f| &f.id == id)
                .map(|f| f.name.as_str()),
            Self::Object(k) => p.scene.nodes.get(k).map(|n| n.name.as_str()),
        }
    }
    fn extent(&self, p: &Project) -> V {
        match self {
            Self::Light(_) => size("fixture"),
            Self::Object(k) => p.scene.nodes.get(k).map_or(V::ONE, dims),
        }
    }
    fn pose(&self, p: &Project, local: bool) -> Result<Transform, String> {
        if let Some(id) = self.resolve(p) {
            if local {
                return Ok(p.scene.nodes[id].local);
            }
            return p.scene.world(id);
        }
        if let Self::Light(id) = self
            && let Some(f) = p.fixtures.iter().find(|f| &f.id == id)
        {
            return Ok(Transform {
                position: f.position,
                rotation: f.rotation,
                ..Default::default()
            });
        }
        Err("Select a scene object".into())
    }
    fn update(&self, p: &mut Project, local: bool, t: Transform) -> Result<(), String> {
        if !t.position.iter().chain(&t.rotation).all(|x| x.is_finite())
            || t.scale.iter().any(|x| !x.is_finite() || *x <= 0.)
        {
            return Err("Use finite transforms and positive scale".into());
        }
        let id = self.ensure(p)?;
        if local {
            p.scene.nodes.get_mut(&id).ok_or("Missing object")?.local = t;
            Ok(())
        } else {
            p.scene.set_world(&id, t)
        }
    }
}
#[derive(Default, Clone, Copy, PartialEq)]
enum Tool {
    #[default]
    Move,
    Rotate,
    Scale,
}
impl Tool {
    fn label(self) -> &'static str {
        match self {
            Self::Move => "Move",
            Self::Rotate => "Rotate",
            Self::Scale => "Scale",
        }
    }
    fn field(self) -> &'static str {
        match self {
            Self::Move => "m",
            Self::Rotate => "r",
            Self::Scale => "s",
        }
    }
}
#[derive(Default, Copy, Clone, PartialEq, Eq)]
enum Snap {
    #[default]
    Bay,
    Half,
    Fine,
    Free,
}
impl Snap {
    fn step(self) -> f64 {
        match self {
            Self::Bay => 0.60,
            Self::Half => 0.30,
            Self::Fine => 0.15,
            Self::Free => 0.,
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Bay => "60 cm",
            Self::Half => "30 cm",
            Self::Fine => "15 cm",
            Self::Free => "Free",
        }
    }
}
#[derive(Default)]
pub(crate) struct Builder {
    pub(crate) selected: Option<String>,
    parent_for: Option<Target>,
    tool: Tool,
    local: bool,
    snap: Snap,
    hide_grid: bool,
    handles_only: bool,
    wheel_delta: f32,
    elevation: f64,
    inherit_local: bool,
}
impl Builder {
    pub(crate) fn direct(&self) -> bool {
        !self.handles_only
    }
    pub(crate) fn clear_selection(&mut self) {
        self.selected = None;
        self.parent_for = None;
        if self.tool == Tool::Scale {
            self.tool = Tool::Move
        }
    }
}

fn add_object(d: &mut Doc, kind: &str, pos: [f64; 3]) -> Result<Target, String> {
    let label = KIT
        .iter()
        .find(|(k, _)| kind == *k)
        .map(|a| a.1)
        .ok_or("Unknown module")?;
    if kind == "fixture" {
        return add_spot(d, pos).map(Target::Light);
    }
    let mut index = 1;
    let name = loop {
        let name = format!("{label} {index:02}");
        if !d.project.scene.nodes.values().any(|node| node.name == name) {
            break name;
        }
        index += 1;
    };
    let mut node = SceneNode::new(
        name,
        kind,
        Transform {
            position: pos,
            ..Default::default()
        },
    );
    if kind == "dome" {
        node.data = json!({"segments":16})
    }
    Ok(Target::Object(d.project.scene.insert(node)))
}
impl Studio {
    fn building(&self) -> bool {
        self.extension_enabled("schema.builder")
            && !self.desk.open
            && !self.trace_mode
            && self.layout.items.values().any(|v| v == "Builder")
    }
    pub fn builder_transform_tool(&self) -> &'static str {
        self.builder.tool.field()
    }
    pub fn builder_can_scale(&self) -> bool {
        matches!(self.builder_target(), Some(Target::Object(_)))
    }
    pub(crate) fn builder_is_box(&self) -> bool {
        self.builder
            .selected
            .as_ref()
            .and_then(|id| self.doc.project.scene.nodes.get(id))
            .is_some_and(|n| matches!(n.kind.as_str(), "box" | "open-box"))
    }
    pub(crate) fn builder_cycle(&mut self, delta: f32) {
        if self.drag.is_some() || delta == 0. {
            return;
        }
        let b = &mut self.builder;
        if b.wheel_delta.signum() != delta.signum() {
            b.wheel_delta = 0.;
        }
        b.wheel_delta += delta;
        if b.wheel_delta.abs() < 32. {
            return;
        }
        let scale = self.builder_can_scale();
        let next = match (self.builder.tool, delta < 0.) {
            (Tool::Move, true) | (Tool::Scale, false) => "tool:r",
            (Tool::Rotate, true) | (Tool::Move, false) if scale => "tool:s",
            (Tool::Move, false) => "tool:r",
            _ => "tool:m",
        };
        self.builder_action(next)
    }
    pub(crate) fn builder_grid_visible(&self) -> bool {
        !self.builder.hide_grid
    }
    pub(crate) fn builder_set_grid_visible(&mut self, show: bool) {
        self.builder.hide_grid = !show;
    }
    pub(crate) fn builder_object_selected(&self) -> bool {
        self.building()
    }
    pub(crate) fn builder_fixture_key(&self, id: &str) -> String {
        if self.building() {
            format!("builder:drag:light:{id}")
        } else {
            format!("fixturepick:{id}")
        }
    }
    fn builder_target(&self) -> Option<Target> {
        if let Some(id) = &self.builder.selected {
            self.doc
                .project
                .scene
                .nodes
                .contains_key(id)
                .then(|| Target::Object(id.clone()))
        } else {
            self.doc
                .fixture_index()
                .map(|_| Target::Light(self.doc.fixture.clone()))
        }
    }
    fn choose_target(&mut self, target: Target) {
        self.builder.parent_for = None;
        match target {
            Target::Object(id) => self.builder.selected = Some(id),
            Target::Light(id) => {
                self.builder.clear_selection();
                if self.doc.fixture != id || self.multi {
                    self.action(&format!("fixturepick:{id}"))
                }
            }
        }
    }
    fn pick_target(&mut self, target: Target) -> Result<(), String> {
        target.label(&self.doc.project).ok_or("Selection changed")?;
        if let Some(child) = self.builder.parent_for.clone() {
            let keep = !self.builder.inherit_local;
            self.edit("Set parent", |d| {
                let id = child.ensure(&mut d.project)?;
                let parent = target.ensure(&mut d.project)?;
                d.project.scene.reparent(&id, Some(&parent), keep)
            })?;
            self.choose_target(child);
        } else {
            self.choose_target(target)
        }
        Ok(())
    }
    pub(crate) fn builder_read(&self, x: &str) -> Value {
        if x == "level" {
            return json!(self.builder.elevation);
        }
        let Some(t) = self.builder_target() else {
            return Value::Null;
        };
        let p = &self.doc.project;
        if x == "name" {
            return json!(t.label(p));
        }
        if let Target::Light(id) = &t
            && x == "angle"
        {
            return json!(angle(p, id));
        }
        let Ok(pose) = t.pose(p, self.builder.local) else {
            return Value::Null;
        };
        let Some((field, i)) = axis_field(x) else {
            return Value::Null;
        };
        match field {
            "p" => json!(pose.position[i]),
            "r" => json!(pose.rotation[i] * 360.),
            "s" => json!(pose.scale[i]),
            _ => Value::Null,
        }
    }
    pub(crate) fn builder_write(&mut self, x: &str, value: Value) -> Result<(), String> {
        if x == "level" {
            self.builder.elevation = value
                .as_f64()
                .filter(|n| n.abs() <= 10000.)
                .ok_or("Enter a build height in metres")?;
            return Ok(());
        }
        if self.stagehand_preview_doc().is_some() {
            return Err("Apply or cancel the Stagehand preview before editing".into());
        }
        let target = self.builder_target().ok_or("Select a scene object")?;
        let local = self.builder.local;
        self.edit("Edited scene object", |d| {
            if x == "name" {
                let name = value
                    .as_str()
                    .map(str::trim)
                    .filter(|s| !s.is_empty() && s.chars().count() <= 100)
                    .ok_or("Name must be 1–100 characters")?;
                let node_id = target.ensure(&mut d.project)?;
                if let Target::Light(id) = &target {
                    d.project
                        .fixtures
                        .iter_mut()
                        .find(|f| &f.id == id)
                        .ok_or("Missing light")?
                        .name = name.into();
                }
                d.project
                    .scene
                    .nodes
                    .get_mut(&node_id)
                    .ok_or("Missing node")?
                    .name = name.into();
                return Ok(());
            }
            let n = value
                .as_f64()
                .filter(|f| f.is_finite())
                .ok_or("Enter a finite number")?;
            if x == "angle" {
                return set_angle(d, &target, n);
            }
            let (field, i) = axis_field(x).ok_or("Invalid axis")?;
            let mut t = target.pose(&d.project, local)?;
            match field {
                "p" => t.position[i] = n,
                "r" => t.rotation[i] = n / 360.,
                "s" if !matches!(target, Target::Light(_)) => t.scale[i] = n,
                _ => return Err("Unsupported transform".into()),
            }
            target.update(&mut d.project, local, t)
        })
    }
    fn insert_at(&mut self, kind: &str, position: [f64; 3]) -> Result<(), String> {
        let mut d = self.doc.clone();
        let target = add_object(&mut d, kind, position)?;
        self.commit(
            d,
            if kind == "fixture" {
                "Added spotlight · No output"
            } else {
                "Placed module"
            },
        )?;
        if matches!(target, Target::Light(_)) {
            self.group.clear();
            self.folded.clear();
            self.pan = P::ZERO;
            self.layer_pages.clear();
        }
        self.choose_target(target);
        Ok(())
    }
    pub(crate) fn builder_action(&mut self, x: &str) {
        if let Err(msg) = self.do_builder(x) {
            self.say(msg)
        }
    }
    fn do_builder(&mut self, x: &str) -> Result<(), String> {
        if self.stagehand_preview_doc().is_some() {
            return Err("Apply or cancel the Stagehand preview before editing".into());
        }
        let (op, arg) = x.split_once(':').unwrap_or((x, ""));
        match op {
            "add" => {
                let pos = self.default_position(arg);
                self.insert_at(arg, pos)?;
                if !self.layout.items.values().any(|kind| kind == "Stage") {
                    self.show("Stage")
                }
            }
            "drag" | "pick" => self.pick_target(Target::parse(arg)?)?,
            "direct" => self.builder.handles_only = !self.builder.handles_only,
            "tool" => {
                self.builder.wheel_delta = 0.;
                self.builder.tool = match arg {
                    "r" => Tool::Rotate,
                    "s" if self.builder_can_scale() => Tool::Scale,
                    "s" => return Err("Select a module to scale".into()),
                    _ => Tool::Move,
                }
            }
            "local" => self.builder.local = !self.builder.local,
            "grid" => self.builder_set_grid_visible(!self.builder_grid_visible()),
            "snap" => {
                self.builder.snap = match arg {
                    "60" => Snap::Bay,
                    "30" => Snap::Half,
                    "15" => Snap::Fine,
                    "free" => Snap::Free,
                    _ if self.builder.snap == Snap::Free => Snap::Bay,
                    _ => Snap::Free,
                }
            }
            "plane" => {
                let level = match arg {
                    "up" => self.builder.elevation + 0.15,
                    "down" => self.builder.elevation - 0.15,
                    "floor" => 0.,
                    "top" => self.selected_top()?,
                    _ => return Err("Choose a build level".into()),
                };
                self.builder_write("level", json!(level))?;
            }
            "keep" => self.builder.inherit_local = !self.builder.inherit_local,
            "parent" => {
                self.builder.parent_for = if self.builder.parent_for.is_none() {
                    self.builder_target()
                } else {
                    None
                }
            }
            "unparent" => {
                let t = self.builder_target().ok_or("Select a child")?;
                let keep = !self.builder.inherit_local;
                self.edit("Clear parent", |d| {
                    let id = t.ensure(&mut d.project)?;
                    d.project.scene.reparent(&id, None, keep)
                })?;
                self.builder.parent_for = None;
            }
            "copy" => {
                let target = self.builder_target().ok_or("Select an object")?;
                let mut d = self.doc.clone();
                let source = target.ensure(&mut d.project)?;
                let root = duplicate(&mut d, &source)?;
                let next = match d.project.scene.nodes[&root].fixture.clone() {
                    Some(f) => Target::Light(f),
                    None => Target::Object(root),
                };
                self.commit(d, "Copied scene object")?;
                self.choose_target(next);
            }
            "delete" => match self.builder_target().ok_or("Select an object")? {
                target if !arg.is_empty() && target.key() != arg => {
                    return Err("Selection changed · choose the object again".into());
                }
                Target::Light(_) if arg.is_empty() => {
                    return Err("Use Delete light on the selected fixture".into());
                }
                Target::Light(_) => self.action("deletefixture"),
                Target::Object(id) => {
                    self.edit("Removed scene object", |d| d.project.scene.remove(&id))?;
                    // Keep the missing object ID as an empty selection. Undo restores
                    // it. Another Delete must never fall through to the last lamp.
                    self.builder.parent_for = None;
                    self.builder.selected = Some(id);
                }
            },
            "focus" => {
                let target = self.builder_target().ok_or("Select an object")?;
                let pose = target.pose(&self.doc.project, false)?;
                let extent = target.extent(&self.doc.project) * f3(pose.scale);
                self.camera.target = f3(pose.position) + V::Y * (extent.y * 0.5);
                self.camera.pan = P::ZERO;
                self.camera.distance = (extent.length() * 1.7).max(3.);
                self.scenery.fitted = None;
            }
            _ => return Err("Unknown Builder command".into()),
        }
        Ok(())
    }
}
fn axis_field(s: &str) -> Option<(&str, usize)> {
    let (field, i) = s.split_once(':')?;
    Some((field, i.parse::<usize>().ok().filter(|&i| i < 3)?))
}
