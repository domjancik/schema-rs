use schema_rs::{
    bindings as b, engine::Command, model::Project, parameters::*, runtime::EngineSession, scenic,
    surface,
};
use serde_json::{json, Value};
fn target() -> ParameterRef {
    ParameterRef {
        instance: "desk".into(),
        parameter: "control".into(),
    }
}
fn setup(behavior: &str, key: &str) -> EngineSession {
    let mut p = Project::demo();
    p.output.enabled = false;
    let root = &mut p.content.get_mut("fixture-1").unwrap()[0]
        .as_mut()
        .unwrap()
        .root;
    *root = scenic::new_node(behavior, root.id).unwrap();
    let id = root.id;
    root.properties.remove(key);
    let definition = suggest_definition(root, key).unwrap();
    let mut s = EngineSession::new(p).unwrap();
    s.edit_parameter(
        ParameterEdit::Expose {
            reference: target(),
            fixture: "fixture-1".into(),
            layer: 0,
            owner: id,
            node: id,
            definition,
        },
        0,
    )
    .unwrap();
    assert!(s.publication().project.content["fixture-1"][0]
        .as_ref()
        .unwrap()
        .root
        .properties
        .contains_key(key));
    s
}
fn button(action: ButtonAction) -> Button {
    Button {
        component: None,
        action,
    }
}
fn val(s: &EngineSession) -> Value {
    s.parameter_catalogue()[0].typed_value.clone().unwrap()
}
fn press(s: &mut EngineSession, b: &Button) {
    let r = s.publication().snapshot.revision;
    let v = s.parameter_button("touch", target(), b, true, r).unwrap();
    assert_eq!(
        s.parameter_button("touch", target(), b, true, v).unwrap(),
        v
    );
    s.parameter_button("touch", target(), b, false, r).unwrap();
}
#[test]
fn all_catalog_defaults_can_be_suggested() {
    let mut missing = vec![];
    for item in scenic::catalog() {
        let n = scenic::new_node(item.key, 1).unwrap();
        for key in n.properties.keys() {
            if suggest_definition(&n, key).is_none() {
                missing.push(format!("{}.{key}", item.key))
            }
        }
    }
    assert!(missing.is_empty(), "{missing:?}");
}
#[test]
fn sparse_typed_values_round_trip() {
    for (behavior, key, kind, value, invalid) in [
        (
            "Create.Color",
            "Dim by incoming value",
            "bool",
            json!(true),
            json!(1),
        ),
        ("Create.Value.LFO", "Type", "enum", json!(2), json!(3)),
        (
            "Create.Value.Counter",
            "Maximum",
            "integer",
            json!(9),
            json!(1.5),
        ),
        (
            "Create.Color",
            "Color",
            "color",
            json!("#55001188"),
            json!("no"),
        ),
        (
            "Create.Position",
            "Position",
            "vector",
            json!([1, 2, 3]),
            json!([1, 2]),
        ),
        ("Script.Value", "Code", "string", json!("0.5"), json!(true)),
        (
            "Spatial.System.Fire",
            "Emitters",
            "json",
            json!(["fire"]),
            json!([3]),
        ),
    ] {
        let mut s = setup(behavior, key);
        assert_eq!(s.parameter_catalogue()[0].kind, kind);
        let before = s.publication().project;
        let write = |v| ParameterEdit::SetTyped {
            reference: target(),
            value: v,
        };
        assert!(s.edit_parameter(write(invalid), 1).is_err(), "{kind}");
        assert_eq!(s.publication().project, before);
        s.edit_parameter(write(value.clone()), 1).unwrap();
        let reopened = EngineSession::new(
            serde_json::from_value(serde_json::to_value(s.publication().project).unwrap()).unwrap(),
        )
        .unwrap();
        assert_eq!(val(&reopened), value, "{kind}");
        s.command(Command::Undo, Some(2)).unwrap();
        assert_eq!(s.publication().project, before);
    }
}
#[test]
fn surface_hold_evaluates_and_releases_without_history() {
    let mut s = setup("Create.Color", "Color");
    let hold = button(ButtonAction::Hold {
        value: json!("#FF0000"),
    });
    let surface = surface::parse(
        &json!({"name":"desk","stack":{"Surface":{"in":[{"Button":{"Target":target(),"Action":hold}}]}}}).to_string(),
    )
    .unwrap();
    let b = surface::button(&surface.root.children[0]).unwrap();
    let history = s.history();
    let project = s.publication().project;
    let original = s.advance(0.1).unwrap().snapshot.fixtures[0]
        .result
        .colors
        .clone();
    s.parameter_button("a", target(), &b, true, 1).unwrap();
    assert!(s.parameter_button("b", target(), &b, true, 1).is_err());
    assert_ne!(
        s.advance(0.1).unwrap().snapshot.fixtures[0].result.colors,
        original
    );
    assert_eq!(s.publication().project, project);
    s.cancel_parameter_buttons("a");
    assert_eq!(
        s.advance(0.1).unwrap().snapshot.fixtures[0].result.colors,
        original
    );
    assert_eq!(history, s.history());
}
#[test]
fn edges_clamping_cycles_and_components() {
    let mut s = setup("Create.Value.LFO", "Type");
    for i in [1, 2, 0] {
        press(&mut s, &button(ButtonAction::Cycle));
        assert_eq!(val(&s), json!(i))
    }
    let mut s = setup("Create.Color", "Color");
    press(
        &mut s,
        &Button {
            component: Some(3),
            action: ButtonAction::Step { delta: -0.5 },
        },
    );
    assert_eq!(val(&s), json!("#FFFFFF80"));
    let mut s = setup("Create.Position", "Position");
    press(
        &mut s,
        &Button {
            component: Some(1),
            action: ButtonAction::Step { delta: 0.5 },
        },
    );
    assert_eq!(scenic::vector(&val(&s)).unwrap(), [0., 0.5, 0.]);
    let mut s = setup("Create.Value.Counter", "Maximum");
    s.parameter_gesture("knob", target(), 1, Gesture::Begin { value: 5.6 }, 1)
        .unwrap();
    assert_eq!(s.parameter_catalogue()[0].value, Some(6.));
    s.parameter_gesture("knob", target(), 2, Gesture::End { value: 5.6 }, 1)
        .unwrap();
    assert_eq!(val(&s), json!(6));
    let mut s = setup("Create.Value.LFO", "Period");
    press(&mut s, &button(ButtonAction::Step { delta: 20. }));
    assert_eq!(val(&s), json!(2.));
    press(&mut s, &button(ButtonAction::Step { delta: 1. }));
    assert_eq!(s.publication().snapshot.revision, 2);
}
#[test]
fn midi_note_hold_loss_and_toggle_press_only() {
    for hold in [false, true] {
        let mut s = setup("Create.Value.LFO", "Period");
        let action = if hold {
            ButtonAction::Hold { value: json!(0.5) }
        } else {
            ButtonAction::Toggle {
                a: json!(1.),
                b: json!(0.5),
            }
        };
        let binding = b::Binding {
            id: "flash".into(),
            source: b::Source {
                device: "mpd218".into(),
                control: "P1".into(),
            },
            target: b::Target::Button {
                reference: target(),
                button: button(action),
            },
            range: None,
            log: None,
        };
        let cmd = b::assign(&s.publication().project, binding).unwrap();
        s.command(cmd, Some(1)).unwrap();
        let mut midi = b::MidiInput::mpd218();
        let mut rt = b::Runtime::default();
        let packet = |sequence| b::MidiPacket {
            generation: 1,
            sequence,
            origin: b::Origin::Input,
            bytes: [0x90, 36, 127],
        };
        let start = midi.feed(packet(1)).unwrap();
        midi.fixed(&mut s, &mut rt, start, 2).unwrap();
        assert!(midi.feed(packet(2)).is_none());
        assert_eq!(val(&s), json!(0.5));
        midi.disconnect(&mut s, &mut rt).unwrap();
        if !hold {
            s.command(Command::Undo, Some(3)).unwrap();
        }
        assert_eq!(val(&s), json!(1.));
    }
}

