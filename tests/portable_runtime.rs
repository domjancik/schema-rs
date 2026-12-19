use schema_rs::{engine::Command, model::Project, runtime::EngineSession};

#[test]
fn cues_follow_headlessly_hold_release_and_leave_authored_state_intact() {
    use schema_rs::{model::FixtureModel, performance::Control, scenic};
    use serde_json::json;
    let look = |level| {
        scenic::parse(&format!(
            "name: Same\nstack:\n  Create.Value: {{Value: {level}}}"
        ))
        .unwrap()
    };
    let mut project = Project::demo();
    project.output.enabled = false;
    project.fixtures.truncate(1);
    project.content.retain(|id, _| id == "fixture-1");
    project.fixtures[0].model = FixtureModel::Dimmer;
    project.content.get_mut("fixture-1").unwrap()[0] = Some(look(0.));
    project.authoring = Some(
        serde_json::from_value(json!({"version":1,"show":{"cues":[
            {"name":"A","items":{"fixture-1":look(1.)},"fade":0.5,"follow":0.25},
            {"name":"B","items":{"fixture-1":{"layers":[look(0.25)],"managed":true}},"fade":0.5}
        ]}}))
        .unwrap(),
    );
    let mut host = EngineSession::new(project.clone()).unwrap();
    let out = |host: &mut EngineSession, dt| host.advance(dt).unwrap().snapshot.universes[&0][0];
    assert_eq!(out(&mut host, 0.), 0);
    host.performance(Some(Control::Go {
        expected_revision: 0,
    }))
    .unwrap();
    assert_eq!(out(&mut host, 0.25), 128);
    host.performance(Some(Control::Hold { held: true }))
        .unwrap();
    for _ in 0..4 {
        out(&mut host, 0.25);
    }
    let status = host.performance(None).unwrap();
    assert_eq!(status["show"]["current"], 0);
    assert_eq!(status["show"]["follow_in"], 0.5);
    host.performance(Some(Control::Hold { held: false }))
        .unwrap();
    assert_eq!(out(&mut host, 0.25), 255);
    out(&mut host, 0.25);
    assert_eq!(host.performance(None).unwrap()["show"]["current"], 1);
    assert_eq!(out(&mut host, 0.25), 159);
    assert_eq!(out(&mut host, 0.25), 64);
    host.performance(Some(Control::Back {
        expected_revision: 0,
    }))
    .unwrap();
    assert_eq!(out(&mut host, 0.25), 159);
    host.performance(Some(Control::Jump {
        index: 1,
        expected_revision: 0,
    }))
    .unwrap();
    assert_eq!(out(&mut host, 0.), 159);
    out(&mut host, 0.25);
    out(&mut host, 0.25);
    host.performance(Some(Control::ReleaseShow { duration: 0.5 }))
        .unwrap();
    assert_eq!(out(&mut host, 0.25), 32);
    assert_eq!(out(&mut host, 0.25), 0);
    assert_eq!(host.publication().project, project);
    assert_eq!(host.publication().snapshot.revision, 0);
    assert!(!host.publication().snapshot.can_undo);
    host.performance(Some(Control::Jump {
        index: 1,
        expected_revision: 0,
    }))
    .unwrap();
    out(&mut host, 0.25);
    let saved = host.encode_session().unwrap();
    let mut reopened = EngineSession::decode_session(&saved).unwrap();
    assert_eq!(reopened.publication().snapshot.universes[&0][0], 0);
    assert_eq!(reopened.performance(None).unwrap()["show"]["active"], false);
}

