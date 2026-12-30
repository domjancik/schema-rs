//! Native construction controls. Only the current tool and selection live here.
//! Object changes always go through the Studio document and its history.
use crate::hierarchy::Target;
use crate::*;
use schema_rs::model::{Fixture, FixtureModel};
use schema_rs::scene::{Node as SceneNode, Transform};
mod assembly;
pub(crate) mod finish;
mod import;
mod library;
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
pub(crate) const STAGE_WIDGET: crate::extensions::StageWidget = crate::extensions::StageWidget {
    title: "Build",
    actions: &KIT,
    draw: Studio::builder_tile,
};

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
#[derive(Clone, Copy)]
pub(crate) enum TopSide {
    Left,
    Center,
    Right,
}
pub(crate) fn light_at_top(
    doc: &mut Doc,
    id: &str,
    follow: bool,
    evaluated: Option<Transform>,
    side: TopSide,
) -> Result<String, String> {
    let node = doc
        .project
        .scene
        .nodes
        .get(id)
        .ok_or("Select a module first")?;
    if !finish::supported(node) || node.data["hidden"] == true {
        return Err("Choose a visible module".into());
    }
    let world = match evaluated {
        Some(pose) if !follow => pose,
        _ => doc.project.scene.world(id)?,
    };
    // Local +Y is the module's top. Aim away from the surface so the host
    // geometry does not immediately occlude the newly created light.
    let [width, height, depth] = crate::construction::top_bounds(doc, node)?;
    let mut position = [0., height, 0.];
    let offset = match side {
        TopSide::Left => -0.35,
        TopSide::Center => 0.,
        TopSide::Right => 0.35,
    };
    // Match the lintel even on kit pieces authored along Z.
    if depth > width && crate::construction::temple_mesh(&node.kind) {
        position[2] = offset * depth;
    } else {
        if width <= 0. && offset != 0. {
            return Err("Choose a module with a known width.".into());
        }
        position[0] = offset * width;
    }
    let local = Transform {
        position,
        rotation: [-0.25, 0., 0.],
        ..Default::default()
    };
    let pose = world.child_world(local, true)?;
    let fixture = add_spot(doc, pose.position)?;
    let key = doc.project.ensure_fixture_node(&fixture)?;
    let lamp = doc
        .project
        .scene
        .nodes
        .get_mut(&key)
        .ok_or("Missing light")?;
    if follow {
        lamp.parent = Some(id.into());
        lamp.local = local;
    } else {
        lamp.local = pose;
    }
    doc.project
        .fixtures
        .iter_mut()
        .find(|f| f.id == fixture)
        .ok_or("Missing spotlight fixture")?
        .rotation = pose.rotation;
    Ok(fixture)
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

impl Target {
    fn extent(&self, p: &Project) -> V {
        match self {
            Self::Light(_) => size("fixture"),
            Self::Object(k) => p.scene.nodes.get(k).map_or(V::ONE, dims),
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
    Edges,
    Free,
}
impl Snap {
    fn step(self) -> f64 {
        match self {
            Self::Bay => 0.60,
            Self::Half => 0.30,
            Self::Fine => 0.15,
            Self::Free | Self::Edges => 0.,
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Bay => "60 cm",
            Self::Half => "30 cm",
            Self::Fine => "15 cm",
            Self::Edges => "Edges",
            Self::Free => "Free",
        }
    }
}
#[derive(Default)]
pub(crate) struct Builder {
    #[cfg(not(any(target_os = "windows", target_arch = "wasm32")))]
    pub(crate) dropping: Option<u64>,
    library: library::Library,
    assembly: Option<Box<assembly::Import>>,
    tool: Tool,
    snap: Snap,
    handles_only: bool,
    wheel_delta: f32,
    elevation: f64,
}
impl Builder {
    pub(crate) fn direct(&self) -> bool {
        !self.handles_only
    }
    pub(crate) fn reset_scale(&mut self) {
        if self.tool == Tool::Scale {
            self.tool = Tool::Move
        }
    }
}

fn add_object(d: &mut Doc, kind: &str, pos: [f64; 3]) -> Result<Target, String> {
    if crate::construction::temple_mesh(kind)
        && d.temple_pack.is_none()
        && crate::construction::INSTALLED.is_none()
    {
        return Err(crate::construction::NEED_KIT.into());
    }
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
            && if phone::compact(self.size) {
                let phone = &self.layout.phone;
                phone.stage_widget.as_deref() == Some(crate::extensions::BUILDER)
                    || phone.panel == crate::extensions::BUILDER
                    || phone.pair.is_some_and(|(a, b)| {
                        [a, b]
                            .iter()
                            .any(|&id| self.layout.kind(id) == Some(crate::extensions::BUILDER))
                    })
            } else {
                self.layout.items.values().any(|v| v == "Builder")
            }
    }
    pub fn builder_transform_tool(&self) -> &'static str {
        self.builder.tool.field()
    }
    pub fn builder_can_scale(&self) -> bool {
        matches!(self.scene_target(), Some(Target::Object(_)))
    }
    pub(crate) fn builder_is_box(&self) -> bool {
        self.hierarchy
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
        !self.stage_layers.grid_off
    }
    pub(crate) fn builder_set_grid_visible(&mut self, show: bool) {
        self.stage_layers.grid_off = !show;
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
    pub(crate) fn builder_read(&self, x: &str) -> Value {
        if x == "search" {
            return json!(self.builder.library.query);
        }
        if x == "level" {
            return json!(self.builder.elevation);
        }
        if x == "angle" {
            if let Some(Target::Light(id)) = self.scene_target() {
                return json!(angle(&self.doc.project, &id));
            }
            return Value::Null;
        }
        self.hierarchy_read(x)
    }
    pub(crate) fn builder_write(&mut self, x: &str, value: Value) -> Result<(), String> {
        if x == "search" {
            self.builder.library.query = value
                .as_str()
                .unwrap_or_default()
                .trim()
                .chars()
                .take(96)
                .collect();
            self.builder.library.page = 0;
            return Ok(());
        }
        if x == "level" {
            self.builder.elevation = value
                .as_f64()
                .filter(|n| n.abs() <= 10000.)
                .ok_or("Enter a build height in metres")?;
            return Ok(());
        }
        if x == "angle" {
            self.hierarchy_guard()?;
            let target = self.scene_target().ok_or("Select a light")?;
            return self.edit("Edited spotlight angle", |d| {
                set_angle(d, &target, value.as_f64().ok_or("Enter an angle")?)
            });
        }
        self.hierarchy_write(x, value)
    }
    fn insert_at(&mut self, kind: &str, position: [f64; 3]) -> Result<(), String> {
        let mut d = self.doc.clone();
        let target = if let Some(id) = kind.strip_prefix("reuse:") {
            self.library_source(id)
                .ok_or("Choose an available project object")?;
            let mut pose = d.project.scene.world(id)?;
            pose.position = position;
            Target::Object(crate::hierarchy::branches::place_branch(
                &mut d,
                id,
                pose,
                false,
                true,
                &self.providers,
            )?)
        } else {
            add_object(&mut d, kind, position)?
        };
        self.commit(
            d,
            if kind == "fixture" {
                "Added spotlight · No output"
            } else {
                "Placed module"
            },
        )?;
        self.select_placed(target);
        Ok(())
    }
    fn select_placed(&mut self, target: Target) {
        if matches!(target, Target::Light(_)) {
            self.group.clear();
            self.folded.clear();
            self.pan = P::ZERO;
            self.layer_pages.clear();
        }
        self.choose_target(target);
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
            "assembly" => self.assembly_action(arg)?,
            "library" => {
                if arg == "kit" {
                    self.clear_assembly();
                }
                self.builder.library.action(arg)
            }
            "import" => self.choose_module()?,
            "add" => {
                let pos = self.default_position(arg);
                self.insert_at(arg, pos)?;
                if phone::compact(self.size) {
                    if !self
                        .layout
                        .phone_tiles(self.size)
                        .panes
                        .iter()
                        .any(|&(id, _)| self.layout.kind(id) == Some("Stage"))
                    {
                        self.open_stage_widget(crate::extensions::BUILDER)?;
                    }
                } else if !self.layout.items.values().any(|kind| kind == "Stage") {
                    self.show("Stage")
                }
            }
            "drag" | "pick" => self.pick_target(Target::parse(arg)?)?,
            "direct" => self.builder.handles_only = !self.builder.handles_only,
            "toplight" => {
                let Some(Target::Object(id)) = self.scene_target() else {
                    return Err("Select a module first".into());
                };
                let follow = match arg {
                    "parent" | "pair" => true,
                    "place" => false,
                    _ => return Err("Choose how to place the light".into()),
                };
                let pose = self.stage_world(&self.doc.project.scene, &id)?;
                let mut d = self.doc.clone();
                let side = if arg == "pair" {
                    light_at_top(&mut d, &id, true, Some(pose), TopSide::Left)?;
                    TopSide::Right
                } else {
                    TopSide::Center
                };
                let fixture = light_at_top(&mut d, &id, follow, Some(pose), side)?;
                self.commit(
                    d,
                    if arg == "pair" {
                        "Parented two spotlights on top · No output"
                    } else if follow {
                        "Parented spotlight on top · No output"
                    } else {
                        "Placed spotlight on top · No output"
                    },
                )?;
                self.select_placed(Target::Light(fixture));
            }
            "finish" => {
                let Some(Target::Object(id)) = self.scene_target() else {
                    return Err("Select a module first".into());
                };
                self.edit("Change finish", |d| {
                    finish::set(
                        d.project.scene.nodes.get_mut(&id).ok_or("Object missing")?,
                        arg,
                    )
                })?;
            }
            "tool" => {
                self.stage_layers.area = crate::map_selection::Tool::Move;
                self.builder.wheel_delta = 0.;
                self.builder.tool = match arg {
                    "r" => Tool::Rotate,
                    "s" if self.builder_can_scale() => Tool::Scale,
                    "s" => return Err("Select a module to scale".into()),
                    _ => Tool::Move,
                }
            }
            "local" => self.hierarchy.local = !self.hierarchy.local,
            "originals" if self.classic_report().is_some() => {
                self.edit("Toggle imported Temple", |d| {
                    let nodes = &mut d.project.scene.nodes;
                    let show = nodes.iter().any(|(id, n)| {
                        n.data["classicOriginal"] == id.as_str() && n.data["hidden"] == true
                    });
                    for (_, n) in nodes
                        .iter_mut()
                        .filter(|(id, n)| n.data["classicOriginal"] == id.as_str())
                    {
                        n.data["hidden"] = json!(!show);
                    }
                    Ok(())
                })?
            }
            "grid" => self.builder_set_grid_visible(!self.builder_grid_visible()),
            "snap" => {
                self.builder.snap = match arg {
                    "60" => Snap::Bay,
                    "30" => Snap::Half,
                    "15" => Snap::Fine,
                    "edges" => Snap::Edges,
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
            "keep" | "parent" | "unparent" => self.hierarchy_action(x)?,
            "copy" | "mirror" => self.hierarchy_action(x)?,
            "delete" => match self.scene_target().ok_or("Select an object")? {
                target if !arg.is_empty() && target.key() != arg => {
                    return Err("Selection changed · choose the object again".into());
                }
                Target::Light(_) if arg.is_empty() => {
                    return Err("Use Delete light on the selected fixture".into());
                }
                Target::Light(_) => self.action("deletefixture"),
                Target::Object(_) => self.hierarchy_action("delete")?,
            },
            "focus" => {
                let target = self.scene_target().ok_or("Select an object")?;
                let pose = self.builder_world(&self.doc.project, &target)?;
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