#[test]
fn bank_loss_releases_a_held_boolean() {
    use schema_rs::performance::banks::*;
    let mut s = setup("Create.Color", "Dim by incoming value");
    let device = "mpd218";
    let mapping = b::Binding {
        id: "gate".into(),
        source: b::Source {
            device: device.into(),
            control: "P1".into(),
        },
        target: b::Target::Button {
            reference: target(),
            button: button(ButtonAction::Hold { value: json!(true) }),
        },
        range: None,
        log: None,
    };
    let cmd = b::assign(&s.publication().project, mapping).unwrap();
    s.command(cmd, Some(1)).unwrap();
    let plans:Plans=serde_json::from_value(json!({"version":1,"devices":{"mpd218":{"pins":{},"banks":[{"id":"a","controls":{"P1":{"fixed":"gate"}}}]}}})).unwrap();
    plans.save(&mut s, 2).unwrap();
    let owner = Owner {
        name: "test",
        grant_epoch: 1,
    };
    s.open_bank_device(device, owner, None).unwrap();
    s.refresh_bank(device, owner).unwrap();
    let before = s.history();
    let epoch = s.bank_router(device).unwrap().epoch();
    s.bank_input(
        device,
        Input {
            control: "P1",
            origin: b::Origin::Input,
            grant_epoch: 1,
            epoch,
            sequence: 1,
            gesture: b::Gesture::Start { value: 1. },
            expected: 3,
        },
    )
    .unwrap();
    assert_eq!(val(&s), json!(true));
    s.change_bank(device, Change::Loss).unwrap();
    assert_eq!(val(&s), json!(false));
    assert_eq!(s.history(), before);
}