#[test]
fn cue_projection_keeps_intensity_driver_and_macro_edits_are_atomic() {
    use schema_rs::{performance::Control, scenic, show};
    use serde_json::json;
    let driven = scenic::parse("name: Base\nstack:\n  Modify.Color.Dim:\n    Amount:\n      Create.Value: {Value: 0.5}\n    in:\n      - Create.Color: {Color: '#ffffff'}").unwrap();
    let incoming = scenic::parse("name: Cue\nstack:\n  Modify.Color.Dim:\n    Amount: 0.4\n    in:\n      - Create.Color: {Color: '#ff0000'}").unwrap();
    let mut project = Project::demo();
    project.output.enabled = false;
    project.content.get_mut("fixture-1").unwrap()[0] = Some(driven);
    project.authoring=Some(serde_json::from_value(json!({"version":1,"show":{
        "cues":[{"name":"Dim only","mask":1,"items":{"fixture-1":incoming}}],
        "controls":[{"id":1,"links":[{"fixture":"fixture-1","layer":0,"node":1,"behavior":"Modify.Color.Dim","field":"max:Amount","bounds":[0.2,0.8]}]}]
    }})).unwrap());
    let projected = show::project_cue(&project, 0).unwrap();
    let root = &projected[0].stack.as_ref().unwrap().root;
    assert_eq!(root.driver_ranges["Amount"], [0., 0.4]);
    assert!(root.drivers.contains_key("Amount"));
    assert_eq!(root.children[0].properties["Color"], "#ffffff");
    let mut host = EngineSession::new(project.clone()).unwrap();
    host.performance(Some(Control::ApplyMacro {
        id: 1,
        value: 0.5,
        expected_revision: 0,
    }))
    .unwrap();
    assert_eq!(
        host.publication().project.content["fixture-1"][0]
            .as_ref()
            .unwrap()
            .root
            .driver_ranges["Amount"],
        [0., 0.5]
    );
    host.command(Command::Undo, Some(1)).unwrap();
    assert_eq!(host.publication().project, project);
}

#[test]
fn authoring_metadata_and_performance_gain_are_separate_and_restore_cleanly() {
    use schema_rs::{history, model::FixtureModel, performance, scenic};
    use serde_json::json;
    let mut project = Project::demo();
    project.output.enabled = false;
    project.fixtures.truncate(1);
    project.content.retain(|id, _| id == "fixture-1");
    project.fixtures[0].model = FixtureModel::Dimmer;
    project.content.get_mut("fixture-1").unwrap()[0] =
        Some(scenic::parse("name: Gain test\nstack:\n  Create.Value: {Value: 1}").unwrap());
    let mut session = EngineSession::new(project).unwrap();
    let authored = json!({"version":1,"show":{"cues":[{"id":"a","unknown":[1,2]}]},"led":{"fixture-1":{"unknown":true}},"extensions":{"bundle_extras":{"x":[null,5]}}});
    session
        .command(
            Command::SetAuthoring {
                authoring: Some(serde_json::from_value(authored.clone()).unwrap()),
            },
            Some(0),
        )
        .unwrap();
    session
        .command(
            Command::SetAuthoring {
                authoring: Some(serde_json::from_value(authored.clone()).unwrap()),
            },
            Some(1),
        )
        .unwrap();
    assert_eq!(session.publication().snapshot.revision, 1);
    let wire = serde_json::to_value(session.bundle()).unwrap();
    assert_eq!(wire["project"]["authoring"], authored);
    let layout = session
        .storage_snapshot(schema_rs::migrations::Kind::Layout, None, vec![], None)
        .unwrap();
    let mut composed = EngineSession::new(Project::demo()).unwrap();
    composed
        .compose_project(Some(layout), None, Some(0))
        .unwrap();
    assert_eq!(
        serde_json::to_value(&composed.publication().project).unwrap()["authoring"],
        authored
    );
    session
        .performance(Some(performance::Control::SetGain {
            fixture: "fixture-1".into(),
            gain: 0.5,
        }))
        .unwrap();
    let output = session.advance(0.).unwrap();
    assert_eq!(output.snapshot.universes[&0][0], 128);
    assert_eq!(output.project.fixtures[0].dimmer, 1.);
    let stored = session.encode_session().unwrap();
    let mut restored = EngineSession::decode_session(&stored).unwrap();
    assert_eq!(restored.advance(0.).unwrap().snapshot.universes[&0][0], 255);
    assert_eq!(
        serde_json::to_value(restored.bundle()).unwrap()["project"]["authoring"],
        authored
    );
    session
        .performance(Some(performance::Control::Capture {
            name: "held".into(),
            fixtures: None,
            expected_revision: 1,
        }))
        .unwrap();
    assert_eq!(session.publication().project.fixtures[0].dimmer, 1.);
    session
        .performance(Some(performance::Control::Release {
            fixtures: None,
            duration: 0.5,
        }))
        .unwrap();
    assert_eq!(
        session.advance(0.25).unwrap().snapshot.universes[&0][0],
        191
    );
    assert_eq!(
        session.advance(0.25).unwrap().snapshot.universes[&0][0],
        255
    );
    session
        .control_history(history::Control::Restore {
            name: "held".into(),
            expected_revision: 2,
        })
        .unwrap();
    assert_eq!(session.publication().project.fixtures[0].dimmer, 0.5);
    session
        .performance(Some(performance::Control::SetGain {
            fixture: "fixture-1".into(),
            gain: 0.5,
        }))
        .unwrap();
    session
        .performance(Some(performance::Control::Promote {
            fixtures: Some(vec!["fixture-1".into()]),
            expected_revision: 3,
        }))
        .unwrap();
    assert_eq!(session.advance(0.).unwrap().snapshot.universes[&0][0], 64);
    assert_eq!(session.performance(None).unwrap()["gains"], json!({}));
    session
        .control_history(history::Control::Undo {
            expected_revision: 4,
        })
        .unwrap();
    assert_eq!(session.publication().project.fixtures[0].dimmer, 0.5);
}

