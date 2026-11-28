use schema_rs::{
    engine::{Command, Engine},
    model::Project,
    scenic, session,
};
use serde_json::json;

fn setup(yaml: &str) -> Engine {
    let mut project = Project::demo();
    project.fixtures.truncate(1);
    project.content.retain(|key, _| key == "fixture-1");
    project.fixtures[0].pixel_positions = vec![[0.; 3]; 8];
    project.content.get_mut("fixture-1").unwrap()[0] = Some(scenic::parse(yaml).unwrap());
    project.output.enabled = false;
    Engine::new(project).unwrap()
}

fn switch(engine: &mut Engine, mode: &str) -> Result<(), String> {
    engine.apply(
        serde_json::from_value(json!({
            "type":"set_wled_effect","fixture":"fixture-1","layer":0,"node":1,"effect":mode
        }))
        .unwrap(),
    )
}

#[test]
fn switching_keeps_authored_profiles_and_active_driver_identity() {
    let mut engine = setup("name: Profile switch\nstack:\n  Create.Color.Pixel.WLED:\n    Effect: Chase\n    Width:\n      Create.Value.Constant: {Value: 0.5}\n    driver ranges:\n      Width: [0.2, 0.6]\n");
    let initial = engine.project().content["fixture-1"][0]
        .as_ref()
        .unwrap()
        .root
        .clone();
    switch(&mut engine, "Blink").unwrap();
    let inactive = engine.project().content["fixture-1"][0].as_ref().unwrap();
    assert_eq!(inactive.root.properties["Effect"], "Blink");
    assert!(!inactive.root.properties.contains_key("Width"));
    assert!(inactive.root.drivers.is_empty());
    let yaml = scenic::encode(inactive).unwrap();
    let mut portable = setup(&yaml);
    let checkpoint = serde_json::to_vec(&engine.checkpoint()).unwrap();
    let mut restored = Engine::from_session(session::decode(&checkpoint).unwrap()).unwrap();
    for engine in [&mut engine, &mut portable, &mut restored] {
        let before = engine.project().clone();
        assert!(switch(engine, "Unimplemented").is_err());
        assert_eq!(&before, engine.project());
        switch(engine, "Chase").unwrap();
        let root = &engine.project().content["fixture-1"][0]
            .as_ref()
            .unwrap()
            .root;
        assert_eq!(root.properties, initial.properties);
        assert_eq!(root.driver_ranges, initial.driver_ranges);
        assert_eq!(
            root.drivers["Width"].properties,
            initial.drivers["Width"].properties
        );
        engine.tick(0.);
        assert!(engine.snapshot().diagnostics.is_empty());
    }
    engine.apply(Command::Undo).unwrap();
    assert_eq!(
        engine.project().content["fixture-1"][0]
            .as_ref()
            .unwrap()
            .root
            .properties["Effect"],
        "Blink"
    );
}

#[test]
fn native_blink_and_rainbow_generate_distinct_pixels_without_companion() {
    let mut engine = setup("name: Native Blink\nstack:\n  Create.Color.Pixel.WLED:\n    Effect: Blink\n    Speed: 1.0\n    Intensity: 0.5\n    Color: '#ff0000'\n    Background: '#0000ff'\n");
    engine.tick(0.);
    assert_eq!(&engine.snapshot().universes[&0][..3], &[255, 0, 0]);
    engine.tick(0.125);
    assert_eq!(&engine.snapshot().universes[&0][..3], &[0, 0, 255]);
    switch(&mut engine, "Rainbow").unwrap();
    engine.tick(0.);
    let frame = engine.snapshot();
    assert_ne!(&frame.universes[&0][..3], &frame.universes[&0][12..15]);
    assert!(frame.diagnostics.is_empty());
}

