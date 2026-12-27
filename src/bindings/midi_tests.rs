use super::*;

pub(super) fn packet(sequence: u64, bytes: [u8; 3]) -> MidiPacket {
    MidiPacket {
        generation: 1,
        sequence,
        bytes,
        origin: Origin::Input,
    }
}

#[test]
fn learn_consumes_one_move_and_preserves_the_binding() {
    let mut host = saved();
    let mut midi = MidiInput::mpd218();
    let mut input = packet(1, [0xb0, 2, 64]);
    input.origin = Origin::Feedback;
    assert!(midi.learn(input).is_none());
    assert!(midi.learn(packet(1, [0x80, 36, 0])).is_none());
    let source = midi.learn(packet(2, [0xb0, 2, 64])).unwrap();
    assert_eq!(source.control, "K2");
    let mut b = assignments(host.engine.project()).unwrap().remove(0);
    b.source = source;
    host.command(assign(host.engine.project(), b.clone()).unwrap(), Some(0))
        .unwrap();
    assert_eq!(assignments(host.engine.project()).unwrap(), vec![b]);
    let movement = midi.feed(packet(3, [0xb0, 2, 65])).unwrap();
    assert!(matches!(movement.gesture, Gesture::Start { .. }));
    assert!(midi.feed(packet(3, [0xb0, 2, 66])).is_none());
    assert!(midi.finish(1, 4, "K2").is_some());
    assert!(midi.finish(1, 5, "K2").is_none());
}

pub(super) fn saved() -> EngineSession {
    let p = serde_json::from_str(include_str!(
        "../../examples/instruments/breathing-speed.json"
    ))
    .unwrap();
    EngineSession::new(p).unwrap()
}

#[test]
fn disconnect_releases_pad_and_rejects_previous_generation() {
    let mut host = saved();
    let mut midi = MidiInput::mpd218();
    let mut rt = Runtime::default();
    let source = midi.learn(packet(1, [0x90, 36, 100])).unwrap();
    let b = Binding {
        id: "pad".into(),
        target: Target::Live(Live::Pad { index: 13 }),
        source,
        range: None,
        log: None,
    };
    let rev = host
        .command(assign(host.engine.project(), b).unwrap(), Some(0))
        .unwrap();
    let down = midi.feed(packet(2, [0x90, 36, 100])).unwrap();
    midi.fixed(&mut host, &mut rt, down, rev).unwrap();
    assert!(host.engine.host().pads[&13]);
    assert!(midi.feed(packet(3, [0x90, 36, 120])).is_none());
    midi.disconnect(&mut host, &mut rt).unwrap();
    assert!(!host.engine.host().pads[&13]);
    assert!(midi.feed(packet(4, [0x90, 36, 100])).is_none());
    let generation = midi.reconnect().unwrap();
    assert!(midi.feed(packet(5, [0x90, 36, 100])).is_none());
    for (i, v) in [127, 0].into_iter().enumerate() {
        let m = midi
            .feed(MidiPacket {
                generation,
                ..packet(i as u64 + 1, [0x90, 36, v])
            })
            .unwrap();
        midi.fixed(&mut host, &mut rt, m, rev).unwrap();
        assert_eq!(host.engine.host().pads[&13], v != 0);
    }
    assert_eq!(host.engine.revision(), rev);
}

#[test]
fn unbinding_during_a_press_releases_the_original_pad() {
    let mut host = saved();
    let mut midi = MidiInput::mpd218();
    let mut rt = Runtime::default();
    let source = midi.learn(packet(1, [0x90, 36, 100])).unwrap();
    let b = Binding {
        id: "pad".into(),
        target: Target::Live(Live::Pad { index: 13 }),
        source,
        range: None,
        log: None,
    };
    let rev = host
        .command(assign(host.engine.project(), b).unwrap(), Some(0))
        .unwrap();
    let down = midi.feed(packet(2, [0x90, 36, 100])).unwrap();
    midi.fixed(&mut host, &mut rt, down, rev).unwrap();
    assert!(host.engine.host().pads[&13]);
    let next = host
        .command(unbind(host.engine.project(), "pad").unwrap(), Some(rev))
        .unwrap();
    let up = midi.feed(packet(3, [0x80, 36, 0])).unwrap();
    assert!(midi.fixed(&mut host, &mut rt, up, next).is_err());
    assert!(!host.engine.host().pads[&13]);
    assert_eq!(host.engine.revision(), next);
}
