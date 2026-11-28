use schema_rs::{
    engine::Engine,
    model::Project,
    pixel_extension::{Frame, Reply, Runtime},
    plugins::Registry,
    scenic, session,
};
use serde_json::{json, Value};
use std::sync::Arc;

fn registry() -> Arc<Registry> {
    Arc::new(
        Registry::default()
            .load_json(
                "sample",
                &json!({
                    "api_version":1, "id":"sample", "version":"1",
                    "components":[{
                        "name":"Effect", "description":"Test color source", "domain":"Color",
                        "defaults":{"Gain":1.0},
                        "graph":{"Plugin.Pixel":{"Operation":"shade"}}
                    }]
                })
                .to_string(),
            )
            .unwrap(),
    )
}

fn project(plugins: Arc<Registry>) -> Project {
    let scene = "name: External effect\nstack:\n  Modify.Color.Dim:\n    Value: 0.5\n    in:\n      - Plugin.sample.Effect:\n          Gain:\n            Create.Value.Constant: {Value: 0.5}\n";
    let mut project = Project::demo();
    project.fixtures.truncate(1);
    project.content.retain(|key, _| key == "fixture-1");
    project.fixtures[0].pixel_positions.resize(8, [0.; 3]);
    project.content.get_mut("fixture-1").unwrap()[0] =
        Some(scenic::with_plugins(plugins, || scenic::parse(scene)).unwrap());
    project.output.enabled = false;
    project
}

struct Sample;
impl Runtime for Sample {
    fn draw(
        &self,
        provider: &str,
        frame: &Frame<'_>,
        _deadline: std::time::Duration,
    ) -> Result<Reply, String> {
        assert_eq!(provider, "sample");
        assert_eq!(frame.operation, "shade");
        let frame_index = frame.state.and_then(Value::as_u64).unwrap_or(0) + 1;
        let gain = frame.parameters["Gain"].as_f64().unwrap();
        Ok(Reply {
            colors: vec![[gain * frame_index as f64 / 8., 0., 0., 1.]; frame.width * frame.height],
            state: Some(json!(frame_index)),
        })
    }
}

#[test]
fn external_bank_composes_and_serializes_host_owned_plugin_state() {
    let plugins = registry();
    let mut engine = Engine::new_with_plugins(project(plugins.clone()), plugins).unwrap();
    assert!(engine.snapshot().diagnostics.is_empty());
    engine.tick(0.);
    assert!(engine
        .snapshot()
        .diagnostics
        .iter()
        .any(|message| message.contains("sample") && message.contains("unavailable")));

    engine.set_pixel_runtime(Some(Arc::new(Sample)));
    engine.tick(0.);
    engine.tick(0.125);
    assert_eq!(
        engine.snapshot().fixtures[0]
            .result
            .colors
            .as_ref()
            .unwrap()[0][0],
        0.0625
    );
    let json = serde_json::to_string(&engine.checkpoint()).unwrap();
    let mut resumed = Engine::from_session(session::decode(json.as_bytes()).unwrap()).unwrap();
    resumed.set_pixel_runtime(Some(Arc::new(Sample)));
    for player in [&mut engine, &mut resumed] {
        player.tick(0.125);
        assert_eq!(
            player.snapshot().fixtures[0]
                .result
                .colors
                .as_ref()
                .unwrap()[0][0],
            0.09375
        );
    }
    resumed.set_pixel_runtime(None);
    resumed.tick(0.125);
    assert!(resumed
        .snapshot()
        .diagnostics
        .iter()
        .any(|message| message.contains("unavailable")));
    assert_eq!(
        resumed.snapshot().fixtures[0]
            .result
            .colors
            .as_ref()
            .unwrap()[0],
        [0.; 4]
    );
}

