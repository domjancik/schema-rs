use schema_rs::{engine::Command, model::Project, parameters::*, runtime::EngineSession};

fn reference() -> ParameterRef {
    ParameterRef {
        instance: "wash-a".into(),
        parameter: "speed".into(),
    }
}
fn expose() -> ParameterEdit {
    let p = Project::demo();
    let n = &p.content["fixture-1"][0].as_ref().unwrap().root;
    ParameterEdit::Expose {
        reference: reference(),
        fixture: "fixture-1".into(),
        layer: 0,
        owner: n.id,
        node: n.drivers["Value"].children[0].children[0].id,
        definition: Definition::breathing_speed(),
    }
}

use schema_rs::timeline::*;
use serde_json::json;
fn demo() -> (EngineSession, Library) {
    let mut s = EngineSession::new(Project::demo()).unwrap();
    let rev = s.edit_parameter(expose(), 0).unwrap();
    let l:Library=serde_json::from_value(json!({"version":1,"assets":{"song":{"name":"Example","resource":"","duration":5.}},
"timelines":{
"root":{"name":"Root","duration":10.,"tempo":[{"at":1.,"bpm":60.}],"lanes":[],"clips":[{"id":"first","source":{"timeline":"child"},"start":1.,"duration":8.,"offset":0.,"rate":2.,"looped":true,"gain":0.5,"muted":false}]},
"child":{"name":"Child","duration":2.,"tempo":[],"lanes":[{"id":"lfo","target":reference(),"keys":[{"at":0.,"value":0.2,"linear":true},{"at":1.,"value":1.2,"linear":false}],"stack":null,"muted":false}],
"clips":[{"id":"voice","source":{"audio":"song"},"start":0.,"duration":2.,"offset":0.25,"rate":1.,"looped":false,"gain":0.4,"muted":false}]}}})).unwrap();
    s.command(
        Command::SetAuthoring {
            authoring: Some(store(None, l.clone()).unwrap()),
        },
        Some(rev),
    )
    .unwrap();
    s.timeline_control(Control::Select("root".into())).unwrap();
    (s, l)
}
#[test]
fn transport() {
    let (mut s, l) = demo();
    let original = s.publication();
    let t = &l.timelines["root"];
    assert_eq!(t.beat_at(2.), 3.);
    assert_eq!(t.seconds_at(3.), 2.);
    s.timeline_control(Control::Seek(1.25)).unwrap();
    let snap = s.timeline_snapshot();
    assert_eq!(snap.values[0].1, json!(0.7));
    let mut null = NullPlayer::default();
    s.sync_audio(&mut null).unwrap();
    assert_eq!(
        null.0.voices[0],
        Voice {
            asset: "song".into(),
            path: vec!["root".into(), "first".into(), "voice".into()],
            gain: 0.2,
            rate: 2.,
            offset: 0.75
        }
    );
    s.timeline_control(Control::Override(reference(), json!(0.3)))
        .unwrap();
    s.timeline_control(Control::Play).unwrap();
    s.advance(0.25).unwrap();
    assert_eq!(s.timeline_snapshot().values[0].1, json!(0.3));
    s.timeline_control(Control::Release(reference())).unwrap();
    assert_eq!(s.timeline_snapshot().values[0].1, json!(1.2));
    s.timeline_control(Control::Loop(Some([1., 1.6]))).unwrap();
    s.advance(0.25).unwrap();
    assert!((s.timeline_snapshot().audio.seconds - 1.15).abs() < 1e-9);
    assert_eq!(
        s.publication().snapshot.revision,
        original.snapshot.revision
    );
    assert_eq!(s.publication().project, original.project);
    let reopened = EngineSession::decode_session(&s.encode_session().unwrap()).unwrap();
    assert_eq!(
        load(reopened.publication().project.authoring.as_ref()).unwrap(),
        l
    );
    assert!(reopened.timeline_snapshot().selected.is_none());
}
#[test]
fn validation() {
    let (_, mut l) = demo();
    l.timelines.get_mut("child").unwrap().clips[0].source = Source::Timeline("root".into());
    assert!(l.validate().unwrap_err().contains("cycle"));
    assert!(media_path("../bad").is_err());
}
#[test]
fn modulation() {
    let (mut s, mut l) = demo();
    let lane = &mut l.timelines.get_mut("child").unwrap().lanes[0];
    lane.stack=Some(serde_json::from_value(json!({"name":"Wave","root":{"id":1,"behavior":"Create.Value.LFO","properties":{"Type":0,"Period":1.}}})).unwrap());
    s.command(
        Command::SetAuthoring {
            authoring: Some(store(None, l).unwrap()),
        },
        Some(2),
    )
    .unwrap();
    for t in [1.25, 2.25] {
        s.timeline_control(Control::Seek(t)).unwrap();
        let snap = s.timeline_snapshot();
        assert!(
            (snap.values[0].1.as_f64().unwrap() - 0.355).abs() < 1e-8,
            "{snap:?}"
        );
    }
}

