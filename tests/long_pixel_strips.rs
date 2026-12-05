use schema_rs::{
    engine::{Command, Engine},
    model::Project,
    runtime::EngineSession,
    scenic,
};

fn project(program: &str) -> Project {
    let mut p = Project::demo();
    p.fixtures.truncate(1);
    p.content.retain(|id, _| id == "fixture-1");
    p.fixtures[0].address = 1;
    p.fixtures[0].universe = 0;
    p.fixtures[0].pixel_positions = (0..1120).map(|i| [i as f64 / 1120., 0., 0.]).collect();
    p.output.channels_per_universe = 510;
    p.output.enabled = false;
    p.content.get_mut("fixture-1").unwrap()[0] = Some(scenic::parse(program).unwrap());
    p
}
#[test]
fn single_1120_pixel_rgb_fixture_spills_without_truncation_and_restores_history() {
    let p = project("name: Color\nstack:\n  Create.Color.Color: {Color: '#72dec2'}");
    let mut s = EngineSession::new(p).unwrap();
    s.command(
        Command::SetDimmer {
            fixture: "fixture-1".into(),
            value: 0.5,
        },
        None,
    )
    .unwrap();
    s.advance(0.).unwrap();
    let bytes = s.encode_session().unwrap();
    let mut restored = EngineSession::decode_session(&bytes).unwrap();
    restored.command(Command::Undo, None).unwrap();
    let published = restored.advance(0.).unwrap();
    let snapshot = published.snapshot;
    assert!(
        snapshot.diagnostics.is_empty(),
        "{:?}",
        snapshot.diagnostics
    );
    assert_eq!(
        snapshot.fixtures[0].result.colors.as_ref().unwrap().len(),
        1120
    );
    assert_eq!(snapshot.universes.len(), 7);
    for i in 0..1120 {
        let slot = i * 3;
        assert_eq!(
            &snapshot.universes[&((slot / 510) as u16)][slot % 510..slot % 510 + 3],
            &[114, 222, 194]
        );
    }
    for universe in snapshot.universes.values() {
        assert_eq!(&universe[510..], &[0, 0]);
    }
    assert!(!published.project.output.enabled);
}
#[test]
fn long_maps_survive_native_pixel_operations_and_restore() {
    for behavior in [
        "Create.Color.Pixel.Rainbow: {}",
        "Script.Pixel: {Code: u}",
        "Modify.SampleAndHold:\n    Sample: true\n    in:\n      - Create.Color.Color: {Color: '#ff0000'}",
        "Modify.Color.Blur:\n    in:\n      - Create.Color.Color: {Color: '#ff0000'}",
    ] {
        let mut s =
            EngineSession::new(project(&format!("name: Pixels\nstack:\n  {behavior}"))).unwrap();
        let snapshot = s.advance(1. / 30.).unwrap().snapshot;
        assert!(
            snapshot.diagnostics.is_empty(),
            "{:?}",
            snapshot.diagnostics
        );
        assert_eq!(
            snapshot.fixtures[0].result.colors.as_ref().unwrap().len(),
            1120,
            "{behavior}"
        );
        // Validate any per-pixel persistent native state by reopening the engine session.
        let mut restored = EngineSession::decode_session(&s.encode_session().unwrap()).unwrap();
        assert_eq!(
            restored.advance(0.).unwrap().snapshot.fixtures[0]
                .result
                .colors,
            snapshot.fixtures[0].result.colors
        );
    }
}

#[test]
fn setup_and_host_pixel_maps_accept_more_than_one_universe() {
    let mut s = EngineSession::new(project(
        "name: Setup\nstack:\n  Setup.Pixels.Circle: {Count: 1120}",
    ))
    .unwrap();
    s.advance(0.).unwrap();
    let published = s.advance(0.).unwrap();
    assert_eq!(
        published.snapshot.fixtures[0].fixture.pixel_positions.len(),
        1120
    );
    assert!(
        published.snapshot.diagnostics.is_empty(),
        "{:?}",
        published.snapshot.diagnostics
    );
    let mut e = Engine::new(project("name: Colors\nstack:\n  Create.Color.Color: {}")).unwrap();
    let mut f = e.project().fixtures[0].clone();
    f.pixel_positions = vec![[0.; 3]; 1200];
    e.apply(Command::SetFixture { fixture: f }).unwrap();
    e.apply(Command::Input {
        event: schema_rs::inputs::Event::Pixels {
            fixture: "fixture-1".into(),
            positions: vec![[0.; 3]; 1120],
        },
    })
    .unwrap();
    e.tick(0.);
    assert_eq!(
        e.snapshot().fixtures[0]
            .result
            .colors
            .as_ref()
            .unwrap()
            .len(),
        1120
    );
}
