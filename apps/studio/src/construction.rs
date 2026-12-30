//! Build the Stage mesh from portable scene nodes. No GPU objects enter a project.
use crate::{
    scenery::{Model, Part, Placement},
    *,
};
use schema_rs::scene::{Node as Object, Transform};
mod classic;
pub(crate) use classic::Review as ClassicReview;
mod imported;
type Vertex = [f32; 12];
fn move_instances(
    model: &mut Model,
    before: &BTreeMap<String, Object>,
    after: &BTreeMap<String, Object>,
) -> bool {
    if before.len() != after.len() || model.motion.items.is_empty() {
        return false;
    }
    for (key, n) in after {
        let Some(old) = before.get(key) else {
            return false;
        };
        if old == n {
            continue;
        }
        if !model.motion.items.contains_key(key)
            || n.kind != old.kind
            || n.data != old.data
            || (n.kind != "glb" && !temple_mesh(&n.kind) && n.local.scale != old.local.scale)
        {
            return false;
        }
    }
    let (mut lo, mut hi) = *model.motion.fixed.get_or_insert_with(|| {
        let mut lo = V::splat(f32::INFINITY);
        let mut hi = -lo;
        for p in &model.parts {
            if p.instances != (0..1) {
                continue;
            }
            for index in p.range.clone() {
                let point = xyz(model.vertices[model.indices[index as usize] as usize]);
                lo = lo.min(point);
                hi = hi.max(point);
            }
        }
        (lo, hi)
    });
    for (id, binding) in &model.motion.items {
        let n = &after[id];
        let matrix = if let Some(shift) = binding.shift {
            mesh_matrix(n, n.local) * shift
        } else {
            kit_pose(n)
        };
        model.instances[binding.slot] = matrix.to_cols_array_2d();
        let (min, max) = Model::instance_bounds(matrix, binding.lo, binding.hi);
        lo = lo.min(min);
        hi = hi.max(max);
    }
    model.min = lo;
    model.max = hi;
    true
}
fn kit_pose(n: &Object) -> Mat4 {
    let mut pose = n.local;
    if !temple_mesh(&n.kind) {
        pose.scale = [1.; 3]
    }
    mat(pose)
}
#[derive(Default)]
pub(crate) struct Geometry {
    pub(crate) imports: BTreeMap<String, Model>,
    module_keys: Vec<String>,
    kit: Option<Kit>,
    last: BTreeMap<String, Object>,
    generation: u64,
    viewer: Option<Model>,
    combined: bool,
}
#[derive(Default)]
struct Piece {
    // Indices into the shared GLB, grouped by material.
    faces: BTreeMap<usize, Vec<u32>>,
    pivot: V,
    size: V,
}
struct Kit {
    source: Model,
    original: Vec<Piece>,
    parts: BTreeMap<&'static str, Piece>,
}
impl Default for Kit {
    fn default() -> Self {
        // Procedural boxes and domes need a material even in a bare workspace.
        let mut source = Model::default();
        source.parts.push(Part {
            instances: 0..1,
            range: 0..0,
            factors: [
                [0.74, 0.63, 0.49, 1.],
                [0.; 4],
                [0., 0.84, -1., 0.],
                [0., 0., 1., 0.],
            ],
            textures: [None; 5],
            wrap: [gltf::texture::WrappingMode::Repeat; 2],
        });
        Self {
            source,
            original: vec![],
            parts: BTreeMap::new(),
        }
    }
}
fn xyz(a: Vertex) -> V {
    v(a[0], a[1], a[2])
}
impl Piece {
    fn measure(&mut self, m: &Model) {
        let (mut lo, mut hi) = (V::splat(f32::INFINITY), V::splat(f32::NEG_INFINITY));
        for &idx in self.faces.values().flatten() {
            let x = xyz(m.vertices[idx as usize]);
            lo = lo.min(x);
            hi = hi.max(x)
        }
        self.pivot = (lo + hi) * 0.5;
        self.pivot.y = lo.y;
        self.size = (hi - lo).max(V::splat(0.015));
    }
}
#[cfg(feature = "bundled-temple")]
pub(crate) const INSTALLED: Option<&[u8]> = Some(include_bytes!("../assets/temple/temple.glb"));
#[cfg(not(feature = "bundled-temple"))]
pub(crate) const INSTALLED: Option<&[u8]> = None;
pub(crate) const NEED_KIT: &str =
    "Open a portable project containing the Temple kit to use Temple modules";
