//! Offscreen Temple regression. See docs/coordination/gpu.md.
use super::*;
use std::time::Instant;

fn scene(count: usize) -> (Studio, String) {
    let mut s = Studio::new();
    s.load_temple(true).unwrap();
    s.builder_action("add:box");
    let caster = s.hierarchy.selected.clone().unwrap();
    let node = s.doc.project.scene.nodes.get_mut(&caster).unwrap();
    node.local.position = [0., 0., 0.];
    node.local.scale = [2., 3., 2.];
    let mut ids: Vec<_> = s
        .doc
        .project
        .fixtures
        .iter()
        .filter(|f| f.dmx_model.is_some())
        .map(|f| f.id.clone())
        .collect();
    assert_eq!(ids.len(), 9);
    while ids.len() < count {
        ids.push(crate::builder::add_spot(&mut s.doc, [0., 6., 0.]).unwrap());
    }
    let p = &mut s.doc.project;
    assert!(!p.output.enabled);
    p.dimming.master = 1.;
    for (i, id) in ids.iter().enumerate() {
        let key = p.ensure_fixture_node(id).unwrap();
        let n = p.scene.nodes.get_mut(&key).unwrap();
        n.local.position = [(i % 7) as f64 - 3., 6., (i / 7) as f64 - 2.];
        n.local.rotation = [0.25, 0., 0.];
        n.data = json!({"angle":85});
        let f = p.fixtures.iter_mut().find(|f| f.id == *id).unwrap();
        f.dimmer = 1.;
        let mut stack = operator::basic(f.position).unwrap();
        let mut color = scenic::new_node("Create.Color", 1).unwrap();
        color.properties.insert("Color".into(), json!("#402010"));
        stack.root = color;
        p.content.insert(id.clone(), vec![Some(stack), None, None]);
    }
    p.project_scene().unwrap();
    s.refresh_geometry().unwrap();
    (s, caster)
}

fn evaluate(s: &mut Studio, count: usize) -> Vec<[u8; 3]> {
    s.stage = rect(0., 0., 640., 360.);
    let mut mixer = Mixer::new(s.doc.playback_project());
    s.rig = mixer.frame(None, 0.).clone();
    s.rig.revision = s.serial.max(s.scenery.capture_floor);
    let colors: Vec<_> = (0..s.visible_count())
        .filter_map(|j| s.pose(j).light?.rgb.first().copied())
        .collect();
    assert_eq!(colors, vec![[64, 32, 16]; count]);
    colors
}

#[test]
#[ignore = "exports portable Temple stress projects"]
fn stage_atlas_projects() {
    let dir = std::path::PathBuf::from(std::env::var_os("STAGE_BENCH_DIR").unwrap());
    std::fs::create_dir_all(&dir).unwrap();
    for count in [9, 21, 57] {
        let (mut s, _) = scene(count);
        std::fs::write(
            dir.join(format!("{count}.schema.json")),
            s.portable_project().unwrap(),
        )
        .unwrap();
        for (i, f) in s
            .doc
            .project
            .fixtures
            .iter_mut()
            .filter(|f| f.id.starts_with("spot-"))
            .enumerate()
        {
            f.output.clear();
            f.universe = 2;
            f.address = 1 + 3 * i as u16;
        }
        std::fs::write(
            dir.join(format!("{count}-patched.schema.json")),
            s.portable_project().unwrap(),
        )
        .unwrap();
        evaluate(&mut s, count);
    }
}
fn buffer(d: &Device, size: u64, usage: BufferUsages) -> Buffer {
    d.create_buffer(&BufferDescriptor {
        label: None,
        size,
        usage,
        mapped_at_creation: false,
    })
}

fn read(d: &Device, q: &Queue, mut e: CommandEncoder, src: &Buffer) -> Vec<u8> {
    let b = buffer(
        d,
        src.size(),
        BufferUsages::COPY_DST | BufferUsages::MAP_READ,
    );
    e.copy_buffer_to_buffer(src, 0, &b, 0, src.size());
    q.submit([e.finish()]);
    b.slice(..)
        .map_async(MapMode::Read, |result| result.unwrap());
    d.poll(PollType::wait_indefinitely()).unwrap();
    b.slice(..).get_mapped_range().to_vec()
}

