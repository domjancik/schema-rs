//! Stage-local controls share the Builder tools and scene visibility actions.
use crate::*;

struct Button {
    key: &'static str,
    title: &'static str,
    on: bool,
}

impl Button {
    fn new(key: &'static str, title: &'static str, on: bool) -> Self {
        Self { key, title, on }
    }

    fn paint(&self, c: &mut Canvas, r: Box2, can_scale: bool, keys: &commands::Bindings) {
        let enabled = self.key != "builder:tool:s" || can_scale;
        let hot = r.has(c.at);
        let active = self.on && enabled;
        let transform = self.key.strip_prefix("builder:tool:");
        if active || (hot && enabled) {
            let fill = match (active, hot, transform.is_some()) {
                (true, true, _) => 0x28594f,
                (true, false, true) => 0x1d493f,
                (true, false, false) => 0x142e30,
                _ => 0x26394c,
            };
            c.fill(r.inset(1.), 5., fill);
        }
        let tone = if !enabled {
            0x48586b
        } else if active {
            MINT
        } else if hot {
            WHITE
        } else {
            0x99acc3
        };
        if let Some(tool) = transform {
            crate::builder::transform_icon(c, r.center(), tool, tone);
        } else {
            symbol(c, r.center(), self.key, tone);
        }
        let title = if !enabled {
            "Select a scene object to scale"
        } else {
            self.title
        };
        let title = keys.tooltip(self.key, title);
        if hot {
            c.port_hint = Some(title.clone());
        }
        // The Builder handler explains why fixtures cannot be scaled.
        c.hit(r, self.key, title);
    }
}

// All layer symbols fit the same 16-unit box as the transform icons. Paths
// are drawn directly so they are available in both native and web builds.
fn symbol(c: &mut Canvas, center: P, key: &str, color: u32) {
    let at = |x: f32, y: f32| center + p(x, y);
    let path = |c: &mut Canvas, points: &[(f32, f32)]| {
        for pair in points.windows(2) {
            let [(x, y), (u, v)] = [pair[0], pair[1]];
            c.line(at(x, y), at(u, v), 1.45, color);
        }
    };
    match key {
        "stagearea:box" => {
            path(c, &[(-7., -5.), (7., -5.), (7., 5.), (-7., 5.), (-7., -5.)]);
            for x in [-7., 7.] {
                for y in [-5., 5.] {
                    c.dot(at(x, y), 1.7, color);
                }
            }
        }
        "stagearea:circle" => {
            for i in 0..12 {
                let a = i as f32 * std::f32::consts::TAU / 12.;
                c.line(
                    center + P::from_angle(a) * 7.,
                    center + P::from_angle(a + 0.34) * 7.,
                    1.55,
                    color,
                );
            }
            c.dot(center, 1.55, color);
        }
        "stagearea:lasso" => {
            path(
                c,
                &[
                    (-4., 3.),
                    (-7., 0.),
                    (-7., -4.),
                    (-3., -7.),
                    (3., -7.),
                    (7., -4.),
                    (7., 0.),
                    (4., 3.),
                    (-4., 3.),
                    (-2., 0.),
                    (1., 1.),
                    (0., 5.),
                    (3., 7.),
                ],
            );
            c.dot(at(-4., 3.), 1.8, color);
        }
        "scene:grid" => {
            for k in [-6.75, -2.25, 2.25, 6.75] {
                path(c, &[(k, -6.75), (k, 6.75)]);
                path(c, &[(-6.75, k), (6.75, k)]);
            }
        }
        "scene:lamps" => {
            path(
                c,
                &[
                    (-7., -3.),
                    (-3., -7.),
                    (2., -5.),
                    (4., -3.),
                    (-3., 4.),
                    (-5., 2.),
                    (-7., -3.),
                ],
            );
            for (a, b) in [
                ((0., 4.), (1., 7.)),
                ((3., 3.), (6., 6.)),
                ((4., 0.), (7., 1.)),
            ] {
                path(c, &[a, b]);
            }
        }
        "scene:helpers" => {
            c.dot(center, 2., color);
            for sign in [-1., 1.] {
                for x in [4., 7.] {
                    let u = sign * x;
                    path(
                        c,
                        &[
                            (u * 0.68, -x * 0.71),
                            (u * 0.94, -x * 0.36),
                            (u, 0.),
                            (u * 0.94, x * 0.36),
                            (u * 0.68, x * 0.71),
                        ],
                    );
                }
            }
        }
        "scene:labels" => {
            path(
                c,
                &[
                    (-7., -6.),
                    (0., -6.),
                    (7., 1.),
                    (1., 7.),
                    (-7., -1.),
                    (-7., -6.),
                ],
            );
            c.dot(at(-3.5, -2.5), 1.3, color);
        }
        "scene:guides" => {
            path(c, &[(-7., -6.), (7., -2.), (-2., 7.), (-7., -6.)]);
            for z in [0.18, 0.5, 0.82] {
                c.dot(at(-7. + 9.5 * z, -6. + 8.5 * z), 0.9, color);
            }
        }
        "scene:gizmos" => {
            for (x, y) in [(0., -6.), (-6., 4.), (6., 4.)] {
                path(c, &[(0., 0.), (x, y)]);
                c.dot(at(x, y), 1.8, color);
            }
            c.dot(center, 1.7, color);
        }
        "scene:clean" => {
            for x in [-1., 1.] {
                for y in [-1., 1.] {
                    path(
                        c,
                        &[(x * 3., y * 6.5), (x * 6.5, y * 6.5), (x * 6.5, y * 3.)],
                    );
                }
            }
        }
        "scene:layers" => {
            path(
                c,
                &[(0., -7.), (7., -3.5), (0., 0.), (-7., -3.5), (0., -7.)],
            );
            for y in [0., 3.5] {
                path(c, &[(-7., y), (0., y + 3.5), (7., y)]);
            }
        }
        _ => {}
    }
}

