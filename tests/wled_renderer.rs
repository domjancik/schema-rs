#![cfg(feature = "wled-renderer")]

use schema_rs::{engine::Engine, model::Project, scenic, session};

fn install() -> bool {
    static INSTALLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *INSTALLED.get_or_init(|| {
        let Some(path) = std::env::var_os("SCHEMA_WLED_RENDERER_WASM") else {
            return false;
        };
        schema_rs::install_wled_renderer(&std::fs::read(path).unwrap()).unwrap();
        true
    })
}

fn engine(yaml: &str, count: usize) -> Engine {
    let stack = scenic::parse(yaml).unwrap();
    let mut project = Project::demo();
    project.fixtures.truncate(1);
    project.content.retain(|key, _| key == "fixture-1");
    project.fixtures[0].pixel_positions = vec![[0.; 3]; count];
    project.content.get_mut("fixture-1").unwrap()[0] = Some(stack);
    project.output.enabled = false;
    Engine::new(project).unwrap()
}

#[test]
fn firmware_solid_composes_as_an_ordinary_pixel_bank() {
    if !install() {
        return;
    }
    let mut engine = engine(
        "name: WLED solid\nstack:\n  Modify.Color.Dim:\n    Value: 0.5\n    in:\n      - Create.Color.Pixel.WLED16.0: {Color: '#ff8000'}\n",
        7,
    );
    engine.tick(0.);
    let frame = engine.snapshot();
    assert!(frame.diagnostics.is_empty(), "{:?}", frame.diagnostics);
    assert_eq!(&frame.universes[&0][..6], &[128, 64, 0, 128, 64, 0]);
}

#[test]
fn firmware_fire_checkpoint_replays_pixels_exactly() {
    if !install() {
        return;
    }
    let yaml =
        "name: WLED Fire\nstack:\n  Create.Color.Pixel.WLED16.66: {Palette: 35, Seed: 149}\n";
    let mut engine = engine(yaml, 31);
    for _ in 0..8 {
        engine.tick(0.125);
    }
    let data = serde_json::to_vec(&engine.checkpoint()).unwrap();
    let mut restored = Engine::from_session(session::decode(&data).unwrap()).unwrap();
    for _ in 0..5 {
        engine.tick(0.125);
        restored.tick(0.125);
        let a = engine.snapshot();
        let b = restored.snapshot();
        assert!(a.diagnostics.is_empty(), "{:?}", a.diagnostics);
        assert_eq!(a.universes, b.universes);
        assert!(a.universes[&0].iter().any(|&x| x != 0));
    }
}

