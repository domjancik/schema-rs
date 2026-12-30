//! Timed, output-disabled fixture isolation. Rasterize the current Studio mesh
//! once, then light the same depth buffer from the combined and isolated banks.
//! This is a pre-patch approximation, not a calibrated or shadow-mapped output.
use super::compare::View;
use crate::{
    BG, Box2, Camera, Canvas, DIM, MINT, Mat4, P, Project, Shape, V, p, scenery::Model, v,
};
#[cfg(test)]
use schema_rs::engine::Engine;
use schema_rs::model::Bank;
use std::{f32::consts::FRAC_PI_2, sync::Arc};
use vello::peniko::{Blob, ImageAlphaType, ImageBrush, ImageData};

pub(super) struct Preview {
    pub(super) direction: Option<[f32; 3]>,
    pub(super) intensity: Option<f64>,
    pub(super) layer_intensity: Option<f64>,
    size: P,
    images: [ImageBrush; 2],
}

impl Preview {
    pub(super) fn draw(&self, c: &mut Canvas, r: Box2) {
        if r.w < 92. || r.h < 72. {
            return;
        }
        let across = r.w >= 240. || r.h < 140.;
        for (i, image) in self.images.iter().enumerate() {
            let pane = if across {
                let w = (r.w - 4.) * 0.5;
                r.part((w + 4.) * i as f32, 0., w, r.h)
            } else {
                let h = (r.h - 4.) * 0.5;
                r.part(0., (h + 4.) * i as f32, r.w, h)
            };
            c.fill(pane, 5., BG);
            let label = if i == 0 { "Fixture" } else { "Layer" };
            c.label(
                pane.part(6., 1., pane.w - 10., 18.),
                label,
                11.,
                if i == 0 { DIM } else { MINT },
            );
            let area = pane.part(2., 20., pane.w - 4., pane.h - 22.);
            let scale = (area.size() / self.size).min_element();
            c.ops.push(Shape::Graphic(
                area.center() - self.size * scale * 0.5,
                scale,
                image.clone(),
            ));
        }
    }
}

fn vec3(a: [f64; 3]) -> V {
    V::from_array(a.map(|x| x as f32))
}

fn peak(bank: &Bank) -> Option<f64> {
    bank.colors
        .iter()
        .flatten()
        .flat_map(|rgba| rgba[..3].iter().copied())
        .filter(|x| x.is_finite())
        .reduce(f64::max)
        .or(bank.value.filter(|v| v.is_finite()))
}

struct Lamp {
    point: V,
    axis: V,
    cutoff: f32,
    rgb: V,
}

impl Lamp {
    fn radiance(&self, at: V, normal: V) -> V {
        let delta = at - self.point;
        let d2 = delta.length_squared();
        let dir = delta / d2.max(1e-8).sqrt();
        let angle = dir.dot(self.axis);
        let edge = ((angle - self.cutoff) / ((1. - self.cutoff) * 0.2).max(1e-6)).clamp(0., 1.);
        self.rgb * ((-normal.dot(dir)).max(0.) * edge * edge * (3. - 2. * edge) * 4. / (0.35 + d2))
    }
}

struct LightField {
    lamps: Vec<Lamp>,
    peak: Option<f64>,
}

impl LightField {
    fn light(&self, ray: V, origin: V, limit: f32, base: V, normal: V) -> V {
        let at = origin + ray * limit;
        let mut result = base * (0.12 + 0.11 * normal.y.max(0.));
        for lamp in &self.lamps {
            result += base * lamp.radiance(at, normal);
            // Integrate the visible section of each cone along the view ray.
            // Limit haze to a small neighborhood of the fixture, not the whole stage.
            let offset = lamp.point - origin;
            let center = offset.dot(ray);
            let radius2 = (offset - ray * center).length_squared();
            if center > 0. && center < limit && radius2 < 0.0025 {
                result += lamp.rgb * 2. + V::splat(0.12);
            }
            if radius2 >= 16. || lamp.rgb == V::ZERO {
                continue;
            }
            let half = (16. - radius2).sqrt();
            let near = (center - half).max(0.);
            let far = (center + half).min(limit);
            if far <= near {
                continue;
            }
            let step = (far - near) / 12.;
            let mut haze = 0.;
            for i in 0..12 {
                let d = ray * (near + step * (i as f32 + 0.5)) - offset;
                let cosine = d.dot(lamp.axis) / d.length().max(1e-5);
                let gain = ((cosine - lamp.cutoff) / (1. - lamp.cutoff).max(1e-6)).max(0.);
                haze += gain * step / (0.25 + d.length_squared());
            }
            result += lamp.rgb * (haze * 0.16);
        }
        result
    }
}

