use super::*;

#[test]
fn direct_drag_is_independent_of_box_stretch_and_object_scale() {
    let mut studio = Studio::new();
    studio.build_layout();
    assert!(studio.builder.direct());
    for (kind, name) in [
        ("box", "Stretch"),
        ("open-box", "Stretch"),
        ("door", "Scale"),
    ] {
        studio.builder_action(&format!("add:{kind}"));
        studio.action("builder:tool:s");
        let mut c = Canvas::default();
        studio.builder_panel(&mut c, rect(0., 0., 225., 1200.), 0.);
        let hit = |key: &str| c.hits.iter().find(|h| h.key == key).unwrap();
        assert!(hit("builder:tool:s").label.starts_with(name));
        let toggle = hit("builder:direct");
        let before = studio.builder.direct();
        studio.action(&toggle.key);
        assert_ne!(studio.builder.direct(), before);
        assert_eq!(studio.builder_transform_tool(), "s");
    }
}

const AXES: [u32; 3] = [ROSE, MINT, BLUE];
fn tile(c: &mut Canvas, r: Box2, kind: &str, label: &str, on: bool) {
    let hover = r.has(c.at);
    let tone = if on || hover {
        MINT
    } else if kind == "fixture" {
        GOLD
    } else {
        0xabc5e2
    };
    c.outline(
        r,
        6.,
        if on {
            0x1b3c3b
        } else if hover {
            HOVER
        } else {
            0x16202f
        },
        if hover || on { MINT } else { EDGE },
    );
    let center = r.center() - p(0., 7.);
    let point = |x: f32, y: f32| center + p(x, y);
    let line = |c: &mut Canvas, x, y, a, b| c.line(point(x, y), point(a, b), 1.4, tone);
    let arch = |c: &mut Canvas, radius: f32, height: f32, base: f32| {
        let mut a = point(-radius, base);
        for k in 1..=12 {
            let u = std::f32::consts::PI * k as f32 / 12.;
            let b = point(-radius * u.cos(), base - height * u.sin());
            c.line(a, b, 1.35, tone);
            a = b;
        }
    };
    match kind {
        "fixture" => {
            c.dot(point(0., -6.), 3., tone);
            line(c, -2., -3., -8., 7.);
            line(c, 2., -3., 8., 7.);
            line(c, -6., 8., 6., 8.);
        }
        "dome" | "shell" => {
            arch(c, 11., 12., 5.);
            if kind == "dome" {
                arch(c, 6., 12., 5.);
                arch(c, 2., 12., 5.)
            }
            line(c, -11., 5., 0., 8.);
            line(c, 11., 5., 0., 8.);
        }
        "door" => {
            line(c, -8., 9., -8., -9.);
            line(c, -8., -9., 8., -9.);
            line(c, 8., -9., 8., 9.);
            line(c, -4., 9., -4., 0.);
            line(c, 4., 9., 4., 0.);
            arch(c, 4., 4., 0.);
        }
        "group" => {
            for (x, y) in [(0., -6.), (-7., 6.), (7., 6.)] {
                c.outline(
                    rect(center.x + x - 3., center.y + y - 3., 6., 6.),
                    1.,
                    BASE,
                    tone,
                );
                line(c, x, y - y.signum() * 3., x, 0.)
            }
            line(c, -7., 0., 7., 0.)
        }
        _ => {
            let (w, h) = match kind {
                "short" => (9., 8.),
                "tall" => (5., 14.),
                "column" => (7., 12.),
                "lintel" => (11., 5.),
                "panel" => (7., 14.),
                "canopy" => (11., 1.),
                _ => (9., 10.),
            };
            let y = -h * 0.5;
            for s in [-1., 1.] {
                line(c, 0., y + 3., s * w, y);
                line(c, s * w, y, s * w, -y);
                line(c, 0., -y + 3., s * w, -y);
                if kind != "corner" {
                    line(c, 0., y - 3., s * w, y)
                }
                if matches!(kind, "column" | "short" | "tall" | "panel") {
                    line(c, s * w * 0.5, y + 3., s * w * 0.5, -y);
                }
            }
            line(c, 0., y + 3., 0., -y + 3.);
            if kind == "open-box" {
                line(c, -5., y, 0., y - 1.);
                line(c, 5., y, 0., y - 1.)
            }
        }
    }
    let font = if r.w >= 66. { 11.5 } else { 10. };
    let inset = ((r.w - crate::panel_kit::width(label, font)) / 2.).max(1.);
    c.caption(
        r.part(inset, r.h - 18., r.w - inset, 16.),
        label,
        font,
        if on { tone } else { WHITE },
    );
    c.hit(
        r,
        format!("builder:add:{kind}"),
        format!("Place {label} · tap or drag onto Stage"),
    )
}