#[test]
fn fire_diffusion_is_repeatable_across_tick_sizes_and_checkpoint_restore() {
    let yaml = "name: Native fire\nstack:\n  Create.Color.Pixel.WLED: {Effect: Fire, Seed: 724, Speed: 0.5, Intensity: 1.0}\n";
    let mut coarse = setup(yaml);
    let mut fine = setup(yaml);
    coarse.tick(0.);
    fine.tick(0.);
    for _ in 0..4 {
        coarse.tick(0.25);
    }
    for _ in 0..16 {
        fine.tick(0.0625);
    }
    let initial = coarse.snapshot();
    assert_eq!(initial.universes, fine.snapshot().universes);
    assert!(initial.universes[&0][..24].iter().any(|&byte| byte > 0));
    coarse.apply(Command::Pause { paused: true }).unwrap();
    coarse.tick(0.25);
    assert_eq!(initial.universes, coarse.snapshot().universes);
    let bytes = serde_json::to_vec(&coarse.checkpoint()).unwrap();
    let mut resumed = Engine::from_session(session::decode(&bytes).unwrap()).unwrap();
    fine.tick(0.25);
    resumed.apply(Command::Pause { paused: false }).unwrap();
    resumed.tick(0.25);
    assert_eq!(fine.snapshot().universes, resumed.snapshot().universes);
}

#[test]
fn listed_modes_and_native_examples_render_at_their_declared_shapes() {
    let rows: Vec<_> = scenic::catalog()
        .iter()
        .filter(|block| block.key.starts_with("Create.Color.Pixel.WLED"))
        .collect();
    assert_eq!(rows.len(), 1);
    let modes = rows[0].info["wled_modes"].as_array().unwrap();
    let official = include_str!("../docs/wled-16-coverage.md");
    let ledger: std::collections::BTreeMap<_, _> = official
        .lines()
        .filter_map(|line| {
            let mut columns = line.strip_prefix("| ")?.split(" | ");
            let id = columns.next()?.parse::<u8>().ok()?;
            Some((id, columns.nth(2)?))
        })
        .collect();
    assert_eq!(ledger.len(), 216);
    assert_eq!(
        modes.len(),
        ledger.values().filter(|&&value| value != "Open").count()
    );
    let mut ids = std::collections::BTreeSet::new();
    for mode in modes {
        let id = mode["upstream_id"].as_u64().unwrap() as u8;
        let name = mode["name"].as_str().unwrap();
        assert!(ids.insert(id));
        assert!(ledger[&id].starts_with(&format!("`{name}`.")));
        let mut engine = setup(&format!(
            "name: Native mode\nstack:\n  Create.Color.Pixel.WLED: {{Effect: {}}}\n",
            mode["name"].as_str().unwrap()
        ));
        engine.tick(0.);
        engine.tick(0.25);
        let frame = engine.snapshot();
        assert!(frame.diagnostics.is_empty(), "{:?}", frame.diagnostics);
        assert_eq!(frame.fixtures[0].result.colors.as_ref().unwrap().len(), 8);
    }
    for (scene, count) in [
        (include_str!("../examples/wled/native-fire.scnq.yaml"), 8),
        (include_str!("../examples/wled/native-copy.scnq.yaml"), 8),
        (include_str!("../examples/wled/native-panel.scnq.yaml"), 153),
        (
            include_str!("../examples/wled/native-layer-blend.scnq.yaml"),
            8,
        ),
    ] {
        let engine = setup(scene);
        let mut project = engine.project().clone();
        project.fixtures[0].pixel_positions.resize(count, [0.; 3]);
        let mut engine = Engine::new(project).unwrap();
        engine.tick(0.);
        engine.tick(0.25);
        assert!(engine.snapshot().diagnostics.is_empty());
        assert_eq!(
            engine.snapshot().fixtures[0]
                .result
                .colors
                .as_ref()
                .unwrap()
                .len(),
            count
        );
    }
}

#[test]
fn native_plasma_uses_row_major_matrix_coordinates() {
    let yaml = "name: Native Panel\nstack:\n  Create.Color.Pixel.WLED: {Effect: Plasma Rotozoom, Columns: 4, Speed: 0.0}\n";
    let mut engine = setup(yaml);
    engine.tick(0.);
    let frame = engine.snapshot();
    assert!(frame.diagnostics.is_empty(), "{:?}", frame.diagnostics);
    let pixels = frame.fixtures[0].result.colors.as_ref().unwrap();
    assert_eq!(pixels.len(), 8);
    assert_ne!(pixels[0], pixels[4]);
    assert_ne!(pixels[0], pixels[1]);
    let invalid = yaml.replace("Columns: 4", "Columns: 3");
    let mut engine = setup(&invalid);
    engine.tick(0.);
    let snapshot = engine.snapshot();
    assert!(snapshot
        .diagnostics
        .iter()
        .any(|message| message.contains("matrix")));
    assert!(snapshot.universes[&0].iter().all(|&byte| byte == 0));
}

