use schema_rs::{engine::Command, model::Project, parameters::*, runtime::EngineSession, scenic};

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
fn set(value: f64) -> ParameterEdit {
    ParameterEdit::Set {
        reference: reference(),
        value,
    }
}
#[test]
fn nested_lfo_round_trip_and_recovery() {
    let mut s = EngineSession::new(Project::demo()).unwrap();
    let start = s.publication().snapshot.revision;
    let r = s.edit_parameter(expose(), start).unwrap();
    assert!(s.edit_parameter(set(1.2), start).is_err());
    assert!(s.edit_parameter(set(0.), r).is_err());
    let r = s
        .edit_parameter(
            ParameterEdit::Rename {
                reference: reference(),
                label: "Pulse".into(),
            },
            r,
        )
        .unwrap();
    let r = s.edit_parameter(set(1.2), r).unwrap();
    let p = s.publication().project;
    let d = catalogue(&p).remove(0);
    assert_eq!(d.value, Some(1.2));
    assert_eq!(d.label, "Pulse");
    let stack = p.content["fixture-1"][0].clone().unwrap();
    assert_eq!(
        stack.root.find(d.node.unwrap()).unwrap().properties["Period"],
        1. / 1.2
    );
    let mut copy = scenic::parse(&scenic::encode(&stack).unwrap()).unwrap();
    remap_copy(&mut copy.root, || Ok("wash-b".into())).unwrap();
    copy.root.reidentify(&mut 90);
    let r = s
        .command(
            Command::ReplaceLayer {
                fixture: d.fixture.clone(),
                layer: 1,
                stack: Some(copy),
            },
            Some(r),
        )
        .unwrap();
    let r = s.edit_parameter(set(0.5), r).unwrap();
    let saved = serde_json::to_string(&s.publication().project).unwrap();
    let mut s = EngineSession::new(serde_json::from_str(&saved).unwrap()).unwrap();
    let p = s.publication();
    assert_eq!(
        catalogue(&p.project)
            .iter()
            .map(|d| d.value.unwrap())
            .collect::<Vec<_>>(),
        [0.5, 1.2]
    );
    assert!(r > start);
    let r = s
        .command(
            Command::SetDriver {
                fixture: d.fixture,
                layer: 0,
                node: d.owner,
                key: "Value".into(),
                driver: None,
            },
            Some(p.snapshot.revision),
        )
        .unwrap();
    assert!(catalogue(&s.publication().project)[0].reason.is_some());
    assert!(s.edit_parameter(set(0.2), r).is_err());
    s.command(Command::Undo, Some(r)).unwrap();
    assert_eq!(catalogue(&s.publication().project)[0].value, Some(0.5));
}

#[test]
fn stale_missing_and_ambiguous_commands_are_atomic() {
    let mut s = EngineSession::new(Project::demo()).unwrap();
    let unchecked = Command::Parameter { edit: expose() };
    assert!(s
        .command(
            Command::Batch {
                commands: vec![unchecked]
            },
            None
        )
        .is_err());
    let rev = s.edit_parameter(expose(), 0).unwrap();
    let original = s.publication().project;
    assert!(s.edit_parameter(expose(), rev).is_err());
    let mut copy = original.content["fixture-1"][0].clone().unwrap();
    assert!(s
        .command(
            Command::ReplaceLayer {
                fixture: "fixture-1".into(),
                layer: 1,
                stack: Some(copy.clone())
            },
            Some(rev)
        )
        .is_err());
    let d = &catalogue(&original)[0];
    let lfo = copy.root.find_mut(d.node.unwrap()).unwrap();
    lfo.instrument = None;
    // Same behavior, label, position and numeric ID. No public anchor.
    let rev = s
        .command(
            Command::ReplaceLayer {
                fixture: d.fixture.clone(),
                layer: 0,
                stack: Some(copy),
            },
            Some(rev),
        )
        .unwrap();
    assert!(catalogue(&s.publication().project)[0].node.is_none());
    assert!(s.edit_parameter(set(0.3), rev).is_err());
    assert!(s
        .edit_parameter(
            ParameterEdit::Repair {
                reference: reference(),
                node: d.owner
            },
            rev
        )
        .is_err());
    let rev = s
        .edit_parameter(
            ParameterEdit::Repair {
                reference: reference(),
                node: d.node.unwrap(),
            },
            rev,
        )
        .unwrap();
    let rev = s.edit_parameter(set(0.3), rev).unwrap();
    assert_eq!(catalogue(&s.publication().project)[0].value, Some(0.3));
    let rev = s
        .edit_parameter(
            ParameterEdit::Unexpose {
                reference: reference(),
            },
            rev,
        )
        .unwrap();
    assert!(catalogue(&s.publication().project).is_empty());
    assert!(!serde_json::to_string(&s.publication().project)
        .unwrap()
        .contains("\"instrument\""));
    assert!(s.edit_parameter(set(1.), rev).is_err());
}

