use schema_rs::{
    engine::{Command, Engine},
    inputs::{Audio, Event},
    model::{Node, Project},
    scenic, session,
};
use serde_json::{json, Value};

fn engine(spec: &str) -> Engine {
    let mut p = Project::demo();
    for layers in p.content.values_mut() {
        *layers = vec![None, None, None];
    }
    p.content.get_mut("fixture-1").unwrap()[0] =
        Some(scenic::parse(&format!("name: Selector\nstack:\n  {spec}\n")).unwrap());
    Engine::new(p).unwrap()
}
fn value(e: &mut Engine) -> Option<f64> {
    e.tick(0.);
    e.snapshot().fixtures[0].result.value
}
fn set(e: &mut Engine, k: &str, v: Value) {
    e.apply(Command::SetProperty {
        fixture: "fixture-1".into(),
        layer: 0,
        node: 1,
        key: k.into(),
        value: v,
    })
    .unwrap();
}
fn input(e: &mut Engine, event: Event) {
    e.apply(Command::Input { event }).unwrap();
}
const BANKS:&str="    in:\n      - Create.Value: {Value: 0.1}\n      - Create.Value: {Value: 0.4}\n      - Create.Value: {Value: 0.2}";
#[test]
fn selectors_choose_ordered_banks() {
    for (spec, want) in [
        ("Combine.Select:\n    Value: -1\n    Wrap: true", 0.2),
        ("Combine.Select:\n    Value: 0.5\n    Blend: true", 0.25),
        ("Combine.Select:\n    Mode: Normalized\n    Value: 1", 0.2),
        (
            "Combine.Select:\n    Mode: Threshold\n    Value: 4\n    Thresholds: [0,4,5]",
            0.4,
        ),
        (
            "Combine.Switch:\n    Mode: Fixture\n    Cases: [a, fixture-1, null]",
            0.4,
        ),
        ("Combine.Priority:\n    Mode: Highest", 0.4),
        (
            "Combine.Priority:\n    Mode: First active\n    Threshold: 0.15",
            0.4,
        ),
        ("Combine.Priority:\n    Mode: Last active", 0.2),
        ("Pick.LTP:\n    AvoidZero: true", 0.2),
    ] {
        let mut e = engine(&format!("{spec}\n{BANKS}"));
        assert_eq!(value(&mut e), Some(want), "{spec}");
    }
}
#[test]
fn edge_counter_and_advance_survive_session_reopen() {
    for (spec, k, start, step) in [
        ("Create.Value.Counter:\n    Maximum: 1", "Increment", 0., 1.),
        (
            "Combine.Select:\n    Mode: Advance\n    in: [Create.Value: {Value: 0}, Create.Value: {Value: 1}]",
            "Advance",
            0.,
            1.,
        ),
    ] {
        let mut e = engine(spec);
        assert_eq!(value(&mut e), Some(start));
        set(&mut e, k, json!(true));
        assert_eq!(value(&mut e), Some(step));
        let mut e = Engine::from_session(
            session::decode(&serde_json::to_vec(&e.checkpoint()).unwrap()).unwrap(),
        )
        .unwrap();
        assert_eq!(value(&mut e), Some(step));
        set(&mut e, k, json!(false));
        value(&mut e);
        set(&mut e, k, json!(true));
        assert_eq!(value(&mut e), Some(start));
    }
}
#[test]
fn schedule_and_clock_cover_midnight() {
    let mut e = engine(&format!(
        "Combine.Switch:\n    Mode: Time\n    Cases: ['18:00','01:00','10:00']\n{BANKS}"
    ));
    for (seconds, want) in [(0, 0.1), (3600, 0.4), (86399, 0.1)] {
        input(&mut e, Event::Clock { seconds });
        assert_eq!(value(&mut e), Some(want));
    }
    let mut e = engine("Create.Value.Clock: {Mode: Normalized}");
    input(&mut e, Event::Clock { seconds: 43200 });
    assert_eq!(value(&mut e), Some(0.5));
}
#[test]
fn providers_can_be_used_independently() {
    let mut e = engine("Create.Value.Controller.Index");
    input(
        &mut e,
        Event::Controller {
            index: 4,
            value: 1.,
        },
    );
    assert_eq!(value(&mut e), Some(4.));
    let mut e = engine("Create.Value.FixtureIndex");
    assert_eq!(value(&mut e), Some(0.));
    for (spec, want) in [
        ("Create.Value.Audio.BPM".into(), 123.),
        (
            format!("Combine.Select:\n    Mode: BPM\n    Thresholds: [0,120,130]\n{BANKS}"),
            0.4,
        ),
        (
            format!("Combine.Select:\n    Mode: Beat\n    Probability: 1\n{BANKS}"),
            0.4,
        ),
    ] {
        let mut e = engine(&spec);
        assert_eq!(value(&mut e), None);
        input(
            &mut e,
            Event::Audio {
                slot: 0,
                audio: Audio {
                    bpm: 123.,
                    level: 1.,
                    beats: vec![true],
                    ..Default::default()
                },
            },
        );
        assert_eq!(value(&mut e), Some(want));
        assert_eq!(value(&mut e), Some(want));
    }
}
#[test]
fn legacy_graphs_migrate_once() {
    for (key, mode) in [
        ("Pick.Alternate", 4),
        ("Pick.Audio.Beat", 5),
        ("Pick.Audio.Power", 6),
        ("Pick.BPM", 7),
        ("Pick.Channel", 8),
        ("Pick.Controller", 9),
        ("Combine.Crossfade", 10),
        ("Pick.Group", 0),
        ("Pick.Time", 1),
        ("Pick.LTP", 0),
    ] {
        let stack = scenic::parse(&format!("name: old\nstack: {key}")).unwrap();
        assert_eq!(stack.root.properties["Mode"], mode);
        let yaml = scenic::encode(&stack).unwrap();
        assert!(!yaml.contains(key));
        scenic::parse(&yaml).unwrap();
        assert!(!scenic::catalog().iter().any(|b| b.key == key));
    }
    let node:Node=serde_json::from_value(json!({"id":1,"behavior":"Pick.BPM","children":[{"id":2,"behavior":"Create.Value","properties":{"BPM":80}}],"drivers":{"BPM":{"id":3,"behavior":"Pick.Controller"}},"driver_ranges":{"BPM":[30,180]}})).unwrap();
    assert_eq!(node.properties["Thresholds"], json!([80]));
    assert!(node.children[0].properties.is_empty());
    assert_eq!(node.drivers["BPM"].properties["Mode"], 9);
    assert_eq!(node.driver_ranges["BPM"], [30., 180.]);
    assert_eq!(serde_json::from_value::<Node>(json!(node)).unwrap(), node);
}