#[derive(Clone, Copy)]
struct Surface {
    z: f32,
    normal: V,
    albedo: V,
}

struct Raster {
    width: usize,
    height: usize,
    matrix: Mat4,
    surfaces: Vec<Surface>,
}

impl Raster {
    fn new(width: usize, camera: Camera) -> Self {
        let height = width * 5 / 8;
        let matrix = camera.frame(p(width as f32, height as f32)).1;
        let surfaces = vec![
            Surface {
                z: 1.,
                normal: V::ZERO,
                albedo: V::ZERO
            };
            width * height
        ];
        Self {
            width,
            height,
            matrix,
            surfaces,
        }
    }
    fn draw_mesh(&mut self, model: &Model) -> Result<(), String> {
        if model.triangles() > 550_000 {
            return Err("Scene exceeds the preview triangle budget.".into());
        }
        let size = p(self.width as f32, self.height as f32);
        let mut budget = 20_000_000usize;
        for part in &model.parts {
            let texture = part.textures[0].and_then(|index| model.images.get(index));
            let factor = part.factors[0];
            let color = v(factor[0], factor[1], factor[2]);
            let indices = &model.indices[part.range.start as usize..part.range.end as usize];
            for slot in part.instances.clone() {
                let matrix = Mat4::from_cols_array_2d(&model.instances[slot as usize]);
                for tri in indices.chunks_exact(3) {
                    let vertices = [tri[0], tri[1], tri[2]].map(|i| model.vertices[i as usize]);
                    let world = vertices.map(|a| matrix.transform_point3(v(a[0], a[1], a[2])));
                    let clip = world.map(|x| self.matrix * x.extend(1.));
                    if clip.iter().any(|q| q.w <= 0. || !q.is_finite()) {
                        continue;
                    }
                    let ndc = clip.map(|q| q.truncate() / q.w);
                    let [a, b, c] = ndc.map(|q| size * p(0.5 + 0.5 * q.x, 0.5 - 0.5 * q.y));
                    let min = a.min(b).min(c).floor().clamp(P::ZERO, size);
                    let max = a.max(b).max(c).ceil().clamp(P::ZERO, size);
                    let area = (b - a).perp_dot(c - a);
                    if min.x >= max.x || min.y >= max.y || area.abs() < 1e-6 {
                        continue;
                    }
                    budget = budget
                        .checked_sub((max.x - min.x) as usize * (max.y - min.y) as usize)
                        .ok_or(
                            "Scene exceeds the preview pixel budget. Try a smaller resolution.",
                        )?;
                    let normal = (world[1] - world[0])
                        .cross(world[2] - world[0])
                        .normalize_or_zero();
                    let z = v(ndc[0].z, ndc[1].z, ndc[2].z);
                    let iw = v(clip[0].w.recip(), clip[1].w.recip(), clip[2].w.recip());
                    for y in min.y as usize..max.y as usize {
                        for x in min.x as usize..max.x as usize {
                            let q = p(x as f32 + 0.5, y as f32 + 0.5) - a;
                            let u = q.perp_dot(c - a) / area;
                            let w = (b - a).perp_dot(q) / area;
                            let bary = v(1. - u - w, u, w);
                            if bary.min_element() < -1e-5 {
                                continue;
                            }
                            let depth = bary.dot(z);
                            let hit = &mut self.surfaces[y * self.width + x];
                            if depth < 0. || depth >= hit.z {
                                continue;
                            }
                            let weights = bary * iw / bary.dot(iw);
                            let channel = |index: usize| {
                                weights.dot(v(
                                    vertices[0][index],
                                    vertices[1][index],
                                    vertices[2][index],
                                ))
                            };
                            let mut albedo = color * v(channel(8), channel(9), channel(10));
                            let mut alpha = factor[3] * channel(11);
                            if let Some(image) = texture {
                                let sample = |t: f32, n: u32| {
                                    ((t.rem_euclid(1.) * n as f32) as u32).min(n - 1)
                                };
                                let [r, g, b, a] = image
                                    .get_pixel(
                                        sample(channel(6), image.width()),
                                        sample(channel(7), image.height()),
                                    )
                                    .0;
                                let rgb = v(r as f32, g as f32, b as f32) / 255.;
                                albedo *= rgb * rgb;
                                alpha *= a as f32 / 255.;
                            }
                            if alpha < part.factors[2][2].max(0.01) {
                                continue;
                            }
                            *hit = Surface {
                                z: depth,
                                normal,
                                albedo,
                            };
                        }
                    }
                }
            }
        }
        Ok(())
    }
    fn shade(&self, lights: [&LightField; 2]) -> [Vec<u8>; 2] {
        let mut buffers = [
            Vec::with_capacity(self.surfaces.len() * 4),
            Vec::with_capacity(self.surfaces.len() * 4),
        ];
        let inv = self.matrix.inverse();
        for (index, pix) in self.surfaces.iter().enumerate() {
            let x = (index % self.width) as f32 + 0.5;
            let y = (index / self.width) as f32 + 0.5;
            let world = |z| {
                inv.project_point3(v(
                    2. * x / self.width as f32 - 1.,
                    1. - 2. * y / self.height as f32,
                    z,
                ))
            };
            let origin = world(0.);
            let ray = (world(0.5) - origin).normalize_or_zero();
            let mut limit = (world(pix.z) - origin).length();
            let mut normal = if pix.normal.dot(ray) > 0. {
                -pix.normal
            } else {
                pix.normal
            };
            let mut base = if pix.z == 1. {
                v(0.015, 0.026, 0.05)
            } else {
                pix.albedo
            };
            if ray.y < -1e-5 && origin.y > 0. {
                let floor = -origin.y / ray.y;
                if floor < limit {
                    limit = floor;
                    normal = V::Y;
                    let at = origin + ray * limit;
                    let grid = (at.x - at.x.round()).abs().min((at.z - at.z.round()).abs());
                    base = v(0.17, 0.21, 0.29) * if grid < 0.012 { 1.4 } else { 1. };
                }
            }
            for (buf, field) in buffers.iter_mut().zip(lights) {
                let linear = field.light(ray, origin, limit, base, normal);
                let bytes = linear
                    .to_array()
                    .map(|v| ((v / (1. + v)).sqrt() * 255.).round() as u8);
                buf.extend_from_slice(&[bytes[0], bytes[1], bytes[2], 255]);
            }
        }
        buffers
    }
}