// Depth24Plus has no portable raw copy format. Sample every texel without filtering.
fn depth(d: &Device, q: &Queue, stage: &Stage) -> Vec<u8> {
    let (view, _, size, _) = stage.props.shadow_probe();
    let shader = d.create_shader_module(ShaderModuleDescriptor {
        label: None,
        source: ShaderSource::Wgsl(
            r#"
        @group(0) @binding(0) var atlas:texture_depth_2d;
        @group(0) @binding(1) var<storage,read_write> out_data:array<f32>;
        @compute @workgroup_size(8,8)
        fn main(@builtin(global_invocation_id) p:vec3u){
            out_data[p.y * textureDimensions(atlas).x + p.x] = textureLoad(atlas,vec2i(p.xy),0);
        }"#
            .into(),
        ),
    });
    let pipeline = d.create_compute_pipeline(&ComputePipelineDescriptor {
        label: None,
        layout: None,
        module: &shader,
        entry_point: Some("main"),
        compilation_options: Default::default(),
        cache: None,
    });
    let out = buffer(
        d,
        u64::from(size).pow(2) * 4,
        BufferUsages::STORAGE | BufferUsages::COPY_SRC,
    );
    let group = d.create_bind_group(&BindGroupDescriptor {
        label: None,
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[
            BindGroupEntry {
                binding: 0,
                resource: BindingResource::TextureView(view),
            },
            BindGroupEntry {
                binding: 1,
                resource: out.as_entire_binding(),
            },
        ],
    });
    let mut e = d.create_command_encoder(&Default::default());
    {
        let mut pass = e.begin_compute_pass(&Default::default());
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(size / 8, size / 8, 1);
    }
    read(d, q, e, &out)
}

fn different(a: &[u8], b: &[u8], size: u32, cols: u32) -> Vec<u32> {
    let width = size / cols;
    assert_eq!(a.len(), (size * size * 4) as usize);
    assert_eq!(a.len(), b.len());
    (0..cols * cols)
        .filter(|&slot| {
            let start = slot / cols * width * size + slot % cols * width;
            (0..width).any(|row| {
                let i = ((start + row * size) * 4) as usize;
                let end = i + (width * 4) as usize;
                a[i..end] != b[i..end]
            })
        })
        .collect()
}

fn time_camera(d: &Device, q: &Queue, stage: &mut Stage, s: &Studio) {
    const N: u32 = 16;
    let timer = d
        .features()
        .contains(Features::TIMESTAMP_QUERY_INSIDE_ENCODERS)
        .then(|| {
            d.create_query_set(&QuerySetDescriptor {
                label: None,
                ty: QueryType::Timestamp,
                count: N + 1,
            })
        });
    let stamp = |i| {
        if let Some(set) = &timer {
            let mut e = d.create_command_encoder(&Default::default());
            e.write_timestamp(set, i);
            q.submit([e.finish()]);
        }
    };
    for _ in 0..3 {
        stage.paint(s, d, q, None);
    }
    d.poll(PollType::wait_indefinitely()).unwrap();
    let start = Instant::now();
    let mut cpu = 0.;
    stamp(0);
    for i in 1..=N {
        let t = Instant::now();
        stage.paint(s, d, q, None);
        cpu += t.elapsed().as_secs_f64();
        assert!(stage.props.shadow_probe().1.is_empty());
        stamp(i);
    }
    d.poll(PollType::wait_indefinitely()).unwrap();
    let wall = start.elapsed().as_secs_f64();
    let gpu = timer.map(|set| {
        let mut e = d.create_command_encoder(&Default::default());
        let out = buffer(
            d,
            u64::from(N + 1) * 8,
            BufferUsages::QUERY_RESOLVE | BufferUsages::COPY_SRC,
        );
        e.resolve_query_set(&set, 0..N + 1, &out, 0);
        let bytes = read(d, q, e, &out);
        let ticks: Vec<_> = bytes
            .chunks_exact(8)
            .map(|b| u64::from_ne_bytes(b.try_into().unwrap()))
            .collect();
        (ticks[N as usize] - ticks[0]) as f64 * q.get_timestamp_period() as f64 / 1e6 / N as f64
    });
    println!(
        "yaw={} CPU submit {:.2} ms, wall {:.2} ms, GPU queue interval {:?} ms",
        s.camera.yaw,
        cpu * 1000. / N as f64,
        wall * 1000. / N as f64,
        gpu
    );
}

