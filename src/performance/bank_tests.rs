use super::*;

fn mpd218() -> Plan {
    serde_json::from_str(r#"{
      "pins":{"K6":"master"},
      "banks":[
        {"id":"motion","controls":{"K1":{"selected":{"a":"a-speed","b":"b-speed"}},"P1":{"fixed":"flash"}}},
        {"id":"looks","controls":{"P1":{"fixed":"recall"}}}
      ]
    }"#).unwrap()
}

fn route(r: &mut Router, seq: u64, control: &str, edge: Edge) -> Option<String> {
    r.route(r.epoch(), seq, Origin::Input, control, edge)
        .map(str::to_owned)
}

#[test]
fn held_pad_never_becomes_a_recall_and_pins_survive() {
    let mut r = Router::new(mpd218(), "desk", 42).unwrap();
    assert!(r.select("phone", Some("a")).is_err());
    assert_eq!(r.binding("K1"), None);
    r.select("desk", Some("a")).unwrap();
    assert_eq!(r.binding("K1"), Some("a-speed"));
    assert_eq!(r.select("desk", Some("b")).unwrap(), ["a-speed"]);
    assert_eq!(r.binding("K1"), Some("b-speed"));
    assert_eq!(route(&mut r, 1, "P1", Edge::Down).as_deref(), Some("flash"));
    let old = r.epoch();
    assert_eq!(r.switch("desk", "looks").unwrap(), ["b-speed", "flash"]);
    assert_eq!(r.binding("K6"), Some("master"));
    assert_eq!(r.route(old, 2, Origin::Input, "P1", Edge::Down), None);
    assert_eq!(route(&mut r, 3, "P1", Edge::Down), None);
    assert_eq!(route(&mut r, 4, "P1", Edge::Up), None);
    assert_eq!(
        route(&mut r, 5, "P1", Edge::Down).as_deref(),
        Some("recall")
    );
    assert_eq!(route(&mut r, 5, "P1", Edge::Up), None);
    assert_eq!(route(&mut r, 6, "P1", Edge::Up).as_deref(), Some("recall"));
}

#[test]
fn loss_and_recall_invalidate_queued_input_even_on_pins() {
    let mut r = Router::new(mpd218(), "desk", 7).unwrap();
    r.select("desk", Some("a")).unwrap();
    let old = r.epoch();
    route(&mut r, 1, "P1", Edge::Down);
    assert_eq!(r.disconnect(), ["a-speed", "master", "flash"]);
    assert_eq!(r.binding("K6"), None);
    assert!(r.select("desk", Some("b")).is_err());
    r.reconnect();
    assert_eq!(r.binding("K1"), None);
    assert_eq!(route(&mut r, 1, "P1", Edge::Down), None);
    assert_eq!(r.route(old, 2, Origin::Input, "K6", Edge::Continuous), None);
    let before = r.epoch();
    assert!(r.recall().contains(&"master".to_string()));
    assert_eq!(
        r.route(before, 3, Origin::Input, "K6", Edge::Continuous),
        None
    );
}

#[test]
fn feedback_is_capture_only_and_never_enters_input() {
    let mut r = Router::new(mpd218(), "desk", 1).unwrap();
    assert!(r.feedback("K6", None, Some(0.5)).is_none());
    assert!(r.feedback("K6", Some(Output::Ring), None).is_none());
    let echo = r.feedback("K6", Some(Output::Ring), Some(0.5)).unwrap();
    assert_eq!(
        r.route(echo.epoch, 1, echo.origin, &echo.control, Edge::Continuous),
        None
    );
    assert_eq!(
        route(&mut r, 1, "K6", Edge::Continuous).as_deref(),
        Some("master")
    );
}

#[test]
fn ordered_plan_roundtrips_and_fails_closed() {
    let mut p = mpd218();
    assert_eq!(
        serde_json::from_slice::<Plan>(&serde_json::to_vec(&p).unwrap()).unwrap(),
        p
    );
    p.banks.reverse();
    let mut r = Router::new(p.clone(), "desk", 7).unwrap();
    assert_eq!(r.bank(), "looks");
    assert!(r.switch("desk", "missing").is_err());
    assert_eq!(r.bank(), "looks");
    p.pins.insert("P1".into(), "collision".into());
    assert!(Router::new(p, "desk", 7).is_err());
}

