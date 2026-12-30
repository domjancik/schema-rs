//! Read-only schematic. Reuse Stage projection, DMX preview decoding and beam
//! geometry. Never install the comparison engine in Studio or attach transport.
use crate::{BG, Box2, Camera, Canvas, DIM, MINT, P, Project, V, WHITE, p, project, v};
use schema_rs::{engine::Engine, lighting::Emitter};
use std::{
    collections::BTreeMap,
    f32::consts::{FRAC_PI_2, TAU},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum View {
    #[default]
    Camera,
    Top,
    Front,
    Side,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Overlays {
    pub(super) bounds: bool,
    pub(super) axes: bool,
    pub(super) beams: bool,
    pub(super) emitters: bool,
}

impl Default for Overlays {
    fn default() -> Self {
        Self {
            bounds: true,
            axes: true,
            beams: true,
            emitters: false,
        }
    }
}

pub(super) struct Comparison {
    camera: Camera,
    frames: [Frame; 2],
    lo: V,
    hi: V,
}

#[derive(Default)]
struct Frame {
    lamps: Vec<(V, u32)>,
    beams: Vec<(V, V, V, f32)>,
    boxes: Vec<[V; 8]>,
    paths: BTreeMap<(String, usize, u64), Vec<V>>,
    emitters: Vec<Emitter>,
}

fn xyz(point: [f64; 3]) -> V {
    V::from_array(point.map(|x| x as f32))
}

fn frame(source: &Project, seconds: f64) -> Result<Frame, String> {
    let mut isolated = source.clone();
    isolated.output.enabled = false;
    let mut engine = Engine::new(isolated)?;
    let mut out = Frame::default();
    let steps = (seconds * 32.).ceil().min(512.) as usize;
    // Sample at most nine positions for each emitter. Keep the actual scene
    // intact so animated parents and receivers evaluate normally.
    for i in 0..=steps {
        engine.tick(if i == 0 { 0. } else { seconds / steps as f64 });
        if i < steps && i % steps.div_ceil(8) != 0 {
            continue;
        }
        let snap = engine.snapshot();
        if snap.emitters.len() > 128 {
            return Err("Compare supports up to 128 emitters.".into());
        }
        for e in &snap.emitters {
            out.paths
                .entry((e.fixture.clone(), e.layer, e.node))
                .or_default()
                .push(xyz(e.position));
        }
        if i != steps {
            continue;
        }
        let mut channels = BTreeMap::new();
        for f in &snap.fixtures {
            let id = &f.fixture.id;
            channels.insert(id.as_str(), (f.result.position, f.result.rotation));
            let light = crate::capture::Light::read(source, &snap, f, None);
            let rotation = crate::capture::rotation(light.turns);
            let pixels = &f.fixture.pixel_positions;
            if out.lamps.len() + pixels.len() > 4096 {
                return Err("Compare supports up to 4096 fixture pixels.".into());
            }
            for (index, pixel) in pixels.iter().enumerate() {
                let at = light.position + rotation * xyz(*pixel);
                let [r, g, b] = light.rgb.get(index).copied().unwrap_or_default();
                out.lamps.push((at, u32::from_be_bytes([0, r, g, b])));
                if pixels.len() == 1 {
                    let angle = source
                        .scene
                        .fixture_node(id)
                        .map(|_| crate::builder::angle(source, id));
                    let (axis, spread) = crate::gpu::beam_axis(rotation, angle);
                    out.beams.push((at, axis, rotation * V::X, spread));
                }
            }
        }
        for (id, node) in &source.scene.nodes {
            if node.fixture.is_some() || node.kind == "group" || node.data["hidden"] == true {
                continue;
            }
            if out.boxes.len() >= 512 {
                return Err("Compare supports up to 512 scene objects.".into());
            }
            let t = source
                .scene
                .evaluated_world(id, |key| channels.get(key).copied().unwrap_or_default())?;
            let rotate = crate::capture::rotation(xyz(t.rotation));
            let extent = serde_json::from_value::<[f32; 3]>(node.data["size"].clone())
                .map(V::from_array)
                .unwrap_or_else(|_| crate::builder::size(&node.kind))
                .max(V::splat(0.02))
                * xyz(t.scale);
            out.boxes.push(std::array::from_fn(|i| {
                let corner = v(
                    (i & 1) as f32 - 0.5,
                    ((i >> 1) & 1) as f32,
                    ((i >> 2) & 1) as f32 - 0.5,
                );
                xyz(t.position) + rotate * (extent * corner)
            }));
        }
        out.emitters = snap.emitters;
    }
    Ok(out)
}

pub(super) fn capture(
    original: &Project,
    draft: &Project,
    camera: Camera,
    seconds: f64,
) -> Result<Comparison, String> {
    if !(0.0..=120.).contains(&seconds) {
        return Err("Choose a preview time from 0 to 120 seconds.".into());
    }
    let frames = [frame(original, seconds)?, frame(draft, seconds)?];
    let mut lo = V::splat(f32::INFINITY);
    let mut hi = -lo;
    for scene in &frames {
        for point in scene
            .lamps
            .iter()
            .map(|x| x.0)
            .chain(scene.boxes.iter().flatten().copied())
            .chain(scene.paths.values().flatten().copied())
        {
            if !point.is_finite() {
                return Err("Invalid scene position.".into());
            }
            lo = lo.min(point);
            hi = hi.max(point);
        }
    }
    if !lo.is_finite() {
        return Err("No fixture pixels, objects or emitters to compare.".into());
    }
    Ok(Comparison {
        camera,
        frames,
        lo,
        hi,
    })
}

impl Comparison {
    fn view(&self, view: View, size: P) -> Camera {
        let (yaw, pitch) = match view {
            View::Camera => return self.camera,
            View::Front => (0., 0.),
            View::Top => (0., FRAC_PI_2),
            View::Side => (FRAC_PI_2, 0.),
        };
        let mut camera = Camera {
            yaw,
            pitch,
            target: (self.lo + self.hi) * 0.5,
            ortho: true,
            ..Camera::default()
        };
        let (right, up, _) = camera.axes();
        let radius = (self.hi - self.lo) * 0.5;
        camera.distance = (radius.dot(right.abs()) * size.y / size.x)
            .max(radius.dot(up.abs()))
            .max(0.45)
            * 1.3
            / (0.79_f32 * 0.5).tan();
        camera.depth = radius.length() * 2. + 2.;
        camera
    }

    pub(super) fn draw(&self, c: &mut Canvas, r: Box2, view: View, overlays: Overlays) {
        if r.w < 100. || r.h < 74. {
            return;
        }
        let horizontal = r.w >= 258.;
        for (i, scene) in self.frames.iter().enumerate() {
            let pane = if horizontal {
                let w = (r.w - 4.) * 0.5;
                r.part(i as f32 * (w + 4.), 0., w, r.h)
            } else {
                let h = (r.h - 4.) * 0.5;
                r.part(0., i as f32 * (h + 4.), r.w, h)
            };
            c.fill(pane, 6., BG);
            let area = pane.part(2., 19., pane.w - 4., pane.h - 21.);
            let cam = self.view(view, area.size());
            c.clip(area);
            scene.draw(c, area, cam, overlays);
            c.pop();
            c.label(
                pane.part(7., 1., pane.w - 12., 17.),
                if i == 0 { "Original" } else { "Draft" },
                11.,
                if i == 0 { DIM } else { MINT },
            );
        }
    }
}

fn ring(center: V, ax: V, ay: V, mut line: impl FnMut(V, V)) {
    let mut last = center + ax;
    for i in 1..=16 {
        let (s, c) = (i as f32 * TAU / 16.).sin_cos();
        let next = center + ax * c + ay * s;
        line(last, next);
        last = next;
    }
}

fn volume(e: &Emitter, mut line: impl FnMut(V, V)) {
    let at = xyz(e.position);
    let dir = xyz(e.direction).normalize_or_zero();
    let radius = e.range as f32;
    let up = if dir.y.abs() < 0.99 { V::Y } else { V::X };
    let u = up.cross(dir).normalize_or_zero();
    let w = dir.cross(u);
    match e.kind {
        1 => {
            let dx = u * (e.width as f32 * 0.5);
            let dy = w * (e.height as f32 * 0.5);
            let corners = [at - dx - dy, at + dx - dy, at + dx + dy, at - dx + dy];
            for i in 0..4 {
                line(corners[i], corners[(i + 1) % 4]);
            }
            line(at, at + dir * radius);
            if e.two_sided {
                line(at, at - dir * radius);
            }
        }
        2 => {
            let (s, c) = (e.angle.to_radians() as f32 * 0.5).sin_cos();
            let end = at + dir * (radius * c);
            ring(end, u * (radius * s), w * (radius * s), &mut line);
            for axis in [u, -u, w, -w] {
                line(at, end + axis * (radius * s));
            }
        }
        _ => {
            for (x, y) in [(V::X, V::Y), (V::X, V::Z), (V::Y, V::Z)] {
                ring(at, x * radius, y * radius, &mut line);
            }
        }
    }
}

impl Frame {
    fn draw(&self, c: &mut Canvas, area: Box2, cam: Camera, o: Overlays) {
        let size = area.size();
        let m = cam.frame(size).1;
        let pixel = |x| {
            project(m, x, size)
                .map(|q| area.at() + q)
                .filter(|q| q.is_finite())
        };
        let line = |c: &mut Canvas, a, b, color| {
            if let (Some(a), Some(b)) = (pixel(a), pixel(b)) {
                c.line(a, b, 1., color);
            }
        };
        if o.axes {
            let (right, up, _) = cam.axes();
            let base = area.at() + p(17., area.h - 17.);
            for (d, label, tint) in [
                (V::X, "X", 0xf48791),
                (V::Y, "Y", MINT),
                (V::Z, "Z", 0x92afff),
            ] {
                let delta = p(right.dot(d), -up.dot(d));
                if delta.length_squared() > 0.05 {
                    c.line(base, base + delta * 9., 1.5, tint);
                    c.text(base + delta * 13. - p(3., 5.), label, 9., tint);
                }
            }
        }
        for corners in &self.boxes {
            for i in 0..8 {
                for bit in [1, 2, 4] {
                    if i & bit == 0 && (o.bounds || (bit != 2 && i & 2 == 0)) {
                        line(
                            c,
                            corners[i],
                            corners[i | bit],
                            if i & 2 == 0 { 0x6b829d } else { 0x495e78 },
                        );
                    }
                }
            }
        }
        if o.emitters {
            for path in self.paths.values() {
                for pair in path.windows(2) {
                    line(c, pair[0], pair[1], 0xffc66e);
                }
                if let Some(q) = path.last().and_then(|at| pixel(*at)) {
                    c.dot(q, 2.5, 0xffc66e);
                }
            }
            for emitter in &self.emitters {
                volume(emitter, |a, b| line(c, a, b, 0xa78355));
            }
        }
        if o.beams {
            for &(at, axis, right, spread) in &self.beams {
                let reach = cam.distance * 0.16 / spread.hypot(1.);
                let center = at + axis * reach;
                let up = axis.cross(right);
                let radius = reach * spread;
                line(c, at, center, 0x78a496);
                for d in [right, -right, up, -up] {
                    line(c, at, center + d * radius, 0x41665e);
                }
                if self.beams.len() <= 64 {
                    ring(center, right * radius, up * radius, |a, b| {
                        line(c, a, b, 0x41665e)
                    });
                }
            }
        }
        let radius = if self.lamps.len() > 128 { 1.6 } else { 3. };
        for &(at, rgb) in &self.lamps {
            if let Some(q) = pixel(at).filter(|q| area.has(*q)) {
                c.dot(q, radius + 0.7, WHITE);
                c.dot(q, radius, rgb);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_views_use_one_camera_and_leave_authored_state_intact() {
        let original = Project::demo();
        let mut draft = original.clone();
        draft.content.get_mut("fixture-1").unwrap()[0]
            .as_mut()
            .unwrap()
            .enabled = false;
        let saved = draft.clone();
        let camera = Camera {
            yaw: 0.87,
            ..Camera::default()
        };
        let comparison = capture(&original, &draft, camera, 0.25).unwrap();
        assert_eq!(saved, draft);
        assert_ne!(
            comparison.frames[0].lamps[0].1,
            comparison.frames[1].lamps[0].1
        );
        let size = p(128., 108.);
        assert!(comparison.view(View::Camera, size) == camera);
        for (view, axis) in [(View::Top, V::Y), (View::Front, V::Z), (View::Side, V::X)] {
            let cam = comparison.view(view, size);
            assert!(cam.axes().2.distance(axis) < 0.001);
            for f in &comparison.frames {
                for &(at, _) in &f.lamps {
                    let q = project(cam.frame(size).1, at, size).unwrap();
                    assert!(q.x > 0. && q.x < size.x && q.y > 0. && q.y < size.y);
                }
            }
        }
    }

    #[test]
    fn comparison_is_bounded_and_adds_no_interactive_targets() {
        let scene = Project::demo();
        assert!(capture(&scene, &scene, Camera::default(), f64::NAN).is_err());
        let a = capture(&scene, &scene, Camera::default(), 0.).unwrap();
        assert_eq!(a.frames[0].lamps, a.frames[1].lamps);
        let mut c = Canvas::default();
        let area = crate::rect(0., 0., 360., 140.);
        a.draw(&mut c, area, View::Top, Overlays::default());
        assert!(c.hits.is_empty());
        assert!(c.clips.is_empty());
        let full = c.ops.len();
        let mut reduced = Canvas::default();
        a.draw(
            &mut reduced,
            area,
            View::Top,
            Overlays {
                axes: false,
                bounds: false,
                beams: false,
                emitters: false,
            },
        );
        assert!(reduced.ops.len() < full);
    }
}

use super::Studio;

// Capture once on demand. Camera and overlay switches only repaint cached data.
pub(super) struct Card {
    pub(super) scene: Comparison,
    pub(super) revision: u64,
    pub(super) view: View,
    pub(super) overlays: Overlays,
    pub(super) seconds: f64,
}
impl Studio {
    pub(super) fn compare_request(&mut self, args: &str) -> Result<(), String> {
        let seconds = if args.is_empty() {
            self.stagehand
                .capture
                .as_ref()
                .filter(|v| v.current(self))
                .map_or(0., |v| v.samples[v.index].seconds)
        } else {
            args.parse()
                .map_err(|_| "Use /compare with seconds, for example /compare 1.5.")?
        };
        let draft = self
            .stagehand_preview_doc()
            .ok_or("Show a draft preview to compare it with the original.")?;
        let scene = capture(&self.doc.project, &draft.project, self.camera, seconds)?;
        self.stagehand.comparison = Some(Card {
            scene,
            revision: self.serial,
            view: View::Camera,
            overlays: Overlays::default(),
            seconds,
        });
        self.stagehand.parameters_open = false;
        self.stagehand.capture = None;
        self.stagehand_reveal();
        Ok(())
    }
    pub(super) fn compare_action(&mut self, key: &str) -> Result<(), String> {
        if key == "close" {
            self.stagehand.comparison = None;
            return Ok(());
        }
        if self.stagehand_preview_doc().is_none() {
            return Err("Preview unavailable.".into());
        }
        let card = self
            .stagehand
            .comparison
            .as_mut()
            .filter(|v| v.revision == self.serial)
            .ok_or("Run /compare again.")?;
        match key {
            "camera" => card.view = View::Camera,
            "top" => card.view = View::Top,
            "front" => card.view = View::Front,
            "side" => card.view = View::Side,
            "axes" => card.overlays.axes ^= true,
            "beams" => card.overlays.beams ^= true,
            "bounds" => card.overlays.bounds ^= true,
            "emitters" => card.overlays.emitters ^= true,
            _ => return Err("Unknown comparison control.".into()),
        }
        Ok(())
    }
}
#[cfg(test)]
mod card_tests {
    use super::*;
    #[test]
    fn comparison_switches_preserve_draft_and_original() {
        let mut s = Studio::new();
        let base = s.doc.project.clone();
        assert!(s.stagehand_submit("/compare").is_err());
        s.stagehand_submit("Make all lights pulse amber").unwrap();
        let draft = s.stagehand_preview_doc().unwrap().project.clone();
        s.stagehand_submit("/compare 1.5").unwrap();
        for mode in [
            "top", "front", "side", "camera", "axes", "beams", "bounds", "emitters",
        ] {
            s.stagehand_action(&format!("compare:{mode}")).unwrap();
        }
        assert_eq!(s.doc.project, base);
        assert_eq!(s.stagehand_preview_doc().unwrap().project, draft);
        s.serial += 1;
        assert!(s.stagehand_action("compare:top").is_err());
    }
}
