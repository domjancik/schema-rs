use crate::scenery::Model;
use crate::stage::layers::Shading;
use crate::*;
use wgpu::{util::DeviceExt, *};
#[path = "diagram_edges.rs"]
mod diagram_edges;

// LayerMajor upload order. Average alpha as well as colour so distant
// perforated surfaces sample a footprint instead of a single texel.
fn mip_chain(image: &image::RgbaImage) -> (u32, Vec<u8>) {
    let (mut w, mut h) = image.dimensions();
    let levels = w.max(h).ilog2() + 1;
    let mut bytes = Vec::with_capacity(image.len() * 4 / 3 + 64);
    bytes.extend_from_slice(image.as_raw());
    let mut previous = image;
    let mut reduced;
    for _ in 1..levels {
        w = (w / 2).max(1);
        h = (h / 2).max(1);
        reduced = image::imageops::thumbnail(previous, w, h);
        bytes.extend_from_slice(reduced.as_raw());
        previous = &reduced;
    }
    (levels, bytes)
}

#[test]
fn material_mips_keep_thin_and_odd_images_and_average_cutouts() {
    let image = image::RgbaImage::from_fn(3, 8, |_, y| {
        image::Rgba([10, 20, 30, if y % 2 == 0 { 255 } else { 0 }])
    });
    let (levels, bytes) = mip_chain(&image);
    assert_eq!(levels, 4);
    assert_eq!(bytes.len(), (24 + 4 + 2 + 1) * 4);
    assert_eq!(&bytes[..96], image.as_raw());
    for pixel in bytes[96..].chunks_exact(4) {
        assert_eq!(&pixel[..3], &[10, 20, 30]);
        assert!((127..=128).contains(&pixel[3]));
    }
}

// One queue write for a drag, even if a parent moves several descendants.
// Keep the exact count separate for selective shadow invalidation.
fn motion_span<T: PartialEq>(before: &[T], after: &[T]) -> Option<(std::ops::Range<usize>, usize)> {
    debug_assert_eq!(before.len(), after.len());
    let mut changes = before
        .iter()
        .zip(after)
        .enumerate()
        .filter_map(|(i, (a, b))| (a != b).then_some(i));
    let first = changes.next()?;
    let mut last = first;
    let mut count = 1;
    for index in changes {
        last = index;
        count += 1;
    }
    Some((first..last + 1, count))
}

#[test]
fn motion_tracks_exact_caster_count_and_single_upload_range() {
    let prior = [0; 5];
    assert_eq!(motion_span(&prior, &prior), None);
    assert_eq!(motion_span(&prior, &[0, 0, 1, 0, 0]), Some((2..3, 1)));
    assert_eq!(motion_span(&prior, &[1, 0, 0, 0, 1]), Some((0..5, 2)));
    assert_eq!(motion_span(&prior, &[0, 1, 0, 1, 1]), Some((1..5, 3)));
}

struct Uploaded {
    poses: Vec<[[f32; 4]; 4]>,
    edges: Option<(Buffer, Vec<std::ops::Range<u32>>)>,
    geometry: Arc<()>,
    id: u64,
    images: Vec<Arc<image::RgbaImage>>,
    views: Vec<TextureView>,
    parts: Vec<crate::scenery::Part>,
    vertices: Buffer,
    instances: Buffer,
    indices: Buffer,
    batches: Vec<(std::ops::Range<u32>, BindGroup, bool)>,
}
impl Uploaded {
    // Motion changes geometry, but usually keeps every material binding.
    // Compare immutable image identities so reloading a same-sized kit is safe.
    fn update_geometry(
        &mut self,
        queue: &Queue,
        id: u64,
        model: &Model,
        atlas: Option<&mut shadows::Atlas>,
    ) -> bool {
        if self.parts != model.parts
            || self.images.len() != model.images.len()
            || !self
                .images
                .iter()
                .zip(&model.images)
                .all(|(a, b)| Arc::ptr_eq(a, b))
            || self.vertices.size() != std::mem::size_of_val(model.vertices.as_slice()) as u64
            || self.instances.size() != std::mem::size_of_val(model.instances.as_slice()) as u64
            || self.indices.size() != std::mem::size_of_val(model.indices.as_slice()) as u64
        {
            return false;
        }
        let changes = motion_span(&self.poses, &model.instances);
        if !Arc::ptr_eq(&self.geometry, &model.motion.geometry) {
            if let Some(atlas) = atlas {
                atlas.invalidate();
            }
            self.edges = None;
            queue.write_buffer(&self.vertices, 0, bytemuck::cast_slice(&model.vertices));
            queue.write_buffer(&self.indices, 0, bytemuck::cast_slice(&model.indices));
            self.geometry = model.motion.geometry.clone();
        } else if let (Some(atlas), Some((_, count))) = (atlas, &changes) {
            atlas.invalidate_motion(&self.poses, model, *count);
        }
        if let Some((range, _)) = changes {
            let offset = std::mem::size_of_val(&model.instances[..range.start]) as u64;
            let matrices = &model.instances[range.clone()];
            queue.write_buffer(&self.instances, offset, bytemuck::cast_slice(matrices));
            self.poses[range].copy_from_slice(matrices);
        }
        self.id = id;
        true
    }
}
#[path = "stage_shadows.rs"]
mod shadows;

