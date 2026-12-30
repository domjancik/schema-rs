use schema_rs::{
    engine::{Command, Engine},
    model::Project,
    scenic,
};
fn engine(yaml: &str) -> Engine {
    let mut p = Project::demo();
    p.fixtures[0].position = [0., 0., 0.];
    p.fixtures[1].position = [3., 4., 0.];
    p.content.get_mut("fixture-1").unwrap()[0] = Some(scenic::parse(yaml).unwrap());
    Engine::new(p).unwrap()
}
#[test]
fn spatial_distance_can_select_a_fixture_and_follows_its_motion() {
    let mut e = engine("name: Distance\nstack:\n  Spatial.Distance: {Fixture: fixture-2}\n");
    e.tick(0.);
    assert_eq!(e.snapshot().fixtures[0].result.value, Some(5.));
    e.apply(Command::MoveFixture {
        fixture: "fixture-2".into(),
        position: [6., 8., 0.],
    })
    .unwrap();
    e.tick(0.);
    assert_eq!(e.snapshot().fixtures[0].result.value, Some(10.));
}
#[test]
fn distance_uses_animated_ancestors_without_overriding_setup_or_fixture_order() {
    use schema_rs::scene::Node;
    let mut p = Project::demo();
    // Early observer, parent, child, late observer. Only the parent emits a
    // bank position. The nested child starts two metres to its right.
    for f in &mut p.fixtures {
        f.position = [0.; 3];
    }
    p.fixtures[2].position = [2., 0., 0.];
    let parent = p.ensure_fixture_node("fixture-2").unwrap();
    let child = p.ensure_fixture_node("fixture-3").unwrap();
    let pivot = p
        .scene
        .insert(Node::new("Pivot", "group", Default::default()));
    p.scene.reparent(&pivot, Some(&parent), true).unwrap();
    p.scene.reparent(&child, Some(&pivot), true).unwrap();
    for id in ["fixture-1", "fixture-4"] {
        p.content.get_mut(id).unwrap()[0] = Some(
            scenic::parse("name: Distance\nstack:\n  Spatial.Distance: {Fixture: fixture-3}")
                .unwrap(),
        );
    }
    p.content.get_mut("fixture-3").unwrap()[0]=Some(scenic::parse("name: Source\nstack:\n  Create.Value.Distance: {Fixture: fixture-4, Auto/Setup: false}").unwrap());
    p.content.get_mut("fixture-3").unwrap()[1] = Some(
        scenic::parse(
            "name: Setup\nstack:\n  Create.Value.Distance: {Fixture: fixture-4, Auto/Setup: true}",
        )
        .unwrap(),
    );
    let mut engine = Engine::new(p).unwrap();
    engine.apply(Command::ReplaceLayer {
        fixture:"fixture-2".into(),layer:0,
        stack:Some(scenic::parse("name: Pose\nstack:\n  Combine.Merge:\n    in:\n      - Create.Position.XYZ: {X: 3, Y: 0, Z: 0}\n      - Create.Rotation.XYZ: {Z: 0.25}").unwrap())
    }).unwrap();
    for n in 0..2 {
        engine.tick(1. / 60.);
        let snap = engine.snapshot();
        let f = &snap.fixtures[2];
        assert!(f.result.position.is_none() && f.result.rotation.is_none());
        let moved = 13f64.sqrt();
        assert!((f.fixture.position[0] - 3.).abs() < 1e-8);
        assert!((f.fixture.position[1] - 2.).abs() < 1e-8);
        assert_eq!(f.layers[1].value, Some(2.));
        for (sample, expected) in [
            (&snap.fixtures[0], if n == 0 { 2. } else { moved }),
            (f, moved),
            (&snap.fixtures[3], moved),
        ] {
            let got = sample.result.value.unwrap();
            assert!(
                (got - expected).abs() < 1e-8,
                "{} tick {n}: {got} vs {expected}",
                sample.fixture.id
            );
        }
    }
}
#[test]
fn native_reference_child_overrides_selector_and_is_consumed() {
    let mut e=engine("name: Referenced\nstack:\n  Create.Value.Distance:\n    Fixture: missing-selector\n    in:\n      - Create.Reference.Fixture: {Fixture: 'Wash 02'}\n");
    e.tick(0.);
    assert_eq!(e.snapshot().fixtures[0].result.value, Some(5.));
    assert!(
        serde_json::to_value(&e.snapshot().fixtures[0].result).unwrap()["fixture_reference"]
            .is_null()
    );
}
#[test]
fn auto_source_uses_input_position_while_setup_forces_scene_position() {
    let yaml="name: Source\nstack:\n  Create.Value.Distance:\n    Fixture: fixture-2\n    Auto/Setup: false\n    in:\n      - Create.Position: {Position: [3, 0, 0]}\n";
    let mut e = engine(yaml);
    e.tick(0.);
    assert_eq!(e.snapshot().fixtures[0].result.value, Some(4.));
    let mut setup = engine(&yaml.replace("Auto/Setup: false", "Auto/Setup: true"));
    setup.tick(0.);
    assert_eq!(setup.snapshot().fixtures[0].result.value, Some(5.));
}
#[test]
fn reference_target_prefers_evaluated_position_with_live_fixture_order() {
    let mut e = engine("name: Distance\nstack:\n  Create.Value.Distance: {Fixture: fixture-2}\n");
    let target =
        scenic::parse("name: Position\nstack:\n  Create.Position: {Position: [0, 0, 12]}\n")
            .unwrap();
    e.apply(Command::ReplaceLayer {
        fixture: "fixture-2".into(),
        layer: 0,
        stack: Some(target),
    })
    .unwrap();
    e.tick(0.);
    assert_eq!(e.snapshot().fixtures[0].result.value, Some(5.));
    e.tick(0.);
    assert_eq!(e.snapshot().fixtures[0].result.value, Some(12.));
}
#[test]
fn missing_fixture_produces_diagnostic_instead_of_distance_to_origin() {
    let mut e = engine("name: Missing\nstack:\n  Spatial.Distance: {Fixture: no-such-fixture}\n");
    e.tick(0.);
    assert!(e.snapshot().fixtures[0].result.value.is_none());
    assert!(e
        .snapshot()
        .diagnostics
        .iter()
        .any(|d| d.contains("no-such-fixture")));
}
#[test]
fn fixed_point_programs_remain_compatible() {
    let mut e = engine("name: Point\nstack:\n  Spatial.Distance: {Position: [0, 0, 7]}\n");
    e.tick(0.);
    assert_eq!(e.snapshot().fixtures[0].result.value, Some(7.));
}
