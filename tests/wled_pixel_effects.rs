use schema_rs::{
    engine::{Command, Engine},
    model::{Project, Snapshot, Stack},
    scenic, session,
};
use serde_json::json;

const RED: [f64; 4] = [1., 0., 0., 1.];
const BLUE: [f64; 4] = [0., 0., 1., 1.];
const BLACK: [f64; 4] = [0., 0., 0., 1.];

fn stack(body: &str) -> Stack {
    scenic::parse(&format!("name: WLED regression\nstack:\n{body}")).unwrap()
}

fn project(lengths: &[usize]) -> Project {
    let mut project = Project::demo();
    project.fixtures.truncate(lengths.len());
    project.content.clear();
    project.output.enabled = false;
    let mut address = 0;
    for (fixture, &count) in project.fixtures.iter_mut().zip(lengths) {
        fixture.universe = (address / 512) as u16;
        fixture.address = (address % 512 + 1) as u16;
        fixture.pixel_positions = vec![fixture.position; count];
        project.content.insert(fixture.id.clone(), vec![None; 3]);
        address += (count * 3).div_ceil(512) * 512;
    }
    project
}

fn install(engine: &mut Engine, stack: &Stack) {
    let commands = engine
        .project()
        .fixtures
        .iter()
        .map(|fixture| Command::ReplaceLayer {
            fixture: fixture.id.clone(),
            layer: 0,
            stack: Some(stack.clone()),
        })
        .collect();
    engine.apply(Command::Batch { commands }).unwrap();
    engine.tick(0.);
}

fn colors(frame: &Snapshot, index: usize) -> &[[f64; 4]] {
    assert!(frame.diagnostics.is_empty(), "{:?}", frame.diagnostics);
    frame.fixtures[index].result.colors.as_deref().unwrap()
}

#[test]
fn chase_renders_on_single_and_unequal_strips_with_palette_and_modifier() {
    let scene = stack(
        "  Modify.Color.Dim:\n    Value: 0.5\n    in:\n      - Create.Color.Pixel.WLED:\n          Effect: Chase\n          Palette: 2\n          Speed: 1.0\n          Width: 0.5\n          in:\n            - Create.Color.Color:\n                Color: '#ff0000'\n            - Create.Color.Color:\n                Color: '#0000ff'\n",
    );
    let exported = scenic::encode(&scene).unwrap();
    assert_eq!(
        scenic::encode(&scenic::parse(&exported).unwrap()).unwrap(),
        exported
    );
    let mut project = project(&[1, 4, 8]);
    project.fixtures[2].pixel_reverse = true;
    let mut engine = Engine::new(project).unwrap();
    install(&mut engine, &scene);
    let frame = engine.snapshot();
    assert_eq!(colors(&frame, 0), &[[0.5, 0., 0., 1.]]);
    assert_eq!(
        colors(&frame, 1),
        &[[0.5, 0., 0., 1.], BLACK, BLACK, [0., 0., 0.5, 1.],]
    );
    let reversed = colors(&frame, 2);
    assert_eq!(reversed[7], [0.5, 0., 0., 1.]);
    assert_eq!(reversed[3], BLACK);
    assert!(!engine.project().output.enabled);
}

#[test]
fn wipe_fills_and_clears_in_order_and_speed_edits_keep_phase() {
    let scene = stack("  Create.Color.Pixel.WLED:\n    Effect: Wipe\n    Speed: 1.0\n    Color: '#ff0000'\n    Background: '#0000ff'\n");
    let mut engine = Engine::new(project(&[4])).unwrap();
    install(&mut engine, &scene);
    assert_eq!(colors(&engine.snapshot(), 0), &[BLUE; 4]);
    engine.tick(0.0625);
    assert_eq!(colors(&engine.snapshot(), 0), &[RED, RED, BLUE, BLUE]);
    engine.tick(0.0625);
    assert_eq!(colors(&engine.snapshot(), 0), &[RED; 4]);
    engine.tick(0.0625);
    let before = engine.snapshot();
    assert_eq!(colors(&before, 0), &[BLUE, BLUE, RED, RED]);
    engine
        .apply(Command::SetProperty {
            fixture: "fixture-1".into(),
            layer: 0,
            node: scene.root.id,
            key: "Speed".into(),
            value: json!(0.0),
        })
        .unwrap();
    engine.tick(0.);
    assert_eq!(colors(&engine.snapshot(), 0), colors(&before, 0));
    engine.tick(0.25);
    assert_eq!(colors(&engine.snapshot(), 0), colors(&before, 0));
}

