//! Portable scene graph shared by Studio and the headless engine.
//! Positions are metres. Rotations use the same fixed-axis XYZ turns as fixtures.
use crate::model::{Fixture, Project, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[cfg(test)]
#[path = "scene/tests.rs"]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Transform {
    pub position: [f64; 3],
    pub rotation: [f64; 3],
    pub scale: [f64; 3],
}
impl Default for Transform {
    fn default() -> Self {
        Self {
            position: [0.; 3],
            rotation: [0.; 3],
            scale: [1.; 3],
        }
    }
}

type V = [f64; 3];

/// Position references observe banks in fixture order. An ancestor may have
/// published its current pose while another still has the preceding sample.
/// Resolve from those explicit channels, never from an already composed offset.
pub(crate) struct LivePoses<'a> {
    tree: &'a Scene,
    children: BTreeMap<&'a str, &'a str>,
    channels: BTreeMap<&'a str, (Option<V>, Option<V>)>,
}

impl<'a> LivePoses<'a> {
    pub(crate) fn new(tree: &'a Scene, previous: &'a crate::model::Snapshot) -> Self {
        let children = tree
            .nodes
            .iter()
            .filter_map(|(id, node)| {
                node.parent.as_ref()?;
                Some((node.fixture.as_deref()?, id.as_str()))
            })
            .collect();
        let mut frame = Self {
            tree,
            children,
            channels: BTreeMap::new(),
        };
        for sample in &previous.fixtures {
            frame.publish(&sample.fixture.id, &sample.result);
        }
        frame
    }

    pub(crate) fn publish(&mut self, id: &'a str, bank: &crate::model::Bank) {
        if bank.position.is_some() || bank.rotation.is_some() {
            self.channels.insert(id, (bank.position, bank.rotation));
        } else {
            self.channels.remove(id);
        }
    }

    pub(crate) fn inherited(&self, fixture: &Fixture) -> Option<Transform> {
        if self.channels.is_empty() {
            return None;
        }
        let id = self.children.get(fixture.id.as_str())?;
        self.tree
            .evaluated_world(id, |key| {
                if key == fixture.id {
                    (None, None)
                } else {
                    self.channels.get(key).copied().unwrap_or_default()
                }
            })
            .ok()
    }

