use schema_rs::position_takeover::{Follower, Registry};
use std::time::{Duration, Instant};
#[test]
fn ownership_release_expiry_and_bounded_registry() {
    let now = Instant::now();
    let mut r = Registry::default();
    r.update_at("touch", "one", Some([1., 2., 3.]), now)
        .unwrap();
    assert!(r.update_at("touch", "two", Some([0.; 3]), now).is_err());
    r.update_at("touch", "two", None, now).unwrap();
    assert_eq!(r.active_at("touch", now).unwrap().owner, "one");
    assert!(r.active_at("touch", now + Duration::from_secs(3)).is_none());
    r.update_at("touch", "two", Some([0.; 3]), now + Duration::from_secs(3))
        .unwrap();
    r.update_at("touch", "two", None, now + Duration::from_secs(3))
        .unwrap();
    assert!(r.active_at("touch", now + Duration::from_secs(3)).is_none());
    for i in 0..32 {
        r.update_at(&format!("input-{i}"), "one", Some([0.; 3]), now)
            .unwrap();
    }
    assert!(r.update_at("overflow", "one", Some([0.; 3]), now).is_err());
    r.update_at(
        "reclaimed",
        "one",
        Some([0.; 3]),
        now + Duration::from_secs(3),
    )
    .unwrap();
}
#[test]
fn attack_and_release_follow_the_current_automatic_trajectory() {
    let t = Instant::now();
    let mut r = Registry::default();
    let mut f = Follower::default();
    assert_eq!(
        f.sample_at("touch", [0.; 3], None, 0.1, 1., t).position,
        [0.; 3]
    );
    r.update_at("touch", "one", Some([10., 0., 0.]), t).unwrap();
    let live = f.sample_at(
        "touch",
        [1., 0., 0.],
        r.active_at("touch", t),
        0.1,
        1.,
        t + Duration::from_millis(100),
    );
    assert!(live.position[0] > 0. && live.position[0] < 10.);
    assert_eq!(live.phase, "live");
    let start = f.sample_at(
        "touch",
        [2., 0., 0.],
        None,
        0.1,
        1.,
        t + Duration::from_millis(200),
    );
    assert_eq!(start.position, live.position);
    assert_eq!(start.phase, "returning");
    let end = f.sample_at(
        "touch",
        [4., 0., 0.],
        None,
        0.1,
        1.,
        t + Duration::from_millis(1200),
    );
    assert_eq!(end.position, [4., 0., 0.]);
    assert_eq!(end.phase, "automatic");
}
#[test]
fn validation_rejects_nonfinite_and_invalid_identifiers() {
    let mut r = Registry::default();
    let t = Instant::now();
    assert!(r.update_at("touch", "", Some([0.; 3]), t).is_err());
    assert!(r
        .update_at("touch", "one", Some([f64::NAN, 0., 0.]), t)
        .is_err());
    assert!(r.update_at("", "one", Some([0.; 3]), t).is_err());
}

#[test]
fn engine_takeover_is_bounded_transient_and_preserves_other_bank_channels() {
    use schema_rs::{
        engine::{Command, Engine},
        inputs::Event,
        model::Project,
        scenic,
    };
    let mut p = Project::demo();
    p.output.enabled = false;
    let stack=scenic::parse("name: Live emitter\nstack:\n  Spatial.Emit.Fuel:\n    in:\n      - Modify.Position.Takeover:\n          Input: touch\n          Minimum: [-2,0,-3]\n          Maximum: [2,4,3]\n          Attack: 0\n          Release: 0\n          in:\n            - Create.Position.XYZ: {X: 0, Y: 1, Z: 0}\n").unwrap();
    for layers in p.content.values_mut() {
        for layer in layers.iter_mut() {
            *layer = None;
        }
    }
    p.content.get_mut("fixture-1").unwrap()[0] = Some(stack);
    let mut e = Engine::new(p).unwrap();
    e.tick(0.01);
    let before = e.snapshot().revision;
    let authored = serde_json::to_value(e.project()).unwrap();
    for _ in 0..20 {
        e.apply(Command::Input {
            event: Event::PositionTakeover {
                name: "touch".into(),
                owner: "phone".into(),
                position: Some([100., -4., 0.]),
            },
        })
        .unwrap();
    }
    e.tick(0.01);
    let snap = e.snapshot();
    assert_eq!(snap.revision, before);
    assert!(!snap.can_undo);
    assert_eq!(snap.fixtures[0].result.position, Some([2., 0., 0.]));
    assert_eq!(
        snap.fixtures[0].result.channels["Position takeover"]["phase"],
        "live"
    );
    assert_eq!(
        snap.fixtures[0].result.channels["Position takeover"]["automatic_position"],
        serde_json::json!([0., 1., 0.])
    );
    assert_eq!(
        snap.fixtures[0].result.spatial_emitters[0].position,
        [2., 0., 0.]
    );
    assert_eq!(serde_json::to_value(e.project()).unwrap(), authored);
    let session = serde_json::to_value(e.checkpoint()).unwrap();
    assert!(session["inputs"].get("position_takeovers").is_none());
    let mut restored = Engine::from_session(serde_json::from_value(session).unwrap()).unwrap();
    restored.tick(0.01);
    assert_eq!(
        restored.snapshot().fixtures[0].result.position,
        Some([0., 1., 0.])
    );
    e.apply(Command::Input {
        event: Event::PositionTakeover {
            name: "touch".into(),
            owner: "phone".into(),
            position: None,
        },
    })
    .unwrap();
    e.tick(0.01);
    assert_eq!(e.snapshot().fixtures[0].result.position, Some([0., 1., 0.]));
}