#[test]
fn rotating_grant_rejects_already_queued_input_at_unchanged_revision() {
    let mut project = crate::model::Project::demo();
    project.output.enabled = false;
    let host = crate::runtime::EngineSession::new(project).unwrap();
    let mut r = Router::new(mpd218(), "grant1", 3).unwrap();
    let queued = r.epoch();
    let revision = host.engine.revision();
    assert_eq!(route(&mut r, 1, "P1", Edge::Down).as_deref(), Some("flash"));
    assert!(r.rotate("grant2").unwrap().contains(&"flash".into()));
    assert!(r.select("grant1", Some("a")).is_err());
    assert_eq!(route(&mut r, 2, "K6", Edge::Continuous), None);
    assert!(r.refresh("grant1", &host).is_err());
    let frame = r.refresh("grant2", &host).unwrap();
    assert_eq!(frame.snapshot.revision, revision);
    assert_eq!(
        r.route(queued, 3, Origin::Input, "K6", Edge::Continuous),
        None
    );
    assert_eq!(route(&mut r, 4, "P1", Edge::Down), None);
    assert_eq!(
        route(&mut r, 5, "K6", Edge::Continuous),
        Some("master".into())
    );
}

#[test]
fn authored_plans_preserve_extensions_and_undo_in_one_step() {
    let mut p = crate::model::Project::demo();
    p.output.enabled = false;
    let mut host = crate::runtime::EngineSession::new(p).unwrap();
    let rev = host.engine.revision();
    let plans = Plans {
        version: 1,
        devices: BTreeMap::from([("mpd218".into(), mpd218())]),
    };
    let next = plans.save(&mut host, rev).unwrap();
    assert!(plans.save(&mut host, rev).is_err());
    let p = host.publication().project;
    let mut loaded: crate::model::Project =
        serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
    assert_eq!(Plans::read(&loaded).unwrap(), Some(plans.clone()));
    loaded
        .authoring
        .as_mut()
        .unwrap()
        .extra
        .insert("another".into(), serde_json::json!(32));
    let mut reopened = crate::runtime::EngineSession::new(loaded).unwrap();
    let rev = reopened.engine.revision();
    plans.save(&mut reopened, rev).unwrap();
    assert_eq!(
        reopened.publication().project.authoring.unwrap().extra["another"],
        32
    );
    host.command(crate::engine::Command::Undo, Some(next))
        .unwrap();
    assert_eq!(Plans::read(host.engine.project()).unwrap(), None);
}

#[test]
fn look_fade_exposes_only_the_incoming_speed_and_undo_restores_the_base() {
    use crate::{
        engine::Command,
        model::{ContentEntry, Project},
        parameters::*,
    };
    let mut p = Project::demo();
    p.output.enabled = false;
    let root = &p.content["fixture-1"][0].as_ref().unwrap().root;
    let reference = ParameterRef {
        instance: "a".into(),
        parameter: "speed".into(),
    };
    let expose = ParameterEdit::Expose {
        reference: reference.clone(),
        fixture: "fixture-1".into(),
        layer: 0,
        owner: root.id,
        node: root.drivers["Value"].children[0].children[0].id,
        definition: Definition::breathing_speed(),
    };
    let mut host = EngineSession::new(p).unwrap();
    let rev = host.edit_parameter(expose, 0).unwrap();
    let rev = host
        .edit_parameter(
            ParameterEdit::Set {
                reference: reference.clone(),
                value: 1.2,
            },
            rev,
        )
        .unwrap();
    let entry = ContentEntry {
        fixture: "fixture-1".into(),
        layer: 0,
        stack: host.engine.project().content["fixture-1"][0].clone(),
    };
    let rev = host
        .edit_parameter(
            ParameterEdit::Set {
                reference,
                value: 0.25,
            },
            rev,
        )
        .unwrap();
    let fade = Command::FadeContent {
        entries: vec![entry],
        duration: 1.,
    };
    let rev = host.command(fade.clone(), Some(rev)).unwrap();
    let frame = host.advance(0.1).unwrap();
    let list = catalogue(&frame.project);
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].value, Some(1.2));
    let rev = host.command(Command::Undo, Some(rev)).unwrap();
    assert_eq!(catalogue(host.engine.project())[0].value, Some(0.25));
    host.command(fade, Some(rev)).unwrap();
    assert_eq!(catalogue(host.engine.project())[0].value, Some(1.2));
}

