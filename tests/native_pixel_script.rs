use schema_rs::{
    engine::{Command, Engine},
    model::{Project, Snapshot},
    scenic,
};
use serde_json::json;

fn setup(code: &str, lengths: [usize; 4], color: &str) -> Engine {
    let mut project = Project::demo();
    project.fixtures.truncate(4);
    project
        .content
        .retain(|id, _| project.fixtures.iter().any(|fixture| &fixture.id == id));
    let mut address = 0usize;
    for (fixture, count) in project.fixtures.iter_mut().zip(lengths) {
        fixture.universe = (address / 512) as u16;
        fixture.address = (address % 512 + 1) as u16;
        address += count * 3;
        fixture.pixel_positions = (0..count)
            .map(|pixel| [1000. + pixel as f64, 20., 30.])
            .collect();
        project
            .content
            .insert(fixture.id.clone(), vec![None, None, None]);
    }
    let stack = scenic::parse(&format!(
        "name: Native pixels\nstack:\n  Script.Pixel:\n    Code: {}\n    Color: {}\n",
        serde_json::to_string(code).unwrap(),
        serde_json::to_string(color).unwrap()
    ))
    .unwrap();
    let commands = project
        .fixtures
        .iter()
        .map(|fixture| Command::ReplaceLayer {
            fixture: fixture.id.clone(),
            layer: 0,
            stack: Some(stack.clone()),
        })
        .collect();
    let mut engine = Engine::new(project).unwrap();
    engine.apply(Command::Batch { commands }).unwrap();
    engine
}
fn capture(engine: &mut Engine) -> Vec<Snapshot> {
    (0..161)
        .map(|_| {
            engine.tick(0.05);
            let snapshot = engine.snapshot();
            assert!(
                snapshot.diagnostics.is_empty(),
                "{:?}",
                snapshot.diagnostics
            );
            snapshot
        })
        .collect()
}
fn roundtrip(code: &str, lengths: [usize; 4], color: &str) -> Vec<Snapshot> {
    let mut engine = setup(code, lengths, color);
    assert!(!engine.project().output.enabled);
    assert!(!engine.checkpoint().undo.is_empty());
    let desired = engine.project().clone();
    let stack = desired.content["fixture-1"][0].as_ref().unwrap();
    let yaml = scenic::encode(stack).unwrap();
    assert_eq!(yaml.matches("Script.Pixel:").count(), 1);
    assert!(!yaml.contains("Pixel.Segment"));
    assert_eq!(
        scenic::encode(&scenic::parse(&yaml).unwrap()).unwrap(),
        yaml
    );
    let frames = capture(&mut engine);
    let mut reloaded = setup(code, lengths, color);
    let imported = scenic::parse(&yaml).unwrap();
    let commands = reloaded
        .project()
        .fixtures
        .iter()
        .map(|f| Command::ReplaceLayer {
            fixture: f.id.clone(),
            layer: 0,
            stack: Some(imported.clone()),
        })
        .collect();
    reloaded.apply(Command::Batch { commands }).unwrap();
    let second = capture(&mut reloaded);
    for (a, b) in frames.iter().zip(&second) {
        assert_eq!(a.universes, b.universes);
        for (f, g) in a.fixtures.iter().zip(&b.fixtures) {
            assert_eq!(f.result.colors, g.result.colors);
        }
    }
    engine.apply(Command::Undo).unwrap();
    assert_ne!(engine.project(), &desired);
    engine.apply(Command::Redo).unwrap();
    assert_eq!(engine.project(), &desired);
    frames
}
#[test]
fn per_strip_coordinates_roundtrip_with_output_disabled() {
    let lengths = [1, 7, 13, 37];
    let frames = roundtrip("[u, If(pixel == 1.0, 1.0, 0.0), 0.0]", lengths, "#ffffff");
    for (fixture, count) in frames[0].fixtures.iter().zip(lengths) {
        let colors = fixture.result.colors.as_ref().unwrap();
        assert_eq!(colors.len(), count);
        let bytes = &frames[0].universes[&0];
        let offset = fixture.fixture.address as usize - 1;
        for pixel in 0..count {
            assert!(
                (bytes[offset + pixel * 3] as f64
                    - 255. * pixel as f64 / (count - 1).max(1) as f64)
                    .abs()
                    <= 0.51
            );
            assert_eq!(
                &bytes[offset + pixel * 3 + 1..offset + pixel * 3 + 3],
                &[if pixel == 1 { 255 } else { 0 }, 0]
            );
        }
    }
}
#[test]
fn unequal_strip_two_stage_orange_blue_sweep_matches_reference() {
    let band = "Max(0.0,1.0-4.0*Abs(If(t%8.0<4.0,u,(3.0-x)/6.0)-t%4.0/4.0))";
    let mix = "(0.5-0.5*Cos(1.5707963268*t))";
    let frames = roundtrip(
        &format!("[{band}*(1.0-{mix}),0.647059*{band}*(1.0-{mix}),{band}*{mix}]"),
        [7, 13, 24, 36],
        "#ffffff",
    );
    for frame in frames {
        let t = frame.time;
        if (t - 4.).abs() < 1e-8 || (t - 8.).abs() < 1e-8 {
            continue;
        }
        let blue = 0.5 - 0.5 * (std::f64::consts::FRAC_PI_2 * t).cos();
        for fixture in frame.fixtures {
            let count = fixture.fixture.pixel_positions.len();
            let offset = fixture.fixture.address as usize - 1;
            for pixel in 0..count {
                let position = if t % 8. < 4. {
                    pixel as f64 / (count - 1) as f64
                } else {
                    (3. - fixture.fixture.position[0]) / 6.
                };
                let power = (1. - 4. * (position - t % 4. / 4.).abs()).max(0.);
                let expected = [
                    255. * power * (1. - blue),
                    165. * power * (1. - blue),
                    255. * power * blue,
                ];
                for (channel, target) in expected.into_iter().enumerate() {
                    assert!(
                        (frame.universes[&0][offset + pixel * 3 + channel] as f64 - target).abs()
                            <= 1.1,
                        "t={t}, pixel={pixel}, channel={channel}"
                    );
                }
            }
        }
    }
}
#[test]
fn invalid_and_budgeted_results_black_the_whole_fixture_and_leave_neighbors_running() {
    for code in [
        "[u,1.0]",
        "[u,false,1.0]",
        "while true {}",
        "Sqrt(-1.0)",
        "true",
        "if pixel==2.0 {[1.0,0.0]} else {[1.0,0.0,0.0]}",
    ] {
        let mut engine = setup("[0.0,1.0,0.0]", [7, 13, 24, 36], "#ffffff");
        engine
            .apply(Command::SetProperty {
                fixture: "fixture-1".into(),
                layer: 0,
                node: 1,
                key: "Code".into(),
                value: json!(code),
            })
            .unwrap();
        engine.tick(0.05);
        let frame = engine.snapshot();
        assert!(!engine.project().output.enabled);
        assert!(
            frame
                .diagnostics
                .iter()
                .any(|message| message.contains("pixel script failed")),
            "{code}"
        );
        assert!(frame.fixtures[0].result.colors.is_none());
        assert!(frame.universes[&0][..21].iter().all(|value| *value == 0));
        assert_eq!(&frame.universes[&0][21..24], &[0, 255, 0]);
    }
}
#[test]
fn source_context_scalar_color_and_session_restore_are_stable() {
    let mut engine = setup(
        "[(index+1.0)/count,If(input==0.0 && t==s,1.0,0.0),u]",
        [1, 7, 13, 37],
        "#ff8000",
    );
    engine.tick(0.1);
    for (index, fixture) in engine.snapshot().fixtures.iter().enumerate() {
        let color = fixture.result.colors.as_ref().unwrap()[0];
        assert_eq!(color[0], (index + 1) as f64 / 4.);
        assert_eq!(color[1], 1.);
        assert_eq!(color[2], 0.);
    }
    let checkpoint = serde_json::to_vec(&engine.checkpoint()).unwrap();
    let mut restored =
        Engine::from_session(schema_rs::session::decode(&checkpoint).unwrap()).unwrap();
    engine.tick(0.05);
    restored.tick(0.05);
    assert_eq!(engine.snapshot().universes, restored.snapshot().universes);
    let mut engine = setup("2", [1, 7, 13, 37], "#ff8000");
    engine.tick(0.);
    assert_eq!(
        engine.snapshot().fixtures[0]
            .result
            .colors
            .as_ref()
            .unwrap()[0],
        [1., 128. / 255., 0., 1.]
    );
    let mut engine = setup(
        "[(x+3.0)/6.0,(y+3.0)/6.0,(z+3.0)/6.0]",
        [1, 7, 13, 37],
        "#ffffff",
    );
    engine.tick(0.);
    assert_eq!(
        engine.snapshot().fixtures[0]
            .result
            .colors
            .as_ref()
            .unwrap()[0],
        [0., 0.5, 0.25, 1.]
    );
}
#[test]
fn malformed_script_edits_are_atomic_and_do_not_change_history() {
    let mut engine = setup("u", [1, 7, 13, 37], "#ffffff");
    let before = engine.project().clone();
    let revision = engine.revision();
    let error = engine
        .apply(Command::SetProperty {
            fixture: "fixture-1".into(),
            layer: 0,
            node: 1,
            key: "Code".into(),
            value: json!("let ="),
        })
        .unwrap_err();
    assert!(error.contains("Script compile"));
    assert_eq!(engine.project(), &before);
    assert_eq!(engine.revision(), revision);
    engine.tick(0.05);
    assert!(engine.snapshot().diagnostics.is_empty());
}