#[test]
fn native_gravimeter_reads_audio_and_retains_a_falling_peak() {
    use schema_rs::inputs::{Audio, Event};
    let mut engine = setup("name: Native Meter\nstack:\n  Create.Color.Pixel.WLED: {Effect: Gravimeter, Audio slot: 1, Gravity: 0.5}\n");
    engine.tick(0.);
    assert!(engine.snapshot().universes[&0]
        .iter()
        .all(|&byte| byte == 0));
    let input = |level| Command::Input {
        event: Event::Audio {
            slot: 1,
            audio: Audio {
                level,
                ..Audio::default()
            },
        },
    };
    engine.apply(input(0.9)).unwrap();
    engine.tick(0.02);
    assert!(engine.snapshot().universes[&0][..18]
        .iter()
        .any(|&byte| byte > 0));
    engine.apply(input(0.)).unwrap();
    engine.tick(0.02);
    let snapshot = engine.snapshot();
    assert!(snapshot.universes[&0][..15].iter().all(|&byte| byte == 0));
    assert!(snapshot.universes[&0][15..24].iter().any(|&byte| byte > 0));
    for _ in 0..8 {
        engine.tick(0.25);
    }
    assert!(engine.snapshot().universes[&0]
        .iter()
        .all(|&byte| byte == 0));
}

#[test]
fn copy_segment_transposes_current_frame_child_pixels() {
    let mut player = setup("name: Copy\nstack:\n  Create.Color.Pixel.WLED:\n    Effect: Copy Segment\n    Columns: 4\n    Source Columns: 2\n    Transpose: true\n    in:\n      - Script.Pixel: {Code: '[(pixel+1)/16,0,0]'}\n");
    player.tick(0.);
    let snapshot = player.snapshot();
    assert!(
        snapshot.diagnostics.is_empty(),
        "{:?}",
        snapshot.diagnostics
    );
    let colors = snapshot.fixtures[0].result.colors.as_ref().unwrap();
    let red: Vec<_> = colors.iter().map(|pixel| pixel[0]).collect();
    assert_eq!(red, [1., 3., 5., 7., 2., 4., 6., 8.].map(|v| v / 16.));
}

#[test]
fn image_plays_bundle_gif_at_engine_time_after_checkpoint_restore() {
    let original =
        setup("name: Image\nstack:\n  Create.Color.Pixel.WLED: {Effect: Image, Image: demo.gif}\n");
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
    player.tick(0.);
    assert_eq!(&player.snapshot().universes[&0][..3], &[255, 0, 0]);
    player.tick(0.125);
    assert_eq!(&player.snapshot().universes[&0][..3], &[0, 0, 255]);
    let checkpoint = serde_json::to_vec(&player.checkpoint()).unwrap();
    let mut restored = Engine::from_session(session::decode(&checkpoint).unwrap()).unwrap();
    restored.tick(0.);
    assert_eq!(restored.snapshot().universes, player.snapshot().universes);
    for player in [&mut player, &mut restored] {
        player.tick(0.125);
        assert_eq!(&player.snapshot().universes[&0][..3], &[255, 0, 0]);
    }
}

