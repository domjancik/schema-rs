use super::*;

impl Studio {
    pub(crate) fn hierarchy_panel(&self, c: &mut Canvas, r: Box2, offset: f32) -> f32 {
        if r.w < 100. {
            return 0.;
        }
        let r = r.part(9., 0., r.w - 18., r.h);
        let mut y = 8. - offset;
        let h = &self.hierarchy;
        let project = &self.doc.project;
        let selected = self.scene_target();
        let half = (r.w - 4.) * 0.5;
        if let Some(ref target) = selected
            && let Ok(pose) = target.pose(project, h.local)
        {
            let name = target.label(project).unwrap_or("Object");
            let title = r.part(0., y, r.w - 70., 27.);
            c.heading(
                title.at() + p(0., 4.),
                crate::panel_kit::fit(name, title.w, 14.),
                14.,
                MINT,
            );
            c.hit(title, "field:hierarchy:name", "Rename");
            c.btn(
                r.part(r.w - 66., y, 66., 26.),
                "hierarchy:local",
                if h.local { "Local" } else { "World" },
                h.local,
            );
            y += 32.;
            row(
                "hierarchy",
                c,
                r.part(0., y, r.w, 26.),
                "Pos m",
                "p",
                pose.position,
            );
            y += 30.;
            row(
                "hierarchy",
                c,
                r.part(0., y, r.w, 26.),
                "Rot °",
                "r",
                pose.rotation.map(|x| x * 360.),
            );
            y += 30.;
            if matches!(target, Target::Object(_)) {
                row(
                    "hierarchy",
                    c,
                    r.part(0., y, r.w, 26.),
                    "Scale",
                    "s",
                    pose.scale,
                );
                y += 30.;
            }
            let parent = target
                .resolve(project)
                .and_then(|id| project.scene.nodes[id].parent.as_ref());
            let text = match parent {
                Some(id) => format!("Parent · {}", project.scene.nodes[id].name),
                None => "No parent".into(),
            };
            c.label(r.part(0., y, r.w, 20.), &text, 11.5, DIM);
            y += 23.;
            c.btn(
                r.part(0., y, half, 27.),
                "hierarchy:parent",
                if h.parent_for.is_some() {
                    "Cancel"
                } else {
                    "Set parent"
                },
                h.parent_for.is_some(),
            );
            c.btn(
                r.part(half + 4., y, half, 27.),
                "hierarchy:keep",
                if h.inherit_local {
                    "Keep local"
                } else {
                    "Keep world"
                },
                !h.inherit_local,
            );
            y += 31.;
            if parent.is_some() {
                c.btn(
                    r.part(0., y, r.w, 26.),
                    "hierarchy:unparent",
                    "Clear parent",
                    false,
                );
                y += 30.;
            }
            c.btn(r.part(0., y, half, 26.), "hierarchy:copy", "Copy", false);
            c.btn(
                r.part(half + 4., y, half, 26.),
                "hierarchy:mirror",
                "Mirror X",
                false,
            );
            y += 30.;
            if h.parent_for.is_none() {
                y = self.repeat_panel(c, r, y);
            }
            if let Target::Object(id) = target {
                c.btn(
                    r.part(0., y, r.w, 26.),
                    format!("hierarchy:delete:{id}"),
                    "Delete object · keep children",
                    false,
                );
                y += 30.;
                if project
                    .scene
                    .nodes
                    .values()
                    .any(|n| n.parent.as_ref() == Some(id))
                {
                    c.btn(
                        r.part(0., y, r.w, 26.),
                        format!("hierarchy:remove-branch:{id}"),
                        "Delete branch…",
                        false,
                    );
                    y += 30.;
                }
            }
        }
        if h.parent_for.is_some() {
            c.label(r.part(0., y, r.w, 28.), "Choose a parent below", 12., GOLD);
        } else if h.marked.is_empty() {
            c.btn(
                r.part(0., y, half, 28.),
                "hierarchy:group",
                "New group",
                false,
            );
            c.label(r.part(half + 4., y, half, 28.), "+ to select", 11.5, DIM);
        } else {
            c.btn(
                r.part(0., y, half, 28.),
                "hierarchy:group",
                &format!("Group {}", h.marked.len()),
                true,
            );
            c.btn(
                r.part(half + 4., y, half, 28.),
                "hierarchy:clear",
                "Clear",
                false,
            );
        }
        y += 36.;
        self.draw_hierarchy(c, r, y, true)
    }

