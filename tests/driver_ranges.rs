use schema_rs::{
    engine::{Command, Engine},
    model::Project,
    scenic,
};
use serde_json::{json, Value};
fn engine(yaml: &str) -> Engine {
    let mut p = Project::demo();
    p.content.get_mut("fixture-1").unwrap()[0] = Some(scenic::parse(yaml).unwrap());
    Engine::new(p).unwrap()
}
fn scalar(input: f64) -> Engine {
    engine(&format!("name: Range\nstack:\n  Create.Value:\n    Value:\n      Create.Value: {{Value: {input}}}\n"))
}
fn range(e: &mut Engine, values: [f64; 2]) {
    e.apply(serde_json::from_value(json!({"type":"set_driver_range","fixture":"fixture-1","layer":0,"node":1,"key":"Value","range":values})).unwrap()).unwrap();
}
#[test]
fn clearing_mapping_preserves_the_driver_and_is_undoable() {
    let mut e = scalar(2.);
    range(&mut e, [5., -5.]);
    e.tick(0.);
    let clear =
        json!({"type":"clear_driver_range","fixture":"fixture-1","layer":0,"node":1,"key":"Value"});
    e.apply(serde_json::from_value(clear).unwrap()).unwrap();
    let owner = |e: &Engine| {
        e.project().content["fixture-1"][0]
            .as_ref()
            .unwrap()
            .root
            .clone()
    };
    assert!(owner(&e).driver_ranges.is_empty());
    assert!(owner(&e).drivers.contains_key("Value"));
    // The previous latch is consumed first, then the legacy Value mapping resumes.
    e.tick(0.);
    assert_eq!(e.snapshot().fixtures[0].result.value, Some(-5.));
    e.tick(0.);
    assert_eq!(e.snapshot().fixtures[0].result.value, Some(1.));
    e.apply(Command::Undo).unwrap();
    assert_eq!(owner(&e).driver_ranges["Value"], [5., -5.]);
}
#[test]
fn explicit_endpoints_clamp_input_and_preserve_original_driver_latency() {
    let mut e = scalar(2.);
    range(&mut e, [-10., 10.]);
    e.tick(0.);
    assert_eq!(e.snapshot().fixtures[0].result.value, Some(1.));
    assert_eq!(
        e.driven_property("fixture-1", 0, 1, "Value"),
        Some(&json!(10.))
    );
    e.tick(0.);
    assert_eq!(e.snapshot().fixtures[0].result.value, Some(10.));
    let mut e = scalar(0.25);
    range(&mut e, [10., -10.]);
    e.tick(0.);
    e.tick(0.);
    assert_eq!(e.snapshot().fixtures[0].result.value, Some(5.));
    range(&mut e, [-3., -3.]);
    e.tick(0.);
    e.tick(0.);
    assert_eq!(e.snapshot().fixtures[0].result.value, Some(-3.));
    let mut e = scalar(-2.);
    range(&mut e, [4., 8.]);
    e.tick(0.);
    assert_eq!(
        e.driven_property("fixture-1", 0, 1, "Value"),
        Some(&json!(4.))
    );
}
#[test]
fn mapping_precedes_integer_and_boolean_conversion() {
    let mut e = engine(
        "name: Type\nstack:\n  Create.Value.LFO:\n    Type:\n      Create.Value: {Value: 0.75}\n",
    );
    e.apply(serde_json::from_value(json!({"type":"set_driver_range","fixture":"fixture-1","layer":0,"node":1,"key":"Type","range":[0,2]})).unwrap()).unwrap();
    e.tick(0.);
    assert_eq!(
        e.driven_property("fixture-1", 0, 1, "Type"),
        Some(&json!(2.))
    );
    let mut e = engine(
        "name: Gate\nstack:\n  Filter.Manual:\n    Open:\n      Create.Value: {Value: 0.25}\n",
    );
    e.apply(serde_json::from_value(json!({"type":"set_driver_range","fixture":"fixture-1","layer":0,"node":1,"key":"Open","range":[1,0]})).unwrap()).unwrap();
    e.tick(0.);
    assert_eq!(
        e.driven_property("fixture-1", 0, 1, "Open"),
        Some(&json!(true))
    );
}
#[test]
fn scenic_session_bundle_and_undo_preserve_endpoints() {
    let text="name: Saved\nstack:\n  Create.Value:\n    driver ranges: {Value: [-4, 12]}\n    Value:\n      Create.Value: {Value: 0.25}\n";
    let stack = scenic::parse(text).unwrap();
    assert_eq!(
        scenic::parse(&scenic::encode(&stack).unwrap()).unwrap(),
        stack
    );
    let mut e = engine(text);
    range(&mut e, [2., 6.]);
    e.tick(0.);
    let expected = e.project().clone();
    let bytes = serde_json::to_vec(&e.checkpoint()).unwrap();
    let mut restored = Engine::from_session(schema_rs::session::decode(&bytes).unwrap()).unwrap();
    assert_eq!(restored.project(), &expected);
    assert_eq!(
        restored.driven_property("fixture-1", 0, 1, "Value"),
        Some(&json!(3.))
    );
    restored.apply(Command::Undo).unwrap();
    let root = &restored.project().content["fixture-1"][0]
        .as_ref()
        .unwrap()
        .root;
    assert_eq!(
        serde_json::to_value(root).unwrap()["driver_ranges"]["Value"],
        json!([-4., 12.])
    );
    restored.apply(Command::Redo).unwrap();
    assert_eq!(restored.project(), &expected);
    let bundle = schema_rs::bundle::Bundle::from_session(&restored.checkpoint());
    let copy: schema_rs::bundle::Bundle =
        serde_json::from_slice(&serde_json::to_vec(&bundle).unwrap()).unwrap();
    assert_eq!(copy.project, expected);
}
#[test]
fn replacement_keeps_endpoints_clear_removes_them_and_old_nodes_remain_compact() {
    let mut e = scalar(0.5);
    let old = serde_json::to_value(e.project()).unwrap();
    assert!(old["content"]["fixture-1"][0]["root"]
        .get("driver_ranges")
        .is_none());
    range(&mut e, [0., 20.]);
    let driver = scenic::new_node("Create.Value", 100).unwrap();
    e.apply(Command::SetDriver {
        fixture: "fixture-1".into(),
        layer: 0,
        node: 1,
        key: "Value".into(),
        driver: Some(driver),
    })
    .unwrap();
    assert_eq!(
        serde_json::to_value(e.project()).unwrap()["content"]["fixture-1"][0]["root"]
            ["driver_ranges"]["Value"],
        json!([0., 20.])
    );
    e.apply(Command::SetDriver {
        fixture: "fixture-1".into(),
        layer: 0,
        node: 1,
        key: "Value".into(),
        driver: None,
    })
    .unwrap();
    assert!(
        serde_json::to_value(e.project()).unwrap()["content"]["fixture-1"][0]["root"]
            .get("driver_ranges")
            .is_none()
    );
    assert!(e.driven_property("fixture-1", 0, 1, "Value").is_none());
}
#[test]
fn invalid_ranges_are_atomic_and_orphan_metadata_is_rejected() {
    let mut e = scalar(0.5);
    let before = e.project().clone();
    for (key, values) in [("Missing", [0., 1.]), ("Value", [0., 1e10])] {
        let cmd:Command=serde_json::from_value(json!({"type":"set_driver_range","fixture":"fixture-1","layer":0,"node":1,"key":key,"range":values})).unwrap();
        assert!(e.apply(cmd).is_err());
        assert_eq!(e.project(), &before);
    }
    let mut wire = serde_json::to_value(&before).unwrap();
    wire["content"]["fixture-1"][0]["root"]["driver_ranges"] = json!({"Unknown":[0,1]});
    assert!(serde_json::from_value::<Project>(wire)
        .unwrap()
        .validate()
        .is_err());
    assert!(scenic::parse(
        "name: Orphan\nstack:\n  Create.Value:\n    driver ranges: {Value: [0,1]}\n"
    )
    .is_err());
    let mut root = serde_json::to_value(before).unwrap();
    root["content"]["fixture-1"][0]["root"]["driver_ranges"] = Value::Null;
    assert!(serde_json::from_value::<Project>(root).is_err());
}

