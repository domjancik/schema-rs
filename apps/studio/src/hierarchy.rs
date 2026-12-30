//! Core scene selection and transforms, independent of geometry providers.
use crate::*;
use schema_rs::scene::Transform;
pub(crate) mod branches;
mod panel;
mod repeat;
#[cfg(test)]
mod tests;
#[derive(Default)]
pub(crate) struct Hierarchy {
    repeat: repeat::Repeat,
    pub selected: Option<String>,
    pub parent_for: Option<Target>,
    pub inherit_local: bool,
    pub local: bool,
    pub marked: BTreeSet<Target>,
}
#[derive(Clone, Debug, PartialEq, Eq, Ord, PartialOrd)]
pub(crate) enum Target {
    Object(String),
    Light(String),
}
impl Target {
    pub(crate) fn resolve<'a>(&'a self, p: &'a Project) -> Option<&'a str> {
        match self {
            Self::Object(k) => p.scene.nodes.contains_key(k).then_some(k.as_str()),
            Self::Light(id) => p.scene.fixture_node(id),
        }
    }
    pub(crate) fn ensure(&self, p: &mut Project) -> Result<String, String> {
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
    pub(crate) fn key(&self) -> String {
        match self {
            Self::Light(id) => format!("light:{id}"),
            Self::Object(id) => format!("object:{id}"),
        }
    }
    pub(crate) fn parse(value: &str) -> Result<Self, String> {
        match value.split_once(':') {
            Some(("light", id)) => Ok(Self::Light(id.into())),
            Some(("object", id)) => Ok(Self::Object(id.into())),
            _ => Err("Unknown scene object".into()),
        }
    }
    pub(crate) fn label<'a>(&self, p: &'a Project) -> Option<&'a str> {
        match self {
            Self::Light(id) => p
                .fixtures
                .iter()
                .find(|f| &f.id == id)
                .map(|f| f.name.as_str()),
            Self::Object(k) => p.scene.nodes.get(k).map(|n| n.name.as_str()),
        }
    }
    pub(crate) fn pose(&self, p: &Project, local: bool) -> Result<Transform, String> {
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
    pub(crate) fn update(&self, p: &mut Project, local: bool, t: Transform) -> Result<(), String> {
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
fn axis_field(s: &str) -> Option<(&str, usize)> {
    let (field, i) = s.split_once(':')?;
    Some((field, i.parse::<usize>().ok().filter(|&i| i < 3)?))
}
pub(crate) fn hierarchy(project: &Project) -> Vec<(usize, Target)> {
    let mut children = BTreeMap::<Option<&str>, Vec<&str>>::new();
    let mut linked = BTreeSet::new();
    for (id, n) in &project.scene.nodes {
        children.entry(n.parent.as_deref()).or_default().push(id);
        if let Some(f) = &n.fixture {
            linked.insert(f.as_str());
        }
    }
    let mut stack = children
        .remove(&None)
        .unwrap_or_default()
        .into_iter()
        .rev()
        .map(|id| (0, id))
        .collect::<Vec<_>>();
    let mut list = Vec::new();
    while let Some((depth, id)) = stack.pop() {
        let node = &project.scene.nodes[id];
        let target = match &node.fixture {
            Some(f) => Target::Light(f.clone()),
            None => Target::Object(id.to_owned()),
        };
        list.push((depth, target));
        if let Some(nested) = children.remove(&Some(id)) {
            stack.extend(nested.into_iter().rev().map(|child| (depth + 1, child)));
        }
    }
    list.extend(
        project
            .fixtures
            .iter()
            .filter(|f| !linked.contains(f.id.as_str()))
            .map(|f| (0, Target::Light(f.id.clone()))),
    );
    list
}
pub(crate) fn number(n: f64) -> String {
    let n = if n.abs() < 0.0005 { 0. } else { n };
    format!("{n:.3}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_owned()
}
pub(crate) fn row(
    scope: &str,
    c: &mut Canvas,
    r: Box2,
    title: &str,
    field: &str,
    values: [f64; 3],
) {
    let left = if r.w > 291. { 63. } else { 45. };
    c.label(r.part(0., 0., left, 26.), title, 11., DIM);
    let pitch = (r.w - left) / 3.;
    for i in 0..3 {
        let a = r.part(left + i as f32 * pitch, 0., pitch - 3., 26.);
        c.outline(a, 4., if a.has(c.at) { HOVER } else { BG }, EDGE);
        let axis = ["X", "Y", "Z"][i];
        c.label(a.part(5., 0., 10., 26.), axis, 11., [ROSE, MINT, BLUE][i]);
        c.right(
            a.part(14., 0., a.w - 18., 26.),
            &number(values[i]),
            11.,
            WHITE,
        );
        c.hit(
            a,
            format!("field:{scope}:{field}:{i}"),
            format!("{title} {axis}"),
        );
    }
}
pub(crate) fn next_group_name(doc: &Doc) -> String {
    let mut n = 1;
    loop {
        let title = format!("Group {n:02}");
        if !doc
            .project
            .scene
            .nodes
            .values()
            .any(|item| item.name == title)
        {
            return title;
        }
        n += 1;
    }
}

impl Studio {
    pub(crate) fn scene_target(&self) -> Option<Target> {
        if let Some(id) = &self.hierarchy.selected {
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
    pub(crate) fn choose_target(&mut self, target: Target) {
        self.hierarchy.parent_for = None;
        match target {
            Target::Object(id) => self.hierarchy.selected = Some(id),
            Target::Light(id) => {
                self.clear_scene_selection();
                if self.doc.fixture != id || self.multi {
                    self.action(&format!("fixturepick:{id}"))
                }
            }
        }
    }
    pub(crate) fn pick_target(&mut self, target: Target) -> Result<(), String> {
        target.label(&self.doc.project).ok_or("Selection changed")?;
        if let Some(child) = self.hierarchy.parent_for.clone() {
            let keep = !self.hierarchy.inherit_local;
            self.edit("Set parent", |d| {
                let id = child.ensure(&mut d.project)?;
                let parent = target.ensure(&mut d.project)?;
                d.project.scene.reparent(&id, Some(&parent), keep)
            })?;
            self.choose_target(child);
        } else {
            if matches!(target, Target::Light(_)) && !self.multi {
                self.group.clear();
            }
            self.choose_target(target)
        }
        Ok(())
    }
    pub(crate) fn hierarchy_read(&self, x: &str) -> Value {
        let Some(t) = self.scene_target() else {
            return Value::Null;
        };
        let p = &self.doc.project;
        if x == "name" {
            return json!(t.label(p));
        }
        let Ok(pose) = t.pose(p, self.hierarchy.local) else {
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
    pub(crate) fn hierarchy_write(&mut self, x: &str, value: Value) -> Result<(), String> {
        self.hierarchy_guard()?;
        let target = self.scene_target().ok_or("Select a scene object")?;
        let local = self.hierarchy.local;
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
    pub(crate) fn hierarchy_action(&mut self, x: &str) -> Result<(), String> {
        self.hierarchy_guard()?;
        let (op, arg) = x.split_once(':').unwrap_or((x, ""));
        match op {
            "repeat" => self.repeat_action(arg)?,
            "keep" => self.hierarchy.inherit_local = !self.hierarchy.inherit_local,
            "copy" | "mirror" => {
                let target = self.scene_target().ok_or("Select an object")?;
                let mut d = self.doc.clone();
                let source = target.ensure(&mut d.project)?;
                let mirror = op == "mirror";
                let root = branches::duplicate(&mut d, &source, mirror, &self.providers)?;
                let next = match d.project.scene.nodes[&root].fixture.clone() {
                    Some(id) => Target::Light(id),
                    None => Target::Object(root),
                };
                self.commit(
                    d,
                    if mirror {
                        "Mirrored branch across X = 0"
                    } else {
                        "Copied scene object"
                    },
                )?;
                self.choose_target(next);
            }
            "remove-branch" | "confirm-branch" => {
                let Some(Target::Object(root)) = self.scene_target() else {
                    return Err("Select a branch".into());
                };
                if op == "remove-branch" {
                    if arg != root {
                        return Err("Selection changed".into());
                    }
                    let ids = branches::branch(&self.doc, &root)?;
                    let lamps = ids
                        .iter()
                        .filter(|id| self.doc.project.scene.nodes[*id].fixture.is_some())
                        .count();
                    self.menu(vec![
                        (
                            format!("hierarchy:confirm-branch:{}:{root}", self.serial),
                            format!("Delete {} objects and {lamps} fixtures", ids.len() - lamps),
                        ),
                        ("paramcancel".into(), "Cancel".into()),
                    ]);
                } else {
                    if arg != format!("{}:{root}", self.serial) {
                        return Err("Branch changed · review again".into());
                    }
                    self.edit("Removed scene branch", |d| {
                        branches::remove_branch(d, &root)
                    })?;
                    self.hierarchy.marked.clear();
                    self.hierarchy.parent_for = None;
                }
            }
            "parent" => {
                self.hierarchy.parent_for = if self.hierarchy.parent_for.is_none() {
                    self.scene_target()
                } else {
                    None
                }
            }
            "unparent" => {
                let t = self.scene_target().ok_or("Select a child")?;
                let keep = !self.hierarchy.inherit_local;
                self.edit("Clear parent", |d| {
                    let id = t.ensure(&mut d.project)?;
                    d.project.scene.reparent(&id, None, keep)
                })?;
                self.hierarchy.parent_for = None;
            }
            "local" => self.hierarchy.local = !self.hierarchy.local,
            "pick" => self.pick_target(Target::parse(arg)?)?,
            "mark" => {
                let item = Target::parse(arg)?;
                item.label(&self.doc.project).ok_or("Selection changed")?;
                if !self.hierarchy.marked.remove(&item) {
                    self.hierarchy.marked.insert(item);
                }
            }
            "clear" => self.hierarchy.marked.clear(),
            "group" => {
                let items = self.hierarchy.marked.clone();
                let mut next = self.doc.clone();
                let ids = items
                    .iter()
                    .map(|t| t.ensure(&mut next.project))
                    .collect::<Result<Vec<_>, _>>()?;
                let name = next_group_name(&next);
                let id = if ids.is_empty() {
                    next.project.scene.insert(schema_rs::scene::Node::new(
                        name,
                        "group",
                        Default::default(),
                    ))
                } else {
                    next.project.scene.group(&ids, &name)?
                };
                self.commit(next, "Group scene objects")?;
                self.hierarchy.marked.clear();
                self.choose_target(Target::Object(id));
            }
            "delete" => {
                let Some(Target::Object(id)) = self.scene_target() else {
                    return Err("Select a scene object".into());
                };
                if !arg.is_empty() && arg != id {
                    return Err("Selection changed".into());
                }
                self.edit("Removed scene object", |d| d.project.scene.remove(&id))?;
                self.hierarchy.marked.remove(&Target::Object(id));
                // The deleted ID guards against a repeated Delete targeting a fixture.
                self.hierarchy.parent_for = None;
            }
            _ => return Err("Unknown hierarchy command".into()),
        }
        Ok(())
    }
    pub(crate) fn clear_scene_selection(&mut self) {
        self.hierarchy.selected = None;
        self.hierarchy.parent_for = None;
        self.builder.reset_scale();
    }
    pub(crate) fn hierarchy_guard(&self) -> Result<(), String> {
        if self.desk.open && self.desk.locked {
            return Err("Unlock Perform to edit the project".into());
        }
        if self.stagehand_preview_doc().is_some() {
            return Err("Apply or cancel the Stagehand preview before editing".into());
        }
        Ok(())
    }
}
