use schema_rs::{
    bindings::*,
    engine::Command,
    instrument_package::breathing_demo,
    performance::banks::{Assignment, Bank, Plan, Plans},
    runtime::EngineSession,
    surface,
};
use std::collections::BTreeMap;
fn custom() -> Profile {
    Profile::from_json(r#"{"version":1,"id":"desk","label":"Test desk","matches":["Port A"],"extent":[5,2],"controls":[
 {"id":"K1","label":"Speed","xy":[1,0],"size":[2,2],"message":{"absolute":71},"channel":16},
 {"id":"trigger","label":"Hit","xy":[3,0],"message":{"note":71},"channel":16},
 {"id":"X","label":"Axis","xy":[4,1],"message":"axis","axis":3}
 ]}"#).unwrap()
}
fn edit(s: &mut EngineSession, e: ProfileEdit) {
    let p = s.publication();
    let cmd = profile_edit(&p.project, e).unwrap();
    s.command(cmd, Some(p.snapshot.revision)).unwrap();
}
#[test]
fn custom_geometry_and_packet_rules() {
    for p in profiles(None).unwrap() {
        p.validate().unwrap()
    }
    let p = custom();
    assert_eq!(
        surface::replica(&p, [500., 100.]).unwrap()[0].bounds,
        [100., 0., 200., 100.]
    );
    assert_eq!(p.axis_at(3, -0.5, Origin::Input).unwrap().value, 0.25);
    assert!(p.axis(0., Origin::Input).is_none());
    let mut midi = MidiInput::new(p).unwrap();
    let packet = |sequence, bytes| MidiPacket {
        generation: 1,
        sequence,
        bytes,
        origin: Origin::Input,
    };
    assert!(midi.learn(packet(1, [0xb0, 71, 0])).is_none());
    let first = packet(2, [0xbf, 71, 0]);
    assert_eq!(
        midi.learn(first).unwrap(),
        Source {
            device: "desk".into(),
            control: "K1".into()
        }
    );
    assert!(midi.feed(first).is_none());
    assert!(matches!(
        midi.feed(packet(3, [0xbf, 71, 127])).unwrap().gesture,
        Gesture::Start { value: 1. }
    ));
    assert!(matches!(
        midi.feed(packet(4, [0xbf, 71, 0])).unwrap().gesture,
        Gesture::Update { value: 0. }
    ));
    assert!(midi.finish(1, 5, "K1").is_some());
    assert_eq!(
        midi.feed(packet(6, [0x9f, 71, 96])).unwrap().source.control,
        "trigger"
    );
    assert!(matches!(
        midi.feed(packet(7, [0x8f, 71, 64])).unwrap().gesture,
        Gesture::End
    ));
}
#[test]
fn recognition_copy_switch_and_undo() {
    let mut s = EngineSession::new(breathing_demo().unwrap().project).unwrap();
    let p = custom();
    edit(&mut s, ProfileEdit::Import(p.clone()));
    let a = s.publication().project.authoring;
    assert_eq!(recognize(a.as_ref(), " port A ").unwrap(), Some(p.clone()));
    assert_eq!(resolve_profile(a.as_ref(), "other").unwrap(), None);
    let mut other = p.clone();
    other.id = "other".into();
    edit(&mut s, ProfileEdit::Import(other));
    assert!(recognize(s.publication().project.authoring.as_ref(), "port a").is_err());
    edit(&mut s, ProfileEdit::Select(p.id.clone()));
    assert_eq!(
        resolve_profile(s.publication().project.authoring.as_ref(), "port a").unwrap(),
        Some(p.clone())
    );
    let mut updated = p.clone();
    updated.controls[0].label = "Rate".into();
    edit(&mut s, ProfileEdit::Replace(updated.clone()));
    assert_eq!(
        active_profile(s.publication().project.authoring.as_ref()).unwrap(),
        updated
    );
    s.command(Command::Undo, Some(4)).unwrap();
    assert_eq!(
        active_profile(s.publication().project.authoring.as_ref()).unwrap(),
        p
    );
    edit(&mut s, ProfileEdit::Delete(p.id));
    assert_eq!(
        active_profile(s.publication().project.authoring.as_ref()).unwrap(),
        active_profile(None).unwrap()
    );
}
#[test]
fn invalid_import_and_orphans_leave_history_alone() {
    let mut bundle = breathing_demo().unwrap();
    let mut s = EngineSession::new(bundle.project.clone()).unwrap();
    let p = custom();
    edit(&mut s, ProfileEdit::Import(p.clone()));
    edit(&mut s, ProfileEdit::Select(p.id.clone()));
    let project = s.publication().project;
    let mut list = assignments(&project).unwrap();
    let mut b = list
        .iter()
        .find(|b| b.source.control == "K1")
        .unwrap()
        .clone();
    b.source.device = p.id.clone();
    b.id = "custom-rate".into();
    list.push(b);
    s.command(store(&project, list.clone()).unwrap(), Some(2))
        .unwrap();
    let project = s.publication().project;
    assert!(profile_edit(&project, ProfileEdit::Delete(p.id.clone())).is_err());
    let mut plans = Plans::read(&project).unwrap().unwrap();
    plans.devices.insert(
        p.id.clone(),
        Plan {
            pins: BTreeMap::from([("K1".into(), "custom-rate".into())]),
            banks: vec![Bank {
                id: "first".into(),
                controls: BTreeMap::from([("trigger".into(), Assignment::Fixed("pending".into()))]),
            }],
        },
    );
    plans.save(&mut s, 3).unwrap();
    let project = s.publication().project;
    let before = s.history();
    for change in 0..7 {
        let mut bad = p.clone();
        match change {
            0 => bad.controls[1].xy = [2, 1],
            1 => bad.controls[1].id = "K1".into(),
            2 => bad.controls[1].message = Message::Absolute(71),
            3 => bad.controls[1].channel = 0,
            4 => bad.controls[1].message = Message::Note(128),
            5 => bad.controls[1].id = "missing".into(),
            _ => bad.controls[0].id = "missing".into(),
        }
        assert!(profile_edit(&project, ProfileEdit::Replace(bad)).is_err());
    }
    assert!(profile_edit(&project, ProfileEdit::Import(p.clone())).is_err());
    assert_eq!(before, s.history());
    bundle.project = project;
    let reopened: schema_rs::bundle::Bundle =
        serde_json::from_slice(&serde_json::to_vec(&bundle).unwrap()).unwrap();
    let restored = EngineSession::new(reopened.project)
        .unwrap()
        .publication()
        .project;
    assert_eq!(active_profile(restored.authoring.as_ref()).unwrap(), p);
    assert_eq!(assignments(&restored).unwrap(), list);
    assert_eq!(Plans::read(&restored).unwrap(), Some(plans));
}