#[test]
fn moving_a_driver_out_cleans_metadata_and_director_driver_ranges_work() {
    let mut e = scalar(0.5);
    range(&mut e, [0., 5.]);
    let driver = e.project().content["fixture-1"][0]
        .as_ref()
        .unwrap()
        .root
        .drivers["Value"]
        .id;
    e.apply(Command::MoveNode {
        fixture: "fixture-1".into(),
        layer: 0,
        node: driver,
        target: 1,
        branch: true,
        below: false,
    })
    .unwrap();
    let root = &e.project().content["fixture-1"][0].as_ref().unwrap().root;
    assert!(serde_json::to_value(root)
        .unwrap()
        .get("driver_ranges")
        .is_none());
    e.apply(Command::Undo).unwrap();
    assert_eq!(
        serde_json::to_value(e.project()).unwrap()["content"]["fixture-1"][0]["root"]
            ["driver_ranges"]["Value"],
        json!([0., 5.])
    );
    let mut p = Project::demo();
    p.director[0]=Some(scenic::parse("name: Director\nstack:\n  Create.Value:\n    driver ranges: {Value: [4, 8]}\n    Value:\n      Create.Value: {Value: 0.25}\n").unwrap());
    let mut e = Engine::new(p).unwrap();
    e.tick(0.);
    assert_eq!(
        e.driven_property("__director", 0, 1, "Value"),
        Some(&json!(5.))
    );
}

#[test]
fn endpoint_only_edits_keep_the_previous_latch_until_the_next_driver_write() {
    let mut e = scalar(0.25);
    e.tick(0.);
    e.tick(0.);
    assert_eq!(e.snapshot().fixtures[0].result.value, Some(0.25));
    range(&mut e, [10., -10.]);
    e.tick(0.);
    assert_eq!(e.snapshot().fixtures[0].result.value, Some(0.25));
    assert_eq!(
        e.driven_property("fixture-1", 0, 1, "Value"),
        Some(&json!(5.))
    );
    e.tick(0.);
    assert_eq!(e.snapshot().fixtures[0].result.value, Some(5.));
}
