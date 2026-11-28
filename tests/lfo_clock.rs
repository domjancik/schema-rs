use schema_rs::{
    engine::{Command, Engine},
    model::Project,
    scenic, session,
};
use serde_json::json;

fn setup(clock: &str) -> Engine {
    let mut project = Project::demo();
    project.fixtures.truncate(1);
    project.content.retain(|key, _| key == "fixture-1");
    let scene = format!("name: Phase\nstack:\n  Create.Value.LFO: {{Period: 1, Type: Sawtooth, Clock mode: {clock}}}\n");
    project.content.get_mut("fixture-1").unwrap()[0] = Some(scenic::parse(&scene).unwrap());
    project.output.enabled = false;
    Engine::new(project).unwrap()
}

fn phase(engine: &Engine) -> f64 {
    engine.snapshot().fixtures[0].result.value.unwrap()
}

fn set_period(engine: &mut Engine, period: f64) {
    engine
        .apply(Command::SetProperty {
            fixture: "fixture-1".into(),
            layer: 0,
            node: 1,
            key: "Period".into(),
            value: json!(period),
        })
        .unwrap();
}

#[test]
fn period_edits_keep_continuous_phase_and_recompute_clock_locked_phase() {
    let mut continuous = setup("Continuous");
    let mut absolute = setup("Clock-locked");
    for lfo in [&mut continuous, &mut absolute] {
        lfo.tick(0.);
        lfo.tick(0.25);
        assert_eq!(phase(lfo), 0.25);
        set_period(lfo, 2.);
        lfo.tick(0.);
    }
    assert_eq!(phase(&continuous), 0.25);
    assert_eq!(phase(&absolute), 0.125);
    continuous.tick(0.25);
    absolute.tick(0.25);
    assert_eq!(phase(&continuous), 0.375);
    assert_eq!(phase(&absolute), 0.25);
}

#[test]
fn paused_continuous_clock_restores_at_the_same_phase_and_rate() {
    let mut engine = setup("Continuous");
    engine.tick(0.);
    engine.tick(0.25);
    set_period(&mut engine, 2.);
    engine.tick(0.);
    engine.apply(Command::Pause { paused: true }).unwrap();
    engine.tick(0.25);
    assert_eq!(phase(&engine), 0.25);
    let bytes = serde_json::to_vec(&engine.checkpoint()).unwrap();
    let mut restored = Engine::from_session(session::decode(&bytes).unwrap()).unwrap();
    assert_eq!(phase(&restored), 0.25);
    restored.tick(0.25);
    assert_eq!(phase(&restored), 0.25);
    for lfo in [&mut engine, &mut restored] {
        lfo.apply(Command::Pause { paused: false }).unwrap();
        lfo.tick(0.25);
        assert_eq!(phase(lfo), 0.375);
    }
}

#[test]
fn driven_period_uses_the_same_continuous_phase_rule() {
    let mut project = setup("Continuous").project().clone();
    let scene = "name: Driven phase\nstack:\n  Create.Value.LFO:\n    Clock mode: Continuous\n    Period:\n      Create.Value.Constant: {Value: 0}\n    driver ranges:\n      Period: [1, 2]\n";
    project.content.get_mut("fixture-1").unwrap()[0] = Some(scenic::parse(scene).unwrap());
    let mut engine = Engine::new(project).unwrap();
    engine.tick(0.);
    engine.tick(0.25);
    assert_eq!(phase(&engine), 0.25);
    engine
        .apply(Command::SetProperty {
            fixture: "fixture-1".into(),
            layer: 0,
            node: 2,
            key: "Value".into(),
            value: json!(1.),
        })
        .unwrap();
    engine.tick(0.);
    engine.tick(0.);
    assert_eq!(phase(&engine), 0.25);
    engine.tick(0.25);
    assert_eq!(phase(&engine), 0.375);
}
