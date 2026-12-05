use schema_rs::{
    engine::{Command, Engine},
    model::Project,
    scenic,
};

fn project(axis: Option<&str>) -> Project {
    let mut p = Project::demo();
    for layers in p.content.values_mut() {
        *layers = vec![None, None, None];
    }
    p.fixtures[0].position = [0.; 3];
    p.fixtures[0].pixel_positions = vec![[0., 1., 0.]];
    p.fixtures[1].position = [0.; 3];
    p.content.get_mut("fixture-1").unwrap()[0] = Some(scenic::parse(&format!("name: Plane\nstack:\n  Create.Color.Pixel.Distance.Plane:\n    Fixture: fixture-2\n    Radius: 2\n{}", axis.map(|s| format!("    Axis: {s}\n")).unwrap_or_default())).unwrap());
    p.content.get_mut("fixture-2").unwrap()[0] =
        Some(scenic::parse("name: Rotate\nstack:\n  Create.Rotation.XYZ: {X: 0.25}").unwrap());
    p
}
fn red(e: &Engine) -> f64 {
    e.snapshot()
        .fixtures
        .iter()
        .find(|f| f.fixture.id == "fixture-1")
        .unwrap()
        .result
        .colors
        .as_ref()
        .unwrap()[0][0]
}
#[test]
fn plane_reads_live_target_rotation_regardless_of_fixture_order() {
    // Existing default plane is Y, rotated into Z by the target's live X rotation.
    for reverse in [false, true] {
        let mut p = project(None);
        if reverse {
            p.fixtures.reverse();
        }
        let mut e = Engine::new(p).unwrap();
        e.tick(0.);
        assert!((red(&e) - 1.).abs() < 1e-12);
        e.apply(Command::SetProperty {
            fixture: "fixture-2".into(),
            layer: 0,
            node: 1,
            key: "X".into(),
            value: serde_json::json!(0.),
        })
        .unwrap();
        e.tick(0.);
        assert_eq!(red(&e), 0.5);
    }
}
#[test]
fn plane_axis_is_selectable_and_round_trips() {
    let p = project(Some("Z"));
    let stack = p.content["fixture-1"][0].as_ref().unwrap();
    assert_eq!(
        *stack,
        scenic::parse(&scenic::encode(stack).unwrap()).unwrap()
    );
    let mut e = Engine::new(p).unwrap();
    e.tick(0.);
    assert!((red(&e) - 0.5).abs() < 1e-12);
    let mut e = Engine::new(project(Some("X"))).unwrap();
    e.tick(0.);
    assert_eq!(red(&e), 1.);
}