impl Studio {
    pub(crate) fn stage_tool_strip(&self, c: &mut Canvas, r: Box2) {
        let layers = &self.stage_layers;
        if layers.clean || r.w < 58. {
            return;
        }
        let top = if self.ambient_rect(r).is_some_and(|b| b.y > r.y + 38.) {
            79.
        } else {
            58.
        };
        let bottom = if self.scenery.until > self.time && r.h >= 260. {
            61.
        } else {
            43.
        };
        let available = r.h - top - bottom;
        if available < 30. {
            return;
        }
        use crate::map_selection::Tool;
        let tool = if layers.area == Tool::Move {
            self.builder_transform_tool()
        } else {
            ""
        };
        let selectors = [
            Button::new(
                "stagearea:box",
                "Box select lights · Shift adds",
                layers.area == Tool::Rectangle,
            ),
            Button::new(
                "stagearea:circle",
                "Circle select lights · Shift adds",
                layers.area == Tool::Circle,
            ),
            Button::new(
                "stagearea:lasso",
                "Lasso select lights · Shift adds",
                layers.area == Tool::Lasso,
            ),
        ];
        let building = self.builder_object_selected();
        let grid_visible = if building {
            self.builder_grid_visible()
        } else {
            !layers.grid_off
        };
        let transforms = [
            Button::new("builder:tool:m", "Move", tool == "m"),
            Button::new("builder:tool:r", "Rotate", tool == "r"),
            Button::new(
                "builder:tool:s",
                if self.builder_is_box() {
                    "Stretch"
                } else {
                    "Scale"
                },
                tool == "s",
            ),
        ];
        let switches = [
            Button::new("scene:grid", "Grid", grid_visible),
            Button::new("scene:lamps", "Light markers", layers.lamps()),
            Button::new("scene:helpers", "Virtual fixtures", layers.helpers()),
            Button::new("scene:labels", "Labels", layers.labels()),
            Button::new("scene:guides", "Light guides", layers.guides()),
            Button::new("scene:gizmos", "Gizmos", layers.gizmos()),
        ];
        let menu = Button::new("scene:layers", "Stage layers", false);
        let clean = Button::new("scene:clean", "Clean view", false);
        let preferred: f32 = if self.touch_input || self.display.touch {
            36.
        } else {
            30.
        };
        let minimum = if preferred > 30. { 30. } else { 25. };
        // Prefer a single column. On a short landscape viewport keep W/E/R
        // together in a row and leave the orientation cube clear on the right.
        let horizontal = available
            < if building {
                4. * minimum + 13.
            } else {
                2. * minimum + 13.
            };
        let space = if horizontal {
            r.w - if r.w >= 205. { 112. } else { 20. }
        } else {
            available
        };
        let tools = building && space >= 4. * minimum + 13.;
        let mut groups: Vec<&[Button]> = Vec::with_capacity(3);
        if tools {
            groups.push(&transforms);
        }
        let mut left = space - 6. - if tools { 3. * minimum + 7. } else { 0. };
        if left >= 4. * minimum + 7. {
            groups.push(&selectors);
            left -= 3. * minimum + 7.;
        }
        if left >= 7. * minimum + 7. && !horizontal {
            groups.push(&switches);
        } else {
            groups.push(std::slice::from_ref(&menu));
        }
        if left >= 2. * minimum + 7. {
            groups.push(std::slice::from_ref(&clean));
        }
        let n = groups.iter().map(|g| g.len()).sum::<usize>() as f32;
        let gaps = (groups.len() - 1) as f32 * 7.;
        let size = preferred
            .min((space - 6. - gaps) / n)
            .min(available - 6.)
            .floor();
        let length = n * size + 6. + gaps;
        let slot = |offset: f32, along: f32, across: f32| {
            if horizontal {
                r.part(10. + offset, top, along, across)
            } else {
                r.part(10., top + offset, across, along)
            }
        };
        c.outline(slot(0., length, size + 6.), 8., 0x0f1825, 0x334253);
        let mut offset = 3.;
        let can_scale = self.builder_can_scale();
        for (index, group) in groups.iter().enumerate() {
            if index > 0 {
                c.fill(slot(offset, 7., size + 6.).inset(3.), 0.5, 0x354658);
                offset += 7.;
            }
            for button in *group {
                let button_box = slot(offset, size, size + 6.);
                let button_box = rect(
                    button_box.center().x - size * 0.5,
                    button_box.center().y - size * 0.5,
                    size,
                    size,
                );
                button.paint(c, button_box, can_scale, &self.bindings);
                offset += size;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stage_tools_fit_between_camera_and_footer_controls() {
        let mut s = Studio::new();
        s.build_layout();
        for (w, h) in [(740., 500.), (390., 320.), (480., 190.), (210., 165.)] {
            let r = rect(53., 81., w, h);
            let mut c = Canvas::default();
            s.scene_toolbar(&mut c, r);
            let first = c.hits.len();
            s.stage_tool_strip(&mut c, r);
            let added = &c.hits[first..];
            assert!(
                added
                    .iter()
                    .any(|b| matches!(b.key.as_str(), "scene:layers" | "scene:grid"))
            );
            if w >= 390. {
                assert!(added.iter().any(|b| b.key == "builder:tool:m"));
            }
            if w >= 390. {
                for tool in ["m", "r", "s"] {
                    let key = format!("builder:tool:{tool}");
                    let button = added.iter().find(|b| b.key == key).unwrap();
                    assert_eq!(button.r.w, button.r.h);
                    assert!(button.r.w <= 36.);
                }
            }
            for (i, b) in added.iter().enumerate() {
                assert!(b.r.end().y < r.end().y - 36.);
                assert!(b.r.x >= r.x && b.r.end().x <= r.end().x);
                for prior in &c.hits[..first + i] {
                    let common = b.r.crop(prior.r);
                    assert!(
                        common.w < 0.01 || common.h < 0.01,
                        "{} overlaps {}",
                        b.key,
                        prior.key
                    );
                }
            }
        }
        s.stage_layers.clean = true;
        let mut c = Canvas::default();
        s.stage_tool_strip(&mut c, rect(0., 0., 800., 550.));
        assert!(c.hits.is_empty());
    }
}