#[test]
fn evaluated_frequency_and_nested_loop() {
    let (mut s, _) = demo();
    s.timeline_control(Control::Seek(1.25)).unwrap();
    let frame = s.advance(0.1).unwrap();
    let d = catalogue(&frame.project).remove(0);
    let key = format!("0/{}", d.node.unwrap());
    let expected = 0.5 - 0.5 * (frame.snapshot.time * 0.7 * std::f64::consts::TAU).cos();
    assert!((frame.snapshot.fixtures[0].nodes[&key].value.unwrap() - expected).abs() < 1e-9);
    s.timeline_control(Control::Seek(1.9)).unwrap();
    s.timeline_control(Control::Play).unwrap();
    let epoch = s.timeline_snapshot().audio.epoch;
    s.advance(0.2).unwrap();
    let a = s.timeline_snapshot().audio;
    assert!(a.epoch > epoch);
    assert!((a.voices[0].offset - 0.45).abs() < 1e-8);
    s.timeline_control(Control::Stop).unwrap();
    assert!(s.timeline_snapshot().values.is_empty());
}

#[cfg(feature = "native")]
#[tokio::test]
async fn node_routes_to_injected_player() {
    use schema_rs::{
        engine::Engine,
        server::{router, AppState, Runtime},
    };
    use std::sync::{Arc, Mutex};
    use tower::ServiceExt;
    struct Probe(Arc<Mutex<AudioFrame>>);
    impl AudioPlayer for Probe {
        fn sync(&mut self, f: &AudioFrame) -> std::result::Result<(), String> {
            *self.0.lock().unwrap() = f.clone();
            Ok(())
        }
    }
    let (s, _) = demo();
    let project = s.publication().project;
    assert!(!project.output.enabled);
    let last = Arc::new(Mutex::new(AudioFrame::default()));
    let runtime = Runtime::start_engine_with_audio(
        Engine::new(project).unwrap(),
        None,
        None,
        Some(Box::new(Probe(last.clone()))),
    )
    .unwrap();
    let app = router(AppState::new(
        runtime.controller.clone(),
        std::env::temp_dir(),
        Some("1357".into()),
    ));
    for (token, control, status) in [
        ("", Control::Play, 401),
        ("1357", Control::Select("root".into()), 200),
        ("1357", Control::Seek(1.25), 200),
        ("1357", Control::Play, 200),
    ] {
        let req = axum::http::Request::builder()
            .method("POST")
            .uri("/api/timeline")
            .header("host", "node")
            .header("origin", "http://node")
            .header("x-schema-token", token)
            .header("content-type", "application/json")
            .body(axum::body::Body::from(
                serde_json::to_vec(&control).unwrap(),
            ))
            .unwrap();
        let response = app.clone().oneshot(req).await.unwrap();
        assert_eq!(response.status(), status);
    }
    for _ in 0..100 {
        if last.lock().unwrap().playing {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    let frame = last.lock().unwrap().clone();
    assert!(frame.playing);
    assert_eq!(frame.voices[0].asset, "song");
}

#[test]
fn independent_and_feedback() {
    let (mut s, mut l) = demo();
    l.make_independent("root", "first", "copy").unwrap();
    assert_eq!(
        l.timelines["root"].clips[0].source,
        Source::Timeline("copy".into())
    );
    assert!(l.make_independent("root", "first", "child").is_err());
    s.timeline_control(Control::Seek(1.25)).unwrap();
    assert_eq!(s.parameter_catalogue()[0].value, Some(0.7));
    let rev = s.publication().snapshot.revision;
    s.parameter_gesture("desk", reference(), 1, Gesture::Begin { value: 0.9 }, rev)
        .unwrap();
    assert_eq!(s.parameter_catalogue()[0].value, Some(0.9));
    s.timeline_control(Control::Seek(1.5)).unwrap();
    s.parameter_gesture("desk", reference(), 2, Gesture::Cancel, rev)
        .unwrap();
    assert_eq!(s.parameter_catalogue()[0].value, Some(1.2));
    assert_eq!(s.publication().snapshot.revision, rev);
}

#[test]
fn legacy_linear_and_eased_keys_agree_with_nested_transport() {
    let (mut s, mut library) = demo();
    for (ease, expected) in [
        (None, 0.45),
        (Some(Ease::In), 0.2625),
        (Some(Ease::Out), 0.6375),
        (Some(Ease::Smooth), 0.35625),
    ] {
        let lane = &mut library.timelines.get_mut("child").unwrap().lanes[0];
        lane.keys[0].ease = ease;
        let encoded = serde_json::to_value(&lane.keys[0]).unwrap();
        assert_eq!(encoded.get("ease").is_some(), ease.is_some());
        let sampled = lane.sample(0.25).unwrap().as_f64().unwrap();
        assert!((sampled - expected).abs() < 1e-12);
        s.command(
            Command::SetAuthoring {
                authoring: Some(store(None, library.clone()).unwrap()),
            },
            Some(s.revision()),
        )
        .unwrap();
        s.timeline_control(Control::Seek(1.125)).unwrap();
        assert_eq!(s.timeline_snapshot().values[0].1.as_f64(), Some(sampled));
    }
}