#[test]
fn numeric_performance_parameters_release_to_driver_and_promote_selectively() {
    use schema_rs::{
        performance::{Control, ParameterTarget},
        scenic,
    };
    let mut project = Project::demo();
    project.output.enabled = false;
    project.content.get_mut("fixture-1").unwrap()[0] = Some(scenic::parse(
        "name: Trim\nstack:\n  Modify.Look:\n    Gain:\n      Create.Value: {Value: 0.5}\n    in:\n      - Create.Color: {Color: '#ff8080'}"
    ).unwrap());
    let mut session = EngineSession::new(project).unwrap();
    session.advance(0.).unwrap();
    let target = |key: &str| ParameterTarget {
        fixture: "fixture-1".into(),
        layer: 0,
        node: 1,
        behavior: "Modify.Look".into(),
        key: key.into(),
    };
    let set = |key, value| Control::SetParameter {
        target: target(key),
        value,
        expected_revision: 0,
    };
    session.performance(Some(set("Gain", 0.25))).unwrap();
    session.performance(Some(set("Saturation", 0.))).unwrap();
    let red = |s: &mut EngineSession, dt| {
        s.advance(dt).unwrap().snapshot.fixtures[0]
            .result
            .colors
            .as_ref()
            .unwrap()[0][0]
    };
    assert_eq!(red(&mut session, 0.), 0.25);
    assert!(session
        .performance(Some(Control::PromoteParameters {
            targets: Some(vec![target("Gain")]),
            expected_revision: 0
        }))
        .is_err());
    session
        .performance(Some(Control::PromoteParameters {
            targets: Some(vec![target("Saturation")]),
            expected_revision: 0,
        }))
        .unwrap();
    let authored = session.publication();
    let stack = authored.project.content["fixture-1"][0].as_ref().unwrap();
    assert!(stack.root.drivers.contains_key("Gain"));
    assert_eq!(stack.root.properties["Saturation"], 0.);
    assert_eq!(red(&mut session, 0.), 0.25);
    session
        .performance(Some(Control::ReleaseParameters {
            targets: Some(vec![target("Gain")]),
            duration: 0.5,
        }))
        .unwrap();
    assert_eq!(red(&mut session, 0.25), 0.375);
    assert_eq!(red(&mut session, 0.25), 0.5);
    assert_eq!(
        session.performance(None).unwrap()["parameters"]
            .as_array()
            .unwrap()
            .len(),
        0
    );
}

