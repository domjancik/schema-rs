use super::*;
use crate::{
    model::Project,
    parameters::{catalogue, Definition, ParameterEdit, ParameterRef},
};

#[test]
fn promote_replace_undo_reconnect() {
    let p = Project::demo();
    let root = &p.content["fixture-1"][0].as_ref().unwrap().root;
    let node = root.drivers["Value"].children[0].children[0].id;
    let reference = ParameterRef {
        instance: "wash-a".into(),
        parameter: "speed".into(),
    };
    let prop = Property {
        fixture: "fixture-1".into(),
        layer: 0,
        node,
        behavior: "Create.Value.LFO".into(),
        key: "Period".into(),
    };
    let expose = ParameterEdit::Expose {
        reference: reference.clone(),
        fixture: prop.fixture.clone(),
        layer: 0,
        node,
        owner: root.id,
        definition: Definition::breathing_speed(),
    };
    let sample = Profile::mpd218()
        .decode([0xb0, 1, 63], Origin::Input)
        .unwrap();
    let b = Binding {
        id: "speed-knob".into(),
        source: sample.source.clone(),
        target: Target::Private(prop.clone()),
        range: Some([1., 10.]),
        log: None,
    };
    let mut host = EngineSession::new(p).unwrap();
    let mut rev = host.engine.revision();
    let mut runtime = Runtime::default();
    rev = host
        .command(assign(host.engine.project(), b.clone()).unwrap(), Some(rev))
        .unwrap();
    rev = host
        .command(
            promote(host.engine.project(), &prop, expose).unwrap(),
            Some(rev),
        )
        .unwrap();
    let list = assignments(host.engine.project()).unwrap();
    let mut b = by_source(&list, &sample.source).next().unwrap().clone();
    assert_eq!(b.target, Target::Public(reference.clone()));
    assert_eq!(
        b.read(host.engine.project()).unwrap().0,
        Response {
            range: [0.01, 2.],
            log: true
        }
    );
    b.range = Some([0.1, 0.8]);
    rev = host
        .command(assign(host.engine.project(), b.clone()).unwrap(), Some(rev))
        .unwrap();
    let read = |host: &EngineSession| catalogue(host.engine.project())[0].value.unwrap();
    for (phase, x) in [(true, 0.), (false, 1.), (false, 0.5)] {
        let g = if phase {
            Gesture::Start { value: x }
        } else {
            Gesture::Update { value: x }
        };
        runtime.gesture(&mut host, &b.id, g, rev).unwrap();
        assert_eq!(read(&host), 0.25);
        assert_eq!(host.engine.revision(), rev);
    }
    runtime
        .gesture(&mut host, &b.id, Gesture::End, rev)
        .unwrap();
    assert!((read(&host) - 0.08_f64.sqrt()).abs() < 1e-12);
    assert_eq!(host.engine.revision(), rev + 1);
    rev = host.command(Command::Undo, Some(rev + 1)).unwrap();
    assert_eq!(read(&host), 0.25);
    let scene = host.engine.project().content.clone();
    b.source = Profile::gamepad().axis(0., Origin::Input).unwrap().source;
    rev = host
        .command(assign(host.engine.project(), b.clone()).unwrap(), Some(rev))
        .unwrap();
    assert_eq!(host.engine.project().content, scene);
    runtime
        .gesture(&mut host, &b.id, Gesture::Start { value: 0. }, rev)
        .unwrap();
    runtime
        .gesture(&mut host, &b.id, Gesture::Update { value: 1. }, rev)
        .unwrap();
    runtime.disconnect(&mut host, "gamepad").unwrap();
    assert!(runtime
        .gesture(&mut host, &b.id, Gesture::End, rev)
        .is_err());
    assert_eq!(read(&host), 0.25);
    rev = host
        .edit_parameter(
            ParameterEdit::Set {
                reference: reference.clone(),
                value: 1.2,
            },
            rev,
        )
        .unwrap();
    assert_eq!(
        runtime
            .gesture(&mut host, &b.id, Gesture::Start { value: 1. }, rev)
            .unwrap(),
        Effect::Unreachable
    );
    runtime
        .gesture(&mut host, &b.id, Gesture::End, rev)
        .unwrap();
    assert_eq!(host.engine.revision(), rev);
    assert_eq!(read(&host), 1.2);
    rev = host
        .edit_parameter(
            ParameterEdit::Rename {
                reference,
                label: "Pulse".into(),
            },
            rev,
        )
        .unwrap();
    let saved = serde_json::to_string(host.engine.project()).unwrap();
    let reopened: Project = serde_json::from_str(&saved).unwrap();
    assert_eq!(
        by_target(&assignments(&reopened).unwrap(), &b.target).next(),
        Some(&b)
    );
    host.command(unbind(host.engine.project(), &b.id).unwrap(), Some(rev))
        .unwrap();
    assert!(assignments(host.engine.project()).unwrap().is_empty());
}