    pub(crate) fn draw_hierarchy(&self, c: &mut Canvas, r: Box2, mut y: f32, core: bool) -> f32 {
        let project = &self.doc.project;
        let selected = self.scene_target();
        let marking = core && self.hierarchy.parent_for.is_none();
        let scope = if core { "hierarchy" } else { "builder" };
        for (depth, t) in hierarchy(project) {
            let a = r.part(0., y, r.w - if marking { 30. } else { 0. }, 25.);
            y += 27.;
            if !r.intersects(a) {
                continue;
            }
            if marking {
                let marked = self.hierarchy.marked.contains(&t);
                c.btn(
                    r.part(r.w - 26., a.y - r.y, 26., 25.),
                    format!("hierarchy:mark:{}", t.key()),
                    if marked { "−" } else { "+" },
                    marked,
                );
            }
            let active = Some(&t) == selected.as_ref();
            if active || a.has(c.at) {
                c.fill(a, 4., if active { 0x1b3b39 } else { HOVER })
            }
            let indent = (depth.min(8) as f32 * 10.).min((a.w - 55.).max(0.));
            if depth > 0 {
                c.line(
                    a.at() + p(indent - 4., 4.),
                    a.at() + p(indent - 4., 12.),
                    1.,
                    MUTED,
                );
                c.line(
                    a.at() + p(indent - 4., 12.),
                    a.at() + p(indent, 12.),
                    1.,
                    MUTED,
                )
            }
            let light = matches!(t, Target::Light(_));
            c.fill(
                a.part(indent + 5., 9., 7., 7.),
                if light { 3.5 } else { 1. },
                if light { GOLD } else { MINT },
            );
            let label = t.label(project).unwrap_or("Object");
            c.label(
                a.part(indent + 19., 0., a.w - indent - 22., 25.),
                label,
                12.,
                if active { MINT } else { WHITE },
            );
            c.hit(a, format!("{scope}:pick:{}", t.key()), label);
        }
        y + 2.
    }

    pub(crate) fn hierarchy_overlay(&self, c: &mut Canvas, r: Box2) {
        if self.builder_object_selected()
            || self.stage_layers.clean
            || !self.stage_layers.helpers()
            || !self.layout.items.values().any(|k| k == "Hierarchy")
        {
            return;
        }
        let scene = &self.doc.project.scene;
        let matrix = self.camera.frame(r.size()).1;
        let point = |id: &str| {
            let world = scene
                .evaluated_world(id, |key| self.stage_channels(key))
                .ok()?
                .position
                .map(|x| x as f32);
            project(matrix, V::from_array(world), r.size()).map(|q| q + r.at())
        };
        for (id, node) in &scene.nodes {
            if node.fixture.is_some() {
                continue;
            }
            let active = self.hierarchy.selected.as_ref() == Some(id);
            if !active && self.extension_enabled("schema.builder") && node.kind != "group" {
                continue;
            }
            let Some(q) = point(id).filter(|q| r.inset(7.).has(*q)) else {
                continue;
            };
            if active && self.stage_layers.guides() {
                for (child, n) in &scene.nodes {
                    if n.parent.as_ref() == Some(id)
                        && let Some(b) = point(child)
                    {
                        c.line(q, b, 1., DIM);
                    }
                }
            }
            let marker = rect(q.x - 4., q.y - 4., 8., 8.);
            c.outline(marker, 2., if active { MINT } else { BG }, MINT);
            let hit = rect(q.x - 7., q.y - 7., 14., 14.);
            if (active || hit.has(c.at)) && self.stage_layers.labels() {
                c.label(rect(q.x + 9., q.y - 10., 150., 20.), &node.name, 11., MINT);
            }
            c.hit(hit, format!("hierarchy:pick:object:{id}"), &node.name);
        }
    }
}
