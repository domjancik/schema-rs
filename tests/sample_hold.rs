use schema_rs::{engine::Command, model::Project, runtime::EngineSession, scenic};
use serde_json::{json, Value};

fn host(sample: bool) -> EngineSession {
    let mut p = Project::demo();
    p.output.enabled = false;
    p.content.get_mut("fixture-1").unwrap()[0]=Some(scenic::parse(&format!("name: Hold\nstack:\n  Modify.SampleAndHold:\n    Sample: {sample}\n    in:\n      - Create.Value: {{Value: 0.25}}\n      - Create.Color: {{Color: '#ff0000'}}")).unwrap());
    EngineSession::new(p).unwrap()
}
fn edit(h: &mut EngineSession, node: u64, key: &str, value: Value) {
    h.command(
        Command::SetProperty {
            fixture: "fixture-1".into(),
            layer: 0,
            node,
            key: key.into(),
            value,
        },
        None,
    )
    .unwrap();
}
fn check(h: &mut EngineSession, value: f64, color: [f64; 4]) {
    let frame = h.advance(0.02).unwrap();
    let bank = &frame.snapshot.fixtures[0].result;
    assert_eq!(bank.value, Some(value));
    assert_eq!(bank.colors.as_ref().unwrap()[0], color);
}
const RED: [f64; 4] = [1., 0., 0., 1.];
const BLUE: [f64; 4] = [0., 0., 1., 1.];
#[test]
fn falling_edge_holds_the_previous_frame_through_edits_and_session_restore() {
    let mut h = host(true);
    check(&mut h, 0.25, RED);
    edit(&mut h, 2, "Value", json!(0.0));
    check(&mut h, 0., RED);
    edit(&mut h, 1, "Sample", json!(false));
    edit(&mut h, 2, "Value", json!(0.9));
    edit(&mut h, 3, "Color", json!("#0000ff"));
    check(&mut h, 0., RED);
    let mut h = EngineSession::decode_session(&h.encode_session().unwrap()).unwrap();
    check(&mut h, 0., RED);
    h.command(Command::Undo, None).unwrap();
    check(&mut h, 0., RED);
    h.command(Command::Redo, None).unwrap();
    check(&mut h, 0., RED);
    edit(&mut h, 1, "Sample", json!(true));
    check(&mut h, 0.9, BLUE);
}
#[test]
fn starts_off_with_first_input_and_child_keeps_running() {
    let mut h = host(false);
    check(&mut h, 0.25, RED);
    edit(&mut h, 2, "Value", json!(0.8));
    check(&mut h, 0.25, RED);
    assert_eq!(
        h.publication().snapshot.fixtures[0].nodes["0/2"].value,
        Some(0.8)
    );
}