#[test]
fn look_modifier_preserves_sparse_and_pixel_banks_and_accepts_drivers() {
    use schema_rs::{model::Bank, scenic};

    fn run(body: &str, ticks: usize) -> schema_rs::runtime::Published {
        let mut project = Project::demo();
        project.fixtures.truncate(1);
        project.content.retain(|id, _| id == "fixture-1");
        project.fixtures[0].pixel_positions = vec![[0.; 3]; 3];
        project.output.enabled = false;
        project.content.get_mut("fixture-1").unwrap()[0] =
            Some(scenic::parse(&format!("name: Look\nstack:\n{body}")).unwrap());
        let mut session = EngineSession::new(project).unwrap();
        for _ in 0..ticks {
            session.advance(0.125).unwrap();
        }
        EngineSession::decode_session(&session.encode_session().unwrap())
            .unwrap()
            .publication()
    }

    let empty = run("  Modify.Look: {Gain: 0, X: 4}", 1);
    assert_eq!(empty.snapshot.fixtures[0].result, Bank::default());
    let sparse = run(
        "  Modify.Look:\n    Gain: 0.5\n    X: 4\n    in:\n      - Create.Value: {Value: 0.4}",
        1,
    );
    assert_eq!(
        sparse.snapshot.fixtures[0].result,
        Bank {
            value: Some(0.2),
            ..Bank::default()
        }
    );

    let source = "      - Combine.Merge:\n          in:\n            - Script.Pixel: {Code: 'u', Color: '#ff804080'}\n            - Create.Position: {Position: [1, 2, 3]}\n            - Create.Speed.Constant: {Value: 0.4}\n";
    for properties in ["", "    bypassed: true\n    Gain: 0\n    Z: 8\n"] {
        let frame = run(&format!("  Modify.Look:\n{properties}    in:\n{source}"), 1);
        let fixture = &frame.snapshot.fixtures[0];
        assert_eq!(fixture.result, fixture.nodes["0/2"]);
    }
    let frame = run(&format!(
        "  Modify.Look:\n    Gain:\n      Create.Value: {{Value: 0.5}}\n    driver ranges: {{Gain: [0, 1]}}\n    Tint:\n      Create.Color: {{Color: '#00ff00'}}\n    Tint Mix: 1\n    Z: -2\n    in:\n{source}"
    ), 2);
    let fixture = &frame.snapshot.fixtures[0];
    let result = &fixture.result;
    let source = &fixture.nodes["0/4"];
    assert_eq!(result.position, Some([1., 2., 1.]));
    assert_eq!(result.speed, Some(0.4));
    for (before, after) in source
        .colors
        .as_ref()
        .unwrap()
        .iter()
        .zip(result.colors.as_ref().unwrap())
    {
        assert_eq!(*after, [0., before[1] * 0.5, 0., before[3]]);
    }
}

#[test]
fn nested_look_modifiers_survive_two_interrupted_fades() {
    use schema_rs::{model::ContentEntry, scenic};

    let look = |level: f64| {
        scenic::parse(&format!(
        "name: Nested\nstack:\n  Modify.Look:\n    Gain: 0.5\n    in:\n      - Modify.Look:\n          Gain: 0.5\n          in:\n            - Create.Color.Grayscale: {{Value: {level}}}"
    )).unwrap()
    };
    let mut project = Project::demo();
    project.output.enabled = false;
    project.content.get_mut("fixture-1").unwrap()[0] = Some(look(0.));
    let mut session = EngineSession::new(project).unwrap();
    let levels = [1., 0.5, 0.75];
    let expected = |time: f64, count: usize| {
        levels[..count]
            .iter()
            .enumerate()
            .fold(0., |out, (i, level)| {
                out + (level * 0.25 - out) * ((time - i as f64 * 0.125) / 0.5).clamp(0., 1.)
            })
    };
    for (revision, level) in levels.into_iter().enumerate() {
        session
            .command(
                Command::FadeContent {
                    entries: vec![ContentEntry {
                        fixture: "fixture-1".into(),
                        layer: 0,
                        stack: Some(look(level)),
                    }],
                    duration: 0.5,
                },
                Some(revision as u64),
            )
            .unwrap();
        let frame = session.advance(0.).unwrap();
        let before = expected(frame.snapshot.time, revision);
        assert_eq!(
            frame.snapshot.fixtures[0].result.colors.as_ref().unwrap()[0],
            [before, before, before, 1.]
        );
        let frame = session.advance(0.125).unwrap();
        let after = expected(frame.snapshot.time, revision + 1);
        assert_eq!(
            frame.snapshot.fixtures[0].result.colors.as_ref().unwrap()[0],
            [after, after, after, 1.]
        );
    }
    let frame = session.advance(0.25).unwrap();
    assert!(frame.snapshot.diagnostics.is_empty());
    let complete = session.advance(0.125).unwrap();
    assert_eq!(
        complete.project.content["fixture-1"][0]
            .as_ref()
            .unwrap()
            .root
            .behavior,
        "Modify.Look"
    );
    assert_eq!(
        complete.snapshot.fixtures[0]
            .result
            .colors
            .as_ref()
            .unwrap()[0],
        [0.1875, 0.1875, 0.1875, 1.]
    );
}

