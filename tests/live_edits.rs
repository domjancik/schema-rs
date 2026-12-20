use schema_rs::{
    engine::Command,
    model::{Project, Stack},
    output_patch::plan_repatch,
    performance::{Control, ParameterTarget},
    runtime::EngineSession,
    scenic,
};
use serde_json::json;
fn color(value: &str) -> Stack {
    scenic::parse(&format!(
        "name: color\nstack:\n  Create.Color: {{Color: '{value}'}}"
    ))
    .unwrap()
}
fn target(id: &str, node: u64) -> ParameterTarget {
    ParameterTarget {
        fixture: id.into(),
        layer: 0,
        node,
        behavior: "Create.Color".into(),
        key: "Color".into(),
    }
}
fn demo() -> Project {
    let mut p = Project::demo();
    p.fixtures.truncate(2);
    p.content
        .retain(|id, _| id == "fixture-1" || id == "fixture-2");
    for layers in p.content.values_mut() {
        layers[0] = Some(color("#ff0000"));
    }
    p.director[0] = Some(color("#ff0000"));
    p
}
#[test]
fn scrubbing_is_transient_and_coalesces_over_multiple_paths() {
    let p = demo();
    let mut host = EngineSession::new(p.clone()).unwrap();
    let history = host.history();
    assert!(host
        .preview_colors(
            0,
            false,
            &[target("fixture-1", 1), target("missing", 1)],
            "#ffffff"
        )
        .is_err());
    assert_eq!(
        &host.advance(0.).unwrap().snapshot.universes[&0][0..3],
        &[255, 0, 0]
    );
    for id in ["fixture-1", "fixture-2", "__director"] {
        for c in ["#ffffff", "#00ff00"] {
            host.preview_color(0, false, target(id, 1), c).unwrap();
        }
    }
    assert!(host
        .preview_color(1, false, target("fixture-1", 1), "#000000")
        .is_err());
    assert!(host
        .preview_color(0, false, target("fixture-1", 1), "invalid")
        .is_err());
    let out = host.advance(0.01).unwrap();
    assert_eq!(out.project, p);
    assert_eq!(&out.snapshot.universes[&0][..6], &[0, 255, 0, 0, 255, 0]);
    assert_eq!(
        out.snapshot.director[0].colors.as_ref().unwrap()[0],
        [0., 1., 0., 1.]
    );
    assert_eq!(host.history(), history);
    let mut restored = EngineSession::decode_session(&host.encode_session().unwrap()).unwrap();
    assert_eq!(restored.advance(0.).unwrap().snapshot.universes[&0][0], 255);
    host.clear_color_preview();
    assert_eq!(host.advance(0.).unwrap().snapshot.universes[&0][0], 255);
}
#[test]
fn preview_driver_and_release_reveals_current_driver() {
    let mut p = demo();
    let stack=scenic::parse("name: tint\nstack:\n  Modify.Look:\n    Tint Mix: 1\n    Tint:\n      Create.Color: {Color: '#ff0000'}\n    in:\n      - Create.Color: {Color: '#ffffff'}").unwrap();
    let id = stack.root.drivers["Tint"].id;
    p.content.get_mut("fixture-1").unwrap()[0] = Some(stack);
    let mut host = EngineSession::new(p).unwrap();
    host.preview_color(0, false, target("fixture-1", id), "#0000ff")
        .unwrap();
    for expected in [[0, 0, 255], [255, 0, 0]] {
        host.advance(0.01).unwrap();
        assert_eq!(
            &host.advance(0.01).unwrap().snapshot.universes[&0][..3],
            &expected
        );
        host.clear_color_preview();
    }
}
#[test]
fn repatch_preserves_active_fade_and_gain_and_performs_one_edit() {
    let mut p = demo();
    p.authoring=Some(serde_json::from_value(json!({"version":1,"show":{"cues":[{"name":"Blue","items":{"fixture-1":color("#0000ff")},"fade":1.0}]}})).unwrap());
    let mut host = EngineSession::new(p.clone()).unwrap();
    host.performance(Some(Control::SetGain {
        fixture: "fixture-1".into(),
        gain: 0.5,
    }))
    .unwrap();
    host.performance(Some(Control::Go {
        expected_revision: 0,
    }))
    .unwrap();
    let id = host.show_project().unwrap().content["fixture-1"][0]
        .as_ref()
        .unwrap()
        .root
        .children[1]
        .id;
    host.preview_color(0, true, target("fixture-1", id), "#00ff00")
        .unwrap();
    let mut next = p.clone();
    next.fixtures[0].address = 4;
    assert!(plan_repatch(&p, &next).is_err());
    next.fixtures[0].address = 7;
    let plan = plan_repatch(&p, &next).unwrap();
    assert_eq!(plan.vacated.len(), 1);
    assert_eq!((plan.vacated[0].start, plan.vacated[0].length), (0, 3));
    let before = host.advance(0.25).unwrap();
    assert!(before.snapshot.universes[&0][1] > 0);
    assert_eq!(before.snapshot.universes[&0][2], 0);
    host.clear_color_preview();
    assert!(host
        .apply_repatch(plan_repatch(&p, &next).unwrap(), 1)
        .is_err());
    assert_eq!(host.apply_repatch(plan, 0).unwrap(), 1);
    let after = host.advance(0.25).unwrap();
    assert_eq!(&after.snapshot.universes[&0][6..9], &[64, 0, 64]);
    assert_eq!(host.performance(None).unwrap()["show"]["current"], 0);
    host.command(Command::Undo, Some(1)).unwrap();
    assert_eq!(host.publication().project, p);
}
#[test]
fn repatch_only_changes_managed_membership_for_added_or_removed_ids() {
    let mut full = demo();
    full.authoring = Some(
        serde_json::from_value(json!({"version":1,"show":{
            "managed":["fixture-1","fixture-2"],
            "cues":[{"name":"Blue","items":{"fixture-1":color("#0000ff")},"fade":1.0}]
        }}))
        .unwrap(),
    );
    let mut one = full.clone();
    one.fixtures.pop();
    one.content.remove("fixture-2");
    one.authoring
        .as_mut()
        .unwrap()
        .show
        .as_mut()
        .unwrap()
        .insert("managed".into(), json!(["fixture-1"]));
    for invalid in [
        json!(["fixture-2"]),
        json!(["fixture-1", "fixture-2", "fixture-2"]),
        json!(["unknown"]),
        json!(1),
    ] {
        let mut bad = full.clone();
        bad.authoring
            .as_mut()
            .unwrap()
            .show
            .as_mut()
            .unwrap()
            .insert("managed".into(), invalid);
        assert!(plan_repatch(&one, &bad).is_err());
    }
    let mut changed = full.clone();
    changed.authoring.as_mut().unwrap().show.as_mut().unwrap()["cues"][0]["fade"] = json!(2.);
    assert!(plan_repatch(&one, &changed).is_err());
    let mut host = EngineSession::new(one.clone()).unwrap();
    host.performance(Some(Control::Go {
        expected_revision: 0,
    }))
    .unwrap();
    host.advance(0.25).unwrap();
    host.apply_repatch(plan_repatch(&one, &full).unwrap(), 0)
        .unwrap();
    assert_eq!(
        &host.advance(0.25).unwrap().snapshot.universes[&0][..3],
        &[128, 0, 128]
    );
    host.apply_repatch(plan_repatch(&full, &one).unwrap(), 1)
        .unwrap();
    assert_eq!(host.advance(0.25).unwrap().project, one);
    assert_eq!(host.performance(None).unwrap()["show"]["current"], 0);
}