#[test]
fn switching_while_moving_cancels_before_reusing_the_same_control_id() {
    let project =
        serde_json::from_str(include_str!("../examples/instruments/breathing-speed.json")).unwrap();
    let mut s = EngineSession::new(project).unwrap();
    let mut midi = MidiInput::new(active_profile(None).unwrap()).unwrap();
    let mut rt = Runtime::default();
    let history = s.history();
    for (sequence, value) in [(1, 0), (2, 127)] {
        let m = midi
            .feed(MidiPacket {
                generation: 1,
                sequence,
                origin: Origin::Input,
                bytes: [0xb0, 1, value],
            })
            .unwrap();
        midi.fixed(&mut s, &mut rt, m, 0).unwrap();
    }
    assert_eq!(s.parameter_catalogue()[0].value, Some(0.8));
    let generation = midi.switch_profile(&mut s, &mut rt, custom()).unwrap();
    assert_eq!(s.parameter_catalogue()[0].value, Some(0.25));
    assert_eq!(s.history(), history);
    let queued = MidiPacket {
        generation: 1,
        sequence: 3,
        origin: Origin::Input,
        bytes: [0xbf, 71, 64],
    };
    assert!(midi.feed(queued).is_none());
    let movement = midi
        .feed(MidiPacket {
            generation,
            ..queued
        })
        .unwrap();
    assert_eq!(movement.source.device, "desk");
    assert_eq!(movement.source.control, "K1");
}

#[test]
fn delete_prunes_only_empty_device_plans_and_undo_restores_selection() {
    for keep_other in [true, false] {
        let mut s = EngineSession::new(breathing_demo().unwrap().project).unwrap();
        edit(&mut s, ProfileEdit::Import(custom()));
        edit(&mut s, ProfileEdit::Select("desk".into()));
        let mut plans = Plans::read(&s.publication().project).unwrap().unwrap();
        if !keep_other {
            plans.devices.clear();
        }
        let expected = keep_other.then(|| plans.clone());
        plans.devices.insert(
            "desk".into(),
            Plan {
                pins: BTreeMap::new(),
                banks: ["a", "b"]
                    .map(|id| Bank {
                        id: id.into(),
                        controls: BTreeMap::new(),
                    })
                    .to_vec(),
            },
        );
        plans.save(&mut s, 2).unwrap();
        let before = s.publication().project;
        edit(&mut s, ProfileEdit::Delete("desk".into()));
        assert_eq!(Plans::read(&s.publication().project).unwrap(), expected);
        s.command(Command::Undo, Some(4)).unwrap();
        assert_eq!(s.publication().project, before);
        plans.devices.get_mut("desk").unwrap().banks[1]
            .controls
            .insert("K1".into(), Assignment::Fixed("rate".into()));
        plans.save(&mut s, 5).unwrap();
        let err = profile_edit(&s.publication().project, ProfileEdit::Delete("desk".into()))
            .err()
            .unwrap();
        assert!(err.contains("desk") && err.contains("bank"), "{err}");
        let d = plans.devices.get_mut("desk").unwrap();
        d.banks[1].controls.clear();
        d.pins.insert("K1".into(), "rate".into());
        plans.save(&mut s, 6).unwrap();
        let err = profile_edit(&s.publication().project, ProfileEdit::Delete("desk".into()))
            .err()
            .unwrap();
        assert!(err.contains("desk") && err.contains("pin"), "{err}");
    }
}
