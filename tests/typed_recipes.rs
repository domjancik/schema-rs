use schema_rs::{
    engine::{Command, Engine},
    model::{Node, Project, Stack},
    recipes, scenic, session,
};
use serde_json::json;
fn engine(root: Node) -> Engine {
    let mut p = Project::demo();
    p.content.get_mut("fixture-1").unwrap()[0] = Some(Stack {
        name: "Test".into(),
        root,
        enabled: true,
    });
    Engine::new(p).unwrap()
}
fn make(s: &str) -> Engine {
    engine(
        scenic::parse(&format!("name: Test\nstack:\n  {s}"))
            .unwrap()
            .root,
    )
}
#[test]
fn registry_matches_catalog_and_every_recipe_runs() {
    let reg = recipes::registry();
    for r in reg["recipes"].as_array().unwrap() {
        let id = r["id"].as_str().unwrap();
        let root = recipes::instantiate(id).unwrap();
        let mut e = engine(root);
        e.tick(0.01);
        e.tick(0.01);
        let b = &e.snapshot().fixtures[0].result;
        assert!(
            match r["output"].as_str().unwrap() {
                "position" => b.position.is_some(),
                "rotation" => id == "rotation.follow" || b.rotation.is_some(),
                "color" => id == "color.global" || b.colors.is_some(),
                _ => id == "value.audio" || b.value.is_some(),
            },
            "{id}"
        );
    }
    for row in scenic::catalog() {
        if row.key == recipes::BOUNDS {
            assert_eq!(
                row.info["driver_targets"]["Coordinates"]["suggestions"],
                json!(["coordinates.random", "coordinates.path"])
            );
        }
        if row.key.starts_with("Script.") && row.info.contains_key("parameter_prefix") {
            assert_eq!(row.info["parameter_target"]["kind"], "value");
        }
        for (_, v) in row.info["driver_targets"].as_object().unwrap() {
            for id in v["suggestions"].as_array().unwrap() {
                let recipe = reg["recipes"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|r| r["id"] == *id)
                    .unwrap();
                assert_eq!(recipe["output"], v["kind"]);
            }
        }
    }
}
#[test]
fn grouped_override_and_release() {
    let mut e=make("Create.Position:\n    Position:\n      Create.Position: {Position: [-2,3,4]}\n    Position.Y:\n      Create.Value: {Value: 0.25}\n    driver ranges: {Position.Y: [8, 0]}");
    e.tick(0.);
    e.tick(0.);
    assert_eq!(
        e.snapshot().fixtures[0].result.position,
        Some([-2., 6., 4.])
    );
    e.resume_snapshot(e.snapshot()).unwrap();
    e.tick(0.);
    assert_eq!(
        e.snapshot().fixtures[0].result.position,
        Some([-2., 6., 4.])
    );
    let bytes = serde_json::to_vec(&e.checkpoint()).unwrap();
    let mut e = Engine::from_session(session::decode(&bytes).unwrap()).unwrap();
    e.apply(Command::SetDriver {
        fixture: "fixture-1".into(),
        node: 1,
        layer: 0,
        key: "Position.Y".into(),
        driver: None,
    })
    .unwrap();
    e.tick(0.);
    assert_eq!(
        e.snapshot().fixtures[0].result.position,
        Some([-2., 3., 4.])
    );
}
#[test]
fn rgba_rotation_and_expression() {
    let mut e=make("Create.Color:\n    Color: {Create.Color: {Color: '#ff000080'}}\n    Color.G: {Create.Value: {Value: 0.75}}\n    Color.B: {Create.Value: {Value: 0.5}}");
    e.tick(0.);
    e.tick(0.);
    assert_eq!(
        e.snapshot().fixtures[0].result.colors.as_ref().unwrap()[0],
        [1., 0.75, 0.5, 128. / 255.]
    );
    let mut e=make("Create.Rotation: {Rotation: {Create.Rotation: {Rotation: [1,2,3]}}, Rotation.Z: {Create.Value: {Value: -4}}}");
    e.tick(0.);
    e.tick(0.);
    assert_eq!(
        e.snapshot().fixtures[0].result.rotation,
        Some([1., 2., -4.])
    );
    let mut e=make("Script.Value: {Code: 'gain * rate', param.gain: 3, param.rate: {Create.Value: {Value: 2}}}");
    e.tick(0.);
    e.tick(0.);
    assert_eq!(e.snapshot().fixtures[0].result.value, Some(6.));
    let mut e = make("Script.Pixel: {Code: 'strength', param.strength: 0.5}");
    e.tick(0.);
    assert_eq!(
        e.snapshot().fixtures[0].result.colors.as_ref().unwrap()[0],
        [0.5, 0.5, 0.5, 1.]
    );
}
#[test]
fn validation_and_roundtrip() {
    for s in [
        "Script.Value: {param.t: 1}",
        "Script.Value: {param.a: hello}",
        "Create.Position: {Position.W: Create.Value}",
        "Create.Position: {Position: Create.Position, driver ranges: {Position: [0,1]}}",
    ] {
        assert!(
            scenic::parse(&format!("name: Test\nstack:\n  {s}")).is_err(),
            "{s}"
        );
    }
    let stack=scenic::parse("name: Test\nstack:\n  Create.Position.Group.XYZ:\n    Group: front\n    X: {Create.Value: {Value: 0.3}}\n    driver ranges: {X: [1, 0]}").unwrap();
    assert_eq!(stack.root.behavior, recipes::BOUNDS);
    assert_eq!(stack.root.driver_ranges["Coordinates.X"], [1., 0.]);
    let encoded = scenic::encode(&stack).unwrap();
    assert_eq!(scenic::parse(&encoded).unwrap(), stack);
    let mut e = make("Script.Value: {Code: gain}");
    for value in [json!(2.), json!(null)] {
        e.apply(Command::SetProperty {
            fixture: "fixture-1".into(),
            layer: 0,
            node: 1,
            key: "param.gain".into(),
            value: value.clone(),
        })
        .unwrap();
        e.tick(0.);
        assert_eq!(e.snapshot().fixtures[0].result.value, value.as_f64());
    }
}
