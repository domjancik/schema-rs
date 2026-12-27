use schema_rs::{
    engine::Command,
    model::Project,
    parameters::{Definition, Gesture, ParameterEdit, ParameterRef},
    runtime::EngineSession,
};
#[test]
fn continuous_lfo_on_one_clock() {
    let p = Project::demo();
    let n = &p.content["fixture-1"][0].as_ref().unwrap().root;
    let r = ParameterRef {
        instance: "a".into(),
        parameter: "speed".into(),
    };
    let expose = ParameterEdit::Expose {
        reference: r.clone(),
        fixture: "fixture-1".into(),
        layer: 0,
        owner: n.id,
        node: n.drivers["Value"].children[0].children[0].id,
        definition: Definition::breathing_speed(),
    };
    let mut s = EngineSession::new(p).unwrap();
    let rev = s.edit_parameter(expose, 0).unwrap();
    let mut baseline = EngineSession::new(s.publication().project).unwrap();
    let before = s.history();
    let g =
        |s: &mut EngineSession, seq, event| s.parameter_gesture("a", r.clone(), seq, event, rev);
    g(&mut s, 1, Gesture::Begin { value: 0.5 }).unwrap();
    assert!(s
        .parameter_gesture("b", r.clone(), 1, Gesture::Begin { value: 1. }, rev)
        .is_err());
    assert!(s
        .edit_parameter(
            ParameterEdit::Set {
                reference: r.clone(),
                value: 1.
            },
            rev
        )
        .is_err());
    let mut changed = false;
    for i in 2..12 {
        let value = i as f64 / 10.;
        g(&mut s, i, Gesture::Update { value }).unwrap();
        assert_eq!(s.parameter_catalogue()[0].value, Some(value));
        let a = s.advance(0.08).unwrap();
        let b = baseline.advance(0.08).unwrap();
        assert_eq!(a.snapshot.time, b.snapshot.time);
        assert_eq!(a.project, b.project);
        changed |= a.snapshot.fixtures[0].result.colors != b.snapshot.fixtures[0].result.colors;
    }
    assert!(changed);
    assert_eq!(before, s.history());
    assert!(g(&mut s, 11, Gesture::End { value: 1. }).is_err());
    g(&mut s, 12, Gesture::Cancel).unwrap();
    assert_eq!(s.parameter_catalogue()[0].value, Some(0.25));
    g(&mut s, 13, Gesture::Begin { value: 0.4 }).unwrap();
    assert_eq!(g(&mut s, 14, Gesture::End { value: 0.25 }).unwrap(), rev);
    assert_eq!(before, s.history());
    s.command(Command::Pause { paused: true }, None).unwrap();
    g(&mut s, 13, Gesture::Begin { value: 0.9 }).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(2050));
    assert_eq!(s.parameter_catalogue()[0].value, Some(0.25));
    assert!(g(&mut s, 14, Gesture::End { value: 0.9 }).is_err());
    s.command(Command::Pause { paused: false }, None).unwrap();
    g(&mut s, 15, Gesture::Begin { value: 0.4 }).unwrap();
    assert_eq!(g(&mut s, 16, Gesture::End { value: 1.2 }).unwrap(), rev + 1);
    s.command(Command::Undo, Some(rev + 1)).unwrap();
    assert_eq!(s.parameter_catalogue()[0].value, Some(0.25));
}
