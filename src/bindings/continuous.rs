use super::midi_tests::{packet, saved};
use super::*;
use crate::{engine::Command, parameters::Gesture as Edit};

#[test]
fn synthetic_midi_motion_changes_output_before_single_undo() {
    let mut host = saved();
    let mut baseline = saved();
    let mut midi = MidiInput::mpd218();
    let mut rt = Runtime::default();
    let history = host.history();
    let mut different = false;
    for (i, cc) in [0, 63, 64, 90, 127].into_iter().enumerate() {
        let movement = midi.feed(packet(i as u64 + 1, [0xb0, 1, cc])).unwrap();
        let effect = midi
            .fixed(&mut host, &mut rt, movement, 0)
            .unwrap()
            .unwrap();
        if i == 0 {
            assert_eq!(effect, Effect::Waiting)
        } else {
            let Effect::Preview(x) = effect else {
                panic!("pickup did not engage")
            };
            assert_eq!(host.parameter_catalogue()[0].value, Some(x));
            assert!((x - 0.1 * 8_f64.powf(f64::from(cc) / 127.)).abs() < 1e-12);
        }
        assert_eq!(host.history(), history);
        let actual = host.advance(0.08).unwrap();
        let original = baseline.advance(0.08).unwrap();
        assert_eq!(actual.project, original.project);
        assert_eq!(actual.snapshot.time, original.snapshot.time);
        different |= actual.snapshot.fixtures[0].result.colors
            != original.snapshot.fixtures[0].result.colors;
    }
    assert!(different);
    let target = host.parameter_catalogue()[0].reference.clone();
    assert!(host
        .parameter_gesture("other", target, 1, Edit::Begin { value: 1.2 }, 0)
        .is_err());
    let end = midi.finish(1, 6, "K1").unwrap();
    assert_eq!(
        midi.fixed(&mut host, &mut rt, end, 0).unwrap(),
        Some(Effect::Commit(0.8))
    );
    assert_eq!(host.engine.revision(), 1);
    host.command(Command::Undo, Some(1)).unwrap();
    assert_eq!(host.parameter_catalogue()[0].value, Some(0.25));
    assert!(host.command(Command::Undo, Some(2)).is_err());
}

#[test]
fn cancel_and_disconnect_never_commit_or_cancel_another_writer() {
    let mut host = saved();
    let mut rt = Runtime::default();
    let mut midi = MidiInput::mpd218();
    let history = host.history();
    let target = host.parameter_catalogue()[0].reference.clone();
    for (i, cc) in [0, 127].into_iter().enumerate() {
        let m = midi.feed(packet(i as u64 + 1, [0xb0, 1, cc])).unwrap();
        midi.fixed(&mut host, &mut rt, m, 0).unwrap();
    }
    assert_eq!(host.parameter_catalogue()[0].value, Some(0.8));
    midi.disconnect(&mut host, &mut rt).unwrap();
    assert_eq!(host.parameter_catalogue()[0].value, Some(0.25));
    let generation = midi.reconnect().unwrap();
    host.parameter_gesture("other", target.clone(), 1, Edit::Begin { value: 1.2 }, 0)
        .unwrap();
    for (i, cc) in [0, 127].into_iter().enumerate() {
        let m = midi
            .feed(MidiPacket {
                generation,
                ..packet(i as u64 + 1, [0xb0, 1, cc])
            })
            .unwrap();
        let result = midi.fixed(&mut host, &mut rt, m, 0);
        if i == 1 {
            assert!(result.is_err())
        }
    }
    midi.disconnect(&mut host, &mut rt).unwrap();
    assert!(host.parameter_gesture_active("other", &target));
    host.cancel_parameter_gestures("other");
    rt.gesture(&mut host, "speed-knob", Gesture::Start { value: 0. }, 0)
        .unwrap();
    rt.gesture(&mut host, "speed-knob", Gesture::Update { value: 1. }, 0)
        .unwrap();
    rt.gesture(&mut host, "speed-knob", Gesture::Cancel, 0)
        .unwrap();
    assert_eq!(host.parameter_catalogue()[0].value, Some(0.25));
    assert_eq!(host.history(), history);
}

#[test]
fn no_op_and_expired_samples_do_not_write() {
    let mut host = saved();
    let mut runtime = Runtime::default();
    let history = host.history();
    let x = 2.5_f64.ln() / 8_f64.ln();
    for g in [Gesture::Start { value: x }, Gesture::End] {
        runtime.gesture(&mut host, "speed-knob", g, 0).unwrap();
    }
    assert_eq!(host.history(), history);
    assert_eq!(host.engine.revision(), 0);
    runtime
        .gesture(&mut host, "speed-knob", Gesture::Start { value: 0. }, 0)
        .unwrap();
    runtime
        .gesture(&mut host, "speed-knob", Gesture::Update { value: 1. }, 0)
        .unwrap();
    std::thread::sleep(std::time::Duration::from_millis(2050));
    assert_eq!(host.parameter_catalogue()[0].value, Some(0.25));
    assert!(runtime
        .gesture(&mut host, "speed-knob", Gesture::End, 0)
        .is_err());
    assert_eq!(host.history(), history);
}

#[test]
fn bank_lease_loss_cancels_the_shared_writer() {
    use crate::performance::banks::{Assignment, Bank, Input, Lease, Owner, Plan, Plans};
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    };
    let mut host = saved();
    let bank = Bank {
        id: "play".into(),
        controls: [("K1".into(), Assignment::Fixed("speed-knob".into()))].into(),
    };
    let plan = Plan {
        pins: Default::default(),
        banks: vec![bank],
    };
    Plans {
        version: 1,
        devices: [("mpd218".into(), plan)].into(),
    }
    .save(&mut host, 0)
    .unwrap();
    let history = host.history();
    let owner = Owner {
        name: "desk",
        grant_epoch: 1,
    };
    let flag = Arc::new(AtomicBool::new(true));
    let guard = flag.clone();
    let lease = Lease::new(1, move || guard.load(Ordering::Acquire));
    host.open_bank_device("mpd218", owner, Some(lease)).unwrap();
    host.refresh_bank("mpd218", owner).unwrap();
    let mut midi = MidiInput::mpd218();
    for (i, value) in [0, 127].into_iter().enumerate() {
        let m = midi.feed(packet(i as u64 + 1, [0xb0, 1, value])).unwrap();
        let input = Input {
            grant_epoch: 1,
            epoch: host.bank_router("mpd218").unwrap().epoch(),
            sequence: m.sequence,
            origin: Origin::Input,
            control: &m.source.control,
            gesture: m.gesture,
            expected: 1,
        };
        host.bank_input("mpd218", input).unwrap();
    }
    assert_eq!(host.parameter_catalogue()[0].value, Some(0.8));
    flag.store(false, Ordering::Release);
    host.service_banks().unwrap();
    assert_eq!(host.parameter_catalogue()[0].value, Some(0.25));
    assert_eq!(host.history(), history);
}