#[test]
fn every_registered_firmware_effect_renders_on_its_supported_geometry() {
    if !install() {
        return;
    }
    let effects: Vec<_> = scenic::catalog()
        .iter()
        .filter(|effect| {
            effect.key.starts_with("Create.Color.Pixel.WLED16.")
                && effect.info.get("wled_adapter").is_none()
        })
        .collect();
    assert_eq!(effects.len(), 214);
    assert!(!effects
        .iter()
        .any(|effect| effect.key.ends_with(".53") || effect.key.ends_with(".77")));
    let mut problems = Vec::new();
    for effect in effects {
        let shape = effect.info["wled_shape"].as_u64().unwrap();
        for (mask, count, props) in [(1, 31, "{}"), (2, 153, "{Columns: 17}")] {
            if shape & mask == 0 {
                continue;
            }
            let mut rendered = engine(
                &format!("name: Firmware smoke\nstack:\n  {}: {props}\n", effect.key),
                count,
            );
            for _ in 0..3 {
                rendered.tick(0.046);
                let frame = rendered.snapshot();
                if !frame.diagnostics.is_empty()
                    || frame.fixtures[0].result.colors.as_ref().map(Vec::len) != Some(count)
                {
                    problems.push(format!("{} on {mask}: {:?}", effect.key, frame.diagnostics));
                    break;
                }
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn firmware_audio_slot_changes_real_effect_output() {
    use schema_rs::{
        engine::Command,
        inputs::{Audio, Event},
    };
    if !install() {
        return;
    }
    let yaml = "name: WLED Audio\nstack:\n  Create.Color.Pixel.WLED16.132: {Audio slot: 0}\n";
    let mut loud = engine(yaml, 31);
    let mut silence = engine(yaml, 31);
    for (engine, level) in [(&mut loud, 0.8), (&mut silence, 0.)] {
        engine
            .apply(Command::Input {
                event: Event::Audio {
                    slot: 0,
                    audio: Audio {
                        level,
                        peak: level,
                        ..Audio::default()
                    },
                },
            })
            .unwrap();
    }
    let mut changed = false;
    for _ in 0..6 {
        for engine in [&mut loud, &mut silence] {
            engine.tick(0.046);
            let frame = engine.snapshot();
            assert!(frame.diagnostics.is_empty(), "{:?}", frame.diagnostics);
        }
        changed |= loud.snapshot().universes != silence.snapshot().universes;
    }
    assert!(changed);
}

#[test]
fn firmware_blink_matches_pinned_23ms_reference_masks() {
    if !install() {
        return;
    }
    let speed = 254. / 255.;
    let yaml = format!(
        "name: WLED Blink\nstack:\n  Create.Color.Pixel.WLED16.1:\n    Speed: {speed}\n    Intensity: 0.0\n    Color: '#ff0000'\n    Background: '#0000ff'\n"
    );
    let mut engine = engine(&yaml, 4);
    for (dt, expected) in [
        (0., [255, 0, 0]),
        (0.023, [255, 0, 0]),
        (0.023, [0, 0, 255]),
        (0.023, [255, 0, 0]),
    ] {
        engine.tick(dt);
        let frame = engine.snapshot();
        assert!(frame.diagnostics.is_empty(), "{:?}", frame.diagnostics);
        assert!(frame.universes[&0][..12]
            .chunks(3)
            .all(|pixel| pixel == expected));
    }
}

#[test]
fn copy_segment_uses_current_color_inputs_and_transposes_a_matrix() {
    if !install() {
        return;
    }
    let yaml = "name: WLED copy\nstack:\n  Create.Color.Pixel.WLED16.77:\n    Columns: 3\n    Source Columns: 2\n    Option 1: true\n    in:\n      - Script.Pixel: {Code: '[(pixel+1)/32,0,0]'}\n";
    let mut engine = engine(yaml, 6);
    engine.tick(0.);
    let frame = engine.snapshot();
    assert!(frame.diagnostics.is_empty(), "{:?}", frame.diagnostics);
    let red: Vec<_> = frame.universes[&0][..18]
        .iter()
        .step_by(3)
        .copied()
        .collect();
    assert_eq!(red, [8, 24, 40, 16, 32, 48]);
}

#[test]
fn image_plays_project_gif_at_engine_time_after_session_restore() {
    use std::borrow::Cow;

    if !install() {
        return;
    }
    let scene = "name: WLED Image\nstack:\n  Create.Color.Pixel.WLED16.53: {Image: demo.gif}\n";
    let original = engine(scene, 2);
    let mut bundle = schema_rs::bundle::Bundle::from_session(&original.checkpoint());
    let mut bytes = Vec::new();
    {
        let mut encoder = gif::Encoder::new(&mut bytes, 2, 1, &[255, 0, 0, 0, 0, 255]).unwrap();
        for pixels in [[0, 1], [1, 0]] {
            encoder
                .write_frame(&gif::Frame {
                    width: 2,
                    height: 1,
                    delay: 10,
                    buffer: Cow::Borrowed(&pixels),
                    ..Default::default()
                })
                .unwrap();
        }
    }
    bundle.resources.insert("demo.gif".into(), bytes);
    let mut player = Engine::from_session(bundle.prepare(original.checkpoint()).unwrap()).unwrap();
    player.tick(0.);
    assert_eq!(
        &player.snapshot().universes[&0][..6],
        &[255, 0, 0, 0, 0, 255]
    );
    player.tick(0.125);
    assert_eq!(
        &player.snapshot().universes[&0][..6],
        &[0, 0, 255, 255, 0, 0]
    );
    let checkpoint = serde_json::to_vec(&player.checkpoint()).unwrap();
    let mut restored = Engine::from_session(session::decode(&checkpoint).unwrap()).unwrap();
    restored.tick(0.);
    assert_eq!(restored.snapshot().universes, player.snapshot().universes);
    for runtime in [&mut player, &mut restored] {
        runtime.tick(0.125);
        assert_eq!(
            &runtime.snapshot().universes[&0][..6],
            &[255, 0, 0, 0, 0, 255]
        );
    }
}