    pub(crate) fn position(&self, fixture: &Fixture) -> V {
        self.channels
            .get(fixture.id.as_str())
            .and_then(|c| c.0)
            .or_else(|| self.inherited(fixture).map(|t| t.position))
            .unwrap_or(fixture.position)
    }
}
fn dot(a: V, b: V) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}
fn columns(rotation: V) -> [V; 3] {
    std::array::from_fn(|i| {
        let mut v = [0.; 3];
        v[i] = 1.;
        crate::lighting::world_point(v, [0.; 3], rotation)
    })
}
fn decompose(mut axes: [V; 3]) -> Result<(V, V)> {
    let scales = axes.map(|v| dot(v, v).sqrt());
    for (v, k) in axes.iter_mut().zip(scales) {
        if !k.is_finite() || k < 1e-9 {
            return Err("Singular scene transform".into());
        }
        *v = v.map(|x| x / k);
    }
    let [a, b, c] = axes;
    if [dot(a, b), dot(a, c), dot(b, c)]
        .iter()
        .any(|d| d.abs() > 1e-8)
    {
        return Err(
            "Parenting would shear this object. Use uniform parent scale or align the axes.".into(),
        );
    }
    let cos_y = a[0].hypot(a[1]);
    let y = (-a[2]).atan2(cos_y);
    let (x, z) = if cos_y > 1e-10 {
        (b[2].atan2(c[2]), a[1].atan2(a[0]))
    } else {
        ((-c[1]).atan2(b[1]), 0.)
    };
    Ok(([x, y, z].map(|x| x / std::f64::consts::TAU), scales))
}
impl Transform {
    fn checked(self) -> Result<Self> {
        if self
            .position
            .into_iter()
            .chain(self.rotation)
            .any(|x| !x.is_finite() || x.abs() > 100_000.)
            || self.scale.iter().any(|s| !(1e-9..=100_000.).contains(s))
        {
            return Err("Invalid scene position, rotation or scale".into());
        }
        Ok(self)
    }
    /// Express a world-space edit relative to this parent at the evaluated frame.
    /// Fixture offsets inherit scale, but their optical calibration stays fixed.
    pub fn child_local(self, world: Self, fixture: bool) -> Result<Self> {
        self.convert(world, true, fixture)
    }
    /// Resolve a prospective child without inserting it into the project.
    pub fn child_world(self, local: Self, fixture: bool) -> Result<Self> {
        self.convert(local, false, fixture)
    }
    fn convert(self, mut child: Self, inverse: bool, fixture: bool) -> Result<Self> {
        self.checked()?;
        child.checked()?;
        let axes = columns(self.rotation);
        let apply = |v: V, scale: bool| {
            let k = if scale { self.scale } else { [1.; 3] };
            if inverse {
                std::array::from_fn(|i| dot(v, axes[i]) / k[i])
            } else {
                crate::lighting::world_point(
                    std::array::from_fn(|i| v[i] * k[i]),
                    [0.; 3],
                    self.rotation,
                )
            }
        };
        child.position = if inverse {
            apply(
                std::array::from_fn(|i| child.position[i] - self.position[i]),
                true,
            )
        } else {
            let offset = apply(child.position, true);
            std::array::from_fn(|i| offset[i] + self.position[i])
        };
        // Fixture bodies follow the parent's offset and orientation. Neither a
        // lens angle nor a pixel calibration is scaled along with the scenery.
        let mut basis = columns(child.rotation);
        for (axis, scale) in basis.iter_mut().zip(child.scale) {
            *axis = apply(axis.map(|x| x * scale), !fixture);
        }
        (child.rotation, child.scale) = decompose(basis)?;
        child.checked()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Node {
    pub name: String,
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    #[serde(default)]
    pub local: Transform,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fixture: Option<String>,
    /// Optional provider-specific parameters. Core never interprets these as code.
    #[serde(default, skip_serializing_if = "Value::is_null")]
    pub data: Value,
}
impl Node {
    pub fn new(name: impl Into<String>, kind: impl Into<String>, local: Transform) -> Self {
        Self {
            name: name.into(),
            kind: kind.into(),
            parent: None,
            local,
            fixture: None,
            data: Value::Null,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scene {
    pub version: u32,
    #[serde(default)]
    pub next_id: u64,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub nodes: BTreeMap<String, Node>,
    /// Namespaced JSON documents have their own independent provider versions.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub extensions: BTreeMap<String, Value>,
    /// Omitted entries use schema 1, independently of the host version.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub extension_versions: BTreeMap<String, u32>,
}
impl Default for Scene {
    fn default() -> Self {
        Self {
            version: 1,
            next_id: 0,
            nodes: BTreeMap::new(),
            extensions: BTreeMap::new(),
            extension_versions: BTreeMap::new(),
        }
    }
}
pub(crate) fn valid_namespace(id: &str) -> bool {
    id.len() <= 128
        && id.split('.').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || b"_-".contains(&c))
        })
}
impl Scene {
    pub fn is_empty(&self) -> bool {
        self.version == 1
            && self.next_id == 0
            && self.nodes.is_empty()
            && self.extensions.is_empty()
            && self.extension_versions.is_empty()
    }
    /// Unknown providers may round-trip without loading code. A provider with a
    /// different schema cannot silently reinterpret or replace saved state.
    pub fn extension(&self, namespace: &str, supported: u32) -> Result<Option<&Value>> {
        if !valid_namespace(namespace) || supported == 0 {
            return Err("Invalid extension namespace or version".into());
        }
        let value = self.extensions.get(namespace);
        let stored = self.extension_versions.get(namespace).copied().unwrap_or(1);
        if value.is_some() && stored != supported {
            return Err(format!(
                "Extension {namespace} uses schema {stored}, expected {supported}"
            ));
        }
        Ok(value)
    }
    pub fn extension_mut(&mut self, namespace: &str, supported: u32) -> Result<&mut Value> {
        if self.extension(namespace, supported)?.is_none() && supported != 1 {
            self.extension_versions.insert(namespace.into(), supported);
        }
        Ok(self
            .extensions
            .entry(namespace.into())
            .or_insert_with(|| serde_json::json!({})))
    }
    pub fn remove_extension(&mut self, namespace: &str, supported: u32) -> Result<Option<Value>> {
        self.extension(namespace, supported)?;
        self.extension_versions.remove(namespace);
        Ok(self.extensions.remove(namespace))
    }
    pub fn insert(&mut self, node: Node) -> String {
        loop {
            self.next_id = self.next_id.wrapping_add(1);
            let id = format!("node-{}", self.next_id);
            if !self.nodes.contains_key(&id) {
                self.nodes.insert(id.clone(), node);
                return id;
            }
        }
    }
    fn node(&self, id: &str) -> Result<&Node> {
        self.nodes
            .get(id)
            .ok_or_else(|| format!("Missing scene node {id}"))
    }
    fn path<'a>(&'a self, id: &'a str) -> Result<Vec<&'a str>> {
        let mut branch = vec![];
        let mut cursor = Some(id);
        while let Some(key) = cursor {
            if branch.contains(&key) {
                return Err("Scene parenting would create a cycle".into());
            }
            if branch.len() == 128 {
                return Err("Scene hierarchy exceeds 128 levels".into());
            }
            branch.push(key);
            cursor = self.node(key)?.parent.as_deref();
        }
        Ok(branch)
    }
    pub fn world(&self, id: &str) -> Result<Transform> {
        self.evaluated_world(id, |_| (None, None))
    }
    /// Explicit evaluated fixture channels are world-space overrides. Missing
    /// channels inherit the resolved pose, even across empty and provider nodes.
    pub fn evaluated_world(
        &self,
        id: &str,
        sample: impl Fn(&str) -> (Option<V>, Option<V>),
    ) -> Result<Transform> {
        let mut result = None;
        for key in self.path(id)?.into_iter().rev() {
            let n = &self.nodes[key];
            let mut pose = match result {
                None => n.local.checked()?,
                Some(parent) => Transform::child_world(parent, n.local, n.fixture.is_some())?,
            };
            if let Some(f) = n.fixture.as_deref() {
                let (position, rotation) = sample(f);
                pose.position = position.unwrap_or(pose.position);
                pose.rotation = rotation.unwrap_or(pose.rotation);
            }
            result = Some(pose.checked()?);
        }
        result.ok_or_else(|| "Missing scene node".into())
    }
    /// Resolve after all banks are available, independent of fixture evaluation
    /// order. Only update the transient snapshot pose. A parent must never add
    /// pan/tilt channels to the child's output bank or a sample to undo history.
    pub(crate) fn evaluate(&self, snap: &mut crate::model::Snapshot) {
        if self.nodes.is_empty()
            || !snap
                .fixtures
                .iter()
                .any(|f| f.result.position.is_some() || f.result.rotation.is_some())
        {
            return;
        }
        let samples: BTreeMap<_, _> = snap
            .fixtures
            .iter()
            .enumerate()
            .map(|(i, f)| {
                (
                    f.fixture.id.clone(),
                    (i, f.result.position, f.result.rotation),
                )
            })
            .collect();
        for (id, node) in &self.nodes {
            if node.parent.is_none() {
                continue;
            }
            let Some((i, _, _)) = node.fixture.as_ref().and_then(|f| samples.get(f)) else {
                continue;
            };
            match self.evaluated_world(id, |f| {
                samples.get(f).map_or((None, None), |(_, p, r)| (*p, *r))
            }) {
                Ok(world) => {
                    let sample = &mut snap.fixtures[*i];
                    if sample.result.position.is_none() {
                        sample.fixture.position = world.position;
                    }
                    if sample.result.rotation.is_none() {
                        sample.fixture.rotation = world.rotation;
                    }
                }
                Err(e) => snap.diagnostics.push(format!("Scene {id}: {e}")),
            }
        }
    }
    fn local(&self, id: &str, parent: Option<&str>, world: Transform) -> Result<Transform> {
        let node = self.node(id)?;
        match parent {
            None => world.checked(),
            Some(key) => self.world(key)?.child_local(world, node.fixture.is_some()),
        }
    }
    pub fn set_world(&mut self, id: &str, world: Transform) -> Result<()> {
        let local = self.local(id, self.node(id)?.parent.as_deref(), world)?;
        let node = self.nodes.get_mut(id).unwrap();
        node.local = local;
        Ok(())
    }
    pub fn reparent(&mut self, id: &str, parent: Option<&str>, keep_world: bool) -> Result<()> {
        if let Some(key) = parent {
            let path = self.path(key)?;
            if path.contains(&id) {
                return Err("Scene parenting would create a cycle".into());
            }
            if path.len() >= 128 {
                return Err("Scene hierarchy exceeds 128 levels".into());
            }
        }
        let current = self.node(id)?;
        if current.parent.as_deref() == parent {
            return Ok(());
        }
        let local = if keep_world {
            self.local(id, parent, self.world(id)?)?
        } else {
            current.local
        };
        let node = self.nodes.get_mut(id).unwrap();
        node.parent = parent.map(str::to_owned);
        node.local = local;
        Ok(())
    }
    /// Insert one pivot around the outermost selected branches. Work on a
    /// candidate so a failed inverse or a depth violation cannot detach siblings.
    pub fn group(&mut self, ids: &[String], name: &str) -> Result<String> {
        if self.nodes.len() >= 16_384 || name.len() > 512 || name.chars().any(char::is_control) {
            return Err("Invalid group name or scene at capacity".into());
        }
        let selected: BTreeSet<_> = ids.iter().map(String::as_str).collect();
        let mut roots = Vec::new();
        for &id in &selected {
            if !self
                .path(id)?
                .iter()
                .skip(1)
                .any(|key| selected.contains(key))
            {
                roots.push(id);
            }
        }
        let first = *roots.first().ok_or("Select objects to group")?;
        let common = self.node(first)?.parent.as_deref().filter(|&parent| {
            roots
                .iter()
                .all(|id| self.nodes[*id].parent.as_deref() == Some(parent))
        });
        let mut pivot = Node::new(name, "group", Transform::default());
        pivot.parent = common.map(str::to_owned);
        for id in &roots {
            let pose = if common.is_some() {
                self.node(id)?.local
            } else {
                self.world(id)?
            };
            for (v, x) in pivot.local.position.iter_mut().zip(pose.position) {
                *v += x / roots.len() as f64;
            }
        }
        let mut candidate = self.clone();
        let group = candidate.insert(pivot);
        for id in roots {
            candidate.reparent(id, Some(&group), true)?;
        }
        for id in candidate.nodes.keys() {
            candidate.world(id)?;
        }
        *self = candidate;
        Ok(group)
    }
    pub fn remove(&mut self, id: &str) -> Result<()> {
        let parent = self.node(id)?.parent.clone();
        let mut children = vec![];
        for (key, node) in &self.nodes {
            if node.parent.as_deref() == Some(id) {
                children.push((
                    key.clone(),
                    self.local(key, parent.as_deref(), self.world(key)?)?,
                ));
            }
        }
        self.nodes.remove(id);
        for (key, local) in children {
            let node = self.nodes.get_mut(&key).unwrap();
            node.parent.clone_from(&parent);
            node.local = local;
        }
        Ok(())
    }
    pub fn duplicate(&mut self, id: &str) -> Result<String> {
        self.node(id)?;
        let mut subtree = vec![];
        for (key, node) in &self.nodes {
            let path = self.path(key)?;
            if path.contains(&id) {
                if node.fixture.is_some() {
                    return Err("Duplicate linked fixtures through fixture setup".into());
                }
                subtree.push((path.len(), key.clone(), node.clone()));
            }
        }
        subtree.sort_by_key(|(depth, _, _)| *depth);
        let mut remap = BTreeMap::new();
        for (_, key, mut node) in subtree {
            if key != id {
                node.parent = node.parent.and_then(|p| remap.get(&p).cloned());
            }
            remap.insert(key, self.insert(node));
        }
        Ok(remap[id].clone())
    }
    pub fn fixture_node(&self, fixture: &str) -> Option<&str> {
        self.nodes
            .iter()
            .find(|(_, n)| n.fixture.as_deref() == Some(fixture))
            .map(|(id, _)| id.as_str())
    }
    pub fn validate(&self, fixtures: &[Fixture]) -> Result<()> {
        if self.version != 1 {
            return Err(format!("Unknown scene version {}", self.version));
        }
        if self.nodes.len() > 16_384 {
            return Err("Too many scene objects".into());
        }
        let valid_key =
            |s: &str| !s.is_empty() && s.len() <= 256 && !s.chars().any(char::is_control);
        if self.extensions.keys().any(|k| !valid_namespace(k))
            || self
                .extension_versions
                .iter()
                .any(|(k, v)| *v == 0 || !self.extensions.contains_key(k))
        {
            return Err("Invalid extension namespace or version".into());
        }
        let mut linked = BTreeSet::new();
        for (id, n) in &self.nodes {
            if !valid_key(id)
                || !valid_key(&n.kind)
                || n.name.chars().any(char::is_control)
                || n.name.len() > 512
            {
                return Err("Invalid scene node identity".into());
            }
            if let Some(f) = &n.fixture {
                if !linked.insert(f) || !fixtures.iter().any(|x| x.id == *f) {
                    return Err(format!("Missing or duplicate fixture link {f}"));
                }
            }
            self.world(id)?;
        }
        Ok(())
    }
}

impl Project {
    pub fn ensure_fixture_node(&mut self, fixture_id: &str) -> Result<String> {
        let f = self
            .fixtures
            .iter()
            .find(|f| f.id == fixture_id)
            .ok_or("Unknown fixture")?;
        if let Some(id) = self.scene.fixture_node(fixture_id) {
            return Ok(id.into());
        }
        let mut node = Node::new(
            &f.name,
            "fixture",
            Transform {
                position: f.position,
                rotation: f.rotation,
                ..Default::default()
            },
        );
        node.fixture = Some(f.id.clone());
        Ok(self.scene.insert(node))
    }
    /// Update the engine projection from local transforms, preserving authored
    /// fixture data unrelated to placement.
    pub fn project_scene(&mut self) -> Result<()> {
        self.scene.validate(&self.fixtures)?;
        for (id, node) in &self.scene.nodes {
            if let Some(f) = node.fixture.as_ref() {
                let pose = self.scene.world(id)?;
                let fixture = self
                    .fixtures
                    .iter_mut()
                    .find(|x| x.id == *f)
                    .ok_or("Missing linked fixture")?;
                fixture.position = pose.position;
                fixture.rotation = pose.rotation;
            }
        }
        Ok(())
    }
    /// Reconcile a candidate with the previous editor revision. A direct
    /// fixture edit is a world-space edit. Unedited descendants follow their
    /// parents. Parents are processed first for mixed selections.
    pub fn sync_scene(&mut self, before: &Project) -> Result<()> {
        self.sync_fixture_nodes(&before.fixtures)
    }
    pub(crate) fn sync_fixture_nodes(&mut self, before: &[Fixture]) -> Result<()> {
        if self.scene.nodes.is_empty() {
            return Ok(());
        }
        let mut changed = vec![];
        for old in before {
            let Some(id) = self.scene.fixture_node(&old.id).map(str::to_string) else {
                continue;
            };
            if let Some(f) = self.fixtures.iter().find(|f| f.id == old.id) {
                if f.name != old.name {
                    self.scene
                        .nodes
                        .get_mut(&id)
                        .unwrap()
                        .name
                        .clone_from(&f.name)
                }
                if f.position != old.position || f.rotation != old.rotation {
                    changed.push((self.scene.path(&id)?.len(), id, f.position, f.rotation))
                }
            } else {
                self.scene.remove(&id)?
            }
        }
        changed.sort_by_key(|(depth, ..)| *depth);
        for (_, id, position, rotation) in changed {
            let pose = self.scene.world(&id)?;
            if position != pose.position || rotation != pose.rotation {
                self.scene.set_world(
                    &id,
                    Transform {
                        position,
                        rotation,
                        ..pose
                    },
                )?;
            }
        }
        self.project_scene()
    }
}
