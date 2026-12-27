use super::*;
use crate::{engine::Command, model::Project, runtime::EngineSession};

#[test]
fn synthetic_learn_and_legacy() {
    let mpd = Profile::mpd218();
    assert_eq!(mpd.controls.len(), 22);
    assert!(mpd.decode([0xb0, 1, 127], Origin::Feedback).is_none());
    assert!(mpd.decode([0xb0, 1, 128], Origin::Input).is_none());
    let sample = mpd.decode([0xb0, 1, 127], Origin::Input).unwrap();
    assert_eq!(sample.source.control, "K1");
    assert_eq!(sample.value, 1.);
    let lpd = Profile::lpd8();
    assert_eq!(lpd.legacy(80).unwrap().control, "K1");
    assert_eq!(
        lpd.legacy(72).unwrap(),
        lpd.decode([0x90, 40, 90], Origin::Input).unwrap().source
    );
    assert_eq!(lpd.decode([0x90, 40, 0], Origin::Input).unwrap().value, 0.);
    assert_eq!(
        lpd.decode([0x80, 40, 100], Origin::Input).unwrap().value,
        0.
    );
    assert!(mpd.legacy(80).is_err());
}

#[test]
fn pickup_replay() {
    let response = Response {
        range: [0.1, 0.8],
        log: true,
    };
    let mut drag = Drag::default();
    assert_eq!(
        drag.step(Gesture::Start { value: 0. }, response, 0.1)
            .unwrap(),
        Effect::Preview(0.1)
    );
    let mid = 0.08_f64.sqrt();
    let Effect::Preview(value) = drag
        .step(Gesture::Update { value: 0.5 }, response, 0.1)
        .unwrap()
    else {
        panic!()
    };
    assert!((value - mid).abs() < 1e-12);
    assert_eq!(
        drag.step(Gesture::Update { value: 1. }, response, 0.1)
            .unwrap(),
        Effect::Preview(0.8)
    );
    assert_eq!(
        drag.step(Gesture::End, response, 0.1).unwrap(),
        Effect::Commit(0.8)
    );
    assert_eq!(
        drag.step(Gesture::Start { value: 1. }, response, 1.2)
            .unwrap(),
        Effect::Unreachable
    );
    assert_eq!(
        drag.step(Gesture::End, response, 1.2).unwrap(),
        Effect::Idle
    );
    assert!(drag
        .step(Gesture::Update { value: 0. }, response, mid)
        .is_err());
    assert_eq!(
        drag.step(Gesture::Start { value: 0. }, response, mid)
            .unwrap(),
        Effect::Waiting
    );
    assert!(matches!(
        drag.step(Gesture::Update { value: 0.7 }, response, mid),
        Ok(Effect::Preview(_))
    ));
    drag.cancel();
    assert!(drag.step(Gesture::End, response, mid).is_err());
}

#[test]
fn momentary_loss_never_authors() {
    let mut host = EngineSession::new(Project::demo()).unwrap();
    let rev = host.engine.revision();
    let live = Live::Pad { index: 72 };
    live.send(&mut host, 1.).unwrap();
    assert!(host.engine.host().pads[&72]);
    live.disconnect(&mut host).unwrap();
    assert!(!host.engine.host().pads[&72]);
    assert_eq!(host.engine.revision(), rev);
    assert!(host.command(Command::Undo, Some(rev)).is_err());
}

#[test]
fn explicit_legacy_migration_preserves_scene_and_live_fallback() {
    let mut host = EngineSession::new(Project::demo()).unwrap();
    let p = host.engine.project();
    let scene = p.content.clone();
    let mut profile = Profile::lpd8();
    let live = Live::Controller {
        index: 80,
        reset: Some(0.3),
    };
    assert!(migrate_index(p, &profile, Live::Pad { index: 80 }, "pad".into()).is_err());
    profile.controls.push(Profile::lpd8().controls.remove(0));
    assert!(migrate_index(p, &profile, live.clone(), "legacy".into()).is_err());
    let profile = Profile::lpd8();
    let command = migrate_index(p, &profile, live.clone(), "legacy".into()).unwrap();
    let rev = host.command(command, Some(0)).unwrap();
    assert!(migrate_index(host.engine.project(), &profile, live, "another".into()).is_err());
    let mut routes = Runtime::default();
    routes
        .gesture(&mut host, "legacy", Gesture::Start { value: 1. }, rev)
        .unwrap();
    assert_eq!(host.engine.host().controllers[&80], 1.);
    routes.disconnect(&mut host, "lpd8").unwrap();
    assert_eq!(host.engine.host().controllers[&80], 0.3);
    assert_eq!(host.engine.project().content, scene);
    assert_eq!(host.engine.revision(), rev);
}

#[test]
fn malformed_documents_and_samples_fail_closed() {
    let mut p = Project::demo();
    p.authoring = Some(
        serde_json::from_value(
            serde_json::json!({"version":1,"instrument_bindings":{"version":2,"bindings":[]}}),
        )
        .unwrap(),
    );
    assert!(p.validate().is_err());
    let mut drag = Drag::default();
    let response = Response {
        range: [0., 1.],
        log: false,
    };
    drag.step(Gesture::Start { value: 0. }, response, 0.)
        .unwrap();
    assert!(drag
        .step(Gesture::Update { value: f64::NAN }, response, 0.)
        .is_err());
    assert!(drag.step(Gesture::End, response, 0.).is_err());
    assert!(Response {
        log: true,
        ..response
    }
    .map(0.5)
    .is_err());
}