fn number(n: f64) -> String {
    let n = if n.abs() < 0.0005 { 0. } else { n };
    format!("{n:.3}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_owned()
}
fn row(c: &mut Canvas, r: Box2, title: &str, field: &str, values: [f64; 3]) {
    let left = if r.w > 291. { 63. } else { 45. };
    c.label(r.part(0., 0., left, 26.), title, 11., DIM);
    let pitch = (r.w - left) / 3.;
    for i in 0..3 {
        let a = r.part(left + i as f32 * pitch, 0., pitch - 3., 26.);
        c.outline(a, 4., if a.has(c.at) { HOVER } else { BG }, EDGE);
        let axis = ["X", "Y", "Z"][i];
        c.label(a.part(5., 0., 10., 26.), axis, 11., AXES[i]);
        c.right(
            a.part(14., 0., a.w - 18., 26.),
            &number(values[i]),
            11.,
            WHITE,
        );
        c.hit(
            a,
            format!("field:builder:{field}:{i}"),
            format!("{title} {axis}"),
        );
    }
}
/// Centered 16 px symbols shared with the Stage toolbar.
pub(crate) fn transform_icon(c: &mut Canvas, center: P, tool: &str, tone: u32) {
    if tool == "r" {
        c.icon(center - p(8., 8.), "rotate-ccw", 16., tone);
        return;
    }
    let mut arrow = |tip: P| {
        let along = tip.normalize();
        let across = p(-along.y, along.x);
        let point = center + tip;
        let base = point - along * 3.;
        c.line(center, point, 1.6, tone);
        for side in [-1., 1.] {
            c.line(point, base + across * (side * 2.8), 1.6, tone);
        }
    };
    for sign in [-1., 1.] {
        if tool == "s" {
            arrow(p(6., -6.) * sign);
        } else {
            arrow(p(7., 0.) * sign);
            arrow(p(0., 7.) * sign);
        }
    }
}

fn direct_row(c: &mut Canvas, r: Box2, direct: bool) {
    let a = r.part(0., 0., r.w.min(125.), r.h);
    if a.has(c.at) {
        c.fill(a, 5., HOVER);
        c.port_hint =
            Some("Dragging the object moves it · The gizmo uses the selected tool".into());
    }
    let track = a.part(4., 6., 26., 14.);
    c.fill(track, 7., if direct { MINT } else { MUTED });
    c.dot(
        track.center() + p(if direct { 6. } else { -6. }, 0.),
        5.,
        BG,
    );
    c.caption(
        a.part(36., 0., a.w - 36., a.h),
        "Drag to move",
        11.5,
        if direct { WHITE } else { DIM },
    );
    c.hit(
        a,
        "builder:direct",
        if direct {
            "Direct drag on"
        } else {
            "Direct drag off"
        },
    );
    let space = r.w - a.w - 3.;
    if space >= 74. {
        let hint = if space >= 112. {
            "Alt + wheel · Gizmo"
        } else {
            "Alt + wheel"
        };
        let area = r.part(r.w - space, 0., space, r.h);
        c.right(area, hint, 11., DIM);
        if area.has(c.at) {
            c.port_hint = Some("Alt + wheel on Stage · Cycle transform tools".into());
        }
    }
}

fn tool_row(c: &mut Canvas, r: Box2, selected: Tool, light: bool, is_box: bool) {
    let tools = if light {
        &[Tool::Move, Tool::Rotate][..]
    } else {
        &[Tool::Move, Tool::Rotate, Tool::Scale][..]
    };
    let pitch = (r.w + 4.) / tools.len() as f32;
    for (i, t) in tools.iter().enumerate() {
        let a = r.part(i as f32 * pitch, 0., pitch - 4., r.h);
        let shortcut = match t {
            Tool::Move => "W",
            Tool::Rotate => "E",
            Tool::Scale => "R",
        };
        let on = *t == selected;
        let hot = a.has(c.at);
        let label = if is_box && *t == Tool::Scale {
            "Stretch"
        } else {
            t.label()
        };
        let tone = if on { BG } else { WHITE };
        c.outline(
            a,
            5.,
            if on {
                MINT
            } else if hot {
                HOVER
            } else {
                BASE
            },
            if on { MINT } else { EDGE },
        );
        let width = crate::panel_kit::width(label, 11.5);
        let stacked = a.h > 36.;
        let keycap = a.w >= 47.;
        let inline_width = if stacked { 0. } else { width + 6. };
        let y = if stacked { a.y + 12.5 } else { a.center().y };
        let x = a.center().x - (inline_width + if keycap { 22. } else { 0. }) * 0.5;
        transform_icon(c, p(x, y), t.field(), tone);
        if keycap {
            let badge = rect(x + 14. + inline_width, y - 8., 16., 16.);
            c.fill(badge, 3., BG);
            let tx = badge.center().x - crate::panel_kit::width(shortcut, 10.5) * 0.5;
            c.caption(
                rect(tx, badge.y, 14., badge.h),
                shortcut,
                10.5,
                if on { MINT } else { DIM },
            );
        }
        let name = if stacked {
            rect(
                (a.center().x - width * 0.5).max(a.x + 2.),
                a.y + 22.,
                (width + 2.).min(a.w - 4.),
                18.,
            )
        } else {
            rect(x + 14., a.y, width + 2., a.h)
        };
        c.caption(name, label, 11.5, tone);
        let hint = format!("{label}  ·  {shortcut}");
        if hot {
            c.port_hint = Some(hint.clone());
        }
        c.hit(a, format!("builder:tool:{}", t.field()), hint);
    }
}
fn hierarchy(project: &Project) -> Vec<(usize, Target)> {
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
impl Studio {
    pub(crate) fn builder_panel(&self, c: &mut Canvas, r: Box2, offset: f32) -> f32 {
        if r.w < 90. {
            return 0.;
        }
        let r = r.part(9., 0., r.w - 18., r.h);
        let mut y = 8. - offset;
        let b = &self.builder;
        let project = &self.doc.project;
        let action_width = if r.w >= 258. {
            c.heading(r.at() + p(0., y + 5.), "Temple kit", 14., WHITE);
            104.
        } else {
            r.w - 62.
        };
        if self.panel_available("Share") {
            c.btn(r.part(r.w - 58., y, 58., 27.), "open:Share", "Share", false);
        }
        c.btn(
            r.part(r.w - action_width - 62., y, action_width, 27.),
            "native:temple",
            if action_width >= 97. {
                "Open Temple"
            } else {
                "Temple"
            },
            false,
        );
        y += 30.;
        c.label(
            r.part(0., y, r.w, 19.),
            "Drag onto Stage or tap to place",
            11.5,
            DIM,
        );
        y += 22.;
        let columns = (((r.w + 4.) / 66.).floor() as usize).clamp(2, 7);
        let pitch = (r.w + 4.) / columns as f32;
        for (i, (kind, label)) in KIT.iter().enumerate() {
            let a = r.part(
                (i % columns) as f32 * pitch,
                y + (i / columns) as f32 * 49.,
                pitch - 4.,
                45.,
            );
            if a.intersects(r) {
                tile(
                    c,
                    a,
                    kind,
                    label,
                    self.drag
                        .as_ref()
                        .and_then(|d| d.key.strip_prefix("builder:add:"))
                        == Some(*kind),
                )
            }
        }
        y += KIT.len().div_ceil(columns) as f32 * 49. + 4.;
        let half = (r.w - 4.) * 0.5;
        c.btn(
            r.part(0., y, half, 26.),
            "builder:grid",
            if b.hide_grid { "Grid off" } else { "Grid on" },
            !b.hide_grid,
        );
        c.btn(
            r.part(half + 4., y, half, 26.),
            "builder:local",
            if b.local { "Local axes" } else { "World axes" },
            b.local,
        );
        y += 30.;
        let prefix = if r.w >= 248. { 40. } else { 0. };
        if prefix > 0. {
            c.label(r.part(0., y, prefix, 26.), "Snap", 11.5, DIM);
        }
        let pitch = (r.w - prefix + 4.) / 4.;
        for (i, (key, snap)) in [
            ("60", Snap::Bay),
            ("30", Snap::Half),
            ("15", Snap::Fine),
            ("free", Snap::Free),
        ]
        .into_iter()
        .enumerate()
        {
            let cell = r.part(prefix + i as f32 * pitch, y, pitch - 4., 26.);
            let text = if pitch < 52. && snap != Snap::Free {
                key
            } else {
                snap.label()
            };
            c.btn(cell, &format!("builder:snap:{key}"), text, b.snap == snap);
            if cell.has(c.at) {
                c.port_hint = Some(format!("Grid snap  ·  {}", snap.label()));
            }
        }
        y += 30.;
        let pitch = (r.w * 0.105).clamp(19., 30.);
        let wrap = r.w < 210.;
        let end_w = if wrap {
            (r.w - 3.) * 0.5
        } else {
            (r.w * 0.21).min(57.)
        };
        let reserve = if wrap { 0. } else { 2. * end_w + 6. };
        let field = r.part(pitch + 3., y, r.w - 2. * pitch - reserve - 6., 26.);
        c.btn(r.part(0., y, pitch, 26.), "builder:plane:down", "−", false);
        c.outline(field, 4., if field.has(c.at) { HOVER } else { BG }, EDGE);
        let prefix = if field.w > 89. { "Level " } else { "" };
        c.label(
            field.part(4., 0., field.w - 6., 26.),
            &format!("{prefix}{} m", number(b.elevation)),
            11.5,
            WHITE,
        );
        c.hit(
            field,
            "field:builder:level",
            "Build height above floor (metres)",
        );
        c.btn(
            r.part(field.end().x - r.x + 3., y, pitch, 26.),
            "builder:plane:up",
            "+",
            false,
        );
        if wrap {
            y += 30.;
        }
        c.btn(
            r.part(r.w - 2. * end_w - 3., y, end_w, 26.),
            "builder:plane:floor",
            "Floor",
            b.elevation.abs() < 1e-6,
        );
        c.btn(
            r.part(r.w - end_w, y, end_w, 26.),
            "builder:plane:top",
            "Top",
            false,
        );
        if r.part(0., y, r.w, 26.).has(c.at) {
            c.port_hint = Some("Build level  ·  ±15 cm  ·  Top aligns to the selection".into());
        }
        y += 30.;
        direct_row(c, r.part(0., y, r.w, 26.), b.direct());
        y += 30.;
        let selected = self.builder_target();
        if let Some(target) = &selected
            && let Ok(pose) = target.pose(project, b.local)
        {
            let light = matches!(target, Target::Light(_));
            let focus_w = if r.w >= 200. { 56. } else { 36. };
            let title = r.part(0., y, r.w - focus_w - 4., 26.);
            c.heading(
                title.at() + p(0., 3.),
                crate::panel_kit::fit(target.label(project).unwrap_or("Selection"), title.w, 14.),
                14.,
                if light { GOLD } else { MINT },
            );
            c.hit(title, "field:builder:name", "Rename selection");
            c.btn(
                r.part(r.w - focus_w, y, focus_w, 25.),
                "builder:focus",
                if focus_w > 40. { "Focus" } else { "Fit" },
                false,
            );
            y += 30.;
            let tool_height = if r.w >= if light { 202. } else { 305. } {
                31.
            } else {
                43.
            };
            let is_box = self.builder_is_box();
            tool_row(c, r.part(0., y, r.w, tool_height), b.tool, light, is_box);
            y += tool_height + 5.;
            row(c, r.part(0., y, r.w, 26.), "Pos m", "p", pose.position);
            y += 30.;
            row(
                c,
                r.part(0., y, r.w, 26.),
                "Rot °",
                "r",
                pose.rotation.map(|a| a * 360.),
            );
            y += 30.;
            if let Target::Light(id) = target {
                c.btn(
                    r.part(0., y, half, 26.),
                    "field:builder:angle",
                    &format!("Cone {}°", number(angle(project, id) as f64)),
                    false,
                );
                c.btn(
                    r.part(half + 4., y, half, 26.),
                    "open:Fixture setup",
                    "Fixture setup",
                    false,
                );
            } else {
                row(
                    c,
                    r.part(0., y, r.w, 26.),
                    if is_box { "Stretch" } else { "Scale" },
                    "s",
                    pose.scale,
                );
            }
            y += 33.;
            let parent = target
                .resolve(project)
                .and_then(|id| project.scene.nodes.get(id))
                .and_then(|n| n.parent.as_ref())
                .and_then(|k| project.scene.nodes.get(k));
            if let Some(n) = parent {
                c.label(
                    r.part(0., y, r.w, 20.),
                    &format!("Parent · {}", n.name),
                    11.5,
                    DIM,
                );
                y += 23.;
            }
            let third = (r.w + 4.) / 3.;
            for (i, key, label) in [
                (0, "copy", "Copy"),
                (
                    1,
                    "parent",
                    if b.parent_for.is_some() {
                        "Cancel"
                    } else {
                        "Parent"
                    },
                ),
                (
                    2,
                    "delete",
                    if matches!(target, Target::Light(_)) {
                        "Delete light"
                    } else {
                        "Delete object"
                    },
                ),
            ] {
                c.btn(
                    r.part(third * i as f32, y, third - 4., 26.),
                    if key == "delete" {
                        format!("builder:delete:{}", target.key())
                    } else {
                        format!("builder:{key}")
                    },
                    label,
                    key == "parent" && b.parent_for.is_some(),
                );
            }
            y += 30.;
            if parent.is_some() || b.parent_for.is_some() {
                let w = if parent.is_some() { half } else { r.w };
                c.btn(
                    r.part(0., y, w, 26.),
                    "builder:keep",
                    if b.inherit_local {
                        "Keep local"
                    } else {
                        "Keep world"
                    },
                    !b.inherit_local,
                );
                if parent.is_some() {
                    c.btn(
                        r.part(half + 4., y, half, 26.),
                        "builder:unparent",
                        "Clear parent",
                        false,
                    );
                }
                y += 31.;
            }
        }
        let list = hierarchy(project);
        c.heading(
            r.at() + p(0., y + 4.),
            if b.parent_for.is_some() {
                "Pick a parent on Stage or below".to_owned()
            } else {
                format!("Hierarchy   {}", list.len())
            },
            12.5,
            if b.parent_for.is_some() { GOLD } else { DIM },
        );
        y += 25.;
        for (depth, t) in list {
            let a = r.part(0., y, r.w, 25.);
            y += 27.;
            if !r.intersects(a) {
                continue;
            }
            let active = Some(&t) == selected.as_ref();
            if active || a.has(c.at) {
                c.fill(a, 4., if active { 0x1b3b39 } else { HOVER })
            }
            let indent = depth.min(8) as f32 * 10.;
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
            let color = if light { GOLD } else { MINT };
            c.fill(
                a.part(indent + 5., 9., 7., 7.),
                if light { 3.5 } else { 1. },
                color,
            );
            let label = t.label(project).unwrap_or("Object");
            c.label(
                a.part(indent + 19., 0., r.w - indent - 22., 25.),
                label,
                12.,
                if active { MINT } else { WHITE },
            );
            c.hit(a, format!("builder:pick:{}", t.key()), label);
        }
        y + 2.
    }
}