#[test]
fn device_releases_real_live_pads_and_blocks_out_of_range_recall() {
    use crate::{
        bindings::*,
        model::Project,
        parameters::{catalogue, Definition, ParameterEdit, ParameterRef},
    };
    let mut p = Project::demo();
    p.output.enabled = false;
    let root = &p.content["fixture-1"][0].as_ref().unwrap().root;
    let reference = ParameterRef {
        instance: "a".into(),
        parameter: "speed".into(),
    };
    let expose = ParameterEdit::Expose {
        reference: reference.clone(),
        fixture: "fixture-1".into(),
        layer: 0,
        owner: root.id,
        node: root.drivers["Value"].children[0].children[0].id,
        definition: Definition::breathing_speed(),
    };
    let mut host = EngineSession::new(p).unwrap();
    let rev = host.edit_parameter(expose, 0).unwrap();
    let binding = |id: &str, control: &str, target: Target| Binding {
        id: id.into(),
        source: Source {
            device: "mpd218".into(),
            control: control.into(),
        },
        target,
        range: None,
        log: None,
    };
    let mut speed = binding("a-speed", "K1", Target::Public(reference.clone()));
    speed.range = Some([0.1, 0.8]);
    let command = store(
        host.engine.project(),
        vec![
            speed,
            binding("flash", "P1", Target::Live(Live::Pad { index: 5 })),
            binding("recall", "P1", Target::Live(Live::Pad { index: 6 })),
        ],
    )
    .unwrap();
    let rev = host.command(command, Some(rev)).unwrap();
    let rev = Plans {
        version: 1,
        devices: BTreeMap::from([("mpd218".into(), mpd218())]),
    }
    .save(&mut host, rev)
    .unwrap();
    let desk = Owner {
        name: "desk",
        grant_epoch: 10,
    };
    let renewed = Owner {
        name: "desk",
        grant_epoch: 11,
    };
    let mut d = Device::open(&host, "mpd218", desk).unwrap();
    let mut rt = Runtime::default();
    d.refresh(desk, &host).unwrap();
    d.change(&mut host, &mut rt, Change::Select(desk, Some("a")))
        .unwrap();
    let send = |d: &mut Device, h: &mut EngineSession, rt: &mut Runtime, seq, control, gesture| {
        let event = super::Input {
            grant_epoch: d.owner().grant_epoch,
            epoch: d.router().epoch(),
            sequence: seq,
            origin: Origin::Input,
            control,
            gesture,
            expected: h.engine.revision(),
        };
        d.dispatch(h, rt, event).unwrap()
    };
    let press = Gesture::Start { value: 1. };
    send(&mut d, &mut host, &mut rt, 1, "P1", press);
    assert!(host.engine.host().pads[&5]);
    assert_eq!(
        d.feedback(&host, "P1", Some(Output::PadLed))
            .unwrap()
            .unwrap()
            .normalized,
        1.
    );
    assert!(d
        .feedback(&host, "P1", Some(Output::Motor))
        .unwrap()
        .is_none());
    d.change(&mut host, &mut rt, Change::Bank(desk, "looks"))
        .unwrap();
    assert!(!host.engine.host().pads[&5]);
    assert_eq!(
        d.feedback(&host, "P1", Some(Output::PadLed))
            .unwrap()
            .unwrap()
            .normalized,
        0.
    );
    assert_eq!(send(&mut d, &mut host, &mut rt, 2, "P1", press), None);
    send(&mut d, &mut host, &mut rt, 3, "P1", Gesture::End);
    send(&mut d, &mut host, &mut rt, 4, "P1", press);
    assert!(host.engine.host().pads[&6]);
    d.change(&mut host, &mut rt, Change::Rotate(renewed))
        .unwrap();
    assert!(!host.engine.host().pads[&6]);
    assert_eq!(host.engine.revision(), rev);
    assert!(d.refresh(desk, &host).is_err());
    d.refresh(renewed, &host).unwrap();
    assert!(d
        .change(&mut host, &mut rt, Change::Bank(desk, "motion"))
        .is_err());
    let late = Input {
        grant_epoch: desk.grant_epoch,
        epoch: d.router().epoch(),
        sequence: 5,
        control: "P1",
        gesture: press,
        expected: rev,
        origin: Origin::Input,
    };
    assert_eq!(d.dispatch(&mut host, &mut rt, late).unwrap(), None);
    d.change(&mut host, &mut rt, Change::Bank(renewed, "motion"))
        .unwrap();
    d.change(&mut host, &mut rt, Change::Select(renewed, Some("a")))
        .unwrap();
    let before = d
        .feedback(&host, "K1", Some(Output::Ring))
        .unwrap()
        .unwrap();
    send(&mut d, &mut host, &mut rt, 5, "K1", press);
    send(
        &mut d,
        &mut host,
        &mut rt,
        6,
        "K1",
        Gesture::Update { value: 0. },
    );
    assert!(matches!(rt.state("a-speed").1, Effect::Preview(_)));
    let after = d
        .feedback(&host, "K1", Some(Output::Ring))
        .unwrap()
        .unwrap();
    assert_eq!(after.normalized, 0.);
    assert_eq!(host.parameter_catalogue()[0].value, Some(0.1));
    assert!(host
        .edit_parameter(
            ParameterEdit::Set {
                reference: reference.clone(),
                value: 1.2
            },
            rev
        )
        .is_err());
    d.change(&mut host, &mut rt, Change::Recall).unwrap();
    assert_eq!(host.parameter_catalogue()[0].value, Some(0.25));
    assert!(
        (Response {
            range: [0.1, 0.8],
            log: true
        }
        .map(before.normalized)
        .unwrap()
            - 0.25)
            .abs()
            < 1e-12
    );
    let rev = host
        .edit_parameter(
            ParameterEdit::Set {
                reference,
                value: 1.2,
            },
            rev,
        )
        .unwrap();
    d.change(&mut host, &mut rt, Change::Recall).unwrap();
    assert_eq!(rt.state("a-speed"), (None, Effect::Idle));
    assert_eq!(
        send(&mut d, &mut host, &mut rt, 7, "K1", press),
        Some(Effect::Unreachable)
    );
    assert!(d
        .feedback(&host, "K1", Some(Output::Motor))
        .unwrap()
        .is_none());
    d.change(&mut host, &mut rt, Change::Loss).unwrap();
    d.change(&mut host, &mut rt, Change::Reconnect).unwrap();
    assert_eq!(send(&mut d, &mut host, &mut rt, 1, "K1", press), None);
    d.refresh(renewed, &host).unwrap();
    d.change(&mut host, &mut rt, Change::Select(renewed, Some("a")))
        .unwrap();
    assert_eq!(
        send(&mut d, &mut host, &mut rt, 1, "K1", press),
        Some(Effect::Unreachable)
    );
    assert_eq!(host.engine.revision(), rev);
    assert_eq!(catalogue(host.engine.project())[0].value, Some(1.2));
}