#[cfg(feature = "native")]
#[test]
fn installed_generated_rust_runner_renders_and_restores_through_the_engine() {
    use schema_rs::pixel_extension::native::Runner;
    use std::{path::PathBuf, time::Instant};
    let Ok(path) = std::env::var("SCHEMA_TEST_WLED_RUNNER") else {
        return;
    };
    let path = PathBuf::from(path);
    let manifest =
        std::env::var("SCHEMA_TEST_WLED_MANIFEST").expect("Generated WLED plugin.json path");
    let registry = Arc::new(
        Registry::default()
            .load_json("wled", &std::fs::read_to_string(manifest).unwrap())
            .unwrap(),
    );
    assert!(
        registry.catalog()[0]["wled_modes"]
            .as_array()
            .unwrap()
            .len()
            >= 14
    );
    let scene = "name: WLED guest with a driver\nstack:\n  Modify.Color.Dim:\n    Value: 0.5\n    in:\n      - Plugin.wled.WLED:\n          Effect: Blink\n          Speed: 0.9803921568627451\n          Color: '#ff0000'\n          Background: '#0000ff'\n          Intensity:\n            Create.Value.Constant: {Value: 0.0}\n";
    let stack = scenic::with_plugins(registry.clone(), || scenic::parse(scene)).unwrap();
    let mut project = Project::demo();
    let mut fixture = project.fixtures[0].clone();
    fixture.pixel_positions.resize(96, [0.; 3]);
    project.fixtures.clear();
    project.content.clear();
    for i in 0..24 {
        fixture.universe = i;
        fixture.id = format!("strip-{i}");
        project.fixtures.push(fixture.clone());
        project
            .content
            .insert(fixture.id.clone(), vec![Some(stack.clone()), None, None]);
    }
    project.output.enabled = false;
    let mut engine = Engine::new_with_plugins(project, registry).unwrap();
    let runtime = Arc::new(Runner::start("wled", &path).unwrap());
    engine.set_pixel_runtime(Some(runtime.clone()));
    engine.tick(0.);
    let snapshot = engine.snapshot();
    assert!(
        snapshot.diagnostics.is_empty(),
        "{:?}",
        snapshot.diagnostics
    );
    assert_eq!(&snapshot.universes[&0][..3], &[128, 0, 0]);
    engine.tick(0.046);
    let snapshot = engine.snapshot();
    assert!(
        snapshot.diagnostics.is_empty(),
        "{:?}",
        snapshot.diagnostics
    );
    assert_eq!(&snapshot.universes[&23][..3], &[0, 0, 128]);
    let checkpoint = serde_json::to_vec(&engine.checkpoint()).unwrap();
    let mut restored = Engine::from_session(session::decode(&checkpoint).unwrap()).unwrap();
    restored.set_pixel_runtime(Some(runtime.clone()));
    engine.tick(0.115);
    restored.tick(0.115);
    assert_eq!(&restored.snapshot().universes[&0][..3], &[128, 0, 0]);
    assert_eq!(engine.snapshot().universes, restored.snapshot().universes);
    let mut compute = Vec::new();
    let mut dropped = 0;
    let runner_pid = runtime.process_id().unwrap();
    #[cfg(windows)]
    let cpu_before = cpu_ticks([std::process::id(), runner_pid]);
    #[cfg(not(windows))]
    let _ = runner_pid;
    for _ in 0..80 {
        let start = Instant::now();
        engine.tick(0.023);
        compute.push(start.elapsed());
        if !engine.snapshot().diagnostics.is_empty() {
            dropped += 1;
        }
    }
    #[cfg(windows)]
    if let (Some(before), Some(after)) = (cpu_before, cpu_ticks([std::process::id(), runner_pid])) {
        println!(
            "Integrated host and runner CPU across 80 frames: {:?} ms",
            std::array::from_fn::<_, 2, _>(|i| (after[i] - before[i]) as f64 / 10_000.0)
        );
    }
    compute.sort_unstable();
    println!("Integrated native 24x96: 80 frames, p50 {:?}, p95 {:?}, max {:?}, {} frames with drop diagnostics",compute[39],compute[75],compute[79],dropped);
    restored.set_pixel_runtime(None);
    restored.tick(0.023);
    assert!(!restored.snapshot().diagnostics.is_empty());
    assert_eq!(&restored.snapshot().universes[&23][..3], &[0; 3]);
}

