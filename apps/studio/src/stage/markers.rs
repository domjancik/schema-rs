//! Screen-space Stage controls. Keep aiming guides behind the Builder axes.
use crate::*;
use vello::peniko::{Color, Gradient};

fn square(a: P, radius: f32) -> Box2 {
    rect(a.x - radius, a.y - radius, 2. * radius, 2. * radius)
}

fn packed(rgb: V) -> u32 {
    let [r, g, b] = rgb.to_array().map(|v| (v * 255.).round() as u8);
    u32::from_be_bytes([0, r, g, b])
}

fn glow(c: &mut Canvas, a: P, radius: f32, rgb: V) {
    let peak = rgb.max_element();
    if peak <= 0. {
        return;
    }
    let [_, r, g, b] = packed(rgb / peak).to_be_bytes();
    let alpha = |n: f32| Color::from_rgba8(r, g, b, (n * peak.sqrt()) as u8);
    let gradient = Gradient::new_radial((a.x as f64, a.y as f64), radius).with_stops([
        alpha(245.),
        alpha(151.),
        alpha(53.),
        alpha(12.),
        alpha(0.),
    ]);
    c.ops.push(Shape::Gradient(
        square(a, radius),
        radius,
        Arc::new(gradient),
    ));
}

// The source sphere in the web builder was 13 cm in radius. Bound it in
// screen space for both close work and wide architectural views.
fn marker_radius(px_per_m: f32, picked: bool) -> f32 {
    (0.132 * px_per_m).clamp(9., 11.) + if picked { 2. } else { 0. }
}

pub(super) fn pixels_per_m(m: Mat4, world: V, r: Box2) -> f32 {
    let depth = (m * world.extend(1.)).w.max(0.001);
    0.5 * r.h * m.row(1).truncate().length() / depth
}

impl Studio {
    pub(crate) fn light_guides(&self, c: &mut Canvas, r: Box2, m: Mat4) -> Option<(P, f32)> {
        if !self.stage_layers.guides()
            || (self.builder_object_selected() && self.hierarchy.selected.is_some())
        {
            return None;
        }
        let j = self.doc.fixture_index()?;
        let pose = self.pose(j);
        if pose.local.len() != 1 {
            return None;
        }
        let angle = self
            .beam_drag_angle(c.pane, r)
            .or_else(|| self.builder_light(&self.doc.fixture));
        if angle.is_none() && !self.desk.transform && !self.builder_object_selected() {
            return None;
        }
        let source = pose.point(0);
        let to_screen = |v| project(m, v, r.size()).map(|a| a + r.at());
        let start = to_screen(source).filter(|a| r.has(*a))?;
        let (dir, spread) = crate::gpu::beam_axis(pose.rotated, angle);
        // A schematic cone, never a claim about throw distance. Bound the
        // projected slant, so even very wide beams remain inspectable.
        let reach =
            (r.w.min(r.h) * 0.29).clamp(55., 138.) / pixels_per_m(m, source, r) / spread.hypot(1.);
        let center = source + dir * reach;
        let right = pose.rotated * V::X;
        let up = dir.cross(right);
        let point = |i: usize| {
            let (s, t) = (i as f32 * std::f32::consts::TAU / 48.).sin_cos();
            to_screen(center + (s * up + t * right) * reach * spread)
        };
        c.clip(r);
        let mut prev = point(0);
        for i in 1..=48 {
            let next = point(i);
            if let (Some(a), Some(b)) = (prev, next) {
                c.line(a, b, 1.25, 0x65bca9);
                if i % 12 == 0 {
                    c.line(start, b, 1., 0x46877f);
                }
            }
            prev = next;
        }
        if let Some(target) = to_screen(center) {
            c.dot(target, 3., BG);
            c.dot(target, 1.8, MINT);
        }
        c.pop();
        let angle = angle?;
        // Prefer a visible outer edge well clear of the pivot. The handle
        // itself is painted after fixture markers and the transform gizmo.
        let rim = (0..48)
            .filter_map(point)
            .filter(|pt| r.inset(12.).has(*pt))
            .max_by(|a, b| {
                a.distance_squared(start)
                    .total_cmp(&b.distance_squared(start))
            })?;
        Some((rim, angle))
    }