#[test]
fn pending_release_cannot_strand_a_pinned_pad_across_epochs() {
    let mut plan = mpd218();
    plan.pins.insert("P2".into(), "white".into());
    let mut r = Router::new(plan, "desk", 45).unwrap();
    let old = r.epoch();
    assert_eq!(route(&mut r, 1, "P2", Edge::Down), Some("white".into()));
    let ids = r.switch("desk", "looks").unwrap();
    assert!(ids.contains(&"white".into()));
    assert!(!ids.contains(&"master".into()));
    assert_eq!(r.route(old, 2, Origin::Input, "P2", Edge::Up), None);
    assert_eq!(route(&mut r, 3, "P2", Edge::Down), None);
    assert_eq!(route(&mut r, 4, "P2", Edge::Up), None);
    assert_eq!(route(&mut r, 5, "P2", Edge::Down), Some("white".into()));
}

#[test]
fn generic_authoring_commands_cannot_install_unknown_bank_versions() {
    use crate::{
        engine::Command,
        model::{Authoring, Project},
    };
    let mut p = Project::demo();
    p.output.enabled = false;
    let mut host = EngineSession::new(p).unwrap();
    let authoring = Authoring {
        version: 1,
        palette: None,
        show: None,
        led: None,
        extra: BTreeMap::from([(KEY.into(), serde_json::json!({"version":2,"devices":{}}))]),
    };
    assert!(host
        .command(
            Command::SetAuthoring {
                authoring: Some(authoring)
            },
            Some(0)
        )
        .is_err());
    assert_eq!(host.engine.revision(), 0);
    assert_eq!(Plans::read(host.engine.project()).unwrap(), None);
}

