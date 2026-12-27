#![cfg(feature = "native")]
use schema_rs::{
    bindings::{assign, Binding, Effect, Gesture, Origin, Profile, Runtime, Target},
    model::Project,
    parameters::{catalogue, Definition, ParameterEdit, ParameterRef},
    remote::Server,
    runtime::EngineSession,
};
use serde_json::json;
use std::{
    process::Command,
    time::{Duration, Instant},
};

#[test]
#[ignore = "requires Node and a local SCHEMA_TEST_BINARY copy"]
fn scoped_sdk_cli_and_mcp_share_one_capture_only_session() {
    let mut project = Project::demo();
    project.output.enabled = false;
    let mut session = EngineSession::new(project).unwrap();
    let target = ParameterRef {
        instance: "wash-a".into(),
        parameter: "speed".into(),
    };
    for fixture in ["fixture-1", "fixture-2"] {
        let p = session.publication();
        let root = &p.project.content[fixture][0].as_ref().unwrap().root;
        session
            .edit_parameter(
                ParameterEdit::Expose {
                    reference: if fixture == "fixture-1" {
                        target.clone()
                    } else {
                        ParameterRef {
                            instance: "wash-b".into(),
                            parameter: "speed".into(),
                        }
                    },
                    fixture: fixture.into(),
                    layer: 0,
                    owner: root.id,
                    node: root.drivers["Value"].children[0].children[0].id,
                    definition: Definition::breathing_speed(),
                },
                p.snapshot.revision,
            )
            .unwrap();
    }
    let before = session.publication();
    let sample = Profile::mpd218()
        .decode([0xb0, 1, 127], Origin::Input)
        .unwrap();
    assert_eq!(sample.source.control, "K1");
    let binding = Binding {
        id: "speed-knob".into(),
        source: sample.source,
        target: Target::Public(target.clone()),
        range: Some([0.1, 0.8]),
        log: Some(true),
    };
    let rev = session
        .command(
            assign(&before.project, binding).unwrap(),
            Some(before.snapshot.revision),
        )
        .unwrap();
    replay(session, target, rev, "speed-knob", 2);
}

#[test]
#[ignore = "requires Node and a local SCHEMA_TEST_BINARY copy"]
fn packaged_pair_uses_same_scoped_transport() {
    let demo = schema_rs::instrument_package::breathing_demo().unwrap();
    assert!(!demo.project.output.enabled);
    let session = EngineSession::new(demo.project).unwrap();
    let rev = session.publication().snapshot.revision;
    replay(
        session,
        ParameterRef {
            instance: "wash-a".into(),
            parameter: "speed".into(),
        },
        rev,
        "wash-a.speed",
        4,
    );
}

fn replay(mut session: EngineSession, target: ParameterRef, rev: u64, id: &str, count: usize) {
    let sample = Profile::mpd218()
        .decode([0xb0, 1, 127], Origin::Input)
        .unwrap();
    let mut controls = Runtime::default();
    for gesture in [
        Gesture::Start { value: 0. },
        Gesture::Update {
            value: sample.value,
        },
        Gesture::Update { value: 0.5 },
        Gesture::End,
    ] {
        controls.gesture(&mut session, id, gesture, rev).unwrap();
    }
    let initial = session.publication();
    assert_eq!(initial.snapshot.revision, rev + 1);
    let mut server = Server::start("127.0.0.1:0".parse().unwrap(), "3124".into(), vec![]).unwrap();
    let mut cmd = Command::new("node");
    let offline = std::env::current_exe()
        .unwrap()
        .with_file_name(format!("capture-{}-{id}.json", std::process::id()));
    let file = std::fs::File::create_new(&offline).unwrap();
    serde_json::to_writer(file, &initial.project).unwrap();
    cmd.arg("tests/instrument-loopback.mjs")
        .env("CAPTURE_PROJECT", &offline)
        .env("PARAMETER_COUNT", count.to_string())
        .env("PANEL_URL", format!("http://{}", server.addr()))
        .env_remove("SCHEMA_PORTAL_SESSION")
        .env_remove("SCHEMA_TOKEN");
    for owner in ["WEB", "AGENT"] {
        let grant = server
            .issue_instrument_token(owner, None, vec![target.clone()])
            .unwrap();
        cmd.env(format!("{owner}_GRANT"), grant.token);
    }
    let mut child = cmd.spawn().unwrap();
    let start = Instant::now();
    let mut observed_preview = false;
    let status = loop {
        server.pump(&mut session, json!({"active":false}));
        let frame = session.advance(1. / 60.).unwrap();
        if session
            .parameter_catalogue()
            .iter()
            .any(|d| d.reference == target && d.value == Some(0.75))
        {
            assert_eq!(frame.snapshot.revision, initial.snapshot.revision + 2);
            assert_eq!(
                catalogue(&frame.project)
                    .iter()
                    .find(|d| d.reference == target)
                    .unwrap()
                    .value,
                Some(0.25)
            );
            observed_preview = true;
        }
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if start.elapsed() > Duration::from_secs(30) {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("Loopback client timed out");
        }
        std::thread::sleep(Duration::from_millis(4));
    };
    server.stop();
    std::fs::remove_file(offline).unwrap();
    assert!(status.success());
    assert!(observed_preview);
    let rev = initial.snapshot.revision + 3;
    controls.disconnect(&mut session, "mpd218").unwrap();
    assert_eq!(
        controls
            .gesture(
                &mut session,
                id,
                Gesture::Start {
                    value: sample.value
                },
                rev
            )
            .unwrap(),
        Effect::Unreachable
    );
    controls
        .gesture(&mut session, id, Gesture::End, rev)
        .unwrap();
    session.advance(1. / 60.).unwrap();
    let final_state = session.publication();
    assert!(!final_state.project.output.enabled);
    assert_eq!(final_state.snapshot.revision, initial.snapshot.revision + 3);
    let descriptors = catalogue(&final_state.project);
    let accepted = descriptors.iter().find(|d| d.reference == target).unwrap();
    assert_eq!(accepted.value, Some(1.2));
    assert_eq!(
        initial.project.content["fixture-2"],
        final_state.project.content["fixture-2"]
    );
    let root = &final_state.project.content["fixture-1"][0]
        .as_ref()
        .unwrap()
        .root;
    assert_eq!(
        root.find(accepted.node.unwrap()).unwrap().properties["Period"],
        1. / 1.2
    );
    let mut reopened = EngineSession::new(
        serde_json::from_slice(&serde_json::to_vec(&final_state.project).unwrap()).unwrap(),
    )
    .unwrap();
    let revision = reopened.publication().snapshot.revision;
    let rename = ParameterEdit::Rename {
        reference: target.clone(),
        label: "Pulse".into(),
    };
    let revision = reopened.edit_parameter(rename, revision).unwrap();
    reopened
        .command(schema_rs::engine::Command::Undo, Some(revision))
        .unwrap();
    let restored = reopened.publication();
    assert_eq!(catalogue(&restored.project), descriptors);
    assert_eq!(
        schema_rs::bindings::assignments(&restored.project)
            .unwrap()
            .into_iter()
            .find(|b| b.id == id)
            .unwrap()
            .target,
        Target::Public(target)
    );
}