pub struct Props {
    mode: Shading,
    study_camera: Buffer,
    study_bind: BindGroup,
    clay: RenderPipeline,
    diagram: RenderPipeline,
    lines: RenderPipeline,
    solid: RenderPipeline,
    glass: RenderPipeline,
    floor: RenderPipeline,
    volume: RenderPipeline,
    shadow: RenderPipeline,
    clear: RenderPipeline,
    material: BindGroupLayout,
    receiver: BindGroupLayout,
    caster: BindGroupLayout,
    atlas: Option<shadows::Atlas>,
    cached: Option<Uploaded>,
}

fn bindings(device: &Device, label: &str, types: &[BindingType]) -> BindGroupLayout {
    let entries = types
        .iter()
        .enumerate()
        .map(|(binding, ty)| BindGroupLayoutEntry {
            binding: binding as u32,
            visibility: if binding == 0 {
                ShaderStages::VERTEX_FRAGMENT
            } else {
                ShaderStages::FRAGMENT
            },
            ty: *ty,
            count: None,
        })
        .collect::<Vec<_>>();
    device.create_bind_group_layout(&BindGroupLayoutDescriptor {
        label: Some(label),
        entries: &entries,
    })
}

impl Props {
    pub fn new(device: &Device, target: TextureFormat) -> Self {
        let shader = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("Stage scenery and projected lighting"),
            source: ShaderSource::Wgsl(
                concat!(
                    include_str!("stage_lights.wgsl"),
                    "\n",
                    include_str!("scenery.wgsl")
                )
                .into(),
            ),
        });
        let uniform = BindingType::Buffer {
            ty: BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        let texture = |sample_type| BindingType::Texture {
            sample_type,
            view_dimension: TextureViewDimension::D2,
            multisampled: false,
        };
        let study_layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("Stage geometry view"),
            entries: &[BindGroupLayoutEntry {
                binding: 4,
                visibility: ShaderStages::VERTEX,
                ty: uniform,
                count: None,
            }],
        });
        let study_camera = device.create_buffer(&BufferDescriptor {
            label: Some("Stage geometry camera"),
            size: 64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let study_bind = device.create_bind_group(&BindGroupDescriptor {
            label: Some("Stage geometry view"),
            layout: &study_layout,
            entries: &[BindGroupEntry {
                binding: 4,
                resource: study_camera.as_entire_binding(),
            }],
        });
        let image = texture(TextureSampleType::Float { filterable: true });
        let material = bindings(
            device,
            "Scenery material",
            &[
                uniform,
                BindingType::Sampler(SamplerBindingType::Filtering),
                image,
                image,
                image,
                image,
                image,
            ],
        );
        let receiver = bindings(
            device,
            "Projected light atlas",
            &[
                uniform,
                texture(TextureSampleType::Depth),
                BindingType::Sampler(SamplerBindingType::Comparison),
            ],
        );
        let caster = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("Shadow projection"),
            entries: &[BindGroupLayoutEntry {
                binding: 3,
                visibility: ShaderStages::VERTEX,
                count: None,
                ty: BindingType::Buffer {
                    ty: BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: BufferSize::new(64),
                },
            }],
        });
        let model = [
            VertexBufferLayout {
                array_stride: 48,
                step_mode: VertexStepMode::Vertex,
                attributes: &vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x2,3=>Float32x4],
            },
            VertexBufferLayout {
                array_stride: 64,
                step_mode: VertexStepMode::Instance,
                attributes: &vertex_attr_array![4=>Float32x4,5=>Float32x4,6=>Float32x4,7=>Float32x4],
            },
        ];
        let plain = [VertexBufferLayout {
            array_stride: 32,
            step_mode: VertexStepMode::Vertex,
            attributes: &vertex_attr_array![0=>Float32x4,1=>Float32x4],
        }];
        let pipeline = |vs: &'static str,
                        fs: Option<&'static str>,
                        buffers: &[VertexBufferLayout<'_>],
                        groups: &[&BindGroupLayout],
                        blend: Option<BlendState>,
                        depth_only: bool| {
            let layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
                label: Some(vs),
                bind_group_layouts: groups,
                push_constant_ranges: &[],
            });
            let targets = [Some(ColorTargetState {
                format: target,
                blend,
                write_mask: ColorWrites::ALL,
            })];
            device.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some(vs),
                layout: Some(&layout),
                vertex: VertexState {
                    module: &shader,
                    entry_point: Some(vs),
                    compilation_options: Default::default(),
                    buffers,
                },
                primitive: PrimitiveState {
                    topology: if vs == "outline_edge" {
                        PrimitiveTopology::LineList
                    } else {
                        PrimitiveTopology::TriangleList
                    },
                    ..Default::default()
                },
                depth_stencil: Some(DepthStencilState {
                    format: TextureFormat::Depth24Plus,
                    depth_write_enabled: blend.is_none(),
                    depth_compare: if fs.is_none() {
                        CompareFunction::Always
                    } else {
                        CompareFunction::LessEqual
                    },
                    stencil: Default::default(),
                    bias: if depth_only && fs.is_some() {
                        DepthBiasState {
                            constant: 2,
                            slope_scale: 1.5,
                            clamp: 0.,
                        }
                    } else {
                        Default::default()
                    },
                }),
                multisample: MultisampleState {
                    count: if depth_only { 1 } else { 4 },
                    ..Default::default()
                },
                fragment: fs.map(|entry| FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: if depth_only { &[] } else { &targets },
                }),
                multiview: None,
                cache: None,
            })
        };
        let additive = BlendState {
            color: BlendComponent {
                src_factor: BlendFactor::SrcAlpha,
                dst_factor: BlendFactor::One,
                operation: BlendOperation::Add,
            },
            alpha: BlendComponent::OVER,
        };
        Self {
            mode: Shading::Lighting,
            study_camera,
            study_bind,
            clay: pipeline("study", Some("clay"), &model, &[&study_layout], None, false),
            diagram: pipeline(
                "study",
                Some("blueprint"),
                &model,
                &[&study_layout],
                None,
                false,
            ),
            lines: pipeline(
                "outline_edge",
                Some("ink_edge"),
                &model,
                &[&study_layout],
                None,
                false,
            ),
            solid: pipeline(
                "vs",
                Some("fs"),
                &model,
                &[&receiver, &material],
                None,
                false,
            ),
            glass: pipeline(
                "vs",
                Some("fs"),
                &model,
                &[&receiver, &material],
                Some(BlendState::ALPHA_BLENDING),
                false,
            ),
            floor: pipeline(
                "ground",
                Some("ground_light"),
                &plain,
                &[&receiver],
                None,
                false,
            ),
            volume: pipeline(
                "volume",
                Some("haze"),
                &plain,
                &[&receiver],
                Some(additive),
                false,
            ),
            shadow: pipeline(
                "project_shadow",
                Some("cutout"),
                &model,
                &[&caster, &material],
                None,
                true,
            ),
            clear: pipeline("clear_tile", None, &[], &[], None, true),
            material,
            receiver,
            caster,
            atlas: None,
            cached: None,
        }
    }
    fn upload(&self, device: &Device, queue: &Queue, id: u64, m: &Model) -> Uploaded {
        // On software WebGPU, mapped-at-creation allocations can fail during
        // a placement drag. Use the same queue path as geometry updates.
        let buf = |contents: &[u8], usage| {
            let buffer = device.create_buffer(&BufferDescriptor {
                label: Some("Stage mesh"),
                size: contents.len() as u64,
                usage: usage | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            queue.write_buffer(&buffer, 0, contents);
            buffer
        };
        let vertices = buf(bytemuck::cast_slice(&m.vertices), BufferUsages::VERTEX);
        let instances = buf(bytemuck::cast_slice(&m.instances), BufferUsages::VERTEX);
        let indices = buf(bytemuck::cast_slice(&m.indices), BufferUsages::INDEX);
        let texture = |width, height, levels, data: &[u8]| {
            device
                .create_texture_with_data(
                    queue,
                    &TextureDescriptor {
                        label: Some("Stage material image"),
                        size: Extent3d {
                            width,
                            height,
                            depth_or_array_layers: 1,
                        },
                        mip_level_count: levels,
                        sample_count: 1,
                        dimension: TextureDimension::D2,
                        format: TextureFormat::Rgba8Unorm,
                        usage: TextureUsages::TEXTURE_BINDING,
                        view_formats: &[],
                    },
                    util::TextureDataOrder::LayerMajor,
                    data,
                )
                .create_view(&Default::default())
        };
        let white = texture(1, 1, 1, &[255; 4]);
        let images = m
            .images
            .iter()
            .map(|x| {
                if let Some(view) = self.cached.as_ref().and_then(|old| {
                    old.images
                        .iter()
                        .position(|prev| Arc::ptr_eq(prev, x))
                        .map(|i| &old.views[i])
                }) {
                    return view.clone();
                }
                let (levels, bytes) = mip_chain(x);
                texture(x.width(), x.height(), levels, &bytes)
            })
            .collect::<Vec<_>>();
        let batches = m
            .parts
            .iter()
            .map(|p| {
                // Use the spare uniform lane to skip sampling fallback white
                // textures. The Temple kit primarily uses albedo cutouts.
                let mut factors = p.factors;
                let mut mask = 0u32;
                for (i, slot) in p.textures.iter().enumerate() {
                    if slot.is_some_and(|j| j < images.len()) {
                        mask |= 1 << i;
                    }
                }
                factors[3][3] = mask as f32;
                let material = buf(bytemuck::cast_slice(&factors), BufferUsages::UNIFORM);
                let wrap = |x| match x {
                    gltf::texture::WrappingMode::ClampToEdge => AddressMode::ClampToEdge,
                    gltf::texture::WrappingMode::MirroredRepeat => AddressMode::MirrorRepeat,
                    _ => AddressMode::Repeat,
                };
                let sampler = device.create_sampler(&SamplerDescriptor {
                    address_mode_u: wrap(p.wrap[0]),
                    address_mode_v: wrap(p.wrap[1]),
                    mag_filter: FilterMode::Linear,
                    min_filter: FilterMode::Linear,
                    mipmap_filter: FilterMode::Linear,
                    ..Default::default()
                });
                let glass = p.factors[2][3] > 0.;
                let mut entries = vec![
                    BindGroupEntry {
                        binding: 0,
                        resource: material.as_entire_binding(),
                    },
                    BindGroupEntry {
                        binding: 1,
                        resource: BindingResource::Sampler(&sampler),
                    },
                ];
                for (i, index) in p.textures.iter().enumerate() {
                    entries.push(BindGroupEntry {
                        binding: 2 + i as u32,
                        resource: BindingResource::TextureView(
                            index.and_then(|j| images.get(j)).unwrap_or(&white),
                        ),
                    });
                }
                let bind = device.create_bind_group(&BindGroupDescriptor {
                    label: None,
                    layout: &self.material,
                    entries: &entries,
                });
                (p.range.clone(), bind, glass)
            })
            .collect();
        Uploaded {
            edges: None,
            geometry: m.motion.geometry.clone(),
            poses: m.instances.clone(),
            id,
            images: m.images.clone(),
            views: images,
            parts: m.parts.clone(),
            vertices,
            instances,
            indices,
            batches,
        }
    }
    pub fn sync(&mut self, device: &Device, queue: &Queue, s: &Studio, beams: &[Option<(V, f32)>]) {
        self.mode = s.stage_layers.shading();
        let Some(model) = s
            .scenery
            .model
            .as_ref()
            .filter(|m| !m.indices.is_empty() && !m.vertices.is_empty())
        else {
            self.cached = None;
            self.atlas = None;
            return;
        };
        let id = s.scenery.generation;
        if self.cached.as_ref().is_none_or(|m| m.id != id) {
            if !self
                .cached
                .as_mut()
                .is_some_and(|m| m.update_geometry(queue, id, model, self.atlas.as_mut()))
            {
                self.cached = Some(self.upload(device, queue, id, model));
                if let Some(atlas) = &mut self.atlas {
                    atlas.invalidate()
                }
            }
        }
        if self.mode != Shading::Lighting {
            let (_, vp) = s.camera.frame(s.view());
            queue.write_buffer(
                &self.study_camera,
                0,
                bytemuck::bytes_of(&vp.to_cols_array()),
            );
            let mesh = self.cached.as_mut().unwrap();
            if self.mode == Shading::Diagram && mesh.edges.is_none() {
                let (lines, ranges) = diagram_edges::build(model);
                if !lines.is_empty() {
                    let buffer = device.create_buffer(&BufferDescriptor {
                        label: Some("Stage diagram edges"),
                        size: lines.len() as u64 * 4,
                        usage: BufferUsages::INDEX | BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    });
                    queue.write_buffer(&buffer, 0, bytemuck::cast_slice(&lines));
                    mesh.edges = Some((buffer, ranges));
                }
            }
            return;
        }
        self.atlas
            .get_or_insert_with(|| shadows::Atlas::new(device, &self.receiver, &self.caster))
            .sync(queue, s, beams);
    }
    #[cfg(test)]
    pub(crate) fn mesh_buffer(&self) -> Buffer {
        self.cached.as_ref().unwrap().vertices.clone()
    }
    #[cfg(test)]
    pub(crate) fn shadow_probe(&self) -> (&TextureView, &[u32], u32, u32) {
        self.atlas.as_ref().unwrap().probe()
    }
    pub fn slot(&self, j: usize) -> Option<u32> {
        self.atlas.as_ref()?.slot(j)
    }
    pub fn shadows(&mut self, encoder: &mut CommandEncoder) {
        if !self.active() {
            return;
        }
        if let (Some(atlas), Some(mesh)) = (&mut self.atlas, &self.cached) {
            atlas.render(encoder, mesh, &self.shadow, &self.clear)
        }
    }
    pub fn paint_floor(&self, pass: &mut RenderPass<'_>, count: u32) {
        if let Some(atlas) = &self.atlas {
            pass.set_pipeline(&self.floor);
            pass.set_bind_group(0, &atlas.read, &[]);
            pass.draw(0..count, 0..1);
        }
    }
    pub fn paint_volume(&self, pass: &mut RenderPass<'_>, range: std::ops::Range<u32>) {
        if let Some(atlas) = &self.atlas {
            pass.set_pipeline(&self.volume);
            pass.set_bind_group(0, &atlas.read, &[]);
            pass.draw(range, 0..1);
        }
    }
    pub fn active(&self) -> bool {
        self.mode == Shading::Lighting && self.atlas.is_some()
    }
    pub fn paint(&self, p: &mut RenderPass<'_>) {
        if self.mode != Shading::Lighting
            && let Some(m) = &self.cached
        {
            p.set_vertex_buffer(0, m.vertices.slice(..));
            p.set_vertex_buffer(1, m.instances.slice(..));
            p.set_index_buffer(m.indices.slice(..), IndexFormat::Uint32);
            p.set_pipeline(if self.mode == Shading::Diagram {
                &self.diagram
            } else {
                &self.clay
            });
            p.set_bind_group(0, &self.study_bind, &[]);
            for part in &m.parts {
                p.draw_indexed(part.range.clone(), 0, part.instances.clone());
            }
            if self.mode == Shading::Diagram
                && let Some((buffer, ranges)) = &m.edges
            {
                p.set_pipeline(&self.lines);
                p.set_index_buffer(buffer.slice(..), IndexFormat::Uint32);
                for (range, part) in ranges.iter().zip(&m.parts) {
                    if !range.is_empty() {
                        p.draw_indexed(range.clone(), 0, part.instances.clone());
                    }
                }
            }
            return;
        }
        if let (Some(m), Some(atlas)) = (&self.cached, &self.atlas) {
            p.set_vertex_buffer(0, m.vertices.slice(..));
            p.set_vertex_buffer(1, m.instances.slice(..));
            p.set_index_buffer(m.indices.slice(..), IndexFormat::Uint32);
            for translucent in [false, true] {
                p.set_pipeline(if translucent {
                    &self.glass
                } else {
                    &self.solid
                });
                p.set_bind_group(0, &atlas.read, &[]);
                for ((range, bind, glass), part) in m.batches.iter().zip(&m.parts) {
                    if *glass != translucent {
                        continue;
                    }
                    p.set_bind_group(1, bind, &[]);
                    p.draw_indexed(range.clone(), 0, part.instances.clone());
                }
            }
        }
    }
}