fn bank_session() -> EngineSession {
    use crate::bindings::{store, Binding, Live, Source, Target};
    let mut p = crate::model::Project::demo();
    p.output.enabled = false;
    let mut s = EngineSession::new(p).unwrap();
    let assign = |id: &str, c: &str, signal: Live| Binding {
        id: id.into(),
        source: Source {
            device: "mpd218".into(),
            control: c.into(),
        },
        target: Target::Live(signal),
        range: None,
        log: None,
    };
    let bindings = vec![
        assign("flash", "P1", Live::Pad { index: 5 }),
        assign("recall", "P1", Live::Pad { index: 6 }),
        assign(
            "master",
            "K6",
            Live::Controller {
                index: 9,
                reset: Some(0.),
            },
        ),
    ];
    let rev = s
        .command(store(s.engine.project(), bindings).unwrap(), Some(0))
        .unwrap();
    Plans {
        version: 1,
        devices: BTreeMap::from([("mpd218".into(), mpd218())]),
    }
    .save(&mut s, rev)
    .unwrap();
    s
}

const DESK: Owner<'static> = Owner {
    name: "desk",
    grant_epoch: 4,
};
const DEVICE: &str = "mpd218";
fn press(s: &EngineSession, owner: Owner<'_>, n: u64) -> Input<'static> {
    Input {
        control: "P1",
        origin: Origin::Input,
        grant_epoch: owner.grant_epoch,
        epoch: s.bank_router(DEVICE).unwrap().epoch(),
        sequence: n,
        gesture: crate::bindings::Gesture::Start { value: 1. },
        expected: s.engine.revision(),
    }
}

#[test]
fn session_revokes_even_paused_and_rotates_without_replaying_a_pad() {
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    };
    let mut s = bank_session();
    let alive = Arc::new(AtomicBool::new(true));
    let flag = alive.clone();
    let lease = Lease::new(4, move || flag.load(Ordering::Acquire));
    s.open_bank_device(DEVICE, DESK, Some(lease)).unwrap();
    s.refresh_bank(DEVICE, DESK).unwrap();
    s.bank_input(DEVICE, press(&s, DESK, 1)).unwrap();
    assert!(s.engine.host().pads[&5]);
    let queued = press(&s, DESK, 2);
    let phone = Owner {
        name: "phone",
        grant_epoch: 5,
    };
    assert!(s.change_bank(DEVICE, Change::Bank(phone, "looks")).is_err());
    assert!(s.change_bank(DEVICE, Change::Rotate(phone)).is_err());
    s.command(crate::engine::Command::Pause { paused: true }, None)
        .unwrap();
    alive.store(false, Ordering::Release);
    s.advance(0.).unwrap();
    assert!(!s.engine.host().pads[&5]);
    assert!(s.refresh_bank(DEVICE, DESK).is_err());
    assert!(s.change_bank(DEVICE, Change::Reconnect).is_err());
    s.open_bank_device(DEVICE, phone, Some(Lease::new(5, || true)))
        .unwrap();
    assert_eq!(s.bank_input(DEVICE, press(&s, phone, 1)).unwrap(), None);
    s.refresh_bank(DEVICE, phone).unwrap();
    assert_eq!(s.bank_input(DEVICE, queued).unwrap(), None);
    assert_eq!(s.bank_input(DEVICE, press(&s, phone, 1)).unwrap(), None);
    s.bank_input(
        DEVICE,
        Input {
            gesture: crate::bindings::Gesture::End,
            ..press(&s, phone, 2)
        },
    )
    .unwrap();
    s.bank_input(DEVICE, press(&s, phone, 3)).unwrap();
    assert!(s.engine.host().pads[&5]);
    s.open_bank_device(
        DEVICE,
        Owner {
            name: "phone",
            grant_epoch: 6,
        },
        None,
    )
    .unwrap();
    assert!(!s.engine.host().pads[&5]);
}