#[test]
fn headless_fade_interrupts_continuously_and_adopts_without_extra_history() {
    use schema_rs::{model::ContentEntry, scenic};

    let look = |value: f64| {
        scenic::parse(&format!(
            "name: Same name\nstack:\n  Create.Value: {{Value: {value}}}"
        ))
        .unwrap()
    };
    let mut project = Project::demo();
    project.output.enabled = false;
    project.content.get_mut("fixture-1").unwrap()[0] = Some(look(0.));
    let mut session = EngineSession::new(project).unwrap();
    let recall = |value| Command::FadeContent {
        entries: vec![ContentEntry {
            fixture: "fixture-1".into(),
            layer: 0,
            stack: Some(look(value)),
        }],
        duration: 0.5,
    };
    let value =
        |frame: &schema_rs::runtime::Published| frame.snapshot.fixtures[0].result.value.unwrap();
    session.command(recall(1.), Some(0)).unwrap();
    session.advance(0.).unwrap();
    let midpoint = session.advance(0.25).unwrap();
    assert_eq!(value(&midpoint), 0.5);
    session.command(recall(0.25), Some(1)).unwrap();
    let mixed = session.publication();
    assert_eq!(mixed.snapshot.revision, 2);
    assert_eq!(mixed.snapshot.evaluated_revision, Some(1));
    assert_eq!(value(&session.advance(0.).unwrap()), 0.5);
    session.advance(0.25).unwrap();
    let completed = session.advance(0.25).unwrap();
    assert_eq!(value(&completed), 0.25);
    assert_eq!(
        completed.project.content["fixture-1"][0]
            .as_ref()
            .unwrap()
            .root
            .behavior,
        "Create.Value"
    );
    assert!(completed.snapshot.diagnostics.is_empty());
    let saved = session.encode_session().unwrap();
    let checkpoint: schema_rs::session::Session = serde_json::from_slice(&saved).unwrap();
    assert_eq!(checkpoint.undo.len(), 2);
}
#[test]
fn commands_are_revision_checked_and_history_survives_host_storage_roundtrip() {
    let mut host = EngineSession::new(Project::demo()).unwrap();
    let original = host.publication().project.fixtures[0].dimmer;
    host.command(
        Command::SetDimmer {
            fixture: "fixture-1".into(),
            value: 0.37,
        },
        Some(0),
    )
    .unwrap();
    assert!(host.command(Command::Undo, Some(0)).is_err());
    host.advance(0.1).unwrap();
    let bytes = host.encode_session().unwrap();
    let mut restored = EngineSession::decode_session(&bytes).unwrap();
    assert_eq!(restored.publication().snapshot.revision, 1);
    assert!(restored.publication().snapshot.can_undo);
    restored.command(Command::Undo, Some(1)).unwrap();
    assert_eq!(restored.publication().project.fixtures[0].dimmer, original);
    assert!(restored.publication().snapshot.can_redo);
}
#[test]
fn host_rejects_invalid_frame_deltas_without_advancing() {
    let mut host = EngineSession::new(Project::demo()).unwrap();
    assert!(host.advance(f64::NAN).is_err());
    assert!(host.advance(-0.1).is_err());
    assert_eq!(host.publication().snapshot.frame, 0);
    host.advance(0.016).unwrap();
    assert_eq!(host.publication().snapshot.frame, 1);
}

#[test]
fn portable_host_matches_native_evaluation_and_isolates_instances() {
    let project = Project::demo();
    let mut native = schema_rs::engine::Engine::new(project.clone()).unwrap();
    let mut portable = EngineSession::new(project.clone()).unwrap();
    let untouched = EngineSession::new(project).unwrap();
    for delta in [0.01, 0.02, 0.1] {
        native.tick(delta);
        let frame = portable.advance(delta).unwrap();
        let expected = native.snapshot();
        assert_eq!(frame.snapshot.universes, expected.universes);
        assert_eq!(
            serde_json::to_value(&frame.snapshot.fixtures).unwrap(),
            serde_json::to_value(expected.fixtures).unwrap()
        );
    }
    portable
        .command(
            Command::SetDimmer {
                fixture: "fixture-1".into(),
                value: 0.2,
            },
            Some(0),
        )
        .unwrap();
    assert_eq!(untouched.publication().snapshot.revision, 0);
    assert_eq!(untouched.publication().project.fixtures[0].dimmer, 1.0);
}
