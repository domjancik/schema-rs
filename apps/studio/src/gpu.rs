use crate::*;
use wgpu::*;
type Vertex = [f32; 8];
// Fixture geometry, haze and projection must share the same optical axis.
pub(crate) fn beam_axis(rotation: glam::Quat, angle: Option<f32>) -> (V, f32) {
    match angle {
        Some(degrees) if degrees.is_finite() => (
            rotation * V::Z,
            (degrees.clamp(1., 179.).to_radians() * 0.5).tan(),
        ),
        _ => (rotation * -V::Y, 0.18),
    }
}
struct Mesh {
    m: Mat4,
    data: Vec<Vertex>,
    pixels: Vec<[f32; 10]>,
    beams: Vec<Option<(V, f32)>>,
}
fn color(c: V, a: f32) -> [f32; 4] {
    c.extend(a).to_array()
}
impl Mesh {
    fn optics(&mut self, s: &Studio) {
        self.beams.clear();
        self.beams
            .extend(s.stage_project().fixtures.iter().enumerate().map(|(j, f)| {
                let pose = s.stage_pose(j);
                (pose.local.len() == 1).then(|| beam_axis(pose.rotated, s.builder_light(&f.id)))
            }));
    }
    fn haze(&mut self, world: bool, slot: Option<u32>, point: V, c: V, intensity: f32) {
        if world {
            // Zero marks unshadowed geometry, 1..=64 addresses a light.
            self.data.push([
                point.x,
                point.y,
                point.z,
                slot.map_or(0, |i| i + 1) as f32,
                c.x,
                c.y,
                c.z,
                intensity,
            ]);
        } else {
            self.point(point, color(c, intensity));
        }
    }
    fn point(&mut self, x: V, c: [f32; 4]) {
        let q = self.m * x.extend(1.);
        self.data.push([q.x, q.y, q.z, q.w, c[0], c[1], c[2], c[3]])
    }
    fn face(&mut self, a: V, b: V, c: V, d: V, t: V) {
        for x in [a, b, c, c, d, a] {
            self.point(x, color(t, 1.))
        }
    }
    fn beam(&mut self, a: V, b: V, r: f32, c: V) {
        let z = (b - a).normalize();
        let u = z.any_orthonormal_vector() * r;
        let y = z.cross(u);
        for (d, e, l) in [(u, y, 1.), (-u, y, 0.55), (y, u, 0.83), (-y, u, 0.68)] {
            self.face(a + d - e, b + d - e, b + d + e, a + d + e, c * l)
        }
        self.face(b - u - y, b + u - y, b + u + y, b - u + y, c)
    }
    fn geometry(&mut self, s: &Studio, props: &crate::scenery_gpu::Props) -> (u32, u32) {
        self.data.clear();
        self.pixels.clear();
        let (eye, mat) = s.camera.frame(s.view());
        // Retain world positions for the lit floor, using the existing compact
        // vertex stream. A Stage without scenery keeps the original fast path.
        self.m = if props.active() { Mat4::IDENTITY } else { mat };
        let floor = s.floor_y();
        let grid = 10f32.powf((s.camera.distance / 8.).log10().floor());
        let scale = if s.camera.distance / grid > 33. {
            grid * 5.
        } else if s.camera.distance / grid > 16. {
            grid * 2.
        } else {
            grid
        };
        let half = scale * 36.;
        let target = s.camera.center();
        let (_, _, view_dir) = s.camera.axes();
        if view_dir.y >= 0. {
            let center = v(
                (target.x / scale).round() * scale,
                floor,
                (target.z / scale).round() * scale,
            );
            let x = V::X * half;
            let z = V::Z * half;
            self.face(
                center - x - z,
                center + x - z,
                center + x + z,
                center - x + z,
                v(0.061, 0.083, 0.122),
            );
            let grid = s.builder_grid();
            let (scale, y, show) = grid.unwrap_or((scale, floor, !s.stage_layers.grid_off));
            let show = show && !s.stage_layers.clean;
            let count = if grid.is_some() {
                (18. / scale).ceil().clamp(36., 120.) as i32
            } else {
                36
            };
            let origin = v(
                (target.x / scale).round() * scale,
                y + 0.009,
                (target.z / scale).round() * scale,
            );
            let x = V::X * scale * count as f32;
            let z = V::Z * scale * count as f32;
            for n in -count..=count {
                if !show {
                    break;
                }
                let shift = n as f32 * scale;
                let t = origin;
                let a = t + V::Z * shift;
                let b = t + V::X * shift;
                let line = |d: f32| {
                    if d.abs() < scale * 0.01 {
                        v(0.13, 0.45, 0.42)
                    } else if grid.is_some() && (d / 1.2 - (d / 1.2).round()).abs() < 0.005 {
                        v(0.16, 0.23, 0.31)
                    } else {
                        v(0.111, 0.15, 0.205)
                    }
                };
                let w = (s.camera.distance * 0.00048).clamp(scale * 0.003, scale * 0.035);
                self.face(
                    a - x - V::Z * w,
                    a + x - V::Z * w,
                    a + x + V::Z * w,
                    a - x + V::Z * w,
                    line(a.z),
                );
                self.face(
                    b - z - V::X * w,
                    b + z - V::X * w,
                    b + z + V::X * w,
                    b - z + V::X * w,
                    line(b.x),
                );
            }
        }
        if !props.active() && s.stage_layers.lit() {
            for vertex in self.data.iter_mut().take(6) {
                for channel in &mut vertex[4..7] {
                    *channel *= s.ambient.sqrt();
                }
            }
        }
        let ground = if props.active() {
            self.data.len() as u32
        } else {
            0
        };
        self.m = mat;
        for j in 0..self.beams.len() {
            let pose = s.stage_pose(j);
            let single = pose.local.len() == 1;
            if single && !s.stage_layers.lamps() {
                continue;
            }
            for i in 0..pose.local.len() {
                let point = pose.point(i);
                let rgb = pose.color(i);
                let q = mat * point.extend(1.);
                if q.w < 0.001
                    || q.z < 0.
                    || q.z > q.w
                    || q.x.abs() > q.w * 1.2
                    || q.y.abs() > q.w * 1.2
                {
                    continue;
                }
                if let Some((dir, _)) = self.beams[j]
                    && j < 4096
                {
                    self.beam(
                        point - dir * 0.29,
                        point - dir * 0.015,
                        0.135,
                        v(0.24, 0.3, 0.4),
                    );
                    self.beam(point - dir * 0.017, point + dir * 0.005, 0.119, rgb);
                }
                let radius = if single { 0.108 } else { 0.032 };
                let depth = if s.camera.ortho {
                    s.camera.distance
                } else {
                    q.w
                };
                let px = (radius * s.view().y / (2. * (0.79f32 * 0.5).tan() * depth))
                    .max(if single { 3. } else { 1.35 });
                self.pixels.push([
                    q.x,
                    q.y,
                    q.z,
                    q.w,
                    rgb.x,
                    rgb.y,
                    rgb.z,
                    1.,
                    px * 6. / s.view().x,
                    px * 6. / s.view().y,
                ]);
            }
        }
        let solid = self.data.len() as u32;
        if !s.stage_layers.lit() {
            return (ground, solid);
        }
        for j in 0..self.beams.len().min(4096) {
            let pose = s.stage_pose(j);
            let Some((dir, slope)) = self.beams[j] else {
                continue;
            };
            let c = pose.color(0);
            if c.max_element() <= 0. {
                continue;
            }
            let a = pose.point(0);
            let slot = props.slot(j);
            // Cone shells are aiming guides. Projected light and shadows are
            // evaluated separately, even in a clean monitor pane.
            let guides = s.stage_layers.guides();
            if !guides && slot.is_some() {
                continue;
            }
            let h = a.y - floor;
            if slot.is_none() && (h <= 0.055 || dir.y >= -0.015) {
                continue;
            }
            let dist = if h > 0. && dir.y < -0.015 {
                h / (-dir.y)
            } else {
                f32::INFINITY
            };
            let len = dist.min(24.);
            let b = a
                + dir * len
                + if slot.is_none() {
                    V::Y * 0.012
                } else {
                    V::ZERO
                };
            let radius = 0.08 + len * slope;
            let side = dir
                .cross(if s.camera.ortho { view_dir } else { eye - a })
                .try_normalize()
                .unwrap_or_else(|| dir.any_orthonormal_vector());
            let down = dir.cross(side);
            let spokes = if j > 256 { 8 } else { 24 };
            for k in 0..spokes {
                let edge = |i: i32| {
                    let (sin, cos) = (i as f32 * std::f32::consts::TAU / spokes as f32).sin_cos();
                    (side * cos + down * sin, v(cos, 0., sin))
                };
                let (l, u) = edge(k);
                let (r, w) = edge(k + 1);
                if guides {
                    for (point, intensity) in [
                        (a + l * 0.104, 0.23),
                        (b + l * radius, 0.017),
                        (b + r * radius, 0.017),
                        (b + r * radius, 0.017),
                        (a + r * 0.104, 0.23),
                        (a + l * 0.104, 0.23),
                    ] {
                        self.haze(props.active(), slot, point, c, intensity);
                    }
                }
                // The floor shader already accounts for projected fixtures.
                if slot.is_none() && dist <= 24. {
                    for (point, intensity) in [
                        (b, 0.88),
                        (b + u * radius * 1.45, 0.),
                        (b + w * radius * 1.45, 0.),
                    ] {
                        self.haze(props.active(), None, point, c, intensity);
                    }
                }
            }
        }
        (ground, solid)
    }
}
pub struct Stage {
    props: crate::scenery_gpu::Props,
    lamps: RenderPipeline,
    pixels: Buffer,
    solid: RenderPipeline,
    light: RenderPipeline,
    vertices: Buffer,
    mesh: Mesh,
    pub view: TextureView,
    depth: TextureView,
    multisampled: TextureView,
    pub size: [u32; 2],
}
impl Stage {
    pub fn new(device: &Device, size: [u32; 2], target: TextureFormat) -> Self {
        let shader = device.create_shader_module(include_wgsl!("scene.wgsl"));
        let sprites = [VertexBufferLayout {
            array_stride: 40,
            step_mode: VertexStepMode::Instance,
            attributes: &vertex_attr_array![0=>Float32x4,1=>Float32x4,2=>Float32x2],
        }];
        let geometry = [VertexBufferLayout {
            array_stride: 32,
            step_mode: VertexStepMode::Vertex,
            attributes: &vertex_attr_array![0=>Float32x4,1=>Float32x4],
        }];
        let pipeline = |solid: bool, lamps: bool| {
            device.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some("Stage"),
                layout: None,
                vertex: VertexState {
                    module: &shader,
                    entry_point: Some(if lamps { "pixel" } else { "vs" }),
                    compilation_options: Default::default(),
                    buffers: if lamps { &sprites } else { &geometry },
                },
                primitive: Default::default(),
                depth_stencil: Some(DepthStencilState {
                    format: TextureFormat::Depth24Plus,
                    depth_write_enabled: solid,
                    depth_compare: CompareFunction::LessEqual,
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: MultisampleState {
                    count: 4,
                    ..Default::default()
                },
                fragment: Some(FragmentState {
                    module: &shader,
                    entry_point: Some(if lamps { "lamp" } else { "fs" }),
                    compilation_options: Default::default(),
                    targets: &[Some(ColorTargetState {
                        format: target,
                        blend: (!solid).then_some(BlendState {
                            color: BlendComponent {
                                src_factor: BlendFactor::SrcAlpha,
                                dst_factor: BlendFactor::One,
                                operation: BlendOperation::Add,
                            },
                            alpha: BlendComponent::OVER,
                        }),
                        write_mask: ColorWrites::ALL,
                    })],
                }),
                multiview: None,
                cache: None,
            })
        };
        let texture = |format, samples| Self::attachment(device, size, format, samples);
        Self {
            solid: pipeline(true, false),
            light: pipeline(false, false),
            lamps: pipeline(false, true),
            pixels: device.create_buffer(&BufferDescriptor {
                label: None,
                size: 4096,
                usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            props: crate::scenery_gpu::Props::new(device, target),
            vertices: device.create_buffer(&BufferDescriptor {
                label: None,
                size: 4 * 1024 * 1024,
                usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            mesh: Mesh {
                beams: vec![],
                pixels: vec![],
                data: vec![],
                m: Mat4::IDENTITY,
            },
            view: texture(TextureFormat::Rgba8Unorm, 1),
            multisampled: texture(TextureFormat::Rgba8Unorm, 4),
            depth: texture(TextureFormat::Depth24Plus, 4),
            size,
        }
    }
    fn attachment(
        device: &Device,
        size: [u32; 2],
        format: TextureFormat,
        samples: u32,
    ) -> TextureView {
        let texture = |format| {
            device
                .create_texture(&TextureDescriptor {
                    label: Some("Night Shift"),
                    size: Extent3d {
                        width: size[0],
                        height: size[1],
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: samples,
                    dimension: TextureDimension::D2,
                    format,
                    usage: if samples == 1 {
                        TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING
                    } else {
                        TextureUsages::RENDER_ATTACHMENT
                    },
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        texture(format)
    }
    pub fn resize(&mut self, device: &Device, size: [u32; 2]) {
        self.size = size;
        self.view = Self::attachment(device, size, TextureFormat::Rgba8Unorm, 1);
        self.multisampled = Self::attachment(device, size, TextureFormat::Rgba8Unorm, 4);
        self.depth = Self::attachment(device, size, TextureFormat::Depth24Plus, 4);
    }
    pub fn paint(
        &mut self,
        s: &Studio,
        device: &Device,
        queue: &Queue,
        output: Option<&TextureView>,
    ) {
        self.mesh.optics(s);
        self.props.sync(device, queue, s, &self.mesh.beams);
        let (ground, n) = self.mesh.geometry(s, &self.props);
        let upload = |b: &mut Buffer, data: &[u8]| {
            if data.is_empty() {
                return;
            }
            if b.size() < data.len() as u64 {
                *b = device.create_buffer(&BufferDescriptor {
                    label: None,
                    size: data.len().next_power_of_two() as u64,
                    usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
            }
            queue.write_buffer(b, 0, data);
        };
        upload(&mut self.vertices, bytemuck::cast_slice(&self.mesh.data));
        upload(&mut self.pixels, bytemuck::cast_slice(&self.mesh.pixels));
        let mut encoder = device.create_command_encoder(&Default::default());
        self.props.shadows(&mut encoder);
        let sky = if s.stage_layers.lit() {
            f64::from(s.ambient.sqrt())
        } else {
            1.
        };
        {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: &self.multisampled,
                    depth_slice: None,
                    resolve_target: Some(output.unwrap_or(&self.view)),
                    ops: Operations {
                        load: LoadOp::Clear(Color {
                            r: 0.032 * sky,
                            g: 0.051 * sky,
                            b: 0.092 * sky,
                            a: 1.,
                        }),
                        store: StoreOp::Discard,
                    },
                })],
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                    view: &self.depth,
                    depth_ops: Some(Operations {
                        load: LoadOp::Clear(1.),
                        store: StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_vertex_buffer(0, self.vertices.slice(..));
            if ground > 0 {
                self.props.paint_floor(&mut pass, ground);
            }
            if ground < n {
                pass.set_pipeline(&self.solid);
                pass.draw(ground..n, 0..1);
            }
            self.props.paint(&mut pass);
            pass.set_vertex_buffer(0, self.vertices.slice(..));
            if n < self.mesh.data.len() as u32 {
                let range = n..self.mesh.data.len() as u32;
                if self.props.active() {
                    self.props.paint_volume(&mut pass, range);
                } else {
                    pass.set_pipeline(&self.light);
                    pass.draw(range, 0..1);
                }
            }
            pass.set_pipeline(&self.lamps);
            pass.set_vertex_buffer(0, self.pixels.slice(..));
            if !self.mesh.pixels.is_empty() {
                pass.draw(0..6, 0..self.mesh.pixels.len() as u32);
            }
        }
        queue.submit([encoder.finish()]);
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod benchmark;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixture_conventions_agree_when_aimed_down() {
        let legacy = beam_axis(glam::Quat::IDENTITY, None);
        let builder = beam_axis(
            glam::Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
            Some(90.),
        );
        assert!((legacy.0 - builder.0).length() < 1e-5);
        assert!((builder.1 - 1.).abs() < 1e-5);
        assert_eq!(legacy.1, 0.18);
    }
}