#[test]
fn session_bank_transition_and_recall_release_only_after_success() {
    use crate::engine::Command;
    let mut s = bank_session();
    s.open_bank_device(DEVICE, DESK, None).unwrap();
    s.refresh_bank(DEVICE, DESK).unwrap();
    s.bank_input(
        DEVICE,
        Input {
            control: "K6",
            ..press(&s, DESK, 1)
        },
    )
    .unwrap();
    s.bank_input(DEVICE, press(&s, DESK, 2)).unwrap();
    s.change_bank(DEVICE, Change::Bank(DESK, "looks")).unwrap();
    assert_eq!(s.bank_state("master").0, Some(1.));
    assert!(!s.engine.host().pads[&5]);
    s.bank_input(
        DEVICE,
        Input {
            gesture: crate::bindings::Gesture::End,
            ..press(&s, DESK, 3)
        },
    )
    .unwrap();
    s.bank_input(DEVICE, press(&s, DESK, 4)).unwrap();
    assert!(s.engine.host().pads[&6]);
    let rev = s.engine.revision();
    let recall = Command::FadeContent {
        entries: vec![crate::model::ContentEntry {
            fixture: "fixture-1".into(),
            layer: 0,
            stack: s.engine.project().content["fixture-1"][0].clone(),
        }],
        duration: 0.5,
    };
    assert!(s.command(recall.clone(), Some(rev - 1)).is_err());
    assert!(s.engine.host().pads[&6]);
    s.command(recall, Some(rev)).unwrap();
    assert!(!s.engine.host().pads[&6]);
    assert_eq!(s.bank_state("master").0, None);
    assert_eq!(s.engine.revision(), rev + 1);
}

fn speed_session() -> (EngineSession, crate::parameters::ParameterRef) {
    use crate::{
        bindings::{assign, Binding, Source, Target},
        parameters::{Definition, ParameterEdit, ParameterRef},
    };
    let mut s = bank_session();
    let root = &s.engine.project().content["fixture-1"][0]
        .as_ref()
        .unwrap()
        .root;
    let reference = ParameterRef {
        instance: "a".into(),
        parameter: "speed".into(),
    };
    let edit = ParameterEdit::Expose {
        reference: reference.clone(),
        fixture: "fixture-1".into(),
        layer: 0,
        owner: root.id,
        node: root.drivers["Value"].children[0].children[0].id,
        definition: Definition::breathing_speed(),
    };
    let rev = s.edit_parameter(edit, s.engine.revision()).unwrap();
    let binding = Binding {
        id: "a-speed".into(),
        source: Source {
            device: DEVICE.into(),
            control: "K1".into(),
        },
        target: Target::Public(reference.clone()),
        range: Some([0.1, 0.8]),
        log: Some(true),
    };
    s.command(assign(s.engine.project(), binding).unwrap(), Some(rev))
        .unwrap();
    s.open_bank_device(DEVICE, DESK, None).unwrap();
    s.refresh_bank(DEVICE, DESK).unwrap();
    s.change_bank(DEVICE, Change::Select(DESK, Some("a")))
        .unwrap();
    (s, reference)
}