pub(crate) fn verified_kit(bytes: &[u8]) -> bool {
    bytes.len() == 2646968
        && schema_rs::project_folder::archive::digest(bytes)
            == "4e42d9189f79ef4c7bee938e19a4b910e83c1aa90ca2fd70c7df880c2d7ed4b9"
}
pub(crate) fn temple_mesh(kind: &str) -> bool {
    matches!(
        kind,
        "temple-original"
            | "column"
            | "short"
            | "tall"
            | "door"
            | "panel"
            | "corner"
            | "lintel"
            | "canopy"
    )
}
impl Kit {
    fn read(bytes: &[u8]) -> Result<Self, String> {
        // The slicing table below is valid only for this exact mesh.
        if !verified_kit(bytes) {
            return Err("Unsupported Temple kit revision".into());
        }
        let source = Model::read(bytes)?;
        let mut original = Vec::<Piece>::new();
        let mut keys = BTreeMap::new();
        for (part, mat) in source.parts.iter().enumerate() {
            let face = &source.indices[mat.range.start as usize..mat.range.end as usize];
            for (j, t) in face.chunks_exact(3).enumerate() {
                let a = source.vertices[t[0] as usize];
                let [x, y, z] = [
                    xyz(a),
                    xyz(source.vertices[t[1] as usize]),
                    xyz(source.vertices[t[2] as usize]),
                ];
                let center = (x.min(y).min(z) + x.max(y).max(z)) * 0.5 - v(a[3], a[4], a[5]) * 0.05;
                let key = if part == 2 {
                    format!("door-{}", j / 2)
                } else {
                    format!(
                        "{},{}",
                        (center.x / 1.2).floor() as i32,
                        ((center.z - 0.02) / 1.2).floor() as i32
                    )
                };
                let idx = *keys.entry(key).or_insert_with(|| {
                    original.push(Piece::default());
                    original.len() - 1
                });
                original[idx]
                    .faces
                    .entry(part)
                    .or_default()
                    .extend_from_slice(t);
            }
        }
        for item in &mut original {
            item.measure(&source)
        }
        let mut parts = BTreeMap::new();
        for (kind, material, first, count) in [
            ("column", 0, 145, 5),
            ("short", 0, 7, 5),
            ("tall", 0, 17, 5),
            ("door", 2, 1, 1),
            ("panel", 0, 161, 6),
            ("corner", 0, 155, 12),
            ("lintel", 0, 203, 6),
            ("canopy", 0, 145, 1),
        ] {
            let mut p = Piece::default();
            let start = source.parts[material].range.start as usize + first * 6;
            p.faces
                .insert(material, source.indices[start..start + count * 6].to_vec());
            p.measure(&source);
            parts.insert(kind, p);
        }
        Ok(Self {
            source,
            original,
            parts,
        })
    }
}
pub(crate) fn mat(t: Transform) -> Mat4 {
    let vec = |a: [f64; 3]| V::from_array(a.map(|x| x as f32));
    let [x, y, z] = t.rotation.map(|r| r as f32 * std::f32::consts::TAU);
    Mat4::from_scale_rotation_translation(
        vec(t.scale),
        glam::Quat::from_euler(glam::EulerRot::ZYX, z, y, x),
        vec(t.position),
    )
}
fn push(model: &mut Model, m: Mat4, normal: Mat4, mut a: Vertex) {
    let pt = m.transform_point3(xyz(a));
    let n = normal
        .transform_vector3(v(a[3], a[4], a[5]))
        .normalize_or_zero();
    a[..3].copy_from_slice(&pt.to_array());
    a[3..6].copy_from_slice(&n.to_array());
    model.min = model.min.min(pt);
    model.max = model.max.max(pt);
    model.indices.push(model.vertices.len() as u32);
    model.vertices.push(a);
}
// Three timber beams share the door's pivot, including mirrored and parented doors.
fn door_frame(out: &mut Model, size: V, m: Mat4) {
    let span = size.x.max(size.z);
    let along = if size.x > size.z { V::X } else { V::Z };
    let normal = m.inverse().transpose();
    let order = if m.determinant() < 0. {
        [0, 2, 1, 0, 3, 2]
    } else {
        [0, 1, 2, 0, 2, 3]
    };
    for side in [-1., 0., 1.] {
        let top = side == 0.;
        let width = if top { span + 0.072 } else { 0.072 };
        let height = if top { 0.085 } else { size.y };
        let center = along * (side * span * 0.5) + V::Y * if top { size.y } else { size.y * 0.5 };
        let half = (v(0.1, height, 0.1) + along * (width - 0.1)) * 0.5;
        for (axis, u, w) in [(V::X, V::Y, V::Z), (V::Y, V::Z, V::X), (V::Z, V::X, V::Y)] {
            for sign in [-1., 1.] {
                let n = axis * sign;
                let a = u * sign;
                for i in order {
                    let pt = center + half * (n + [-a - w, a - w, a + w, -a + w][i]);
                    push(
                        out,
                        m,
                        normal,
                        [pt.x, pt.y, pt.z, n.x, n.y, n.z, 0., 0., 1., 1., 1., 1.],
                    );
                }
            }
        }
    }
}