#[test]
fn twinkle_replays_by_clock_and_survives_pause_and_serialized_history() {
    let scene = stack(
        "  Create.Color.Pixel.WLED:\n    Effect: Twinkle\n    Seed: 184\n    Speed: 0.5\n    Intensity: 0.75\n",
    );
    let mut engine = Engine::new(project(&[13, 13])).unwrap();
    let mut direct = Engine::new(project(&[13, 13])).unwrap();
    install(&mut engine, &scene);
    install(&mut direct, &scene);
    engine.tick(0.25);
    for _ in 0..4 {
        direct.tick(0.0625);
    }
    let frame = engine.snapshot();
    assert_eq!(frame.universes, direct.snapshot().universes);
    assert_ne!(colors(&frame, 0), colors(&frame, 1));
    engine.apply(Command::Pause { paused: true }).unwrap();
    engine.tick(0.25);
    assert_eq!(engine.snapshot().universes, frame.universes);
    let checkpoint = serde_json::to_vec(&engine.checkpoint()).unwrap();
    let saved = session::decode(&checkpoint).unwrap();
    assert!(!saved.undo.is_empty());
    let mut restored = Engine::from_session(saved).unwrap();
    restored.tick(0.25);
    assert_eq!(restored.snapshot().universes, frame.universes);
    for runtime in [&mut engine, &mut restored] {
        runtime.apply(Command::Pause { paused: false }).unwrap();
        runtime.tick(0.125);
    }
    assert_eq!(engine.snapshot().universes, restored.snapshot().universes);
    assert_ne!(engine.snapshot().universes, frame.universes);
    restored.apply(Command::Undo).unwrap();
    restored.apply(Command::Redo).unwrap();
    assert_eq!(engine.project(), restored.project());
}

#[test]
fn invalid_settings_are_atomic_and_output_uses_normal_dimming_and_spillover() {
    let scene = stack("  Create.Color.Pixel.WLED:\n    Effect: Breath\n    Intensity: 0.0\n");
    let mut project = project(&[512]);
    project.fixtures[0].dimmer = 0.5;
    project.dimming.master = 0.5;
    let mut engine = Engine::new(project).unwrap();
    install(&mut engine, &scene);
    let revision = engine.revision();
    for (key, value) in [
        ("Palette", json!(3)),
        ("Speed", json!(1.1)),
        ("Intensity", json!(-0.1)),
        ("Background", json!("blue")),
    ] {
        assert!(
            engine
                .apply(Command::SetProperty {
                    fixture: "fixture-1".into(),
                    layer: 0,
                    node: scene.root.id,
                    key: key.into(),
                    value,
                })
                .is_err(),
            "accepted {key}"
        );
        assert_eq!(engine.revision(), revision);
    }
    let frame = engine.snapshot();
    assert_eq!(colors(&frame, 0).len(), 512);
    assert_eq!(&frame.universes[&0][507..512], &[64, 64, 64, 64, 64]);
    assert_eq!(&frame.universes[&1][..3], &[64, 64, 64]);
    assert_eq!(&frame.universes[&2][..3], &[64, 64, 64]);
    engine.apply(Command::Blackout { enabled: true }).unwrap();
    engine.tick(0.);
    assert!(engine
        .snapshot()
        .universes
        .values()
        .flatten()
        .all(|&v| v == 0));
}

#[test]
fn running_wave_uses_saved_driver_ranges() {
    let scene = stack(
        "  Create.Color.Pixel.WLED:\n    Effect: Running\n    Width: 1.0\n    Color: '#ff0000'\n    Speed: 1.0\n    Intensity:\n      Create.Value.Constant:\n        Value: 1.0\n    driver ranges:\n      Intensity: [0.25, 0.5]\n",
    );
    let scene = scenic::parse(&scenic::encode(&scene).unwrap()).unwrap();
    let mut engine = Engine::new(project(&[4])).unwrap();
    install(&mut engine, &scene);
    engine.tick(0.);
    let frame = engine.snapshot();
    assert_eq!(colors(&frame, 0)[0], RED);
    assert_eq!(colors(&frame, 0)[2], [0.5, 0., 0., 1.]);
    engine.tick(0.125);
    let frame = engine.snapshot();
    assert_eq!(colors(&frame, 0)[0], [0.5, 0., 0., 1.]);
    assert_eq!(colors(&frame, 0)[2], RED);
}

