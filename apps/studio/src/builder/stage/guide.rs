use super::*;
use vello::kurbo::BezPath;

fn face(c: &mut Canvas, pts: &[Option<P>], tone: u32) {
    let mut path = BezPath::new();
    for (i, p) in pts.iter().enumerate() {
        let Some(p) = p else { return };
        let q = (p.x as f64, p.y as f64);
        if i == 0 {
            path.move_to(q)
        } else {
            path.line_to(q)
        }
    }
    path.close_path();
    c.ops.push(Shape::Curve(Arc::new(path), tone, 0.));
}

fn strip(c: &mut Canvas, pts: &[Option<P>], width: f32, color: u32) {
    for pair in pts.windows(2) {
        if let [Some(a), Some(b)] = pair {
            c.line(*a, *b, width, color);
        }
    }
}

pub(super) struct Ghost<'a> {
    pub kind: &'a str,
    pub pose: Transform,
    pub extent: V,
    pub angle: f32,
}

impl Studio {
    pub(super) fn draw_guide(&self, c: &mut Canvas, r: Box2, g: Ghost<'_>) {
        let cam = self.camera;
        let pos = f3(g.pose.position);
        let plane = v(pos.x, self.build_plane(), pos.z);
        let matrix = cam.frame(r.size()).1;
        let view = |world| project(matrix, world, r.size()).map(|q| q + r.at());
        let rot = crate::capture::rotation(f3(g.pose.rotation));
        let point = |local: V| view(pos + rot * (local * f3(g.pose.scale)));
        let snap = self.builder.snap;
        let tone = if snap == Snap::Free { GOLD } else { MINT };
        let step = if snap == Snap::Free {
            0.6
        } else {
            snap.step() as f32
        };
        // The two projected rulers meet at the exact origin that will be saved.
        if self.builder_grid_visible() {
            for (axis, perp, color) in [(V::X, V::Z, ROSE), (V::Z, V::X, BLUE)] {
                let half = (cam.distance * 0.18 / step).clamp(3., 14.).ceil() as i32;
                let end = axis * half as f32 * step;
                strip(c, &[view(plane - end), view(plane + end)], 1.5, color);
                if snap != Snap::Free {
                    for i in -half..=half {
                        let q = plane + axis * i as f32 * step;
                        let tick = perp * step * if i % 2 == 0 { 0.15 } else { 0.08 };
                        strip(c, &[view(q - tick), view(q + tick)], 1.5, color);
                    }
                }
            }
        }
        if let (Some(a), Some(b)) = (view(plane), view(pos)) {
            if a.distance(b) > 5. {
                c.line(a, b, 1.5, tone);
                c.dot(a, 5., BG);
                c.dot(a, 3., tone);
            }
            c.dot(b, 6., BG);
            c.dot(b, 3.5, tone);
        }
        if g.kind == "fixture" {
            let slope = (g.angle.to_radians() * 0.5).tan();
            let dy = (rot * V::Z).y;
            let distance = if dy.abs() > 1e-4 {
                (plane.y - pos.y) / dy
            } else {
                0.
            };
            let depth = if distance > 0. { distance.min(5.) } else { 1. };
            let radius = (depth * slope).min(4.);
            let ring: Vec<_> = (0..=40)
                .map(|i| {
                    let (s, h) = (i as f32 * std::f32::consts::TAU / 40.).sin_cos();
                    view(pos + rot * v(radius * s, radius * h, depth))
                })
                .collect();
            c.ops.push(Shape::Fade(r, 0.22, P::ZERO));
            face(c, &ring, GOLD);
            c.ops.push(Shape::Pop);
            strip(c, &ring, 1.6, GOLD);
            for i in [0, 10, 20, 30] {
                strip(c, &[view(pos), ring[i]], 1., GOLD);
            }
            return;
        }
        if matches!(g.kind, "dome" | "shell") {
            for i in 0..16 {
                let (s, h) = (i as f32 * std::f32::consts::PI / 16.).sin_cos();
                let arc: Vec<_> = (0..=24)
                    .map(|j| {
                        let (y, x) = (j as f32 * std::f32::consts::PI / 24.).sin_cos();
                        point(v(s * x, y, h * x) * 1.2)
                    })
                    .collect();
                strip(c, &arc, 1., tone);
            }
            return;
        }
        let corners = frame(cam, r, g.pose, g.extent);
        c.ops.push(Shape::Fade(r, 0.25, P::ZERO));
        for side in [
            [0, 1, 3, 2],
            [4, 5, 7, 6],
            [0, 4, 6, 2],
            [1, 5, 7, 3],
            [0, 1, 5, 4],
            [2, 3, 7, 6],
        ] {
            face(c, &side.map(|i| corners[i]), tone);
        }
        c.ops.push(Shape::Pop);
        wire(c, &corners, tone);
        if g.kind == "door" {
            let arch: Vec<_> = (0..=20)
                .map(|i| {
                    let (s, h) = (i as f32 * std::f32::consts::PI / 20.).sin_cos();
                    point(v(h * 0.46, 1.72 + s * 0.46, 0.))
                })
                .collect();
            strip(c, &arch, 1.8, tone);
            for sign in [-1., 1.] {
                strip(
                    c,
                    &[
                        point(v(sign * 0.46, 0., 0.)),
                        point(v(sign * 0.46, 1.72, 0.)),
                    ],
                    1.8,
                    tone,
                );
            }
        }
    }
}