// Call after Studio::refresh_geometry. The scene mesh is the current Stage
// geometry. The selected fixture's channels are evaluated at the chosen time.
#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub(super) fn capture_with_model(
    project: &Project,
    fixture: &str,
    layer: usize,
    seconds: f64,
    camera: Camera,
    view: View,
    width: usize,
    model: Option<&Model>,
) -> Result<Preview, String> {
    if !(96..=320).contains(&width) || !(0.0..=120.000001).contains(&seconds) {
        return Err("Choose a preview width of 96–320 px and a time of 0–120 seconds.".into());
    }
    let active = project
        .content
        .get(fixture)
        .and_then(|layers| layers.get(layer))
        .and_then(Option::as_ref);
    if !active.is_some_and(|stack| stack.enabled) {
        return Err("Choose an enabled layer.".into());
    }
    let mut isolated = project.clone();
    isolated.output.enabled = false;
    let mut engine = Engine::new(isolated)?;
    engine.tick(0.);
    let steps = (seconds * 32.).ceil().min(512.) as usize;
    for _ in 0..steps {
        engine.tick(seconds / steps as f64);
    }
    let snap = engine.snapshot();
    let frame = snap
        .fixtures
        .iter()
        .find(|f| f.fixture.id == fixture)
        .ok_or("Fixture unavailable.")?;
    render(project, frame, layer, camera, view, width, model)
}
pub(super) fn render(
    project: &Project,
    frame: &schema_rs::model::FixtureSnapshot,
    layer: usize,
    camera: Camera,
    view: View,
    width: usize,
    model: Option<&Model>,
) -> Result<Preview, String> {
    if !(96..=320).contains(&width) {
        return Err("Invalid frame size.".into());
    }
    let fixture = frame.fixture.id.as_str();
    let selected = frame.layers.get(layer).ok_or("Layer unavailable.")?;
    let f = &frame.fixture;
    if f.pixel_positions.is_empty() {
        return Err("Choose a fixture with physical pixels.".into());
    }
    if f.pixel_positions.len() > 32 {
        return Err("Light isolation supports up to 32 fixture pixels.".into());
    }
    let angle = project
        .scene
        .fixture_node(fixture)
        .map(|_| crate::builder::angle(project, fixture));
    let lights = |bank: &Bank| {
        let origin = vec3(
            bank.position
                .or(frame.result.position)
                .unwrap_or(f.position),
        );
        let rotation = crate::capture::rotation(vec3(
            bank.rotation
                .or(frame.result.rotation)
                .unwrap_or(f.rotation),
        ));
        let (axis, spread) = crate::gpu::beam_axis(rotation, angle);
        let cutoff = 1. / spread.hypot(1.);
        let lamps = f
            .pixel_positions
            .iter()
            .enumerate()
            .map(|(index, position)| {
                let [r, g, b, a] = bank
                    .colors
                    .as_ref()
                    .filter(|v| !v.is_empty())
                    .map(|v| v[index % v.len()])
                    .unwrap_or_else(|| {
                        let level = bank.value.unwrap_or(0.);
                        [level, level, level, 1.]
                    });
                let rgb =
                    vec3([r, g, b]).clamp(V::ZERO, V::ONE) * (f.dimmer * a.clamp(0., 1.)) as f32;
                Lamp {
                    point: origin + rotation * vec3(*position),
                    axis,
                    cutoff,
                    rgb,
                }
            })
            .collect();
        LightField {
            lamps,
            peak: peak(bank),
        }
    };
    let fixture_light = lights(&frame.result);
    let layer_light = lights(selected);
    let camera = match view {
        View::Camera => camera,
        _ => {
            let axis = &fixture_light.lamps[0];
            let (yaw, pitch) = match view {
                View::Top => (0., FRAC_PI_2),
                View::Side => (FRAC_PI_2, 0.),
                _ => (0., 0.),
            };
            let mut lo = axis.point;
            let mut hi = axis.point;
            for lamp in fixture_light.lamps.iter().chain(&layer_light.lamps) {
                let end = lamp.point + lamp.axis * 2.;
                lo = lo.min(lamp.point).min(end);
                hi = hi.max(lamp.point).max(end);
            }
            if let Some(m) = model.filter(|m| m.min.is_finite() && m.max.is_finite()) {
                lo = lo.min(m.min);
                hi = hi.max(m.max);
            }
            let radius = (hi - lo) * 0.5;
            let mut ortho = Camera {
                target: (hi + lo) * 0.5,
                yaw,
                pitch,
                ortho: true,
                ..Camera::default()
            };
            let (right, up, _) = ortho.axes();
            ortho.depth = radius.length() * 2. + 4.;
            ortho.distance = (radius.dot(right.abs()) * 0.625)
                .max(radius.dot(up.abs()))
                .max(1.)
                * 1.28
                / (0.79_f32 * 0.5).tan();
            ortho
        }
    };
    let mut raster = Raster::new(width, camera);
    if let Some(m) = model {
        raster.draw_mesh(m)?;
    }
    let images = raster.shade([&fixture_light, &layer_light]).map(|bytes| {
        ImageBrush::new(ImageData {
            data: Blob::new(Arc::new(bytes)),
            width: width as u32,
            height: raster.height as u32,
            format: vello::peniko::ImageFormat::Rgba8,
            alpha_type: ImageAlphaType::Alpha,
        })
    });
    Ok(Preview {
        direction: (f.pixel_positions.len() == 1).then(|| fixture_light.lamps[0].axis.to_array()),
        intensity: fixture_light.peak,
        layer_intensity: layer_light.peak,
        size: p(width as f32, raster.height as f32),
        images,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selected_layer_and_fixture_are_two_cached_images() {
        let mut scene = Project::demo();
        scene.content.get_mut("fixture-1").unwrap()[1] = Some(
            schema_rs::scenic::parse("name: Solo\nstack:\n  Create.Color: {Color: '#ff0000'}\n")
                .unwrap(),
        );
        let saved = scene.clone();
        for view in [View::Top, View::Front, View::Side, View::Camera] {
            let preview = capture_with_model(
                &scene,
                "fixture-1",
                1,
                0.25,
                Camera::default(),
                view,
                96,
                None,
            )
            .unwrap();
            assert_eq!(preview.layer_intensity, Some(1.));
            assert!(preview.direction.is_some());
            let mut c = Canvas::default();
            preview.draw(&mut c, crate::rect(0., 0., 340., 160.));
            assert_eq!(
                c.ops
                    .iter()
                    .filter(|op| matches!(op, Shape::Graphic(..)))
                    .count(),
                2
            );
            assert!(c.hits.is_empty());
        }
        assert_eq!(scene, saved);
    }

    #[test]
    fn bounds_and_inactive_layers_are_rejected() {
        let scene = Project::demo();
        for (width, seconds, layer) in [(321, 0., 0), (95, 0., 0), (100, f64::NAN, 0), (100, 0., 2)]
        {
            assert!(
                capture_with_model(
                    &scene,
                    "fixture-1",
                    layer,
                    seconds,
                    Camera::default(),
                    View::Top,
                    width,
                    None
                )
                .is_err()
            );
        }
    }

    #[test]
    fn nearer_faces_occlude_distant_ones_and_cones_light_surfaces() {
        let camera = Camera {
            yaw: 0.,
            pitch: 0.,
            target: V::ZERO,
            distance: 4.,
            ..Camera::default()
        };
        let mut raster = Raster::new(96, camera);
        let part = crate::scenery::Part {
            instances: 0..1,
            range: 0..6,
            factors: [[1.; 4]; 4],
            textures: [None; 5],
            wrap: [gltf::texture::WrappingMode::Repeat; 2],
        };
        let mut model = Model {
            parts: vec![part],
            instances: vec![Mat4::IDENTITY.to_cols_array_2d()],
            indices: vec![0, 1, 2, 3, 4, 5],
            ..Model::default()
        };
        for (z, color) in [(1., V::X), (0., V::Z)] {
            for (x, y) in [(-1., -1.), (1., -1.), (0., 1.)] {
                model
                    .vertices
                    .push([x, y, z, 0., 0., 1., 0., 0., color.x, color.y, color.z, 1.]);
            }
        }
        raster.draw_mesh(&model).unwrap();
        let center = 30 * 96 + 48;
        assert_eq!(raster.surfaces[center].albedo, V::X);
        let lit = LightField {
            lamps: vec![Lamp {
                point: v(0.2, 0., 2.),
                axis: -V::Z,
                cutoff: 0.85,
                rgb: V::ONE,
            }],
            peak: Some(1.),
        };
        let dark = LightField {
            lamps: vec![],
            peak: None,
        };
        let [bright, dim] = raster.shade([&lit, &dark]);
        assert!(bright[center * 4] > dim[center * 4]);
    }
}