fn shape(out: &mut Model, obj: &Object, t: Transform) {
    let mirrored = obj.data["mirrorX"] == true;
    let m = mesh_matrix(obj, t);
    let normal = m.inverse().transpose();
    let mut quad = |q: [V; 4], width: f32, height: f32| {
        let n = (q[1] - q[0]).cross(q[3] - q[0]).normalize_or_zero();
        for i in if mirrored {
            [0, 2, 1, 0, 3, 2]
        } else {
            [0, 1, 2, 0, 2, 3]
        } {
            let u = if i == 1 || i == 2 { width } else { 0. };
            let w = if i < 2 { height } else { 0. };
            let pt = q[i];
            push(
                out,
                m,
                normal,
                [pt.x, pt.y, pt.z, n.x, n.y, n.z, u, w, 1., 1., 1., 1.],
            );
        }
    };
    let [sx, sy, sz] = t.scale.map(|x| x as f32);
    if matches!(obj.kind.as_str(), "box" | "open-box") {
        for (axis, side, width) in [(V::X, V::Z, sz), (V::Z, V::X, sx)] {
            for sign in [-1., 1.] {
                let a = (axis * sign - side) * 0.6;
                let b = a + side * 1.2;
                let up = V::Y * 1.2;
                quad([a, b, b + up, a + up], width, sy * 0.5);
            }
        }
        for h in [0., 1.2] {
            if h > 0. && obj.kind == "open-box" {
                continue;
            }
            quad(
                [
                    v(-0.6, h, -0.6),
                    v(0.6, h, -0.6),
                    v(0.6, h, 0.6),
                    v(-0.6, h, 0.6),
                ],
                sx,
                sz * 0.5,
            )
        }
    } else {
        let arches = obj.kind == "dome";
        let count = if arches {
            obj.data["segments"].as_u64().unwrap_or(16).clamp(1, 64) as usize
        } else {
            48
        };
        let step = std::f32::consts::PI
            / if arches {
                count as f32
            } else {
                count as f32 * 0.5
            };
        for i in 0..count {
            let angle = i as f32 * step;
            let end = if arches { 32 } else { 16 };
            let point = |j: usize, edge: f32| {
                let (s, c) = (j as f32 * std::f32::consts::PI / 32.).sin_cos();
                let (a, b) = (angle + if arches { 0. } else { edge * step }).sin_cos();
                let off = if arches { (edge - 0.5) * 0.07 } else { 0. };
                v(c * b * 1.2 - off * a, s * 1.2, c * a * 1.2 + off * b)
            };
            for j in 0..end {
                quad(
                    [
                        point(j, 0.),
                        point(j, 1.),
                        point(j + 1, 1.),
                        point(j + 1, 0.),
                    ],
                    if arches { 0.06 } else { 0.15 },
                    0.06 * sy,
                )
            }
        }
    }
}
// Local dimensions, before the scene hierarchy applies rotation and scale.
pub(crate) fn top_bounds(doc: &Doc, node: &Object) -> Result<[f64; 3], String> {
    if temple_mesh(&node.kind) {
        // The verified kit has a single revision. Keep just the measurements
        // so a multi-light proposal never decodes a texture per placement.
        type Bounds = (BTreeMap<&'static str, [f64; 3]>, Vec<[f64; 3]>);
        static SIZES: std::sync::OnceLock<Bounds> = std::sync::OnceLock::new();
        let bytes = doc.temple_pack.as_deref().or(INSTALLED).ok_or(NEED_KIT)?;
        if SIZES.get().is_none() {
            let kit = Kit::read(bytes)?;
            let size = |p: &Piece| {
                let mut bounds = p.size.to_array().map(f64::from);
                if p.faces.contains_key(&2) {
                    bounds[1] += 0.0425;
                }
                bounds
            };
            let _ = SIZES.set((
                kit.parts.iter().map(|(&key, p)| (key, size(p))).collect(),
                kit.original.iter().map(size).collect(),
            ));
        }
        let (parts, original) = SIZES.get().unwrap();
        return if node.kind == "temple-original" {
            node.data["source"]
                .as_u64()
                .and_then(|i| original.get(i as usize))
        } else {
            parts.get(node.kind.as_str())
        }
        .copied()
        .ok_or("Missing Temple piece".into());
    }
    if node.kind == "glb" {
        let size = [0usize, 1, 2].map(|i| node.data["size"][i].as_f64().unwrap_or(0.));
        if size[1] <= 0. {
            return Err("Missing mesh height".into());
        }
        return Ok(size);
    }
    Ok([1.2; 3])
}
fn mesh_matrix(node: &Object, world: Transform) -> Mat4 {
    let mut matrix = mat(world);
    if node.data["mirrorX"] == true {
        matrix.x_axis = -matrix.x_axis;
    }
    matrix
}
fn render(
    kit: &Kit,
    nodes: &BTreeMap<String, Object>,
    viewer: Option<&Model>,
) -> Result<Model, String> {
    render_with_motion(kit, nodes, viewer, &BTreeSet::new())
}
fn render_with_motion(
    kit: &Kit,
    nodes: &BTreeMap<String, Object>,
    viewer: Option<&Model>,
    moving: &BTreeSet<String>,
) -> Result<Model, String> {
    let mut out = Model {
        motion: Default::default(),
        instances: vec![Mat4::IDENTITY.to_cols_array_2d()],
        vertices: vec![],
        indices: vec![],
        images: kit.source.images.clone(),
        parts: vec![],
        min: V::splat(f32::INFINITY),
        max: V::splat(f32::NEG_INFINITY),
    };
    if let Some(v) = viewer {
        out.images.extend(v.images.iter().cloned())
    }
    use crate::builder::finish;
    let mut batches = BTreeMap::<(usize, bool), Vec<(&String, &Object)>>::new();
    for (id, node) in nodes {
        if !finish::supported(node) || node.kind == "glb" || node.data["hidden"] == true {
            continue;
        }
        let index = finish::current(node).unwrap_or_default();
        let solid = index != 0 && !temple_mesh(&node.kind);
        batches.entry((index, solid)).or_default().push((id, node));
    }
    let mut expanded = 0;
    for ((index, solid), batch) in batches {
        // Share one local mesh per compatible set. Mirrored pieces bake the
        // flipped winding once. Shape UVs depend on the authored dimensions.
        let mut sets = BTreeMap::new();
        for (id, n) in batch {
            let uv_scale = if temple_mesh(&n.kind) {
                [0; 3]
            } else {
                n.local.scale.map(f64::to_bits)
            };
            let key = (
                &n.kind,
                n.data["source"].as_u64(),
                n.data["segments"].as_u64(),
                n.data["mirrorX"] == true,
                uv_scale,
            );
            sets.entry(key).or_insert_with(Vec::new).push((id, n));
        }
        // Give small sets of individually placed modules the same transform
        // path as repeated modules. Keep source sections and large groups of
        // unique shapes batched to bound the draw count.
        let individual = sets
            .values()
            .filter(|nodes| nodes.len() == 1 && nodes[0].1.data["source"].is_null())
            .count()
            <= 8;
        let mut singles = vec![];
        let mut groups = vec![];
        for nodes in sets.into_values() {
            if nodes.len() == 1
                && (!individual || !nodes[0].1.data["source"].is_null())
                && !moving.contains(nodes[0].0)
            {
                singles.push(nodes[0]);
            } else {
                groups.push((nodes, true));
            }
        }
        if !singles.is_empty() {
            groups.push((singles, false))
        }
        for (group, repeated) in groups {
            let first = out.parts.len();
            let vertex_start = out.vertices.len();
            let bounds = (out.min, out.max);
            if repeated {
                out.min = V::splat(f32::INFINITY);
                out.max = V::splat(f32::NEG_INFINITY);
            }
            let mut pieces = vec![];
            let mut shapes = vec![];
            for &(_, node) in group.iter().take(if repeated { 1 } else { group.len() }) {
                let world = if repeated {
                    Transform {
                        scale: if temple_mesh(&node.kind) {
                            [1.; 3]
                        } else {
                            node.local.scale
                        },
                        ..Default::default()
                    }
                } else {
                    node.local
                };
                if matches!(node.kind.as_str(), "dome" | "box" | "open-box" | "shell") {
                    shapes.push((node, world));
                    continue;
                }
                let p = if node.kind == "temple-original" {
                    node.data["source"]
                        .as_u64()
                        .and_then(|i| kit.original.get(i as usize))
                } else {
                    kit.parts.get(node.kind.as_str())
                };
                if let Some(p) = p {
                    pieces.push((
                        p,
                        mesh_matrix(node, world) * Mat4::from_translation(-p.pivot),
                    ))
                }
            }
            for (i, material) in kit.source.parts.iter().enumerate() {
                let start = out.indices.len() as u32;
                for &(piece, m) in &pieces {
                    if let Some(idx) = piece.faces.get(&i) {
                        let normal = m.inverse().transpose();
                        let reversed = m.determinant() < 0.;
                        for tri in idx.chunks_exact(3) {
                            for i in if reversed { [0, 2, 1] } else { [0, 1, 2] } {
                                push(&mut out, m, normal, kit.source.vertices[tri[i] as usize])
                            }
                        }
                    }
                }
                if i == 0 {
                    for &(node, t) in &shapes {
                        if out.vertices.len() > 1_450_000 {
                            return Err("Stage geometry exceeds the preview budget".into());
                        }
                        shape(&mut out, node, t)
                    }
                }
                if out.indices.len() as u32 > start {
                    let mut factors = material.factors;
                    factors[3][2] = 1.;
                    factors[1][3] = 0.;
                    out.parts.push(Part {
                        instances: 0..1,
                        range: start..out.indices.len() as u32,
                        factors,
                        textures: material.textures,
                        wrap: material.wrap,
                    });
                }
            }
            let start = out.indices.len() as u32;
            for &(piece, m) in &pieces {
                if piece.faces.contains_key(&2) {
                    door_frame(
                        &mut out,
                        piece.size,
                        m * Mat4::from_translation(piece.pivot),
                    );
                }
            }
            if out.indices.len() as u32 > start {
                out.parts.push(Part {
                    instances: 0..1,
                    range: start..out.indices.len() as u32,
                    factors: [
                        [0.503, 0.250, 0.095, 1.],
                        [0.; 4],
                        [0., 0.85, -1., 0.],
                        [0.; 4],
                    ],
                    textures: [None; 5],
                    wrap: [gltf::texture::WrappingMode::Repeat; 2],
                });
            }
            let count = out.vertices.len() - vertex_start;
            expanded += count * if repeated { group.len() } else { 1 };
            if expanded > 1_500_000 {
                return Err("Stage geometry exceeds the preview budget".into());
            }
            let instances = if repeated {
                let (lo, hi) = (out.min, out.max);
                (out.min, out.max) = bounds;
                if count == 0 {
                    continue;
                }
                let start = out.instances.len() as u32;
                for (id, n) in group {
                    out.motion.items.insert(
                        id.clone(),
                        Placement {
                            slot: out.instances.len(),
                            lo,
                            hi,
                            shift: None,
                        },
                    );
                    out.add_instance(kit_pose(n), lo, hi);
                }
                start..out.instances.len() as u32
            } else {
                0..1
            };
            for part in &mut out.parts[first..] {
                part.instances = instances.clone();
                finish::apply(part, index, solid);
            }
        }
    }
    if let Some(v) = viewer {
        let offset = out.vertices.len() as u32;
        let base = out.indices.len() as u32;
        out.vertices.extend_from_slice(&v.vertices);
        out.indices.extend(v.indices.iter().map(|i| i + offset));
        out.min = out.min.min(v.min);
        out.max = out.max.max(v.max);
        for p in &v.parts {
            out.parts.push(Part {
                instances: 0..1,
                range: base + p.range.start..base + p.range.end,
                factors: p.factors,
                textures: p.textures.map(|t| t.map(|i| i + kit.source.images.len())),
                wrap: p.wrap,
            });
        }
    }
    Ok(out)
}
impl Studio {
    pub(crate) fn builder_light(&self, id: &str) -> Option<f32> {
        let p = &self.stagehand_preview_doc().unwrap_or(&self.doc).project;
        p.scene
            .fixture_node(id)
            .map(|_| crate::builder::angle(p, id))
    }
    pub(crate) fn release_builder_geometry(&mut self) {
        let cache = std::mem::take(&mut self.construction);
        if cache.combined && cache.generation == self.scenery.generation {
            self.scenery.model = cache.viewer;
            self.scenery.generation += 1;
        }
    }
    pub(crate) fn refresh_geometry(&mut self) -> Result<(), String> {
        let cache = &mut self.construction;
        let changed = cache.generation != self.scenery.generation;
        if changed {
            cache.combined = false;
            cache.viewer = None;
        }
        let doc = self.stagehand_preview_doc().unwrap_or(&self.doc);
        // Repair, undo and redo can change availability without changing a
        // single node. Compare content addresses, never mesh bytes per frame.
        let resources_changed = !self.construction.module_keys.iter().eq(doc.modules.keys());
        let pack = doc.temple_pack.clone();
        let preview = self.dragged_mesh().map(|(id, pose)| {
            let mut tree = doc.project.scene.clone();
            if let Some(node) = tree.nodes.get_mut(&id) {
                node.local = pose;
            }
            tree
        });
        let tree = preview.as_ref().unwrap_or(&doc.project.scene);
        // Most frames only change lighting. Avoid cloning the whole scene tree
        // and its material metadata just to rediscover static scenery.
        if !changed && !resources_changed {
            let meshes = tree
                .nodes
                .iter()
                .filter(|(_, n)| n.fixture.is_none() && n.kind != "group");
            let mut count = 0;
            let stable = meshes.into_iter().all(|(key, node)| {
                count += 1;
                node.parent.is_none() && self.construction.last.get(key) == Some(node)
            });
            if stable && count == self.construction.last.len() {
                return Ok(());
            }
        }
        // Only mesh poses invalidate the shadow atlas. Fixture motion without
        // mesh descendants needs to invalidate just its own projection.
        let mut scene = BTreeMap::new();
        for (id, node) in &tree.nodes {
            if node.fixture.is_some() || node.kind == "group" {
                continue;
            }
            let mut part = node.clone();
            if node.parent.is_some() {
                part.local = self.stage_world(tree, id)?;
            }
            scene.insert(id.clone(), part);
        }
        if !changed && !resources_changed && self.construction.last == scene {
            return Ok(());
        }
        let resources = doc.modules.clone();
        let cache = &mut self.construction;
        if resources_changed {
            cache.module_keys = resources.keys().cloned().collect();
            cache.imports.retain(|k, _| resources.contains_key(k));
        }
        if !changed
            && !resources_changed
            && cache.combined
            && let Some(model) = self.scenery.model.as_mut()
            && move_instances(model, &cache.last, &scene)
        {
            cache.last = scene;
            self.scenery.generation += 1;
            cache.generation = self.scenery.generation;
            return Ok(());
        }
        let has_mesh = !scene.is_empty();
        // Unique original sections normally share a static batch. On the
        // first movement split out just the moving pieces. Later frames use
        // move_instances, including during undo and multi-object drags.
        let mut moving = BTreeSet::new();
        if !changed && cache.combined {
            for (id, node) in &scene {
                if cache
                    .last
                    .get(id)
                    .is_some_and(|old| old.local != node.local)
                {
                    moving.insert(id.clone());
                    if moving.len() > 8 {
                        // Bound the extra draw calls for large group edits.
                        moving.clear();
                        break;
                    }
                }
            }
        }
        cache.last = scene;
        if !has_mesh {
            cache.imports.clear();
            if cache.combined {
                self.scenery.model = cache.viewer.take();
                self.scenery.generation += 1;
                cache.combined = false;
            }
            cache.generation = self.scenery.generation;
            return Ok(());
        }
        if cache.kit.is_none() {
            if let Some(bytes) = pack.as_deref().or(INSTALLED) {
                cache.kit = Some(Kit::read(bytes)?);
            } else if cache.last.values().any(|n| temple_mesh(&n.kind)) {
                return Err(NEED_KIT.into());
            }
        }
        if !cache.combined {
            cache.viewer = self.scenery.model.take();
        }
        let mut model = render_with_motion(
            cache.kit.as_ref().unwrap_or_else(|| {
                static PLAIN: std::sync::OnceLock<Kit> = std::sync::OnceLock::new();
                PLAIN.get_or_init(Kit::default)
            }),
            &cache.last,
            cache.viewer.as_ref(),
            &moving,
        )?;
        let issue = imported::append(&mut model, &cache.last, &mut cache.imports, &resources);
        self.scenery.model = (!model.indices.is_empty()).then_some(model);
        self.scenery.generation += 1;
        self.construction.combined = true;
        self.construction.generation = self.scenery.generation;
        if let Some(issue) = issue {
            return Err(issue);
        }
        Ok(())
    }
    pub(crate) fn temple_doc(&mut self) -> Result<Doc, String> {
        let mut b: schema_rs::bundle::Bundle =
            serde_json::from_str(include_str!("../assets/temple/temple.json"))
                .map_err(|e| e.to_string())?;
        if b.project.output.enabled {
            return Err("Temple example must be capture-only".into());
        }
        let mut project = std::mem::replace(&mut b.project, seed());
        project
            .scene
            .extensions
            .insert("schema.builder".into(), json!({"floor":-1.25}));
        let ids: Vec<_> = project
            .fixtures
            .iter()
            .filter(|f| f.id == "l" || f.id.starts_with("l-"))
            .map(|f| f.id.clone())
            .collect();
        for id in ids {
            let key = project.ensure_fixture_node(&id)?;
            project.scene.nodes.get_mut(&key).unwrap().data = json!({"angle":107.718});
        }
        let pack = INSTALLED.ok_or(NEED_KIT)?;
        if self.construction.kit.is_none() {
            self.construction.kit = Some(Kit::read(pack)?)
        }
        for (i, p) in self
            .construction
            .kit
            .as_ref()
            .unwrap()
            .original
            .iter()
            .enumerate()
        {
            let name = if p.faces.contains_key(&2) {
                "Door"
            } else {
                "Temple section"
            };
            let mut piece = Object::new(
                format!("{name} {}", i + 1),
                "temple-original",
                Transform {
                    position: p.pivot.as_dvec3().to_array(),
                    ..Default::default()
                },
            );
            piece.data = json!({"source":i,"size":p.size.to_array()});
            project.scene.insert(piece);
        }
        let mut doc = Doc::new(project);
        doc.extras = Some(serde_json::to_string(&b).map_err(|e| e.to_string())?);
        doc.switch("l".into(), 0);
        doc.validate()?;
        Ok(doc)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn procedural_meshes_render_without_installed_materials() {
        let mut scene = schema_rs::scene::Scene::default();
        scene.insert(Object::new("Box", "box", Transform::default()));
        let model = render(&Kit::default(), &scene.nodes, None).unwrap();
        assert_eq!(model.indices.len(), 36);
        assert_eq!(model.parts[0].range, 0..36);
        assert!(model.images.is_empty());
    }
    #[test]
    fn unpatched_parent_drives_nested_mesh_handles_and_drag_in_one_live_frame() {
        let mut s = Studio::new();
        s.build_layout();
        let spot = crate::builder::add_spot(&mut s.doc, [0., 3., 0.]).unwrap();
        let project = &mut s.doc.project;
        let parent = project.ensure_fixture_node(&spot).unwrap();
        project.content.get_mut(&spot).unwrap()[0] = Some(operator::basic([3., 3., 0.]).unwrap());
        let tree = &mut project.scene;
        let group = tree.insert(Object::new("Pivot", "group", Transform::default()));
        let id = tree.insert(Object::new("Caster", "box", Transform::default()));
        tree.reparent(&group, Some(&parent), true).unwrap();
        tree.reparent(&id, Some(&group), true).unwrap();
        s.action(&format!("builder:pick:object:{id}"));
        let mut m = Mixer::new(s.doc.playback_project());
        s.rig = m.frame(None, 0.).clone();
        s.rig.revision = s.serial.max(s.scenery.capture_floor);
        let lamp = s.rig.lights.iter().find(|l| l.id == spot).unwrap();
        assert!(!lamp.captured && lamp.driven_position);
        assert_eq!(lamp.position, v(3., 3., 0.));
        let before = s.doc.project.clone();
        s.refresh_geometry().unwrap();
        let world = s.construction.last[&id].local;
        assert!(V::from_array(world.position.map(|v| v as f32)).distance(v(3., 0., 0.)) < 1e-5);
        assert_eq!(s.stage_world(&before.scene, &id).unwrap(), world);
        s.action("builder:focus");
        assert!((s.camera.target.x - 3.).abs() < 1e-5);
        let r = rect(0., 0., 800., 500.);
        let q = r.center();
        let end = q + p(90., -40.);
        s.canvas.hit(r, "orbit", "Stage");
        s.canvas.hit(r, format!("builder:drag:object:{id}"), "Box");
        s.down(q, false);
        s.motion(end);
        let (_, local) = s.dragged_mesh().unwrap();
        s.refresh_geometry().unwrap();
        let pending = s.construction.last[&id].local;
        assert_ne!(world.position, pending.position);
        assert_eq!(s.doc.project, before);
        s.up(end);
        assert_eq!(s.doc.project.scene.nodes[&id].local, local);
        assert_eq!(s.stage_world(&s.doc.project.scene, &id).unwrap(), pending);
        s.action("undo");
        assert_eq!(s.doc.project, before);
        s.scenery.capture_floor = s.rig.revision + 1;
        s.refresh_geometry().unwrap();
        assert_eq!(
            s.construction.last[&id].local,
            before.scene.world(&id).unwrap()
        );
    }
    #[test]
    fn mirror_preserves_door_uvs_and_reverses_the_winding() {
        let kit = Kit::read(INSTALLED.unwrap()).unwrap();
        let mut d = Doc::new(seed());
        let id = d.project.scene.insert(Object::new(
            "Door",
            "door",
            Transform {
                position: [2., 1., 3.],
                rotation: [0.15, 0.12, 0.09],
                ..Default::default()
            },
        ));
        let mirror =
            crate::hierarchy::branches::duplicate(&mut d, &id, true, &Default::default()).unwrap();
        let mesh = |key: &str| {
            render(
                &kit,
                &BTreeMap::from([(key.to_string(), d.project.scene.nodes[key].clone())]),
                None,
            )
            .unwrap()
        };
        let a = mesh(&id);
        let b = mesh(&mirror);
        assert_eq!(a.parts[0].range, 0..6);
        assert_eq!(a.parts[1].range, 6..114);
        assert_eq!(a.vertices.len(), 6 + 3 * 36);
        assert_eq!(a.vertices.len(), b.vertices.len());
        for (face, flipped) in a.vertices.chunks_exact(3).zip(b.vertices.chunks_exact(3)) {
            for (point, i) in face.iter().zip([0, 2, 1]) {
                for k in 0..6 {
                    let expected = if k % 3 == 0 { -point[k] } else { point[k] };
                    assert!((flipped[i][k] - expected).abs() < 1e-5)
                }
                assert_eq!(point[6..], flipped[i][6..]);
            }
        }
    }
    #[test]
    fn temple_lighting_export_matches_headless_capture_and_preserves_editor() {
        use schema_rs::runtime::EngineSession;
        let mut s = Studio::new();
        s.load_temple(true).unwrap();
        s.stagehand_action("example:1").unwrap();
        s.stagehand_action("apply").unwrap();
        let before = s.doc.project.clone();
        let history = s.undo.len();
        let compact = s.lighting_bundle().unwrap();
        assert_eq!(before, s.doc.project);
        assert_eq!(history, s.undo.len());
        assert!(!compact.to_string().contains("schema.stagehand"));
        assert_eq!(compact["project"]["fixtures"].as_array().unwrap().len(), 15);
        let mut a = EngineSession::new(seed()).unwrap();
        let mut b = EngineSession::new(seed()).unwrap();
        a.import_bundle(s.doc.engine_bundle().unwrap(), None)
            .unwrap();
        b.import_bundle(serde_json::from_value(compact).unwrap(), None)
            .unwrap();
        let mut samples = vec![];
        for _ in 0..120 {
            let left = a.advance(1. / 40.).unwrap();
            let right = b.advance(1. / 40.).unwrap();
            assert_eq!(left.snapshot.universes, right.snapshot.universes);
            assert_eq!(right.snapshot.fixtures.len(), 15);
            for (x, y) in left.snapshot.fixtures.iter().zip(&right.snapshot.fixtures) {
                assert_eq!(x.fixture.id, y.fixture.id);
                assert_eq!(x.fixture.position, y.fixture.position);
                assert_eq!(x.fixture.rotation, y.fixture.rotation);
            }
            samples.push(right.snapshot.universes.clone());
        }
        assert!(samples.windows(2).any(|w| w[0] != w[1]));
    }
    #[test]
    fn dragging_an_original_section_reuses_geometry_after_the_first_move() {
        let mut studio = Studio::new();
        studio.load_temple(true).unwrap();
        studio.refresh_geometry().unwrap();
        let original = studio.scenery.model.as_ref().unwrap();
        let triangles = original.triangles();
        let id = studio
            .doc
            .project
            .scene
            .nodes
            .iter()
            .find(|(id, n)| n.kind == "temple-original" && !original.motion.items.contains_key(*id))
            .unwrap()
            .0
            .clone();
        let start = studio.doc.project.scene.nodes[&id].local;
        let mut geometry = None;
        for offset in [0.5, 1., 2., -1., 0.] {
            let node = studio.doc.project.scene.nodes.get_mut(&id).unwrap();
            node.local.position[0] = start.position[0] + offset;
            let expected = kit_pose(node);
            studio.refresh_geometry().unwrap();
            let model = studio.scenery.model.as_ref().unwrap();
            let slot = model.motion.items[&id].slot;
            assert_eq!(model.instances[slot], expected.to_cols_array_2d());
            assert_eq!(model.triangles(), triangles);
            let baseline = geometry.get_or_insert_with(|| model.motion.geometry.clone());
            assert!(Arc::ptr_eq(baseline, &model.motion.geometry));
        }
    }
    #[test]
    fn temple_roundtrip_keeps_individual_bays_and_captured_lamps() {
        let mut studio = Studio::new();
        let doc = studio.temple_doc().unwrap();
        assert!(!doc.project.output.enabled);
        assert_eq!(doc.project.fixtures.len(), 15);
        assert_eq!(
            doc.project
                .scene
                .nodes
                .values()
                .filter(|n| n.fixture.is_some())
                .count(),
            9
        );
        assert!(doc.project.scene.nodes.len() > 20);
        let b = doc.engine_bundle().unwrap();
        assert_eq!(b.project.scene, doc.project.scene);
        let k = studio.construction.kit.as_ref().unwrap();
        let model = render(k, &b.project.scene.nodes, None).unwrap();
        assert_eq!(model.indices.len(), k.source.indices.len() + 3 * 3 * 36);
        assert_eq!(model.images.len(), 3);
        assert!(k.parts["column"].faces[&0].len() == 30);
    }
}
