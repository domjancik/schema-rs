use schema_rs::{
    engine::{Command, Engine},
    model::Project,
    scenic,
};
use serde_json::json;
fn project() -> Project {
    let mut p = Project::demo();
    p.fixtures.truncate(2);
    p.content
        .retain(|k, _| p.fixtures.iter().any(|f| &f.id == k));
    for f in &mut p.fixtures {
        f.pixel_positions = if f.id == "fixture-1" {
            vec![]
        } else {
            (0..40).map(|i| [0., i as f64 * 0.04, 0.]).collect()
        };
        f.position = [0.; 3];
    }
    p.content.get_mut("fixture-1").unwrap()[0]=Some(scenic::parse("name: World\nstack:\n  Combine.Merge:\n    in:\n      - Spatial.System.Fire: {Neighbor distance: 0.1, Emitters: ['fixture-2/0/2']}\n      - Spatial.System.Sparks: {Emitters: ['fixture-2/0/3']}\n").unwrap());
    p.content.get_mut("fixture-2").unwrap()[0]=Some(scenic::parse("name: Pixels\nstack:\n  Combine.Merge:\n    in:\n      - Spatial.Emit.Fuel: {System: 'fixture-1/0/2', Radius: 0.4}\n      - Spatial.Emit.Sparks: {System: 'fixture-1/0/3', Rate: 30}\n      - Spatial.Sample.Fire: {System: 'fixture-1/0/2'}\n").unwrap());
    for layers in p.content.values_mut() {
        for s in layers.iter_mut().skip(1) {
            *s = None;
        }
    }
    p.output.enabled = false;
    p
}
#[test]
fn hosts_are_ordinary_unpatched_fixtures_and_colors_are_pixel_banks() {
    let p = project();
    assert_eq!(p.footprint(&p.fixtures[0]).unwrap(), 0);
    let mut e = Engine::new(p).unwrap();
    for _ in 0..60 {
        e.tick(1. / 30.);
    }
    let s = e.snapshot();
    assert!(s.diagnostics.is_empty(), "{:?}", s.diagnostics);
    let colors = s.fixtures[1].result.colors.as_ref().unwrap();
    assert_eq!(colors.len(), 40);
    assert!(colors.iter().any(|c| c[0] > 0.01));
}
#[test]
fn sessions_restore_shared_state_and_paused_reads_do_not_advance_it() {
    let mut e = Engine::new(project()).unwrap();
    for _ in 0..30 {
        e.tick(1. / 30.);
    }
    let session = e.checkpoint();
    let mut restored = Engine::from_session(
        serde_json::from_value(serde_json::to_value(session).unwrap()).unwrap(),
    )
    .unwrap();
    for _ in 0..20 {
        e.tick(1. / 30.);
        restored.tick(1. / 30.);
        assert_eq!(
            e.snapshot().fixtures[1].result,
            restored.snapshot().fixtures[1].result
        );
    }
    e.apply(Command::Pause { paused: true }).unwrap();
    let state = serde_json::to_value(e.checkpoint()).unwrap()["states"].clone();
    for _ in 0..10 {
        e.tick(1. / 30.);
    }
    assert_eq!(
        serde_json::to_value(e.checkpoint()).unwrap()["states"],
        state
    );
}
#[test]
fn typed_filters_are_explicit_and_empty_selection_creates_no_heat() {
    let mut p = project();
    p.content.get_mut("fixture-1").unwrap()[0]
        .as_mut()
        .unwrap()
        .root
        .children[0]
        .properties
        .insert("Emitters".into(), json!([]));
    let mut e = Engine::new(p).unwrap();
    for _ in 0..60 {
        e.tick(1. / 30.);
    }
    assert!(e.snapshot().fixtures[1]
        .result
        .colors
        .as_ref()
        .unwrap()
        .iter()
        .all(|c| c[0] == 0.));
}
#[test]
fn fixture_order_does_not_change_shared_results_and_systems_step_once() {
    let p = project();
    let mut reversed = p.clone();
    reversed.fixtures.reverse();
    let mut a = Engine::new(p).unwrap();
    let mut b = Engine::new(reversed).unwrap();
    for _ in 0..30 {
        a.tick(1. / 30.);
        b.tick(1. / 30.);
    }
    let result = |e: &Engine| {
        e.snapshot()
            .fixtures
            .into_iter()
            .find(|f| f.fixture.id == "fixture-2")
            .unwrap()
            .result
    };
    assert_eq!(result(&a), result(&b));
    let session = serde_json::to_value(a.checkpoint()).unwrap();
    assert_eq!(session["states"]["fixture-1/0/2"]["spatial"]["steps"], 30);
    assert_eq!(session["states"]["fixture-1/0/3"]["spatial"]["steps"], 30);
    assert_eq!(
        session["states"]["fixture-1/0/2"]["spatial"]["heat"]
            .as_array()
            .unwrap()
            .len(),
        40
    );
}
#[test]
fn removal_cleans_references_in_one_undo_transaction() {
    let mut e = Engine::new(project()).unwrap();
    e.apply(Command::DeleteNode {
        fixture: "fixture-1".into(),
        layer: 0,
        node: 2,
        branch: true,
    })
    .unwrap();
    assert_eq!(
        e.project().content["fixture-2"][0]
            .as_ref()
            .unwrap()
            .root
            .children[0]
            .properties["System"],
        ""
    );
    e.apply(Command::Undo).unwrap();
    assert_eq!(
        e.project().content["fixture-2"][0]
            .as_ref()
            .unwrap()
            .root
            .children[0]
            .properties["System"],
        "fixture-1/0/2"
    );
}
#[test]
fn spatial_sparks_have_independent_positions_and_typed_inputs() {
    let mut e = Engine::new(project()).unwrap();
    for _ in 0..30 {
        e.tick(1. / 30.);
    }
    let value = serde_json::to_value(e.checkpoint()).unwrap();
    let particles = value["states"]["fixture-1/0/3"]["spatial"]["particles"]
        .as_array()
        .unwrap();
    assert!(!particles.is_empty());
    assert!(particles
        .iter()
        .any(|p| p["position"][0].as_f64().unwrap().abs() > 0.00001));
}
#[test]
fn old_session_without_spatial_fields_restores_and_invalid_new_state_is_rejected() {
    let mut e = Engine::new(project()).unwrap();
    e.tick(1. / 30.);
    let mut value = serde_json::to_value(e.checkpoint()).unwrap();
    for state in value["states"].as_object_mut().unwrap().values_mut() {
        state.as_object_mut().unwrap().remove("spatial");
    }
    let session = serde_json::from_value(value).unwrap();
    assert!(Engine::from_session(session).is_ok());
    let mut value = serde_json::to_value(e.checkpoint()).unwrap();
    value["states"]["fixture-1/0/2"]["spatial"]["heat"][0] = json!(2.);
    let session = serde_json::from_value(value).unwrap();
    assert!(Engine::from_session(session).is_err());
}
#[test]
fn selected_source_lists_round_trip_through_scenicscript() {
    let p = project();
    let stack = p.content["fixture-1"][0].as_ref().unwrap();
    let text = scenic::encode(stack).unwrap();
    let restored = scenic::parse(&text).unwrap();
    assert_eq!(
        restored.root.children[0].properties["Emitters"],
        json!(["fixture-2/0/2"])
    );
}
#[test]
fn authored_spatial_example_is_valid_and_runs_output_disabled() {
    let p: Project = serde_json::from_str(include_str!(
        "../examples/shared-spatial/mapped-fire-sparks.project.json"
    ))
    .unwrap();
    assert!(!p.output.enabled);
    let mut e = Engine::new(p).unwrap();
    for _ in 0..90 {
        e.tick(1. / 30.);
    }
    assert!(
        e.snapshot().diagnostics.is_empty(),
        "{:?}",
        e.snapshot().diagnostics
    );
    assert!(e
        .snapshot()
        .fixtures
        .iter()
        .filter(|f| f.fixture.id.starts_with("ring-"))
        .any(|f| f
            .result
            .colors
            .as_ref()
            .is_some_and(|c| c.iter().any(|v| v[0] > 0.01))));
}
#[test]
fn bypassed_system_freezes_without_catching_up_when_enabled_again() {
    let mut e = Engine::new(project()).unwrap();
    e.tick(1. / 30.);
    e.apply(Command::SetNodeBypassed {
        fixture: "fixture-1".into(),
        layer: 0,
        node: 2,
        bypassed: true,
    })
    .unwrap();
    for _ in 0..30 {
        e.tick(1. / 30.);
    }
    e.apply(Command::SetNodeBypassed {
        fixture: "fixture-1".into(),
        layer: 0,
        node: 2,
        bypassed: false,
    })
    .unwrap();
    e.tick(1. / 30.);
    let value = serde_json::to_value(e.checkpoint()).unwrap();
    assert_eq!(value["states"]["fixture-1/0/2"]["spatial"]["steps"], 2);
}
#[test]
fn control_edits_and_undo_keep_surviving_simulation_state() {
    let mut e = Engine::new(project()).unwrap();
    for _ in 0..30 {
        e.tick(1. / 30.);
    }
    let before =
        serde_json::to_value(e.checkpoint()).unwrap()["states"]["fixture-1/0/2"]["spatial"].clone();
    e.apply(Command::SetProperty {
        fixture: "fixture-1".into(),
        layer: 0,
        node: 2,
        key: "Cooling".into(),
        value: json!(0.8),
    })
    .unwrap();
    assert_eq!(
        serde_json::to_value(e.checkpoint()).unwrap()["states"]["fixture-1/0/2"]["spatial"],
        before
    );
    e.tick(1. / 30.);
    let after =
        serde_json::to_value(e.checkpoint()).unwrap()["states"]["fixture-1/0/2"]["spatial"].clone();
    e.apply(Command::Undo).unwrap();
    assert_eq!(
        serde_json::to_value(e.checkpoint()).unwrap()["states"]["fixture-1/0/2"]["spatial"],
        after
    );
    assert!(Engine::from_session(e.checkpoint()).is_ok());
}
#[test]
fn closed_normal_stack_gate_suppresses_typed_emitter_contributions() {
    let mut p = project();
    let root = &mut p.content.get_mut("fixture-2").unwrap()[0]
        .as_mut()
        .unwrap()
        .root;
    let fuel = root.children.remove(0);
    let mut gate = scenic::new_node("Filter.Manual", 99).unwrap();
    gate.properties.insert("Open".into(), json!(false));
    gate.children.push(fuel);
    root.children.insert(0, gate);
    let mut e = Engine::new(p).unwrap();
    for _ in 0..60 {
        e.tick(1. / 30.);
    }
    let v = serde_json::to_value(e.checkpoint()).unwrap();
    assert!(v["states"]["fixture-1/0/2"]["spatial"]["heat"]
        .as_array()
        .unwrap()
        .iter()
        .all(|v| v.as_f64() == Some(0.)));
}
#[test]
fn bypassing_a_sampler_keeps_its_physical_pixels_in_the_shared_domain() {
    let mut e = Engine::new(project()).unwrap();
    for _ in 0..20 {
        e.tick(1. / 30.);
    }
    e.apply(Command::SetNodeBypassed {
        fixture: "fixture-2".into(),
        layer: 0,
        node: 4,
        bypassed: true,
    })
    .unwrap();
    e.tick(1. / 30.);
    let v = serde_json::to_value(e.checkpoint()).unwrap();
    assert_eq!(
        v["states"]["fixture-1/0/2"]["spatial"]["heat"]
            .as_array()
            .unwrap()
            .len(),
        40
    );
}
