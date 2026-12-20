use schema_rs::{
    engine::Engine,
    model::{DebugFocus, Project},
    scenic,
};

fn project(yaml: &str) -> Project {
    let mut p = Project::demo();
    p.output.enabled = false;
    p.fixtures.truncate(1);
    p.fixtures[0].pixel_positions = vec![[0.; 3]; 12];
    p.content.retain(|id, _| id == "fixture-1");
    p.content.get_mut("fixture-1").unwrap()[0] =
        Some(scenic::parse(&format!("name: Test\nstack:\n{yaml}")).unwrap());
    p
}
fn engine(yaml: &str) -> Engine {
    Engine::new(project(yaml)).unwrap()
}
#[test]
fn grayscale_fills_fixture_and_follows_setup_changes() {
    for (extra, count) in [("", 12), ("\n      - Setup.Pixels.Circle: {Count: 7}", 7)] {
        let mut e = schema_rs::runtime::EngineSession::new(project(&format!(
            "  Convert.Value.ToColor:\n    in:\n      - Create.Value: {{Value: 0.25}}{extra}"
        )))
        .unwrap();
        e.advance(0.).unwrap();
        let frame = e.advance(0.).unwrap();
        let bank = &frame.snapshot.fixtures[0].result;
        assert_eq!(bank.value, Some(0.25));
        assert_eq!(
            bank.colors.as_ref().unwrap(),
            &vec![[0.25, 0.25, 0.25, 1.]; count]
        );
    }
}
#[test]
fn running_map_immediate_flat_signal_uses_minimum() {
    let mut e=engine("  Modify.Value.RunningMap:\n    Minimum: 0.2\n    Maximum: 0.8\n    Filter Time: 0\n    in:\n      - Create.Value: {Value: 0.7}");
    e.tick(0.1);
    assert_eq!(e.snapshot().fixtures[0].result.value, Some(0.2));
}
#[test]
fn inspect_raw_driver_before_range_mapping() {
    let mut e=engine("  Modify.Color.Dim:\n    Value:\n      Create.Value: {Value: 0.25}\n    driver ranges: {Value: [0.5, 1]}");
    let target = DebugFocus {
        fixture: "fixture-1".into(),
        layer: 0,
        node: 2,
    };
    e.request_inspection(vec![target.clone()]).unwrap();
    e.tick(0.01);
    let response = e.request_inspection(vec![target]).unwrap();
    assert_eq!(response.blocks[0].outgoing.attributes["value"], 0.25);
    assert_eq!(
        e.driven_property("fixture-1", 0, 1, "Value").unwrap(),
        0.625
    );
}
