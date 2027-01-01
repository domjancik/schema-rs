use super::*;
mod edges;
mod guide;

pub(super) fn ground(cam: Camera, r: Box2, q: P, height: f32) -> Option<V> {
    if r.w < 1. || r.h < 1. {
        return None;
    }
    let uv = (q - r.at()) / r.size();
    let (right, up, front) = cam.axes();
    let offset =
        (right * ((2. * uv.x - 1.) * r.w / r.h) + up * (1. - 2. * uv.y)) * (0.79f32 * 0.5).tan();
    let eye = cam.center() + front * cam.distance;
    let (origin, dir) = if cam.ortho {
        (eye + offset * cam.distance, -front)
    } else {
        (eye, offset - front)
    };
    let depth = (height - origin.y) / dir.y;
    let a = origin + dir * depth;
    (depth.is_finite()
        && (depth >= 0. || cam.ortho)
        && a.is_finite()
        && a.distance(cam.center()) < cam.distance * 120.)
        .then_some(a)
}
fn screen(cam: Camera, r: Box2, world: V) -> Option<P> {
    project(cam.frame(r.size()).1, world, r.size()).map(|q| q + r.at())
}
fn frame(cam: Camera, r: Box2, t: Transform, extent: V) -> [Option<P>; 8] {
    let pos = f3(t.position);
    let rot = crate::capture::rotation(f3(t.rotation));
    let sz = extent * f3(t.scale);
    let m = cam.frame(r.size()).1;
    std::array::from_fn(|i| {
        let corner = v(
            (i & 1) as f32 - 0.5,
            ((i >> 1) & 1) as f32,
            ((i >> 2) & 1) as f32 - 0.5,
        );
        project(m, pos + rot * (sz * corner), r.size()).map(|q| q + r.at())
    })
}
fn wire(c: &mut Canvas, corners: &[Option<P>; 8], tone: u32) {
    for j in 0..8 {
        for bit in [1, 2, 4] {
            if j & bit == 0
                && let (Some(a), Some(b)) = (corners[j], corners[j | bit])
            {
                c.line(a, b, 1.4, tone)
            }
        }
    }
}
fn pick_box(c: &mut Canvas, corners: &[Option<P>; 8], key: &str, label: &str) {
    for idx in [
        [0, 1, 3, 2],
        [4, 5, 7, 6],
        [0, 4, 6, 2],
        [1, 5, 7, 3],
        [0, 1, 5, 4],
        [2, 3, 7, 6],
    ] {
        let [Some(a), Some(b), Some(d), Some(e)] = idx.map(|i| corners[i]) else {
            continue;
        };
        if (b - a).perp_dot(e - a).abs() < 0.01 {
            continue;
        }
        let lo = a.min(b).min(d).min(e);
        let hi = a.max(b).max(d).max(e);
        let start = c.hits.len();
        c.hit(rect(lo.x, lo.y, hi.x - lo.x, hi.y - lo.y), key, label);
        if let Some(h) = c.hits.get_mut(start) {
            h.quad = Some(Box::new([a, b, d, e]))
        }
    }
}
fn snapped(x: f64, active: bool, step: f64) -> f64 {
    if active { (x / step).round() * step } else { x }
}
fn on_grid(pos: V, snap: Snap) -> [f64; 3] {
    let mut result = d3(pos);
    if snap.step() > 0. {
        for i in [0, 2] {
            result[i] = snapped(result[i], true, snap.step());
        }
    }
    result
}
fn axis_direction(
    cam: Camera,
    r: Box2,
    t: Transform,
    index: usize,
    parent: Option<Transform>,
    tool: Tool,
) -> Option<(P, f32)> {
    let pivot = f3(t.position);
    let mut axis = [V::X, V::Y, V::Z][index];
    if tool == Tool::Scale {
        axis = crate::capture::rotation(f3(t.rotation)) * axis;
    } else if let Some(frame) = parent {
        axis = crate::capture::rotation(f3(frame.rotation)) * (axis * f3(frame.scale));
    }
    let a = screen(cam, r, pivot)?;
    let b = screen(cam, r, pivot + axis * 0.1)?;
    let factor = (b - a).length() * 10.;
    if factor < 0.5 {
        return None;
    }
    let dir = (b - a).normalize();
    Some((
        if tool == Tool::Rotate {
            p(-dir.y, dir.x)
        } else {
            dir
        },
        factor,
    ))
}
impl Studio {
    pub(super) fn builder_world(&self, p: &Project, target: &Target) -> Result<Transform, String> {
        match target.resolve(p) {
            Some(id) => self.stage_world(&p.scene, id),
            None => target.pose(p, false),
        }
    }
    fn stage_parent(&self, p: &Project, t: &Target) -> Result<Option<Transform>, String> {
        t.resolve(p)
            .and_then(|id| p.scene.nodes[id].parent.as_deref())
            .map(|parent| {
                p.scene
                    .evaluated_world(parent, |key| self.stage_channels(key))
            })
            .transpose()
    }
    // Pending geometry and the committed edit must use the same inverse.
    fn drag_local(
        &self,
        target: &Target,
        axis: &str,
        pose: Transform,
    ) -> Result<Transform, String> {
        if axis != "drag" && self.hierarchy.local {
            return Ok(pose);
        }
        match self.stage_parent(
            &self.stagehand_preview_doc().unwrap_or(&self.doc).project,
            target,
        )? {
            Some(parent) => parent.child_local(pose, matches!(target, Target::Light(_))),
            None => Ok(pose),
        }
    }
    fn floor_level(&self) -> f32 {
        self.floor_y() + 0.025
    }
    fn build_plane(&self) -> f32 {
        self.floor_level() + self.builder.elevation as f32
    }
    pub(crate) fn builder_grid_context(&self) -> Value {
        json!({"floorY":self.floor_level(),"offsetY":self.builder.elevation,"planeY":self.build_plane(),"snapMetres":self.builder.snap.step()})
    }
    pub(crate) fn builder_grid(&self) -> Option<(f32, f32, bool)> {
        self.building().then(|| {
            let b = &self.builder;
            let step = if b.snap.step() == 0. {
                0.6
            } else {
                b.snap.step() as f32
            };
            (
                step,
                self.build_plane(),
                self.builder_grid_visible() && !self.stage_layers.clean,
            )
        })
    }
    pub(super) fn selected_top(&self) -> Result<f64, String> {
        let target = self.scene_target().ok_or("Select a module first")?;
        let project = &self.doc.project;
        let pose = self.builder_world(project, &target)?;
        let ext = target.extent(project) * f3(pose.scale);
        let q = crate::capture::rotation(f3(pose.rotation));
        let offset = if matches!(target, Target::Light(_)) {
            0.
        } else {
            ((q * V::X).y.abs() * ext.x + (q * V::Z).y.abs() * ext.z) * 0.5
                + (q * V::Y).y.max(0.) * ext.y
        };
        Ok(pose.position[1] + f64::from(offset - self.floor_level()))
    }
    fn placement(&self, kind: &str, point: V) -> [f64; 3] {
        let mut pos = on_grid(point, self.builder.snap);
        pos[1] = f64::from(self.floor_level()) + self.builder.elevation;
        if kind == "fixture" {
            pos[1] += 2.5;
        }
        pos
    }
    fn drop_position(&self, kind: &str, r: Box2, q: P) -> Option<[f64; 3]> {
        let point = ground(self.camera, r, q, self.build_plane())?;
        let position = self.placement(kind, point);
        let (kind, pose, extent) = self.library_pose(kind, position)?;
        Some(
            self.edge_contact(kind, pose, extent, None)
                .map_or(position, |c| c.position),
        )
    }
    pub(super) fn default_position(&self, kind: &str) -> [f64; 3] {
        let center = self.camera.center();
        let initial = self.placement(kind, center);
        let project = &self.doc.project;
        let mut used = project
            .scene
            .nodes
            .keys()
            .filter_map(|k| {
                self.stage_world(&project.scene, k)
                    .ok()
                    .map(|t| f3(t.position))
            })
            .collect::<Vec<_>>();
        used.extend(project.fixtures.iter().map(|f| f3(f.position)));
        // Alternating offsets keep successive taps visible around the view center.
        for i in 0..=used.len() + 1 {
            let distance = (i.div_ceil(2) as f64) * 1.2 * if i % 2 == 0 { -1. } else { 1. };
            let mut pos = initial;
            pos[0] += distance;
            if !used.iter().any(|old| old.distance(f3(pos)) < 0.1) {
                return pos;
            }
        }
        initial
    }
    fn drag_pose(
        &self,
        op: &str,
        target: &Target,
        d: &Drag,
        cam: Camera,
        r: Box2,
        q: P,
    ) -> Result<Transform, String> {
        let project = &self.stagehand_preview_doc().unwrap_or(&self.doc).project;
        let world = self.builder_world(project, target)?;
        let mut t = world;
        if op == "drag" {
            let pos = f3(world.position);
            let from = ground(cam, r, d.start, pos.y);
            let to = ground(cam, r, q, pos.y);
            let delta = match (from, to) {
                (Some(a), Some(b)) => b - a,
                _ => {
                    // A front elevation has no horizontal-plane intersection.
                    let (right, up, _) = cam.axes();
                    let delta = q - d.start;
                    (right * delta.x - up * delta.y)
                        * (cam.distance * 2. * (0.79f32 * 0.5).tan() / r.h.max(1.))
                }
            };
            t.position = on_grid(pos + delta, self.builder.snap);
            if delta.y.abs() < 1e-4 {
                t.position[1] = world.position[1];
            }
            if self.builder.snap == Snap::Edges
                && let Target::Object(id) = target
                && let Some(node) = project.scene.nodes.get(id)
                && let Some(hit) = self.edge_contact(&node.kind, t, dims(node), Some(id))
            {
                t.position = hit.position;
            }
            return Ok(t);
        }
        let i = op
            .parse::<usize>()
            .ok()
            .filter(|i| *i < 3)
            .ok_or("Choose an axis")?;
        let b = &self.builder;
        let parent = if self.hierarchy.local {
            self.stage_parent(project, target)?
        } else {
            None
        };
        if self.hierarchy.local {
            t = target.pose(project, true)?
        }
        let (dir, factor) =
            axis_direction(cam, r, world, i, parent, b.tool).ok_or("Orbit to see this axis")?;
        let delta = (q - d.start).dot(dir);
        let snap = b.snap != Snap::Free;
        match b.tool {
            Tool::Move => {
                let origin = if i == 1 && parent.is_none() {
                    f64::from(self.build_plane())
                } else {
                    0.
                };
                let step = if i == 1 { 0.15 } else { b.snap.step() };
                t.position[i] = origin
                    + snapped(
                        t.position[i] - origin + (delta / factor) as f64,
                        b.snap.step() > 0.,
                        step,
                    );
            }
            Tool::Rotate => {
                t.rotation[i] = snapped(t.rotation[i] + (delta / 360.) as f64, snap, 1. / 24.)
            }
            Tool::Scale => {
                let factor = target.extent(project)[i].max(0.2) * factor;
                t.scale[i] = snapped(t.scale[i] + (delta / factor) as f64, snap, 0.1).max(0.01);
            }
        }
        Ok(t)
    }
    // A draft hit carries its proposal revision through pointer-up. Never
    // reinterpret a stale hit as an ordinary project edit after Apply/Discard.
    fn drag_target(&self, key: &str) -> Result<(Target, Option<u64>), String> {
        let stale = "The Stagehand preview changed. Pick the object again.";
        if let Some(key) = key.strip_prefix("draft:") {
            let (version, key) = key.split_once(':').ok_or(stale)?;
            let version = version.parse::<u64>().map_err(|_| stale)?;
            let t = Target::parse(key)?;
            if self.stagehand_draft_version() != Some(version) || !self.stagehand_draft_can_move(&t)
            {
                return Err(stale.into());
            }
            Ok((t, Some(version)))
        } else if self.stagehand_busy() {
            Err("Apply or discard the Stagehand preview first".into())
        } else {
            Ok((Target::parse(key)?, None))
        }
    }
    // Render the pending pose without writing the project or recording intermediate edits.
    pub(crate) fn dragged_mesh(&self) -> Option<(String, Transform)> {
        let d = self.drag.as_ref().filter(|d| d.moved)?;
        if self.hierarchy.parent_for.is_some() {
            return None;
        }
        let (axis, key) = if let Some(key) = d.key.strip_prefix("builder:drag:") {
            ("drag", key)
        } else {
            d.key.strip_prefix("builder:axis:")?.split_once(':')?
        };
        let (target, _) = self.drag_target(key).ok()?;
        let Target::Object(id) = &target else {
            return None;
        };
        let r = self
            .canvas
            .hits
            .iter()
            .find(|h| h.pane == d.pane && h.key == "orbit" && h.r.has(d.start))?
            .r;
        let pose = self.drag_pose(axis, &target, d, d.cam, r, self.at).ok()?;
        Some((id.clone(), self.drag_local(&target, axis, pose).ok()?))
    }
    fn release_builder_drag(&mut self, d: &Drag, q: P) -> Result<(), String> {
        let s = d.key.strip_prefix("builder:").ok_or("Unknown action")?;
        let (op, arg) = s.split_once(':').unwrap_or((s, ""));
        if !d.moved {
            if op != "axis" && !arg.starts_with("draft:") {
                self.do_builder(s)?
            }
            return Ok(());
        }
        if op == "add" && self.stagehand_busy() {
            return Err("Apply or cancel the Stagehand preview first".into());
        }
        if !matches!(op, "add" | "drag" | "axis") {
            return Ok(());
        }
        let at = if op == "add" { q } else { d.start };
        let Some(stage) = self
            .canvas
            .hits
            .iter()
            .rev()
            .find(|h| h.key == "orbit" && h.r.has(at) && (op == "add" || h.pane == d.pane))
        else {
            return Err("Drop onto a Stage view".into());
        };
        let pane = stage.pane;
        let r = stage.r;
        if op == "add" && self.canvas.find(q).is_none_or(|h| h.pane != pane) {
            return Err("Drop onto Stage".into());
        }
        self.camera_for(pane);
        if op == "add" {
            let pos = self
                .drop_position(arg, r, q)
                .ok_or("Orbit to see the build plane")?;
            return self.insert_at(arg, pos);
        }
        let (axis, key) = if op == "axis" {
            arg.split_once(':').ok_or("Choose an axis")?
        } else {
            ("drag", arg)
        };
        let (t, version) = self.drag_target(key)?;
        if let Some(version) = version {
            if self.hierarchy.parent_for.is_some() || self.camera != d.cam || !q.is_finite() {
                return Err("Pick the object again.".into());
            }
            let pose = self.drag_pose(axis, &t, d, d.cam, r, q)?;
            let pose = self.drag_local(&t, axis, pose)?;
            return self.stagehand_edit_draft(version, "Transform scene object", |doc| {
                t.update(&mut doc.project, true, pose)
            });
        }
        if self.hierarchy.parent_for.is_some() {
            return self.pick_target(t);
        }
        let pose = self.drag_pose(axis, &t, d, d.cam, r, q)?;
        let pose = self.drag_local(&t, axis, pose)?;
        self.edit("Transformed scene object", |doc| {
            t.update(&mut doc.project, true, pose)
        })?;
        self.choose_target(t);
        Ok(())
    }
    pub(crate) fn builder_release(&mut self, d: &Drag, q: P) {
        if let Err(e) = self.release_builder_drag(d, q) {
            self.say(e)
        }
    }
    pub(crate) fn builder_overlay(&self, c: &mut Canvas, r: Box2) {
        if !self.building() || self.stage_layers.clean {
            return;
        }
        let draft = self.stagehand_preview_doc();
        let version = draft.and_then(|_| self.stagehand_draft_version());
        let guides = self.stage_layers.guides();
        let gizmos = self.stage_layers.gizmos();
        let project = &draft.unwrap_or(&self.doc).project;
        let selected = self.scene_target();
        let cam = self.camera;
        let eye = cam.frame(r.size()).0;
        let mut nodes = Vec::new();
        for (id, node) in &project.scene.nodes {
            if node.fixture.is_some() || node.data["hidden"] == true {
                continue;
            }
            let Ok(t) = self.stage_world(&project.scene, id) else {
                continue;
            };
            let extent = dims(node);
            let center = f3(t.position)
                + crate::capture::rotation(f3(t.rotation))
                    * (V::Y * extent.y * t.scale[1] as f32 * 0.5);
            nodes.push((eye.distance_squared(center), id, node, t, extent));
        }
        nodes.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, id, node, t, extent) in nodes {
            let corners = frame(cam, r, t, extent);
            let active = self.hierarchy.selected.as_ref() == Some(id);
            let editable = draft.is_none()
                || version.is_some() && self.stagehand_draft_can_move(&Target::Object(id.clone()));
            let prefix = version.map_or_else(String::new, |v| format!("draft:{v}:"));
            let key = format!("builder:drag:{prefix}object:{id}");
            if editable {
                pick_box(c, &corners, &key, &node.name)
            }
            if node.kind == "group"
                && let Some(a) = screen(cam, r, f3(t.position))
            {
                if guides {
                    c.outline(rect(a.x - 7., a.y - 7., 14., 14.), 2., BG, MINT);
                }
                if editable {
                    c.hit(rect(a.x - 10., a.y - 10., 20., 20.), &key, &node.name);
                }
            }
            if guides
                && (active || draft.is_some() && self.doc.project.scene.nodes.get(id) != Some(node))
            {
                wire(c, &corners, if active { MINT } else { GOLD })
            }
        }
        if guides && draft.is_some() {
            let old = &self.doc.project.scene;
            for (id, node) in &old.nodes {
                if node.fixture.is_none()
                    && node.data["hidden"] != true
                    && !project.scene.nodes.contains_key(id)
                    && let Ok(t) = self.stage_world(old, id)
                {
                    wire(c, &frame(cam, r, t, dims(node)), ROSE);
                    if let Some(a) = screen(cam, r, f3(t.position)) {
                        c.line(a - p(7., 7.), a + p(7., 7.), 2., ROSE);
                        c.line(a - p(-7., 7.), a + p(-7., 7.), 2., ROSE);
                    }
                }
            }
        }
        if gizmos
            && let Some(target) = selected
            && (draft.is_none() || version.is_some() && self.stagehand_draft_can_move(&target))
            && let Ok(t) = self.builder_world(project, &target)
            && let Some(a) = screen(cam, r, f3(t.position))
            && self.hierarchy.parent_for.is_none()
        {
            c.dot(a, 5.5, MINT);
            c.dot(a, 3.5, BG);
            let tool = self.builder.tool;
            let parent = if self.hierarchy.local {
                self.stage_parent(project, &target).ok().flatten()
            } else {
                None
            };
            for (i, tone) in [ROSE, MINT, BLUE].into_iter().enumerate() {
                let Some((dir, _)) = axis_direction(cam, r, t, i, parent, tool) else {
                    continue;
                };
                let axis = if tool == Tool::Rotate {
                    p(dir.y, -dir.x)
                } else {
                    dir
                };
                let b = a + axis * 60.;
                if !r.inset(11.).has(b) {
                    continue;
                }
                c.line(a, b, 2., tone);
                if tool == Tool::Rotate {
                    c.line(b - dir * 19., b + dir * 19., 2., tone);
                    c.dot(b + dir * 19., 2.5, tone);
                }
                c.outline(
                    rect(b.x - 11., b.y - 11., 22., 22.),
                    if tool == Tool::Scale { 3. } else { 11. },
                    BASE,
                    tone,
                );
                c.caption(
                    rect(b.x - 4., b.y - 10., 14., 20.),
                    ["X", "Y", "Z"][i],
                    12.,
                    tone,
                );
                let prefix = version.map_or_else(String::new, |v| format!("draft:{v}:"));
                let key = format!("builder:axis:{i}:{prefix}{}", target.key());
                let name = if tool == Tool::Scale && self.builder_is_box() {
                    "Stretch"
                } else {
                    tool.label()
                };
                let label = format!("{} {}", name, ["X", "Y", "Z"][i]);
                c.hit(rect(b.x - 14., b.y - 14., 28., 28.), &key, &label);
                // Leave the pivot available for an unconstrained move.
                let (start, end) = (a + axis * 14., b);
                let normal = (end - start).normalize().perp() * 6.;
                let lo = start.min(end) - normal.abs();
                let hi = start.max(end) + normal.abs();
                let index = c.hits.len();
                c.hit(rect(lo.x, lo.y, hi.x - lo.x, hi.y - lo.y), key, label);
                if let Some(hit) = c.hits.get_mut(index) {
                    hit.quad = Some(Box::new([
                        start - normal,
                        start + normal,
                        end + normal,
                        end - normal,
                    ]));
                }
            }
        }
        if guides
            && let Some(d) = self
                .drag
                .as_ref()
                .filter(|d| d.moved && d.key.starts_with("builder:"))
        {
            self.builder_ghost(c, r, d);
        }
    }
    fn builder_ghost(&self, c: &mut Canvas, r: Box2, d: &Drag) {
        let Some(s) = d.key.strip_prefix("builder:") else {
            return;
        };
        let Some((op, arg)) = s.split_once(':') else {
            return;
        };
        let cam = self.camera;
        let project = &self.stagehand_preview_doc().unwrap_or(&self.doc).project;
        let (pose, extent, label, kind, angle) = if op == "add" && r.has(self.at) {
            let Some(pos) = self.drop_position(arg, r, self.at) else {
                c.caption(
                    r.part(12., 42., r.w - 24., 26.),
                    "Orbit to see the build plane",
                    12.,
                    GOLD,
                );
                return;
            };
            let Some((kind, pose, extent)) = self.library_pose(arg, pos) else {
                return;
            };
            (pose, extent, "Place", kind, 35.)
        } else if matches!(op, "drag" | "axis") && d.pane == c.pane {
            let (axis, key) = if op == "drag" {
                ("drag", arg)
            } else {
                let Some(pair) = arg.split_once(':') else {
                    return;
                };
                pair
            };
            let Ok((target, _)) = self.drag_target(key) else {
                return;
            };
            let Ok(mut t) = self.drag_pose(axis, &target, d, cam, r, self.at) else {
                return;
            };
            if op == "axis"
                && self.hierarchy.local
                && let Some(id) = target.resolve(project)
            {
                let mut scene = project.scene.clone();
                if let Some(n) = scene.nodes.get_mut(id) {
                    n.local = t;
                }
                let Ok(world) = self.stage_world(&scene, id) else {
                    return;
                };
                t = world;
            }
            let (kind, angle) = match &target {
                Target::Light(id) => ("fixture", angle(project, id)),
                Target::Object(id) => (project.scene.nodes[id].kind.as_str(), 0.),
            };
            (
                t,
                target.extent(project),
                if op == "drag" {
                    "Move"
                } else if self.builder.tool == Tool::Scale && matches!(kind, "box" | "open-box") {
                    "Stretch"
                } else {
                    self.builder.tool.label()
                },
                kind,
                angle,
            )
        } else {
            return;
        };
        self.draw_guide(
            c,
            r,
            guide::Ghost {
                kind,
                pose,
                extent,
                angle,
            },
        );
        let contact = if op == "axis" {
            None
        } else {
            self.edge_contact(kind, pose, extent, arg.strip_prefix("object:"))
        };
        if let Some(hit) = &contact
            && let Some(pt) = screen(cam, r, hit.point)
        {
            c.dot(pt, 7., BG);
            c.dot(pt, 5., MINT);
        }
        let values = match label {
            "Rotate" => pose.rotation.map(|n| n * 360.),
            "Scale" | "Stretch" => pose.scale,
            _ => pose.position,
        };
        let note = format!(
            "{}   ·   {}    X {:.2}    Y {:.2}    Z {:.2}",
            label,
            if contact.is_some() {
                "Aligned"
            } else if self.builder.snap == Snap::Free
                || self.builder.snap == Snap::Edges && matches!(label, "Move" | "Place")
            {
                "Free"
            } else {
                match label {
                    "Rotate" => "15°",
                    "Scale" | "Stretch" => "0.1×",
                    _ => self.builder.snap.label(),
                }
            },
            values[0],
            values[1],
            values[2]
        );
        let width = (crate::panel_kit::width(&note, 12.) + 18.).min(r.w - 18.);
        let a = r.part((r.w - width) * 0.5, (r.h - 69.).max(0.), width, 26.);
        c.outline(a, 5., BG, EDGE);
        c.caption(a.part(8., 0., width - 12., 26.), &note, 12., GOLD);
    }
}