#[test]
fn driven_period_is_read_only_and_native_edits_are_visible() {
    let mut s = EngineSession::new(Project::demo()).unwrap();
    let rev = s.edit_parameter(expose(), 0).unwrap();
    let d = catalogue(&s.publication().project).remove(0);
    let period = |x: f64| Command::SetProperty {
        fixture: d.fixture.clone(),
        layer: 0,
        node: d.node.unwrap(),
        key: "Period".into(),
        value: serde_json::json!(x),
    };
    assert!(s.command(period(0.), Some(rev)).is_err());
    assert_eq!(s.publication().snapshot.revision, rev);
    assert_eq!(catalogue(&s.publication().project)[0].value, Some(0.25));
    let rev = s.command(period(5.), Some(rev)).unwrap();
    let rev = s
        .command(
            Command::SetDriver {
                fixture: d.fixture.clone(),
                layer: 0,
                node: d.node.unwrap(),
                key: "Period".into(),
                driver: Some(scenic::new_node("Create.Value", 1).unwrap()),
            },
            Some(rev),
        )
        .unwrap();
    let base = catalogue(&s.publication().project).remove(0);
    assert_eq!(base.value, Some(0.2));
    assert!(!base.writable && base.reason.unwrap().contains("Driven"));
    assert!(s.edit_parameter(set(1.), rev).is_err());
    assert_eq!(s.publication().snapshot.revision, rev);
}

#[test]
fn reorder_and_move_keep_the_reference() {
    let mut s = EngineSession::new(Project::demo()).unwrap();
    let rev = s.edit_parameter(expose(), 0).unwrap();
    let mut another = expose();
    let ParameterEdit::Expose {
        reference: other,
        definition,
        node,
        ..
    } = &mut another
    else {
        unreachable!()
    };
    other.parameter = "minimum".into();
    let p = s.publication().project;
    let mut stack = p.content["fixture-1"][0].clone().unwrap();
    *node = stack.root.drivers["Value"].children[0].id;
    *definition = Definition {
        label: "Floor".into(),
        min: 0.,
        max: 1.,
        default: 0.25,
        curve: Curve::Linear,
        target: Target::Scalar {
            behavior: "Modify.Value.Map".into(),
            key: "Minimum".into(),
            unit: "".into(),
        },
    };
    let rev = s.edit_parameter(another, rev).unwrap();
    let rev = s
        .edit_parameter(
            ParameterEdit::Reorder {
                reference: reference(),
                order: 1,
            },
            rev,
        )
        .unwrap();
    stack = s.publication().project.content["fixture-1"][0]
        .clone()
        .unwrap();
    stack
        .root
        .drivers
        .get_mut("Value")
        .unwrap()
        .children
        .swap(0, 1);
    let stack = scenic::parse(&scenic::encode(&stack).unwrap()).unwrap();
    let rev = s
        .command(
            Command::ReplaceLayer {
                fixture: "fixture-1".into(),
                layer: 0,
                stack: Some(stack),
            },
            Some(rev),
        )
        .unwrap();
    s.edit_parameter(set(0.4), rev).unwrap();
    let rows = catalogue(&s.publication().project);
    assert_eq!(rows[1].reference, reference());
    assert_eq!(rows[1].value, Some(0.4));
    assert_eq!(rows[0].value, Some(0.25));
}

#[test]
fn public_frequency_controls_the_running_lfo_after_session_restore() {
    let mut s = EngineSession::new(Project::demo()).unwrap();
    let rev = s.edit_parameter(expose(), 0).unwrap();
    let rev = s.edit_parameter(set(1.2), rev).unwrap();
    let mut restored = EngineSession::decode_session(&s.encode_session().unwrap()).unwrap();
    let desc = catalogue(&restored.publication().project).remove(0);
    let key = format!("0/{}", desc.node.unwrap());
    for _ in 0..3 {
        let frame = restored.advance(0.1).unwrap();
        assert!(!frame.project.output.enabled);
        assert_eq!(frame.snapshot.revision, rev);
        let sample = frame.snapshot.fixtures[0].nodes[&key].value.unwrap();
        let expected = 0.5 - 0.5 * (frame.snapshot.time * 1.2 * std::f64::consts::TAU).cos();
        assert!((sample - expected).abs() < 1e-9);
    }
}