#[test]
fn map_feedback_is_per_resource_and_omits_bypassed_controls() {
    use schema_rs::{
        engine::{Command, Engine},
        model::Project,
        scenic,
    };
    let mut p = Project::demo();
    p.output.enabled = false;
    for layers in p.content.values_mut() {
        for layer in layers.iter_mut() {
            *layer = None;
        }
    }
    p.content.get_mut("fixture-1").unwrap()[0]=Some(scenic::parse("name: Pair\nstack:\n  Combine.Merge:\n    in:\n      - Modify.Position.Takeover: {Input: left}\n      - Modify.Position.Takeover: {Input: right}\n").unwrap());
    let mut e = Engine::new(p).unwrap();
    e.tick(0.01);
    let statuses = e.position_takeovers();
    assert_eq!(statuses.len(), 2);
    assert_eq!(statuses["fixture-1/0/2"].input, "left");
    assert_eq!(statuses["fixture-1/0/3"].input, "right");
    e.apply(Command::SetNodeBypassed {
        fixture: "fixture-1".into(),
        layer: 0,
        node: 2,
        bypassed: true,
    })
    .unwrap();
    e.tick(0.01);
    assert_eq!(
        e.position_takeovers().len(),
        1,
        "Bypassed resources must not advertise active map controls"
    );
}

#[test]
fn omitted_defaults_and_invalid_authored_bounds_are_handled_without_panics() {
    use schema_rs::scenic;
    let mut stack = scenic::parse("name: Live\nstack:\n  Modify.Position.Takeover: {}\n").unwrap();
    stack.root.properties.clear();
    assert!(scenic::validate(&stack).is_ok());
    stack
        .root
        .properties
        .insert("Minimum".into(), serde_json::json!([4, 0, 0]));
    stack
        .root
        .properties
        .insert("Maximum".into(), serde_json::json!([1, 0, 0]));
    assert!(scenic::validate(&stack).is_err());
}

#[test]
fn same_input_and_automatic_path_remain_exactly_aligned_during_return() {
    use schema_rs::{
        engine::{Command, Engine},
        inputs::Event,
        model::Project,
        scenic,
    };
    let mut p = Project::demo();
    p.output.enabled = false;
    for layers in p.content.values_mut() {
        for layer in layers.iter_mut() {
            *layer = None;
        }
    }
    for id in ["fixture-1", "fixture-2"] {
        p.content.get_mut(id).unwrap()[0]=Some(scenic::parse("name: Paired\nstack:\n  Modify.Position.Takeover:\n    Input: paired\n    Attack: 0\n    Release: 0.6\n    in:\n      - Create.Position.XYZ: {X: 0, Y: 1, Z: 0}\n").unwrap());
    }
    let mut e = Engine::new(p).unwrap();
    e.tick(0.01);
    e.apply(Command::Input {
        event: Event::PositionTakeover {
            name: "paired".into(),
            owner: "phone".into(),
            position: Some([2., 3., 1.]),
        },
    })
    .unwrap();
    e.tick(0.01);
    e.apply(Command::Input {
        event: Event::PositionTakeover {
            name: "paired".into(),
            owner: "phone".into(),
            position: None,
        },
    })
    .unwrap();
    e.tick(0.01);
    for _ in 0..3 {
        std::thread::sleep(Duration::from_millis(2));
        e.tick(0.01);
        let s = e.snapshot();
        assert_eq!(
            s.fixtures[0].result.position, s.fixtures[1].result.position,
            "A single engine frame must use one monotonic timestamp for paired controls"
        );
    }
}