#[test]
#[ignore = "requires a WGPU adapter"]
fn stage_atlas_benchmark() {
    pollster::block_on(async {
        let adapter = wgpu::Instance::default()
            .request_adapter(&Default::default())
            .await
            .unwrap();
        println!("{:?}", adapter.get_info());
        let features = adapter.features()
            & (Features::TIMESTAMP_QUERY | Features::TIMESTAMP_QUERY_INSIDE_ENCODERS);
        let (d, q) = adapter
            .request_device(&DeviceDescriptor {
                required_features: features,
                ..Default::default()
            })
            .await
            .unwrap();
        let new_stage = || Stage::new(&d, [640, 360], TextureFormat::Rgba8Unorm);
        for count in [9, 21, 57] {
            let (mut s, caster) = scene(count);
            let mut stage = new_stage();
            let rgb = evaluate(&mut s, count);
            let mut mixer = Mixer::new(s.doc.playback_project());
            mixer.frame(None, 0.);
            let clock = Instant::now();
            for _ in 0..32 {
                mixer.frame(None, 0.);
            }
            println!(
                "{count} lights, mixer {:.3} ms",
                clock.elapsed().as_secs_f64() * 1000. / 32.
            );
            stage.paint(&s, &d, &q, None);
            let (_, updates, size, cols) = stage.props.shadow_probe();
            assert_eq!(updates.len(), count);
            println!("{size}px, {cols} columns, {}px tiles", size / cols);
            let baseline = depth(&d, &q, &stage);
            for mode in ["diagram", "solid", "presentation", "lighting"] {
                s.stage_action(mode);
                stage.paint(&s, &d, &q, None);
                assert_eq!(
                    stage.props.active(),
                    matches!(mode, "presentation" | "lighting")
                );
                assert!(different(&baseline, &depth(&d, &q, &stage), size, cols).is_empty());
            }
            time_camera(&d, &q, &mut stage, &s);
            s.camera.yaw += 1.2;
            time_camera(&d, &q, &mut stage, &s);
            assert!(different(&baseline, &depth(&d, &q, &stage), size, cols).is_empty());
            let p = &mut s.doc.project;
            let key = p.ensure_fixture_node("l").unwrap();
            p.scene.nodes.get_mut(&key).unwrap().local.position[0] += 1.5;
            p.project_scene().unwrap();
            assert_eq!(evaluate(&mut s, count), rgb);
            s.refresh_geometry().unwrap();
            stage.paint(&s, &d, &q, None);
            let updates = stage.props.shadow_probe().1;
            assert_eq!(updates.len(), 1);
            let moved = depth(&d, &q, &stage);
            assert_eq!(different(&baseline, &moved, size, cols), updates);
            // Reset only the renderer. A model generation change signals a new
            // external asset to Builder and would merge the old caster twice.
            stage = new_stage();
            stage.paint(&s, &d, &q, None);
            assert_eq!(stage.props.shadow_probe().1.len(), count);
            assert!(different(&moved, &depth(&d, &q, &stage), size, cols).is_empty());
            let buffer = stage.props.mesh_buffer();
            s.doc
                .project
                .scene
                .nodes
                .get_mut(&caster)
                .unwrap()
                .local
                .position[0] += 3.;
            s.refresh_geometry().unwrap();
            stage.paint(&s, &d, &q, None);
            let updated = stage.props.shadow_probe().1;
            let final_map = depth(&d, &q, &stage);
            assert_eq!(buffer, stage.props.mesh_buffer());
            let changed = different(&moved, &final_map, size, cols);
            assert!(!changed.is_empty() && changed.iter().all(|t| updated.contains(t)));
            let mut reopened = Studio::new();
            reopened
                .open_portable(&s.portable_project().unwrap())
                .unwrap();
            reopened.refresh_geometry().unwrap();
            assert_eq!(evaluate(&mut reopened, count), rgb);
            let mut fresh = new_stage();
            fresh.paint(&reopened, &d, &q, None);
            assert!(different(&final_map, &depth(&d, &q, &fresh), size, cols).is_empty());
            // Compare a shared mesh against the old, world-baked path under
            // exactly the same lights, with one independently moving copy.
            let mut extra = s.doc.project.scene.nodes[&caster].clone();
            extra.local.position[0] = -2.;
            extra.name = "Other caster".into();
            let second = s.doc.project.scene.insert(extra);
            s.refresh_geometry().unwrap();
            let model = s.scenery.model.as_ref().unwrap();
            assert!(model.parts.iter().any(|p| p.instances.len() == 2));
            let identity = model.motion.geometry.clone();
            stage.paint(&s, &d, &q, None);
            let pair = depth(&d, &q, &stage);
            assert!(!different(&final_map, &pair, size, cols).is_empty());
            s.doc
                .project
                .scene
                .nodes
                .get_mut(&second)
                .unwrap()
                .local
                .position[0] = -3.;
            s.refresh_geometry().unwrap();
            assert!(Arc::ptr_eq(
                &identity,
                &s.scenery.model.as_ref().unwrap().motion.geometry
            ));
            stage.paint(&s, &d, &q, None);
            let shifted = depth(&d, &q, &stage);
            assert!(!different(&pair, &shifted, size, cols).is_empty());
            // Cross the edge of the light rig in both directions. Compare
            // every texel against a fresh renderer, including vacated tiles.
            let mut prior = shifted.clone();
            for x in [-8., -40., -41., -8., -3.] {
                s.doc
                    .project
                    .scene
                    .nodes
                    .get_mut(&second)
                    .unwrap()
                    .local
                    .position[0] = x;
                s.refresh_geometry().unwrap();
                stage.paint(&s, &d, &q, None);
                let updated = stage.props.shadow_probe().1;
                let now = depth(&d, &q, &stage);
                let changed = different(&prior, &now, size, cols);
                println!(
                    "{count} lights at x={x}: {} caster tiles updated, {} changed",
                    updated.len(),
                    changed.len()
                );
                assert!(changed.iter().all(|tile| updated.contains(tile)));
                if x == -40. {
                    assert!(!changed.is_empty() && updated.len() < count);
                } else if x == -41. {
                    assert!(updated.is_empty());
                }
                let mut full = new_stage();
                full.paint(&s, &d, &q, None);
                assert!(different(&now, &depth(&d, &q, &full), size, cols).is_empty());
                prior = now;
            }
            assert_eq!(evaluate(&mut s, count), rgb);
            assert!(different(&prior, &shifted, size, cols).is_empty());
            // A distinct source key separates the groups without changing box shape.
            s.doc.project.scene.nodes.get_mut(&caster).unwrap().data["source"] = json!(122);
            s.doc.project.scene.nodes.get_mut(&second).unwrap().data["source"] = json!(123);
            s.refresh_geometry().unwrap();
            assert!(
                s.scenery
                    .model
                    .as_ref()
                    .unwrap()
                    .parts
                    .iter()
                    .all(|p| p.instances.len() == 1)
            );
            let mut baked = new_stage();
            baked.paint(&s, &d, &q, None);
            assert!(different(&shifted, &depth(&d, &q, &baked), size, cols).is_empty());
            println!("{count} lights: repeated and baked caster depth matched");
            s.doc.project.scene.nodes.remove(&second);
            s.refresh_geometry().unwrap();
            stage.paint(&s, &d, &q, None);
            let buffer = stage.props.mesh_buffer();
            // A replacement pack can have identical dimensions and material slots.
            let image = &mut s.scenery.model.as_mut().unwrap().images[0];
            *image = Arc::new((**image).clone());
            s.scenery.generation += 1;
            stage.paint(&s, &d, &q, None);
            assert_ne!(buffer, stage.props.mesh_buffer());
        }
    });
}
