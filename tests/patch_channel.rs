use schema_rs::{
    engine::{Command, Engine},
    model::Project,
    scenic,
};

fn scene(block: &str, offset: Option<usize>) -> Engine {
    let mut p = Project::demo();
    p.fixtures.truncate(1);
    p.fixtures[0].pixel_positions = vec![[0.; 3]; 4];
    p.fixtures[0].setup_channel = offset;
    p.content.retain(|id, _| id == "fixture-1");
    p.content.get_mut("fixture-1").unwrap()[0] =
        Some(scenic::parse(&format!("name: Patch\nstack:\n  {block}")).unwrap());
    Engine::new(p).unwrap()
}
fn repatch(e: &mut Engine, address: u16, legacy: Option<usize>) {
    let mut fixture = e.project().fixtures[0].clone();
    fixture.address = address;
    fixture.setup_channel = legacy;
    e.apply(Command::SetFixture { fixture }).unwrap();
    e.tick(0.);
}
const PICK:&str="Pick.Channel:\n    in:\n      - Create.Value: {Value: 0.2}\n      - Create.Value: {Value: 0.8}";
#[test]
fn patch_wrap_and_legacy_zero_survive_reopen_and_undo() {
    let mut e = scene(PICK, None);
    for (address, expected) in [(1, 0.2), (2, 0.8), (3, 0.2), (10, 0.8)] {
        repatch(&mut e, address, None);
        assert_eq!(e.snapshot().fixtures[0].result.value, Some(expected));
    }
    repatch(&mut e, 10, Some(0));
    let mut json = serde_json::to_value(e.checkpoint()).unwrap();
    json["inputs"]["pong"] = serde_json::Value::Null;
    let mut e = Engine::from_session(serde_json::from_value(json).unwrap()).unwrap();
    e.tick(0.);
    assert_eq!(e.snapshot().fixtures[0].result.value, Some(0.2));
    repatch(&mut e, 10, None);
    assert_eq!(e.snapshot().fixtures[0].result.value, Some(0.8));
    e.apply(Command::Undo).unwrap();
    e.tick(0.);
    assert_eq!(e.snapshot().fixtures[0].result.value, Some(0.2));
}
#[test]
fn whole_strip_parity_reverses_even_and_dims_rgb_only() {
    let mut e=scene("Modify.Color.EvenOdd:\n    Show Even: false\n    in:\n      - Create.Color.Pixel.Segment:\n          Repeat: 1\n          in:\n            - Create.Color: {Color: '#ff0000'}\n            - Create.Color: {Color: '#0000ff'}",None);
    repatch(&mut e, 1, None);
    let snapshot = e.snapshot();
    let colors = snapshot.fixtures[0].result.colors.as_ref().unwrap();
    assert_eq!(colors[0], [0., 0., 0.01, 1.]);
    assert_eq!(colors[3], [0.01, 0., 0., 1.]);
    repatch(&mut e, 2, None);
    assert_eq!(
        e.snapshot().fixtures[0].result.colors.as_ref().unwrap()[0],
        [1., 0., 0., 1.]
    );
    repatch(&mut e, 2, Some(0));
    assert_eq!(
        e.snapshot().fixtures[0].result.colors.as_ref().unwrap(),
        &vec![[0.; 4]; 4]
    );
}