#[test]
fn copy_segment_reads_the_previous_published_fixture_after_resume() {
    let copy = scenic::parse("name: Publish copy\nstack:\n  Create.Color.Pixel.WLED: {Effect: Copy Segment, Source fixture: fixture-2, Source layer: 1}\n").unwrap();
    let source = scenic::parse("name: Source fixture\nstack:\n  Create.Color.Pixel.WLED: {Effect: Blink, Speed: 1.0, Intensity: 0.5, Color: '#ff0000', Background: '#0000ff'}\n").unwrap();
    let mut project = Project::demo();
    project.fixtures.truncate(2);
    project
        .content
        .retain(|key, _| key == "fixture-1" || key == "fixture-2");
    for (fixture, count) in project.fixtures.iter_mut().zip([2, 1]) {
        fixture.pixel_positions = vec![[0.; 3]; count];
    }
    project.fixtures[1].address = 7;
    project.content.get_mut("fixture-1").unwrap()[0] = Some(copy);
    project.content.get_mut("fixture-2").unwrap()[0] = Some(source);
    project.output.enabled = false;
    let mut engine = Engine::new(project).unwrap();
    let colors = |engine: &Engine| engine.snapshot().fixtures[0].result.colors.clone().unwrap();
    engine.tick(0.);
    assert_eq!(colors(&engine), vec![[0.; 4]; 2]);
    let bytes = serde_json::to_vec(&engine.checkpoint()).unwrap();
    let mut restored = Engine::from_session(session::decode(&bytes).unwrap()).unwrap();
    for engine in [&mut engine, &mut restored] {
        engine.tick(0.125);
        assert!(
            engine.snapshot().diagnostics.is_empty(),
            "{:?}",
            engine.snapshot().diagnostics
        );
        assert_eq!(colors(engine), vec![[1., 0., 0., 1.], [0.; 4]]);
        engine.tick(0.);
        assert_eq!(colors(engine), vec![[0., 0., 1., 1.], [0.; 4]]);
    }
}

#[test]
fn image_reports_unavailable_or_invalid_bundle_data_without_emitting_light() {
    let mut player = setup("name: GIF validation\nstack:\n  Create.Color.Pixel.WLED: {Effect: Image, Image: bad.gif}\n");
    player.tick(0.);
    assert!(player
        .snapshot()
        .diagnostics
        .iter()
        .any(|message| message.contains("cannot find project resource bad.gif")));
    let mut bundle = schema_rs::bundle::Bundle::from_session(&player.checkpoint());
    bundle.resources.insert("bad.gif".into(), vec![0; 24]);
    let mut player = Engine::from_session(bundle.prepare(player.checkpoint()).unwrap()).unwrap();
    player.tick(0.);
    let snapshot = player.snapshot();
    assert!(snapshot
        .diagnostics
        .iter()
        .any(|message| message.contains("WLED GIF")));
    assert_eq!(
        snapshot.fixtures[0].result.colors.as_ref().unwrap(),
        &vec![[0.; 4]; 8]
    );
}

#[test]
fn moving_point_falloff_masks_each_wled_pixel_at_its_position() {
    let mask = include_str!("../examples/wled/moving-point-mask.scnq.yaml");
    let emitter = include_str!("../examples/wled/moving-point-emitter.scnq.yaml");
    let mut project = Project::demo();
    project.fixtures.truncate(2);
    project.fixtures.swap(0, 1);
    project
        .content
        .retain(|key, _| key == "fixture-1" || key == "fixture-2");
    project.fixtures[0].address = 1;
    project.fixtures[1].address = 4;
    project.fixtures[1].position = [0.; 3];
    project.fixtures[1].rotation = [0.; 3];
    project.fixtures[1].pixel_positions = [-2., -1., 0., 1., 2.].map(|x| [x, 0., 0.]).to_vec();
    project.content.get_mut("fixture-2").unwrap()[0] = Some(scenic::parse(emitter).unwrap());
    project.content.get_mut("fixture-1").unwrap()[0] = Some(scenic::parse(mask).unwrap());
    project.output.enabled = false;
    let mut scene = Engine::new(project).unwrap();
    for (dt, expected) in [
        (0., [0., 1., 0., 0., 0.]),
        (0.25, [0., 0., 1., 0., 0.]),
        (0.25, [0., 0., 0., 1., 0.]),
    ] {
        scene.tick(dt);
        let frame = scene.snapshot();
        assert!(frame.diagnostics.is_empty(), "{:?}", frame.diagnostics);
        let colors = frame.fixtures[1].result.colors.as_ref().unwrap();
        assert_eq!(colors, &expected.map(|level| [0., level, level, 1.]));
    }
}
