//! A single depth attachment and comparison sampler for all Stage spotlights.
//! CPU data is packed as vec4 rows to keep the native/WASM uniform ABI identical.
use super::*;

const CAPACITY: usize = 64;
const HEADER: usize = 6;
const STRIDE: usize = 7;
type Rows = [[f32; 4]; HEADER + STRIDE * CAPACITY];
type Projection = [[f32; 4]; 4];

fn projection(position: V, direction: V, slope: f32) -> Mat4 {
    // Match the visible beam's 8 cm aperture and full fixture angle.
    let apex = 0.08 / slope;
    let up = if direction.y.abs() > 0.98 { V::Z } else { V::Y };
    Mat4::perspective_rh(2. * slope.atan(), 1., apex + 0.005, apex + 24.)
        * Mat4::look_to_rh(position - direction * apex, direction, up)
}

// Reject only bounds entirely outside one WebGPU clip plane. Keep a margin
// for GPU rounding at grazing angles and treat invalid bounds conservatively.
fn overlaps(vp: Mat4, (lo, hi): (V, V)) -> bool {
    if !lo.is_finite() || !hi.is_finite() || !lo.cmple(hi).all() {
        return true;
    }
    let [x, y, z, w] = [vp.row(0), vp.row(1), vp.row(2), vp.row(3)];
    let center = ((lo + hi) * 0.5).extend(1.);
    let radius = ((hi - lo) * 0.5).extend(0.);
    let magnitude = center.abs() + radius;
    let margin =
        0.0001 + 16. * f32::EPSILON * (x.abs() + y.abs() + z.abs() + w.abs()).dot(magnitude);
    ![w + x, w - x, w + y, w - y, z, w - z]
        .iter()
        .any(|plane| plane.dot(center) + plane.abs().dot(radius) < -margin)
}

// Half-open pixel bounds relative to one shadow tile. A moving caster
// must refresh both the depth it left behind and its new silhouette.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Region {
    x: u32,
    y: u32,
    right: u32,
    bottom: u32,
}

impl Region {
    fn full(width: u32) -> Self {
        Self {
            x: 0,
            y: 0,
            right: width,
            bottom: width,
        }
    }