#[cfg(all(feature = "native", windows))]
fn cpu_ticks(ids: [u32; 2]) -> Option<[u64; 2]> {
    use std::{os::windows::process::CommandExt, process::Command};
    // Both IDs are from processes started for this test.
    let command = format!(
        "[Console]::WriteLine((Get-Process -Id {}).TotalProcessorTime.Ticks); [Console]::WriteLine((Get-Process -Id {}).TotalProcessorTime.Ticks)",
        ids[0], ids[1]
    );
    let result = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", &command])
        .creation_flags(0x0800_0000)
        .output()
        .ok()?;
    let values: Vec<u64> = std::str::from_utf8(&result.stdout)
        .ok()?
        .lines()
        .map(|line| line.trim().parse())
        .collect::<Result<_, _>>()
        .ok()?;
    values.try_into().ok()
}

#[test]
fn plugin_effect_profiles_keep_typed_controls_and_archived_drivers() {
    use schema_rs::engine::Command;
    let profiles = json!({
        "Shaded":{"upstream_id":10,"family":"Pattern","summary":"Driven gain",
            "spec":{"defaults":{"Gain":1.0},"types":{"Gain":"Float32"},"options":{},"ranges":{"Gain":[0.0,1.0]}}},
        "Plain":{"upstream_id":11,"family":"Light","summary":"Plain rendering",
            "spec":{"defaults":{"Color":"#ffffff"},"types":{"Color":"Color"},"options":{}}}
    });
    let plugins = Arc::new(
        Registry::default()
            .load_json(
                "sample",
                &json!({
                    "api_version":1,"id":"sample","version":"1",
                    "components":[{"name":"Effect","description":"Two modes","domain":"Color",
                        "defaults":{"Effect":"Shaded"},"effect_modes":profiles,
                        "graph":{"Plugin.Pixel":{"Operation":"$Effect"}}}]
                })
                .to_string(),
            )
            .unwrap(),
    );
    assert_eq!(
        plugins.catalog()[0]["wled_modes"].as_array().unwrap().len(),
        2
    );
    let mut engine = Engine::new_with_plugins(project(plugins.clone()), plugins.clone()).unwrap();
    let effect = |mode: &str| Command::SetWledEffect {
        fixture: "fixture-1".into(),
        layer: 0,
        node: 2,
        effect: mode.into(),
    };
    engine.apply(effect("Plain")).unwrap();
    let root = &engine.project().content["fixture-1"][0]
        .as_ref()
        .unwrap()
        .root
        .children[0];
    assert!(!root.properties.contains_key("Gain"));
    assert!(root.drivers.is_empty());
    assert!(root.effect_presets["Shaded"].drivers.contains_key("Gain"));
    let yaml = scenic::encode(engine.project().content["fixture-1"][0].as_ref().unwrap()).unwrap();
    scenic::with_plugins(plugins, || scenic::parse(&yaml)).unwrap();
    engine.apply(effect("Shaded")).unwrap();
    let root = &engine.project().content["fixture-1"][0]
        .as_ref()
        .unwrap()
        .root
        .children[0];
    assert!(root.drivers.contains_key("Gain"));
    assert!(engine.apply(effect("Unsupported")).is_err());
}

struct PassthroughInput;

impl Runtime for PassthroughInput {
    fn draw(&self, _: &str, frame: &Frame<'_>, _: std::time::Duration) -> Result<Reply, String> {
        let colors = if frame.operation == "raster" {
            let wire: Value =
                serde_json::from_slice(&schema_rs::pixel_extension::encode(frame)?).unwrap();
            let pixels = wire["raster"]["rgba8"].as_array().ok_or("No image bank")?;
            assert_eq!(
                (
                    wire["raster"]["width"].as_u64(),
                    wire["raster"]["height"].as_u64()
                ),
                (Some(2), Some(1))
            );
            vec![
                (pixels[0].as_u64().unwrap() as u32)
                    .to_be_bytes()
                    .map(|c| f64::from(c) / 255.);
                frame.width * frame.height
            ]
        } else {
            (0..frame.width * frame.height)
                .map(|i| frame.input_colors.get(i).copied().unwrap_or_default())
                .collect()
        };
        Ok(Reply {
            colors,
            state: None,
        })
    }
}