#[test]
fn layer_above_blends_wled_sources_after_bundle_roundtrip() {
    let mut project = project(&[7]);
    let layers = project.content.get_mut("fixture-1").unwrap();
    layers[1] = Some(stack(
        "  Create.Color.Pixel.WLED:\n    Effect: Breath\n    Color: '#ff0000'\n    Speed: 0.0\n",
    ));
    layers[0] = Some(stack(
        "  Combine.Color.Mix:\n    in:\n      - Create.Layer.Above: {Layer: 0}\n      - Create.Color.Pixel.WLED: {Effect: Breath, Color: '#0000ff', Speed: 0.0}\n",
    ));
    let original = Engine::new(project).unwrap();
    let portable = schema_rs::bundle::Bundle::from_session(&original.checkpoint());
    let imported: schema_rs::bundle::Bundle =
        serde_json::from_slice(&serde_json::to_vec(&portable).unwrap()).unwrap();
    let blank = Engine::new(Project::demo()).unwrap();
    let mut restored = Engine::from_session(imported.prepare(blank.checkpoint()).unwrap()).unwrap();
    restored.tick(0.);
    let frame = restored.snapshot();
    assert_eq!(
        frame.fixtures[0].result.colors.as_deref(),
        Some(&[[0.5, 0., 0.5, 1.]; 7][..])
    );
    assert!(!restored.project().output.enabled);
}

#[test]
fn documented_scenes_render_at_unequal_strip_lengths() {
    for yaml in [
        include_str!("../examples/wled/amber-blue-chase.scnq.yaml"),
        include_str!("../examples/wled/wave-and-twinkle.scnq.yaml"),
    ] {
        let mut engine = Engine::new(project(&[1, 9, 31])).unwrap();
        install(&mut engine, &scenic::parse(yaml).unwrap());
        engine.tick(0.25);
        let frame = engine.snapshot();
        for (fixture, length) in [1, 9, 31].into_iter().enumerate() {
            let pixels = colors(&frame, fixture);
            assert_eq!(pixels.len(), length);
            assert!(pixels.iter().flatten().all(|v| (0. ..=1.).contains(v)));
        }
    }
}

#[test]
fn color_source_respects_per_destination_510_packing() {
    let scene =
        stack("  Create.Color.Pixel.WLED: {Effect: Breath, Color: '#ff8000', Intensity: 0.0}\n");
    let mut project = project(&[512, 1]);
    project.fixtures[0].output = "strip".into();
    project.fixtures[1].universe = 0;
    project.output.destinations.insert(
        "strip".into(),
        schema_rs::output_patch::Destination {
            target: "127.0.0.1:16454".into(),
            channels_per_universe: 510,
        },
    );
    let mut engine = Engine::new(project).unwrap();
    install(&mut engine, &scene);
    let frame = engine.snapshot();
    assert_eq!(&frame.universes[&0][..6], &[255, 128, 0, 0, 0, 0]);
    let strip = &frame.destination_universes["strip"];
    assert_eq!(&strip[&0][507..], &[255, 128, 0, 0, 0]);
    assert_eq!(&strip[&1][..3], &[255, 128, 0]);
    assert_eq!(&strip[&3][..6], &[255, 128, 0, 255, 128, 0]);
    assert!(!engine.project().output.enabled);
}

#[test]
fn chase_can_feed_a_per_pixel_alpha_mask() {
    let scene = stack(
        "  Modify.Color.Alpha.AsAlpha:\n    in:\n      - Create.Color.Pixel.WLED: {Effect: Chase, Speed: 0.0, Width: 0.5}\n",
    );
    let mut engine = Engine::new(project(&[4])).unwrap();
    install(&mut engine, &scene);
    let frame = engine.snapshot();
    let alpha: Vec<_> = colors(&frame, 0).iter().map(|pixel| pixel[3]).collect();
    assert_eq!(alpha, [1., 0., 0., 1.]);
}