#[test]
fn feedback_follows_second_writer_without_clamping_or_stealing() {
    use crate::parameters::Gesture;
    let (mut s, target) = speed_session();
    let rev = s.engine.revision();
    let sample = |s: &EngineSession| {
        s.bank_feedback(DEVICE, "K1", Some(Output::Ring))
            .unwrap()
            .map(|x| x.normalized)
    };
    let base = sample(&s);
    s.parameter_gesture(
        "phone",
        target.clone(),
        1,
        Gesture::Begin {
            value: 0.08_f64.sqrt(),
        },
        rev,
    )
    .unwrap();
    assert!((sample(&s).unwrap() - 0.5).abs() < 1e-10);
    assert!(s
        .parameter_gesture(
            "other",
            target.clone(),
            1,
            Gesture::Begin { value: 0.6 },
            rev
        )
        .is_err());
    s.parameter_gesture(
        "phone",
        target.clone(),
        2,
        Gesture::Update { value: 1.2 },
        rev,
    )
    .unwrap();
    assert_eq!(sample(&s), None);
    s.change_bank(DEVICE, Change::Loss).unwrap();
    assert!(s.parameter_gesture_active("phone", &target));
    s.parameter_gesture("phone", target, 3, Gesture::Cancel, rev)
        .unwrap();
    s.change_bank(DEVICE, Change::Reconnect).unwrap();
    s.refresh_bank(DEVICE, DESK).unwrap();
    s.change_bank(DEVICE, Change::Select(DESK, Some("a")))
        .unwrap();
    assert_eq!(sample(&s), base);
    assert_eq!(s.engine.revision(), rev);
}

#[test]
fn live_transport_releases_held_pad_on_jump_and_auto_follow() {
    let mut s = bank_session();
    let p = s.engine.project();
    let mut a = p.authoring.clone().unwrap();
    let items = serde_json::json!({"fixture-1":{"layers":p.content["fixture-1"]}});
    a.show=Some(serde_json::from_value(serde_json::json!({"cues":[{"name":"intro","items":items,"follow":0.05},{"name":"verse","items":items}]})).unwrap());
    let rev = s
        .command(
            crate::engine::Command::SetAuthoring { authoring: Some(a) },
            Some(s.engine.revision()),
        )
        .unwrap();
    s.open_bank_device(DEVICE, DESK, None).unwrap();
    s.refresh_bank(DEVICE, DESK).unwrap();
    s.bank_input(DEVICE, press(&s, DESK, 1)).unwrap();
    s.performance(Some(crate::performance::Control::Jump {
        index: 0,
        expected_revision: rev,
    }))
    .unwrap();
    assert!(!s.engine.host().pads[&5]);
    s.bank_input(
        DEVICE,
        Input {
            gesture: crate::bindings::Gesture::End,
            ..press(&s, DESK, 2)
        },
    )
    .unwrap();
    s.bank_input(DEVICE, press(&s, DESK, 3)).unwrap();
    assert!(s.engine.host().pads[&5]);
    s.advance(0.1).unwrap();
    assert_eq!(s.engine.performance_status()["show"]["current"], 1);
    assert!(!s.engine.host().pads[&5]);
    assert_eq!(s.engine.revision(), rev);
}

#[test]
fn synthetic_pad_feedback_and_frame_latency() {
    use std::time::Instant;
    let mut s = bank_session();
    s.open_bank_device(DEVICE, DESK, None).unwrap();
    s.refresh_bank(DEVICE, DESK).unwrap();
    let mut feedback = Vec::new();
    let mut frames = Vec::new();
    for n in 1..=128 {
        let mut input = press(&s, DESK, n);
        if n % 2 == 0 {
            input.gesture = crate::bindings::Gesture::End;
        }
        let start = Instant::now();
        assert!(s.bank_input(DEVICE, input).unwrap().is_some());
        let sample = s
            .bank_feedback(DEVICE, "P1", Some(Output::PadLed))
            .unwrap()
            .unwrap();
        feedback.push(start.elapsed().as_micros());
        assert_eq!(sample.normalized, (n % 2) as f64);
        let start = Instant::now();
        s.advance(1. / 60.).unwrap();
        frames.push(start.elapsed().as_micros());
    }
    for (name, mut data) in [
        ("input to captured LED", feedback),
        ("advance with publication", frames),
    ] {
        data.sort_unstable();
        eprintln!(
            "{name} (128 samples, microseconds) p50={} p95={}",
            data[63], data[121]
        );
    }
}

