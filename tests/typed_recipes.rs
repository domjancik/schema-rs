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

#[test]
fn whole_ranges_are_opt_in_and_components_win() {
    let mut e=make("Create.Position:\n    Position: {Create.Position: {Position: [-2,0.25,4]}}\n    Position.Z: {Create.Value: {Value: 0.75}}");
    let sample = |e: &mut Engine| {
        e.tick(0.);
        e.tick(0.);
        e.snapshot().fixtures[0].result.position.unwrap()
    };
    assert_eq!(sample(&mut e), [-2., 0.25, 0.75]);
    let set = |range| Command::SetVectorRange {
        fixture: "fixture-1".into(),
        layer: 0,
        node: 1,
        key: "Position".into(),
        range,
    };
    assert!(e.apply(set(Some(vec![[0., 1.]; 2]))).is_err());
    e.apply(set(Some(vec![[1., 3.], [4., 0.], [7., 7.]])))
        .unwrap();
    assert_eq!(sample(&mut e), [1., 3., 0.75]);
    let stack = e.project().content["fixture-1"][0].as_ref().unwrap();
    assert_eq!(
        &scenic::parse(&scenic::encode(stack).unwrap()).unwrap(),
        stack
    );
    let mut e = Engine::from_session(
        session::decode(&serde_json::to_vec(&e.checkpoint()).unwrap()).unwrap(),
    )
    .unwrap();
    let remove = |key: &str| Command::SetDriver {
        fixture: "fixture-1".into(),
        layer: 0,
        node: 1,
        key: key.into(),
        driver: None,
    };
    e.apply(remove("Position.Z")).unwrap();
    assert_eq!(sample(&mut e), [1., 3., 7.]);
    e.apply(set(None)).unwrap();
    assert_eq!(sample(&mut e), [-2., 0.25, 4.]);
    e.apply(Command::Undo).unwrap();
    assert_eq!(sample(&mut e), [1., 3., 7.]);
    e.apply(remove("Position")).unwrap();
    assert!(e.project().content["fixture-1"][0]
        .as_ref()
        .unwrap()
        .root
        .vector_ranges
        .is_empty());
}

#[test]
fn rotation_and_color_map_typed_channels() {
    let mut e=make("Create.Rotation: {Rotation: {Create.Rotation: {Rotation: [0.5,2,-1]}}, vector ranges: {Rotation: [[-1,1],[5,6],[4,5]]}}");
    e.tick(0.);
    e.tick(0.);
    assert_eq!(e.snapshot().fixtures[0].result.rotation, Some([0., 6., 4.]));
    let mut e=make("Create.Color: {Color: {Create.Color: {Color: '#ff000080'}}, vector ranges: {Color: [[1,0],[1,1],[0,0],[0,1]]}}");
    e.tick(0.);
    e.tick(0.);
    assert_eq!(
        e.snapshot().fixtures[0].result.colors.as_ref().unwrap()[0],
        [0., 1., 0., 128. / 255.]
    );
    for s in [
        "Create.Color: {Color: Create.Color, vector ranges: {Color: [[1,2],[0,1],[0,1],[0,1]]}}",
        "Create.Position: {vector ranges: {Position: [[1,2],[1,2],[1,2]]}}",
        "Create.Value: {Value: Create.Value, vector ranges: {Value: [[1,2]]}}",
    ] {
        assert!(scenic::parse(&format!("name: Test\nstack:\n  {s}")).is_err())
    }
}

#[test]
fn recipe_controls_survive_reidentification_and_edit_in_public_units() {
    use schema_rs::parameters::{catalogue, suggest_definition, ParameterEdit};
    for row in recipes::registry()["recipes"].as_array().unwrap() {
        let id = row["id"].as_str().unwrap();
        let mut root = recipes::instantiate_promoted(id, "demo").unwrap();
        root.reidentify(&mut 42);
        let e = engine(root);
        assert_eq!(
            catalogue(e.project()).len(),
            row["controls"].as_array().unwrap().len(),
            "{id}"
        );
    }
    let mut e = engine(recipes::instantiate_promoted("group.sweep", "sweep").unwrap());
    let d = catalogue(e.project()).remove(0);
    assert_eq!(d.unit, "Hz");
    assert_eq!(d.value, Some(0.25));
    e.apply(Command::Parameter {
        edit: ParameterEdit::Set {
            reference: d.reference,
            value: 1.2,
        },
    })
    .unwrap();
    let root = &e.project().content["fixture-1"][0].as_ref().unwrap().root;
    let source = &root.drivers["Coordinates.X"];
    assert_eq!(source.properties["Period"], 1. / 1.2);
    assert!(suggest_definition(source, "Type").is_some());
    assert!(suggest_definition(source, "Period").is_some());
    let mut e = engine(recipes::instantiate_promoted("value.expression", "expression").unwrap());
    let rows = catalogue(e.project());
    let rate = rows.iter().find(|d| d.key == "param.rate").unwrap();
    assert!(suggest_definition(
        &e.project().content["fixture-1"][0].as_ref().unwrap().root,
        "param.rate"
    )
    .is_some());
    e.apply(Command::Parameter {
        edit: ParameterEdit::Set {
            reference: rate.reference.clone(),
            value: 3.,
        },
    })
    .unwrap();
    assert_eq!(catalogue(e.project())[rate.order].value, Some(3.));
}

#[test]
fn deleting_and_recreating_a_script_field_does_not_reconnect_it() {
    let mut e = engine(recipes::instantiate_promoted("value.expression", "expr").unwrap());
    let write = |value| Command::SetProperty {
        fixture: "fixture-1".into(),
        layer: 0,
        node: 1,
        key: "param.rate".into(),
        value,
    };
    e.apply(write(json!(null))).unwrap();
    e.apply(write(json!(5.))).unwrap();
    let rows = schema_rs::parameters::catalogue(e.project());
    let rate = rows.iter().find(|d| d.key == "param.rate").unwrap();
    assert_eq!(rate.node, None);
    assert!(!rate.writable);
    assert!(rows.iter().any(|d| d.key == "Period" && d.writable));
}

#[test]
fn metadata_is_shared_and_old_raw_files_stay_sparse() {
    let e = make("Create.Position: {Position: {Create.Position: {Position: [-1,0,2]}}}");
    let stack = e.project().content["fixture-1"][0].as_ref().unwrap();
    assert!(!serde_json::to_string(stack)
        .unwrap()
        .contains("vector_ranges"));
    assert!(!scenic::encode(stack).unwrap().contains("vector ranges"));
    for (behavior, key, axes) in [
        ("Create.Position", "Position", "XYZ"),
        ("Create.Rotation", "Rotation", "XYZ"),
        ("Create.Color", "Color", "RGBA"),
    ] {
        let row = scenic::catalog()
            .iter()
            .find(|r| r.key == behavior)
            .unwrap();
        assert_eq!(row.info["driver_targets"][key]["vector_axes"], axes);
    }
}