    fn union(self, other: Self) -> Self {
        Self {
            x: self.x.min(other.x),
            y: self.y.min(other.y),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }

    fn caster(vp: Mat4, (lo, hi): (V, V), width: u32) -> Option<Self> {
        if !overlaps(vp, (lo, hi)) {
            return None;
        }
        let full = Some(Self::full(width));
        if !lo.is_finite() || !hi.is_finite() || !lo.cmple(hi).all() {
            return full;
        }
        // Perspective projection preserves convexity while all corners
        // are in front of the eye. Near the pole use the entire tile.
        let half = width as f32 * 0.5;
        let mut rect = Self {
            x: width,
            y: width,
            right: 0,
            bottom: 0,
        };
        for x in [lo.x, hi.x] {
            for y in [lo.y, hi.y] {
                for z in [lo.z, hi.z] {
                    let p = vp * v(x, y, z).extend(1.);
                    if !p.is_finite() || p.w <= 0.001 {
                        return full;
                    }
                    let u = half * (1. + p.x / p.w);
                    let t = half * (1. - p.y / p.w);
                    // Outward rounding and two guard pixels cover subpixel
                    // rasterization and differences between CPU/GPU math.
                    rect.x = rect.x.min((u - 2.) as u32);
                    rect.y = rect.y.min((t - 2.) as u32);
                    rect.right = rect.right.max(((u + 3.) as u32).min(width));
                    rect.bottom = rect.bottom.max(((t + 3.) as u32).min(width));
                }
            }
        }
        if rect.x >= rect.right || rect.y >= rect.bottom {
            full
        } else {
            Some(rect)
        }
    }
}

fn columns(count: usize) -> u32 {
    if count <= 16 { 4 } else { 8 }
}

fn tile(slot: usize, cols: u32, size: u32) -> [f32; 4] {
    let span = 1. / cols as f32;
    [
        (slot as u32 % cols) as f32 * span,
        (slot as u32 / cols) as f32 * span,
        span,
        1. / size as f32,
    ]
}

pub(super) struct Atlas {
    pub view: TextureView,
    pub read: BindGroup,
    pub write: BindGroup,
    frame: Buffer,
    projections: Buffer,
    projection_stride: u32,
    size: u32,
    cols: u32,
    dirty: Vec<(u32, Region)>,
    // Keep accumulating damage while a lamp is dark.
    damage: [Option<Region>; CAPACITY],
    #[cfg(test)]
    last_updates: Vec<u32>,
    cached: [Option<Projection>; CAPACITY],
    slots: Vec<Option<u32>>,
    reset: bool,
}

impl Atlas {
    pub fn new(
        device: &Device,
        read_layout: &BindGroupLayout,
        write_layout: &BindGroupLayout,
    ) -> Self {
        let size = device.limits().max_texture_dimension_2d.min(2048) / 8 * 8;
        let frame = device.create_buffer(&BufferDescriptor {
            label: Some("Stage camera and spotlights"),
            size: std::mem::size_of::<Rows>() as u64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let view = device
            .create_texture(&TextureDescriptor {
                label: Some("Stage shadow atlas"),
                size: Extent3d {
                    width: size,
                    height: size,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: TextureFormat::Depth24Plus,
                usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default());
        let sampler = device.create_sampler(&SamplerDescriptor {
            label: Some("Stage shadow PCF"),
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            compare: Some(CompareFunction::LessEqual),
            ..Default::default()
        });
        let uniform = BindGroupEntry {
            binding: 0,
            resource: frame.as_entire_binding(),
        };
        // Per-light dynamic offsets leave the instance index free for mesh
        // transforms in both camera and shadow draws.
        let projection_stride = device.limits().min_uniform_buffer_offset_alignment.max(64);
        let projections = device.create_buffer(&BufferDescriptor {
            label: Some("Shadow projection matrices"),
            size: u64::from(projection_stride) * CAPACITY as u64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let write = device.create_bind_group(&BindGroupDescriptor {
            label: Some("Stage shadow transforms"),
            layout: write_layout,
            entries: &[BindGroupEntry {
                binding: 3,
                resource: BindingResource::Buffer(BufferBinding {
                    buffer: &projections,
                    offset: 0,
                    size: BufferSize::new(64),
                }),
            }],
        });
        let read = device.create_bind_group(&BindGroupDescriptor {
            label: Some("Stage shadow receivers"),
            layout: read_layout,
            entries: &[
                uniform,
                BindGroupEntry {
                    binding: 1,
                    resource: BindingResource::TextureView(&view),
                },
                BindGroupEntry {
                    binding: 2,
                    resource: BindingResource::Sampler(&sampler),
                },
            ],
        });
        Self {
            view,
            read,
            write,
            projections,
            projection_stride,
            frame,
            size,
            cols: 0,
            dirty: vec![],
            damage: [None; CAPACITY],
            #[cfg(test)]
            last_updates: vec![],
            cached: [None; CAPACITY],
            slots: vec![],
            reset: true,
        }
    }
    #[cfg(test)]
    pub(super) fn probe(&self) -> (&TextureView, &[u32], u32, u32) {
        (&self.view, &self.last_updates, self.size, self.cols)
    }
    pub fn invalidate(&mut self) {
        self.cached.fill(None);
        self.damage.fill(None);
        self.reset = true;
    }
    pub(super) fn invalidate_motion(
        &mut self,
        previous: &[Projection],
        model: &Model,
        mut changed: usize,
    ) {
        // Slots are immutable for one geometry identity. Check cached dark
        // lights too, since they may come back without a projection change.
        for item in model.motion.items.values() {
            if changed == 0 {
                break;
            }
            let old = previous[item.slot];
            let new = model.instances[item.slot];
            if old == new {
                continue;
            }
            changed -= 1;
            let bounds = |m| Model::instance_bounds(Mat4::from_cols_array_2d(m), item.lo, item.hi);
            let before = bounds(&old);
            let after = bounds(&new);
            for (entry, damage) in self.cached.iter().zip(&mut self.damage) {
                if let Some(matrix) = entry {
                    let vp = Mat4::from_cols_array_2d(matrix);
                    for bounds in [before, after] {
                        if let Some(rect) = Region::caster(vp, bounds, self.size / self.cols) {
                            *damage = Some(damage.map_or(rect, |old| old.union(rect)));
                        }
                    }
                }
            }
        }
        if changed != 0 {
            self.invalidate();
        }
    }
    pub fn slot(&self, fixture: usize) -> Option<u32> {
        self.slots.get(fixture).copied().flatten()
    }
    pub fn sync(&mut self, queue: &Queue, s: &Studio, beams: &[Option<(V, f32)>]) {
        let (eye, m) = s.camera.frame(s.view());
        let mut rows = [[0.; 4]; HEADER + STRIDE * CAPACITY];
        rows[..4].copy_from_slice(&m.to_cols_array_2d());
        rows[4] = if s.camera.ortho {
            s.camera.axes().2.extend(0.)
        } else {
            eye.extend(1.)
        }
        .to_array();
        self.slots.clear();
        self.slots.resize(beams.len(), None);
        self.dirty.clear();
        // Dark fixtures retain their tile so color animation never moves neighbours.
        let count = beams.iter().flatten().count();
        let cols = columns(count);
        if self.cols != cols {
            self.invalidate();
            self.cols = cols;
        }
        let mut lights = 0;
        let mut ordinal = 0;
        for (j, &beam) in beams.iter().enumerate() {
            if lights == CAPACITY {
                break;
            }
            let Some((dir, slope)) = beam else { continue };
            let pose = s.stage_pose(j);
            let slot = if count > CAPACITY { lights } else { ordinal };
            ordinal += 1;
            let rgb = pose.color(0);
            if rgb.max_element() <= 0. {
                continue;
            }
            let pos = pose.point(0);
            let vp = projection(pos, dir, slope).to_cols_array_2d();
            let i = HEADER + STRIDE * lights;
            rows[i..i + 4].copy_from_slice(&vp);
            rows[i + 4] = pos.extend(1.).to_array();
            rows[i + 5] = rgb.extend(1.).to_array();
            rows[i + 6] = tile(slot, cols, self.size);
            let damage = self.damage[slot].take();
            if self.cached[slot] != Some(vp) {
                queue.write_buffer(
                    &self.projections,
                    slot as u64 * u64::from(self.projection_stride),
                    bytemuck::bytes_of(&vp),
                );
                self.dirty
                    .push((slot as u32, Region::full(self.size / cols)));
                self.cached[slot] = Some(vp);
            } else if let Some(rect) = damage {
                self.dirty.push((slot as u32, rect));
            }
            self.slots[j] = Some(lights as u32);
            lights += 1;
        }
        rows[5][0] = lights as f32;
        rows[5][1] = s.ambient.clamp(0., 1.);
        queue.write_buffer(
            &self.frame,
            0,
            bytemuck::cast_slice(&rows[..HEADER + STRIDE * lights]),
        );
    }
    pub fn render(
        &mut self,
        encoder: &mut CommandEncoder,
        mesh: &Uploaded,
        shadow: &RenderPipeline,
        clear: &RenderPipeline,
    ) {
        #[cfg(test)]
        {
            self.last_updates = self.dirty.iter().map(|&(slot, _)| slot).collect();
        }
        if self.dirty.is_empty() {
            return;
        }
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("Stage shadow updates"),
            color_attachments: &[],
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: &self.view,
                depth_ops: Some(Operations {
                    load: if self.reset {
                        LoadOp::Clear(1.)
                    } else {
                        LoadOp::Load
                    },
                    store: StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        let width = self.size / self.cols;
        pass.set_vertex_buffer(0, mesh.vertices.slice(..));
        pass.set_vertex_buffer(1, mesh.instances.slice(..));
        pass.set_index_buffer(mesh.indices.slice(..), IndexFormat::Uint32);
        for &(slot, rect) in &self.dirty {
            let x = slot % self.cols * width;
            let y = slot / self.cols * width;
            pass.set_viewport(x as f32, y as f32, width as f32, width as f32, 0., 1.);
            pass.set_scissor_rect(
                x + rect.x,
                y + rect.y,
                rect.right - rect.x,
                rect.bottom - rect.y,
            );
            if !self.reset {
                // Attachment clears ignore viewport and scissor. Draw depth 1 in this tile only.
                pass.set_pipeline(clear);
                pass.draw(0..3, 0..1);
            }
            pass.set_pipeline(shadow);
            pass.set_bind_group(0, &self.write, &[slot * self.projection_stride]);
            for ((range, bind, glass), part) in mesh.batches.iter().zip(&mesh.parts) {
                if *glass {
                    continue;
                }
                pass.set_bind_group(1, bind, &[]);
                pass.draw_indexed(range.clone(), 0, part.instances.clone());
            }
        }
        self.reset = false;
        self.dirty.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // Ordinary engine headless tests never create a render pipeline.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    #[ignore = "requires a WGPU adapter"]
    fn validate_stage_pipelines() {
        pollster::block_on(async {
            let adapter = wgpu::Instance::default()
                .request_adapter(&Default::default())
                .await
                .unwrap();
            let (device, _) = adapter.request_device(&Default::default()).await.unwrap();
            device.push_error_scope(ErrorFilter::Validation);
            let props = Props::new(&device, TextureFormat::Rgba8Unorm);
            let _atlas = Atlas::new(&device, &props.receiver, &props.caster);
            if let Some(error) = device.pop_error_scope().await {
                panic!("{error}")
            }
        });
    }
    #[test]
    fn caster_bounds_reject_only_disjoint_clip_volumes() {
        let vp = projection(V::ZERO, -V::Z, 1.);
        let visible = |p: V| overlaps(vp, (p - V::splat(0.5), p + V::splat(0.5)));
        assert!(visible(V::ZERO));
        assert!(visible(v(5.9, 0., -5.)));
        assert!(visible(v(0., 0., -24.4)));
        for dir in [V::X, -V::X, V::Y, -V::Y] {
            assert!(!visible(dir * 7. - V::Z * 5.));
        }
        assert!(!visible(V::Z));
        assert!(!visible(-V::Z * 26.));
        assert!(overlaps(vp, (V::NAN, V::ZERO)));
    }
    #[test]
    fn motion_regions_are_clamped_and_cover_both_positions() {
        let vp = projection(V::ZERO, -V::Z, 1.);
        let region = |p: V| Region::caster(vp, (p - V::splat(0.5), p + V::splat(0.5)), 256);
        assert_eq!(region(V::ZERO), Some(Region::full(256)));
        assert_eq!(region(V::Z * 2.), None);
        let a = region(v(-2., 2., -5.)).unwrap();
        let b = region(v(5., 0., -5.)).unwrap();
        assert!(a.right < 128 && a.bottom < 128 && a.x > 0 && a.y > 0);
        assert_eq!(b.right, 256);
        assert!(a.union(b).x == a.x && a.union(b).bottom == b.bottom);
        assert_eq!(a.union(b), b.union(a));
    }
    #[test]
    fn every_tile_fits_and_is_unique() {
        for (count, width) in [(9, 512), (16, 512), (17, 256), (57, 256), (64, 256)] {
            let n = columns(count);
            assert_eq!(2048 / n, width);
            let mut occupied = std::collections::HashSet::new();
            for i in 0..count {
                let [x, y, w, _] = tile(i, n, 2048);
                assert!(x + w <= 1. && y + w <= 1.);
                assert!(occupied.insert((x.to_bits(), y.to_bits())));
            }
        }
    }
    #[test]
    fn beam_axes_and_aperture_match_stage() {
        let pos = v(2., 5., 3.);
        for dir in [-V::Y, V::Y, V::X, v(1., -1., -1.).normalize()] {
            let vp = projection(pos, dir, 0.18);
            let c = vp.project_point3(pos + dir * 3.);
            assert!(c.x.abs() < 1e-4 && c.y.abs() < 1e-4 && (0.0..1.).contains(&c.z));
            let edge = vp
                .project_point3(pos + dir * 3. + dir.any_orthonormal_vector() * (0.08 + 3. * 0.18));
            assert!((edge.truncate().length() - 1.).abs() < 1e-4);
            assert!(vp.project_point3(pos + dir * 25.).z > 1.);
        }
    }
}