#[test]
fn full_length_strip_uses_standard_dimming_spillover_and_blackout() {
    let source = setup("u", [512, 1, 1, 1], "#ffffff");
    let mut project = source.project().clone();
    project.fixtures[0].dimmer = 0.5;
    project.dimming.master = 0.5;
    let mut engine = Engine::new(project).unwrap();
    engine.tick(0.);
    let frame = engine.snapshot();
    assert!(frame.diagnostics.is_empty());
    let colors = frame.fixtures[0].result.colors.as_ref().unwrap();
    assert_eq!(colors.len(), 512);
    assert_eq!(colors[0], [0., 0., 0., 1.]);
    assert_eq!(colors[511], [1., 1., 1., 1.]);
    let bytes: Vec<_> = (0..3)
        .flat_map(|universe| frame.universes[&universe].iter().copied())
        .collect();
    for pixel in 0..512 {
        let expected = (255. * 0.25 * pixel as f64 / 511.).round() as u8;
        assert_eq!(&bytes[pixel * 3..pixel * 3 + 3], &[expected; 3]);
    }
    engine.apply(Command::Blackout { enabled: true }).unwrap();
    engine.tick(0.);
    assert!(engine
        .snapshot()
        .universes
        .values()
        .flatten()
        .all(|value| *value == 0));
}