#[test]
fn pixel_component_can_read_a_bundle_raster_or_an_earlier_fixture_layer() {
    let plugins = Arc::new(Registry::default().load_json("inputs", &json!({
        "api_version": 1, "id": "inputs", "version": "1",
        "components": [
            {"name":"Raster", "description":"Read project GIF frames", "domain":"Color",
             "defaults":{"Resource":"demo.gif","Speed":0.5},
             "graph":{"Plugin.Pixel":{"Operation":"raster","Raster input":true}}},
            {"name":"Mirror", "description":"Read previous source colors", "domain":"Color",
             "defaults":{"Fixture":"fixture-2","Source layer":1},
             "graph":{"Plugin.Pixel":{"Operation":"mirror","Fixture input":true}}}
        ]
    }).to_string()).unwrap());
    let mut project = Project::demo();
    project.fixtures.truncate(2);
    project
        .content
        .retain(|key, _| key == "fixture-1" || key == "fixture-2");
    project.fixtures[0].pixel_positions.resize(3, [0.; 3]);
    project.fixtures[1].pixel_positions.resize(2, [0.; 3]);
    project.fixtures[1].address = 20;
    let parse = |yaml| Some(scenic::with_plugins(plugins.clone(), || scenic::parse(yaml)).unwrap());
    project.content.get_mut("fixture-1").unwrap()[0] =
        parse("name: Guest copy\nstack:\n  Plugin.inputs.Mirror: {}\n");
    project.content.get_mut("fixture-2").unwrap()[0] =
        parse("name: Guest raster\nstack:\n  Plugin.inputs.Raster: {}\n");
    project.output.enabled = false;
    let original = Engine::new_with_plugins(project, plugins).unwrap();
    let mut bundle = schema_rs::bundle::Bundle::from_session(&original.checkpoint());
    bundle.resources.insert(
        "demo.gif".into(),
        vec![
            71, 73, 70, 56, 57, 97, 2, 0, 1, 0, 128, 0, 0, 255, 0, 0, 0, 0, 255, 33, 249, 4, 4, 10,
            0, 0, 0, 44, 0, 0, 0, 0, 2, 0, 1, 0, 0, 2, 2, 68, 10, 0, 33, 249, 4, 4, 10, 0, 0, 0,
            44, 0, 0, 0, 0, 2, 0, 1, 0, 0, 2, 2, 12, 10, 0, 59,
        ],
    );
    let mut player = Engine::from_session(bundle.prepare(original.checkpoint()).unwrap()).unwrap();
    player.set_pixel_runtime(Some(Arc::new(PassthroughInput)));
    player.tick(0.);
    assert!(
        player.snapshot().diagnostics.is_empty(),
        "{:?}",
        player.snapshot().diagnostics
    );
    assert_eq!(
        player.snapshot().fixtures[1]
            .result
            .colors
            .as_ref()
            .unwrap()[0],
        [1., 0., 0., 1.]
    );
    let checkpoint = serde_json::to_vec(&player.checkpoint()).unwrap();
    let mut restored = Engine::from_session(session::decode(&checkpoint).unwrap()).unwrap();
    restored.set_pixel_runtime(Some(Arc::new(PassthroughInput)));
    for player in [&mut player, &mut restored] {
        player.tick(0.125);
        let snapshot = player.snapshot();
        assert!(
            snapshot.diagnostics.is_empty(),
            "{:?}",
            snapshot.diagnostics
        );
        assert_eq!(
            snapshot.fixtures[1].result.colors.as_ref().unwrap()[0],
            [0., 0., 1., 1.]
        );
        assert_eq!(
            snapshot.fixtures[0].result.colors.as_ref().unwrap(),
            &[[1., 0., 0., 1.], [1., 0., 0., 1.], [0.; 4]]
        );
    }
}