#[test]
fn held_pad_and_stale_edit() {
    let mut host = EngineSession::new(Project::demo()).unwrap();
    let b = Binding {
        id: "pad".into(),
        source: Profile::mpd218()
            .decode([0x90, 36, 100], Origin::Input)
            .unwrap()
            .source,
        target: Target::Live(Live::Pad { index: 5 }),
        range: None,
        log: None,
    };
    let rev = host
        .command(assign(host.engine.project(), b).unwrap(), Some(0))
        .unwrap();
    let mut runtime = Runtime::default();
    runtime
        .gesture(&mut host, "pad", Gesture::Start { value: 1. }, rev)
        .unwrap();
    assert!(host.engine.host().pads[&5]);
    assert!(runtime
        .gesture(&mut host, "pad", Gesture::End, rev - 1)
        .is_err());
    assert!(!host.engine.host().pads[&5]);
    assert_eq!(host.engine.revision(), rev);
}
#[test]
fn energy_fans_out_and_rejects_self_reference() {
    use crate::parameters::{Curve, Target};
    let mut p = Project::demo();
    let stack = crate::scenic::parse("name: Energy\nstack:\n  Create.Value: {Value: 0.5}").unwrap();
    let owner = stack.root.id;
    p.content.get_mut("fixture-1").unwrap()[0] = Some(stack);
    let mut source = None;
    for (i, (lo, hi)) in [(0.1, 5.), (0.2, 1.), (5., 0.2)].into_iter().enumerate() {
        let s=crate::scenic::parse(&format!("name: Range\nstack:\n  Modify.Value.MapTo: {{Minimum: {lo}, Maximum: {hi}, in: [{{Create.Value.Parameter: {{Instance: wash, Parameter: energy}}}}]}}")).unwrap();
        source = Some(s.root.children[0].clone());
        p.content.get_mut(&format!("fixture-{}", i + 2)).unwrap()[0] = Some(s);
    }
    let mut host = EngineSession::new(p).unwrap();
    let reference = ParameterRef {
        instance: "wash".into(),
        parameter: "energy".into(),
    };
    let rev = host
        .edit_parameter(
            ParameterEdit::Expose {
                reference: reference.clone(),
                fixture: "fixture-1".into(),
                layer: 0,
                node: owner,
                owner,
                definition: Definition {
                    label: "Energy".into(),
                    min: 0.,
                    max: 1.,
                    default: 0.5,
                    curve: Curve::Linear,
                    target: Target::Scalar {
                        behavior: "Create.Value".into(),
                        key: "Value".into(),
                        unit: String::new(),
                    },
                },
            },
            0,
        )
        .unwrap();
    for (value, expected) in [(0.5, [2.55, 0.6, 2.6]), (1., [5., 1., 0.2])] {
        if value == 1. {
            host.edit_parameter(
                ParameterEdit::Set {
                    reference: reference.clone(),
                    value,
                },
                rev,
            )
            .unwrap();
        }
        let frame = host.advance(0.01).unwrap();
        for (fixture, want) in frame.snapshot.fixtures[1..4].iter().zip(expected) {
            assert!((fixture.result.value.unwrap() - want).abs() < 1e-10);
        }
    }
    let err = host
        .command(
            Command::SetDriver {
                fixture: "fixture-1".into(),
                layer: 0,
                node: owner,
                key: "Value".into(),
                driver: source,
            },
            Some(rev + 1),
        )
        .unwrap_err();
    assert!(err.contains("Circular macro"), "{err}");
}

#[test]
fn saved_mpd_replay() {
    let p: Project = serde_json::from_str(include_str!(
        "../../examples/instruments/breathing-speed.json"
    ))
    .unwrap();
    assert!(!p.output.enabled);
    let mut host = EngineSession::new(p).unwrap();
    let mut routes = Runtime::default();
    let binding = assignments(host.engine.project()).unwrap().remove(0);
    for (cc, want) in [
        (0, 0.1),
        (63, 0.2805365947737797),
        (64, 0.28516778734165055),
        (127, 0.8),
    ] {
        let sample = Profile::mpd218()
            .decode([0xb0, 1, cc], Origin::Input)
            .unwrap();
        assert_eq!(sample.source, binding.source);
        let rev = host.engine.revision();
        routes
            .gesture(&mut host, &binding.id, Gesture::Start { value: 0. }, rev)
            .unwrap();
        routes
            .gesture(&mut host, &binding.id, Gesture::Update { value: 1. }, rev)
            .unwrap();
        routes
            .gesture(
                &mut host,
                &binding.id,
                Gesture::Update {
                    value: sample.value,
                },
                rev,
            )
            .unwrap();
        routes
            .gesture(&mut host, &binding.id, Gesture::End, rev)
            .unwrap();
        let hz = binding.read(host.engine.project()).unwrap().1;
        assert!((hz - want).abs() < 1e-12);
    }
    let rev = host.engine.revision();
    let Target::Public(reference) = binding.target.clone() else {
        panic!()
    };
    let rev = host
        .edit_parameter(
            ParameterEdit::Set {
                reference,
                value: 1.2,
            },
            rev,
        )
        .unwrap();
    for _ in 0..2 {
        assert_eq!(
            routes
                .gesture(&mut host, &binding.id, Gesture::Start { value: 1. }, rev)
                .unwrap(),
            Effect::Unreachable
        );
        routes.disconnect(&mut host, "mpd218").unwrap();
        assert_eq!(host.engine.revision(), rev);
        assert_eq!(binding.read(host.engine.project()).unwrap().1, 1.2);
    }
}