    pub(crate) fn fixture_markers(&self, c: &mut Canvas, r: Box2, m: Mat4) {
        let mut tip = None;
        let object = self.builder_object_selected() && self.hierarchy.selected.is_some();
        let screen = |v| project(m, v, r.size()).map(|a| a + r.at());
        let lamps = self.stage_layers.lamps();
        let helpers = self.stage_layers.helpers();
        let labels = self.stage_layers.labels();
        let guides = self.stage_layers.guides();
        c.clip(r);
        let draft = self.stagehand_preview_doc();
        let version = draft
            .filter(|_| self.builder_object_selected())
            .and_then(|_| self.stagehand_draft_version());
        // Resolve by stable ID. Insertion and deletion can change every
        // following capture index. Compute permission scope once per pane.
        let linked: BTreeSet<_> = draft
            .into_iter()
            .flat_map(|d| d.project.scene.nodes.values())
            .filter_map(|n| n.fixture.as_deref())
            .collect();
        let mut proposed: BTreeMap<_, _> = draft
            .into_iter()
            .flat_map(|d| d.project.fixtures.iter())
            .map(|f| (f.id.as_str(), f))
            .collect();
        let draft_hit = |c: &mut Canvas, a: P, id: &str, name: &str, helper: bool| {
            if let Some(v) = version
                && linked.contains(id)
                && self.stagehand_draft_fixture_allowed(id, helper)
            {
                c.hit(
                    square(a, if self.touch_input { 22. } else { 13. }),
                    format!("builder:drag:draft:{v}:light:{id}"),
                    name,
                );
            }
        };
        for j in 0..self.visible_count() {
            let f = &self.doc.project.fixtures[j];
            let edited = proposed.remove(f.id.as_str());
            let helper = f.pixel_positions.is_empty();
            if (helper && !helpers) || (!helper && !lamps) {
                continue;
            }
            let setup = edited.map_or_else(
                || self.position(j),
                |e| V::from_array(e.position.map(|x| x as f32)),
            );
            let Some(a) = screen(setup).filter(|a| r.inset(14.).has(*a)) else {
                continue;
            };
            if draft.is_some() && edited.is_none() {
                if guides {
                    c.line(a - p(8., 8.), a + p(8., 8.), 2., ROSE);
                    c.line(a - p(-8., 8.), a + p(-8., 8.), 2., ROSE);
                }
                continue;
            }
            let picked = self.selection_ui.area.stage_preview(r).map_or_else(
                || !object && (f.id == self.doc.fixture || self.group.contains(&f.id)),
                |group| group.contains(&f.id),
            );
            let hovered = a.distance(self.at) < 16.;
            let radius = marker_radius(pixels_per_m(m, setup, r), picked || hovered);
            let pose = self.pose(j);
            let emitter =
                if helper && !self.black && self.rig.revision >= self.scenery.capture_floor {
                    self.rig.emitters.iter().find(|e| e.fixture == f.id)
                } else {
                    None
                };
            let (live, rgb) = if let Some(e) = emitter {
                let [red, green, blue, _] = e.color;
                (
                    V::from_array(e.position.map(|x| x as f32)),
                    (v(red as f32, green as f32, blue as f32) * e.intensity as f32)
                        .clamp(V::ZERO, V::ONE),
                )
            } else {
                (pose.origin, pose.color(0))
            };
            let peak = rgb.max_element();
            let tone = if picked {
                MINT
            } else if hovered {
                WHITE
            } else if helper {
                GOLD
            } else {
                0x718299
            };
            let end = screen(live).filter(|b| guides && b.distance(a) > 17.);
            if let Some(b) = end {
                c.line(a, b, 1., if picked { MINT } else { 0x697d96 });
                if r.has(b) {
                    glow(c, b, 22., rgb);
                    c.dot(b, 5., BG);
                    c.dot(b, 3.5, if peak > 0. { packed(rgb) } else { tone });
                }
            } else if !helper || picked || hovered {
                glow(c, a, radius * 3.1, rgb);
            }
            // Use a different silhouette for virtual sources. Selection is
            // independent of output color and remains visible at blackout.
            let face = if peak > 0. {
                rgb / peak.sqrt()
            } else {
                V::ZERO
            };
            let dot = |c: &mut Canvas, size, color| {
                c.fill(square(a, size), if helper { 3.5 } else { size }, color);
            };
            dot(c, radius + 1., BG);
            dot(c, radius, tone);
            dot(c, radius - if picked { 2. } else { 1. }, BG);
            if peak > 0. {
                dot(c, radius - if picked { 3.5 } else { 2. }, packed(face));
            }
            if labels {
                let label = format!("{:02}", j + 1);
                let font = (radius * 2.55 / label.len() as f32).min(10.);
                let ink = if face.dot(v(0.213, 0.715, 0.072)) > 0.52 {
                    BG
                } else {
                    WHITE
                };
                c.bold(
                    a - p(label.len() as f32 * font * 0.3, font * 0.6),
                    label,
                    font,
                    ink,
                );
            }
            if draft.is_some() {
                draft_hit(c, a, &f.id, &f.name, helper);
            } else {
                c.hit(square(a, 13.), self.builder_fixture_key(&f.id), &f.name);
            }
            if hovered {
                let state = if self.black {
                    "Blackout".to_owned()
                } else if let Some(e) = emitter.filter(|_| guides) {
                    format!("Emitter · {:.2} m", e.range)
                } else if helper {
                    "Virtual".to_owned()
                } else if pose.light.is_none() {
                    "No capture".to_owned()
                } else {
                    format!("{:.0}% · #{:06X}", peak * 100., packed(rgb))
                };
                tip = Some((a, &f.name, state, tone));
            }
        }
        for f in proposed.into_values() {
            if !lamps || f.pixel_positions.is_empty() {
                continue;
            }
            let Some(j) = self
                .stage_project()
                .fixtures
                .iter()
                .position(|v| v.id == f.id)
            else {
                continue;
            };
            let pose = self.stage_pose(j);
            let Some(a) = screen(pose.point(0)).filter(|a| r.inset(14.).has(*a)) else {
                continue;
            };
            glow(c, a, 11., pose.color(0));
            c.outline(square(a, 11.), 11., packed(pose.color(0)), GOLD);
            c.line(a - p(5., 0.), a + p(5., 0.), 2., GOLD);
            c.line(a - p(0., 5.), a + p(0., 5.), 2., GOLD);
            draft_hit(c, a, &f.id, &f.name, false);
        }
        if let Some((a, name, state, tone)) =
            tip.filter(|_| r.w > 140. && r.h > 100. && self.drag.is_none())
        {
            let width = 166_f32.min(r.w - 8.);
            let x = (a.x - width * 0.5).clamp(r.x + 4., r.end().x - width - 4.);
            let offset = if self.builder_object_selected() || self.desk.transform {
                79.
            } else {
                21.
            };
            let y = if a.y + offset + 48. < r.end().y {
                a.y + offset
            } else {
                (a.y - offset - 44.).max(r.y + 4.)
            };
            let panel = rect(x, y, width, 44.);
            c.outline(panel, 7., BASE, 0x455270);
            c.label(panel.part(9., 4., width - 18., 18.), name, 12., WHITE);
            c.label(panel.part(9., 22., width - 18., 17.), &state, 11., tone);
        }
        c.pop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn optical_radius_stays_readable_in_orthographic_and_perspective_views() {
        let rect = rect(10., 40., 800., 600.);
        for ortho in [false, true] {
            let camera = Camera {
                ortho,
                ..Default::default()
            };
            let (_, m) = camera.frame(rect.size());
            let center = camera.center();
            let right = camera.axes().0;
            let a = project(m, center, rect.size()).unwrap();
            let b = project(m, center + right, rect.size()).unwrap();
            assert!((pixels_per_m(m, center, rect) - a.distance(b)).abs() < 0.001);
        }
        assert_eq!(marker_radius(0.1, false), 9.);
        assert_eq!(marker_radius(1000., true), 13.);
    }

    #[test]
    fn blackout_removes_glow_without_changing_the_fixture_target() {
        let mut s = Studio::new();
        s.doc.project.fixtures.truncate(1);
        s.stage = rect(0., 0., 800., 600.);
        s.camera.target = s.position(0);
        s.rig.revision = s.scenery.capture_floor;
        let id = s.doc.project.fixtures[0].id.clone();
        s.rig.lights = vec![crate::capture::Light {
            id: id.clone(),
            position: s.position(0),
            captured: true,
            rgb: vec![[255, 96, 0]],
            ..Default::default()
        }];
        let (_, m) = s.camera.frame(s.view());
        for black in [false, true] {
            s.black = black;
            let mut canvas = Canvas::default();
            s.fixture_markers(&mut canvas, s.stage, m);
            assert_eq!(
                canvas.ops.iter().any(|x| matches!(x, Shape::Gradient(..))),
                !black
            );
            let target = canvas.find(p(400., 300.)).unwrap();
            assert_eq!(target.key, s.builder_fixture_key(&id));
            assert_eq!(target.r.size(), p(26., 26.));
            assert!(canvas.clips.is_empty());
        }
    }
}
