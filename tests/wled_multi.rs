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
    assert_eq!(modes.len(), 16);
    for mode in modes {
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