#[test]
fn scene_session_history_show_and_palette_upgrade_together() {
    let mut e = engine(&format!("Combine.Select:\n    Mode: Crossfade\n{BANKS}"));
    set(&mut e, "Fader", json!(1.));
    value(&mut e);
    let mut doc = json!(e.checkpoint());
    fn old(project: &mut Value) {
        let root = &mut project["content"]["fixture-1"][0]["root"];
        let fader = root["properties"]["Fader"].clone();
        root["behavior"] = json!("Combine.Crossfade");
        root["properties"] = json!({"Fader":fader,"Shape":0});
    }
    old(&mut doc["project"]);
    old(&mut doc["undo"][0]);
    doc["checkpoints"] = json!({"old":doc["project"]});
    let mut e =
        Engine::from_session(session::decode(&serde_json::to_vec(&doc).unwrap()).unwrap()).unwrap();
    assert_eq!(value(&mut e), Some(0.2));
    e.apply(Command::Undo).unwrap();
    assert_eq!(value(&mut e), Some(0.1));
    e.apply(Command::Redo).unwrap();
    assert_eq!(value(&mut e), Some(0.2));
    assert!(!json!(e.checkpoint())
        .to_string()
        .contains("Combine.Crossfade"));
    let mut show = json!({"cues":[{"items":{"fixture-1":{"layers":[doc["project"]["content"]["fixture-1"][0]]}},"controls":[{"links":[{"behavior":"Combine.Crossfade","field":"prop:Fader"}]}]}]});
    schema_rs::model::normalize_show(show.as_object_mut().unwrap());
    assert!(!show.to_string().contains("Combine.Crossfade"));
    assert_eq!(
        show["cues"][0]["items"]["fixture-1"]["layers"][0]["root"]["properties"]["Mode"],
        10
    );
    let palette:schema_rs::model::PaletteGroup=serde_json::from_value(json!({"name":"Live","blocks":["Pick.BPM","Pick.Controller","Pick.Group","Combine.Select"]})).unwrap();
    assert_eq!(palette.blocks, ["Combine.Select", "Combine.Switch"]);
}
#[test]
fn migrated_threshold_driver_is_preserved_but_not_used_as_a_condition() {
    let source="Pick.BPM:\n    in:\n      - Create.Value: {BPM: '0', Value: 0.1}\n      - Create.Value: {BPM: {Create.Value: {Value: 1}}, Value: 0.9}";
    let mut e = engine(source);
    input(
        &mut e,
        Event::Audio {
            slot: 0,
            audio: Audio {
                bpm: 80.,
                ..Default::default()
            },
        },
    );
    assert_eq!(value(&mut e), Some(0.1));
    let checkpoint = session::decode(&serde_json::to_vec(&e.checkpoint()).unwrap()).unwrap();
    let stack = checkpoint.project.content["fixture-1"][0].as_ref().unwrap();
    let again = scenic::parse(&scenic::encode(stack).unwrap()).unwrap();
    assert!(again.root.children[1].drivers.contains_key("BPM"));
    assert_eq!(again.root.properties["Thresholds"], json!([0., null]));
}
#[test]
fn switching_blends_running_sources_and_does_not_require_user_edits() {
    let mut e = engine(&format!(
        "Combine.Select:\n    Mode: Controller\n    Duration: 0.2\n{BANKS}"
    ));
    assert_eq!(value(&mut e), Some(0.1));
    input(
        &mut e,
        Event::Controller {
            index: 1,
            value: 1.,
        },
    );
    assert_eq!(value(&mut e), Some(0.1));
    e.tick(0.1);
    assert!((value(&mut e).unwrap() - 0.25).abs() < 1e-8);
    e.tick(0.1);
    assert_eq!(value(&mut e), Some(0.4));
    assert!(e.checkpoint().undo.is_empty());
}

#[test]
fn published_example_repeats_by_fixture_order() {
    let yaml = include_str!("../docs/selection.md")
        .split("```yaml")
        .nth(1)
        .unwrap()
        .split("```")
        .next()
        .unwrap();
    let mut project = Project::demo();
    let stack = scenic::parse(yaml).unwrap();
    for layers in project.content.values_mut() {
        *layers = vec![Some(stack.clone()), None, None];
    }
    let mut engine = Engine::new(project).unwrap();
    engine.tick(0.);
    engine.tick(0.);
    for (i, f) in engine.snapshot().fixtures.iter().enumerate() {
        assert_eq!(f.result.pick, Some(i % 3));
    }
}