#[test]
fn swaps_additions_and_removed_destinations_are_reviewed_by_physical_slot() {
    let p = demo();
    let mut next = p.clone();
    next.fixtures[0].address = 4;
    next.fixtures[1].address = 1;
    assert!(plan_repatch(&p, &next).unwrap().vacated.is_empty());
    next.fixtures.remove(0);
    next.content.remove("fixture-1");
    next.output.target = "127.0.0.2:6454".into();
    let plan = plan_repatch(&p, &next).unwrap();
    assert_eq!(plan.vacated[0].target, p.output.target);
    assert_eq!(plan.vacated[0].length, 6);
    let mut host = EngineSession::new(p.clone()).unwrap();
    host.apply_repatch(plan, 0).unwrap();
    host.apply_repatch(plan_repatch(&next, &p).unwrap(), 1)
        .unwrap();
    assert_eq!(host.advance(0.).unwrap().project, p);
}

#[test]
fn vacated_slots_track_physical_coverage_across_universes_and_models() {
    let mut p = demo();
    p.output.channels_per_universe = 510;
    p.fixtures[1].address = 509;
    p.fixtures[1].pixel_positions = vec![[0.; 3]; 2];
    let mut next = p.clone();
    next.fixtures[1].model = schema_rs::model::FixtureModel::Dimmer;
    let plan = plan_repatch(&p, &next).unwrap();
    assert_eq!(
        plan.vacated
            .iter()
            .map(|s| (s.universe, s.start, s.length))
            .collect::<Vec<_>>(),
        vec![(1, 0, 4)]
    );
    next.output.enabled = true;
    assert!(plan_repatch(&p, &next).is_err());
}

#[test]
fn color_selection_commits_once_and_undo_restores_original() {
    let p = demo();
    let mut host = EngineSession::new(p.clone()).unwrap();
    let targets = [target("fixture-1", 1), target("fixture-2", 1)];
    for color in ["#112233", "#ff00ff"] {
        host.preview_colors(0, false, &targets, color).unwrap();
        host.advance(0.01).unwrap();
    }
    let commands = targets
        .into_iter()
        .map(|t| Command::SetProperty {
            fixture: t.fixture,
            layer: t.layer,
            node: t.node,
            key: t.key,
            value: json!("#ff00ff"),
        })
        .collect();
    assert_eq!(
        host.command(Command::Batch { commands }, Some(0)).unwrap(),
        1
    );
    assert_eq!(host.advance(0.).unwrap().snapshot.universes[&0][2], 255);
    host.command(Command::Undo, Some(1)).unwrap();
    assert_eq!(host.advance(0.).unwrap().project, p);
}