#[test]
fn pressing_another_button_does_not_release_a_hold() {
    let mut s = setup("Create.Color", "Color");
    let other = ParameterRef {
        instance: "desk".into(),
        parameter: "dim".into(),
    };
    let p = s.publication();
    let root = &p.project.content["fixture-1"][0].as_ref().unwrap().root;
    let definition = suggest_definition(root, "Dim by incoming value").unwrap();
    s.edit_parameter(
        ParameterEdit::Expose {
            reference: other.clone(),
            fixture: "fixture-1".into(),
            layer: 0,
            owner: root.id,
            node: root.id,
            definition,
        },
        1,
    )
    .unwrap();
    let hold = button(ButtonAction::Hold {
        value: json!("#00FF00"),
    });
    let toggle = button(ButtonAction::Cycle);
    s.parameter_button("left", target(), &hold, true, 2)
        .unwrap();
    s.parameter_button("right", other.clone(), &toggle, true, 2)
        .unwrap();
    s.advance(0.1).unwrap();
    assert_eq!(val(&s), json!("#00FF00"));
    s.parameter_button("left", target(), &hold, false, 2)
        .unwrap();
    assert_eq!(val(&s), json!("#ffffff"));
    assert_eq!(s.parameter_catalogue()[1].typed_value, Some(json!(true)));
}

#[test]
fn frequency_toggle_survives_reciprocal_rounding() {
    let mut s = setup("Create.Value.LFO", "Period");
    let toggle = button(ButtonAction::Toggle {
        a: json!(0.9),
        b: json!(0.3),
    });
    for expected in [0.9, 0.3, 0.9, 0.3] {
        press(&mut s, &toggle);
        assert!((val(&s).as_f64().unwrap() - expected).abs() < 1e-15);
    }
    assert_eq!(s.publication().snapshot.revision, 5);
}

#[test]
fn remote_access_checks_whole_stack() {
    let s = setup("Create.Value.LFO", "Period");
    let d = &s.parameter_catalogue()[0];
    let mut p = s.publication().project;
    assert!(remote_writable(&p, d));
    let mut blocked = d.clone();
    blocked.writable = false;
    assert!(!remote_writable(&p, &blocked));
    let root = &mut p.content.get_mut("fixture-1").unwrap()[0]
        .as_mut()
        .unwrap()
        .root;
    root.drivers.insert(
        "Period".into(),
        scenic::new_node("Setup.Pixels.Circle", 555).unwrap(),
    );
    assert!(!remote_writable(&p, d));
    let setup_session = setup("Setup.Pixels.Circle", "Radius");
    let d = &setup_session.parameter_catalogue()[0];
    assert!(d.writable);
    assert!(!remote_writable(&setup_session.publication().project, d));
}