#[test]
fn mpd218_sample_stream_is_cancelled_on_switch_and_commits_once_on_release() {
    use crate::bindings::{MidiInput, MidiPacket, Movement};
    use crate::parameters::Gesture;
    let (mut s, target) = speed_session();
    let rev = s.engine.revision();
    let before = s.history();
    let mut midi = MidiInput::mpd218();
    let generation = midi.generation();
    let packet = |sequence, value| MidiPacket {
        generation,
        sequence,
        origin: Origin::Input,
        bytes: [0xb0, 1, value],
    };
    let send = |s: &mut EngineSession, m: Movement| {
        let input = Input {
            epoch: s.bank_router(DEVICE).unwrap().epoch(),
            grant_epoch: DESK.grant_epoch,
            control: &m.source.control,
            sequence: m.sequence,
            gesture: m.gesture,
            expected: rev,
            origin: Origin::Input,
        };
        s.bank_input(DEVICE, input).unwrap()
    };
    for (n, value) in [(1, 0), (2, 127), (3, 64)] {
        send(&mut s, midi.feed(packet(n, value)).unwrap());
    }
    let accepted = s.parameter_catalogue()[0].value.unwrap();
    assert!((accepted - 0.25).abs() > 0.01);
    assert!(s
        .parameter_gesture(
            "phone",
            target.clone(),
            1,
            Gesture::Begin { value: 0.6 },
            rev
        )
        .is_err());
    let old = s.bank_router(DEVICE).unwrap().epoch();
    let late = midi.finish(generation, 4, "K1").unwrap();
    s.change_bank(DEVICE, Change::Bank(DESK, "looks")).unwrap();
    assert_eq!(s.parameter_catalogue()[0].value, Some(0.25));
    assert_eq!(
        s.bank_input(
            DEVICE,
            Input {
                epoch: old,
                grant_epoch: DESK.grant_epoch,
                control: "K1",
                sequence: 4,
                gesture: late.gesture,
                expected: rev,
                origin: Origin::Input
            }
        )
        .unwrap(),
        None
    );
    assert_eq!(s.history(), before);
    s.change_bank(DEVICE, Change::Bank(DESK, "motion")).unwrap();
    for (n, value) in [(5, 0), (6, 127), (7, 64)] {
        send(&mut s, midi.feed(packet(n, value)).unwrap());
    }
    send(&mut s, midi.finish(generation, 8, "K1").unwrap());
    assert_eq!(s.engine.revision(), rev + 1);
    assert_eq!(s.parameter_catalogue()[0].value, Some(accepted));
    s.command(crate::engine::Command::Undo, Some(rev + 1))
        .unwrap();
    assert_eq!(s.parameter_catalogue()[0].value, Some(0.25));
}

#[test]
fn revoked_knob_draft_releases_the_writer_without_history() {
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    };
    let (mut s, target) = speed_session();
    let rev = s.engine.revision();
    let flag = Arc::new(AtomicBool::new(true));
    let valid = flag.clone();
    let owner = Owner {
        name: "phone",
        grant_epoch: 6,
    };
    s.open_bank_device(
        DEVICE,
        owner,
        Some(Lease::new(6, move || valid.load(Ordering::Acquire))),
    )
    .unwrap();
    s.refresh_bank(DEVICE, owner).unwrap();
    s.change_bank(DEVICE, Change::Select(owner, Some("a")))
        .unwrap();
    s.bank_input(
        DEVICE,
        Input {
            control: "K1",
            ..press(&s, owner, 1)
        },
    )
    .unwrap();
    s.bank_input(
        DEVICE,
        Input {
            control: "K1",
            gesture: crate::bindings::Gesture::Update { value: 0. },
            ..press(&s, owner, 2)
        },
    )
    .unwrap();
    assert_eq!(s.parameter_catalogue()[0].value, Some(0.1));
    flag.store(false, Ordering::Release);
    s.service_banks().unwrap();
    assert_eq!(s.parameter_catalogue()[0].value, Some(0.25));
    assert_eq!(s.engine.revision(), rev);
    s.parameter_gesture(
        "desk",
        target,
        1,
        crate::parameters::Gesture::Begin { value: 0.6 },
        rev,
    )
    .unwrap();
}
