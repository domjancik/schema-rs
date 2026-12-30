//! Live library of reusable scene branches. Never serialize a second project.
use super::*;

#[derive(Default)]
pub(super) struct Library {
    pub query: String,
    pub page: usize,
    project: bool,
}
impl Library {
    pub(super) fn action(&mut self, op: &str) {
        match op {
            _ if op.starts_with("page:") => self.page = op[5..].parse().unwrap_or_default(),
            "clear" => {
                self.query.clear();
                self.page = 0;
            }
            "kit" | "project" => {
                self.project = op == "project";
                self.page = 0;
            }
            _ => {}
        }
    }
    pub(super) fn matches(&self, kind: &str, label: &str) -> bool {
        if self.query.is_empty() {
            return true;
        }
        let terms = match kind {
            "column" | "short" | "tall" => "column pillar",
            "fixture" => "spotlight lamp light",
            "panel" => "wall",
            "door" => "entrance",
            "group" => "assembly",
            "shell" => "dome",
            _ => "",
        };
        let haystack = format!("{kind} {label} {terms}").to_lowercase();
        self.query
            .to_lowercase()
            .split_whitespace()
            .all(|term| haystack.contains(term))
    }
}
impl Studio {
    pub(super) fn reusable(node: &SceneNode) -> bool {
        node.fixture.is_none()
            && node.data["hidden"] != true
            && (node.kind == "glb"
                || KIT
                    .iter()
                    .any(|(kind, _)| *kind != "fixture" && *kind == node.kind))
    }
    pub(super) fn library_source(&self, id: &str) -> Option<&SceneNode> {
        self.doc
            .project
            .scene
            .nodes
            .get(id)
            .filter(|n| Self::reusable(n))
    }
    pub(super) fn library_pose<'a>(
        &'a self,
        key: &'a str,
        position: [f64; 3],
    ) -> Option<(&'a str, Transform, V)> {
        if let Some(id) = key.strip_prefix("reuse:") {
            let n = self.library_source(id)?;
            let mut pose = self.doc.project.scene.world(id).ok()?;
            pose.position = position;
            return Some((&n.kind, pose, dims(n)));
        }
        let mut pose = Transform {
            position,
            ..Default::default()
        };
        if key == "fixture" {
            pose.rotation = [0.25, 0., 0.]
        }
        Some((key, pose, size(key)))
    }
    pub(super) fn library_panel(&self, c: &mut Canvas, r: Box2, mut y: f32) -> f32 {
        let lib = &self.builder.library;
        let tabs = if r.w >= 246. { 110. } else { r.w };
        for (i, (key, label)) in [("kit", "Kit"), ("project", "Project")].iter().enumerate() {
            let split = tabs * 0.39;
            let (x, w) = if i == 0 {
                (0., split - 3.)
            } else {
                (split, tabs - split)
            };
            c.btn(
                r.part(x, y, w, 26.),
                format!("builder:library:{key}"),
                label,
                lib.project == (i == 1),
            );
        }
        let left = if tabs == r.w {
            y += 30.;
            0.
        } else {
            tabs + 5.
        };
        let clear = if lib.query.is_empty() { 0. } else { 28. };
        let field = r.part(left, y, r.w - left - clear, 26.);
        c.outline(field, 5., BG, EDGE);
        c.icon(field.at() + p(6., 6.), "search", 14., DIM);
        c.caption(
            field.part(24., 0., field.w - 27., 26.),
            if lib.query.is_empty() {
                "Find…"
            } else {
                &lib.query
            },
            12.,
            if lib.query.is_empty() { DIM } else { WHITE },
        );
        c.hit(
            field,
            "field:builder:search",
            "Find modules by name or type",
        );
        if clear > 0. {
            c.btn(
                r.part(r.w - 25., y, 25., 26.),
                "builder:library:clear",
                "×",
                false,
            );
        }
        y += 30.;
        let columns = (((r.w + 4.) / 66.).floor() as usize).clamp(2, 7);
        let pitch = (r.w + 4.) / columns as f32;
        if lib.project {
            if self.builder.assembly.is_some() {
                return self.assembly_panel(c, r, y);
            }
            c.btn(
                r.part(0., y, r.w, 27.),
                "builder:assembly:file",
                "Import from project…",
                false,
            );
            y += 31.;
            let nodes = &self.doc.project.scene.nodes;
            let results: Vec<_> = nodes
                .iter()
                .filter(|(_, n)| Self::reusable(n) && lib.matches(&n.kind, &n.name))
                .collect();
            if results.is_empty() {
                c.caption(
                    r.part(0., y, r.w, 26.),
                    if lib.query.is_empty() {
                        "Place a module to reuse it"
                    } else {
                        "No matching project objects"
                    },
                    12.,
                    DIM,
                );
                return y + 30.;
            }
            let pages = results.len().div_ceil(5);
            let page = lib.page.min(pages - 1);
            c.caption(
                r.part(0., y, r.w, 20.),
                "Drag a copy with children · lights unpatched",
                11.,
                DIM,
            );
            y += 23.;
            for (id, n) in results.iter().skip(page * 5).take(5).copied() {
                let a = r.part(0., y, r.w, 27.);
                let key = format!("builder:add:reuse:{id}");
                c.outline(a, 4., if a.has(c.at) { HOVER } else { BASE }, EDGE);
                let kind_width = 68f32.min(r.w * 0.38);
                c.caption(
                    a.part(7., 0., r.w - kind_width - 12., 27.),
                    &n.name,
                    12.,
                    WHITE,
                );
                c.caption(
                    a.part(r.w - kind_width, 0., kind_width - 3., 27.),
                    &n.kind,
                    11.,
                    MINT,
                );
                c.hit(a, key, format!("Place a copy of {}", n.name));
                y += 30.;
            }
            if pages > 1 {
                if page > 0 {
                    c.btn(
                        r.part(0., y, 30., 25.),
                        format!("builder:library:page:{}", page - 1),
                        "‹",
                        false,
                    );
                }
                c.caption(
                    r.part(37., y, r.w - 72., 25.),
                    &format!("{} / {pages}", page + 1),
                    12.,
                    DIM,
                );
                if page + 1 < pages {
                    c.btn(
                        r.part(r.w - 30., y, 30., 25.),
                        format!("builder:library:page:{}", page + 1),
                        "›",
                        false,
                    );
                }
                y += 29.;
            }
        } else {
            let mut count = 0;
            for &(kind, label) in &KIT {
                if !lib.matches(kind, label) {
                    continue;
                }
                let a = r.part(
                    (count % columns) as f32 * pitch,
                    y + (count / columns) as f32 * 49.,
                    pitch - 4.,
                    45.,
                );
                if a.intersects(r) {
                    self.builder_tile(c, a, kind, label)
                }
                count += 1;
            }
            y += count.div_ceil(columns) as f32 * 49.;
            if count == 0 {
                c.caption(r.part(0., y, r.w, 26.), "No matching modules", 12., DIM);
                y += 30.;
            }
        }
        y + 4.
    }
}
