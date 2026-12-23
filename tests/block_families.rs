use schema_rs::{
    engine::Engine,
    model::{Bank, Project},
    output_design::{self, Source},
    scenic,
};
use serde_json::json;

fn run(spec: &str, count: usize) -> Bank {
    let mut p = Project::demo();
    p.fixtures.truncate(1);
    p.content.retain(|id, _| id == "fixture-1");
    p.fixtures[0].pixel_positions = vec![[0.; 3]; count];
    p.content.get_mut("fixture-1").unwrap()[0] =
        Some(scenic::parse(&format!("name: Test\nstack:\n  {spec}")).unwrap());
    let mut e = Engine::new(p).unwrap();
    e.tick(0.);
    e.snapshot().fixtures[0].result.clone()
}
#[test]
fn aliases_have_one_catalog_entry_and_roundtrip() {
    for key in [
        "Create.Position.XYZ",
        "Create.Rotation.Constant",
        "Create.Rotation.XYZ",
        "Modify.Value.Edge.Falling",
        "Modify.Value.Edge.Rising",
        "Modify.Value.MapTo",
        "Modify.Value.MapFromTo",
        "Create.Value.Controller.Value",
        "Create.Value.Distance",
        "Create.Value.Expression",
        "Global.Set.Color",
        "Create.Color.Flash.BPM",
        "Create.Color.Flash.Timed",
        "Create.Color.Flash.Beat",
        "Create.Color.Pixel.Pulse.Manual",
        "Create.Color.Pixel.Pulse.Cannon",
        "Create.Color.Pixel.Distance.Plane",
        "Create.Color.Pixel.Distance.Axis",
        "Create.Color.Pixel.Distance.Point",
    ] {
        let (new, mode) = schema_rs::model::family_alias(key).unwrap();
        assert!(!scenic::catalog().iter().any(|r| r.key == key));
        let row = scenic::catalog().iter().find(|r| r.key == new).unwrap();
        let s = scenic::parse(&format!("name: Test\nstack: {key}")).unwrap();
        assert_eq!(s.root.behavior, new);
        if let Some(fields) = row.info.get("mode_properties") {
            assert_eq!(s.root.properties["Mode"], mode);
            assert!(fields[mode].is_array());
        }
        assert_eq!(
            s,
            scenic::parse(&scenic::encode(&s).unwrap()).unwrap(),
            "{key}"
        );
    }
    for hidden in [
        "Modify.Color.Flickerize",
        "Create.Shapes.ResourceMode.Constant",
        "Test.Widgets.FilePicker",
    ] {
        assert!(!scenic::catalog().iter().any(|b| b.key == hidden));
    }
}
#[test]
fn migrations_cover_nested_drivers_ranges_show_and_presets() {
    let old = json!({"id":1,"behavior":"Modify.Value.MapTo","drivers":{"Minimum":{"behavior":"Create.Value.Controller.Value","id":2}},"driver_ranges":{"Minimum":[0.2,0.8]},"children":[{"id":3,"behavior":"Create.Value.Expression","properties":{"Expression":"s"}}]});
    let mut show = json!({"cues":[{"items":{"a":{"layers":[{"name":"A","root":old}]}},"controls":[{"links":[{"behavior":"Create.Value.Expression","field":"prop:Expression"}]}]}]});
    schema_rs::model::normalize_show(show.as_object_mut().unwrap());
    let n = &show["cues"][0]["items"]["a"]["layers"][0]["root"];
    assert_eq!(n["behavior"], "Modify.Value.Map");
    assert_eq!(n["drivers"]["Minimum"]["behavior"], "Create.Value.Control");
    assert_eq!(n["driver_ranges"]["Minimum"], json!([0.2, 0.8]));
    assert_eq!(n["children"][0]["properties"]["Code"], "s");
    assert_eq!(
        show["cues"][0]["controls"][0]["links"][0]["field"],
        "prop:Code"
    );
    let before = show.clone();
    schema_rs::model::normalize_show(show.as_object_mut().unwrap());
    assert_eq!(show, before);
}
#[test]
fn active_mode_filters_hidden_fields_and_broadcasts_flash() {
    for timing in ["Timed", "BPM"] {
        let b = run(&format!("Create.Color.Flash: {{Mode: {timing}}}"), 10);
        assert_eq!(b.colors.unwrap(), vec![[1.; 4]; 10]);
    }
    let b = run(
        "Create.Position: {Mode: XYZ, Position: [9,9,9], X: -2, Y: 4}",
        1,
    );
    assert_eq!(b.position, Some([-2., 4., 0.]));
    assert_eq!(
        run("Modify.Value.Edge: {Mode: Both, in: [Create.Value]}", 1).value,
        Some(1.)
    );
    assert_eq!(
        run(
            "Modify.Value.MapTo: {Minimum: 1, Maximum: 5, in: [{Create.Value: {Value: 0.25}}]}",
            1
        )
        .value,
        Some(2.)
    );
    assert!(run("Create.Value.Distance: {Fixture: ''}", 1)
        .value
        .is_none());
    assert!(run("Spatial.Distance: {Fixture: ''}", 1).value.is_some());
    assert!(run(
        "Create.Color.Pixel.Distance: {Mode: Point, Target/Local: true, Fixture: missing}",
        2
    )
    .colors
    .is_some());
}
#[test]
fn clamp_keeps_alpha_and_global_set_keeps_color() {
    let s = "in: [{Create.Color: {Color: '#ff800080'}}]";
    let b = run(&format!("Modify.Color.Clamp: {{Maximum: 0.25, {s}}}"), 1);
    assert_eq!(b.colors.unwrap()[0], [0.25, 0.25, 0., 128. / 255.]);
    assert!(run(&format!("Assign.Global.Color: {{{s}}}"), 1)
        .colors
        .is_none());
    assert!(run(&format!("Global.Set.Color: {{{s}}}"), 1)
        .colors
        .is_some());
}
#[test]
fn pan_tilt_and_nested_slots_reach_dmx() {
    let mut p = Project::demo();
    let f = &mut p.fixtures[0];
    f.dmx_model = Some("uv-cob".into());
    f.pixel_positions = vec![[0.; 3]];
    let model = p.dmx_models.get_mut("uv-cob").unwrap();
    model.slots[0].source = Source::Pan;
    model.slots[1].source = Source::Tilt;
    let b = run("Create.Rotation.PanTilt: {Pan: 0.25, Tilt: 0.75}", 1);
    assert_eq!(
        output_design::encode(&p, &p.fixtures[0], &b, false, 1.),
        [64, 191]
    );
    let model = p.dmx_models.get_mut("uv-cob").unwrap();
    for (slot, key) in model.slots.iter_mut().zip(["Frost", "Frost.2"]) {
        slot.source = Source::Channel;
        slot.channel = key.into();
    }
    let b=run("Combine.Merge: {in: [{Create.Frost.Value: {Slot: 0, Value: 0.25}}, {Create.Frost.Value: {Slot: 2, Value: 0.75}}]}",1);
    assert_eq!(
        output_design::encode(&p, &p.fixtures[0], &b, false, 1.),
        [64, 191]
    );
}

#[test]
fn follow_uses_depth_and_quadrant() {
    let aim = |z: f64| {
        let mut p = Project::demo();
        p.fixtures[0].position = [0.; 3];
        p.fixtures[0].rotation = [0.; 3];
        p.fixtures[1].position = [0., 1., z];
        p.content.get_mut("fixture-1").unwrap()[0] = Some(
            scenic::parse("name: Test\nstack:\n  Create.Rotation.Follow: {Fixture: fixture-2}")
                .unwrap(),
        );
        let mut e = Engine::new(p).unwrap();
        e.tick(0.);
        e.snapshot().fixtures[0].result.rotation.unwrap()
    };
    assert!(aim(1.)[2] > aim(10.)[2]);
    assert_ne!(aim(-1.)[1], aim(1.)[1]);
}
#[test]
fn smooth_defaults_move_but_explicit_zero_stays() {
    for (key, field) in [
        ("Smooth", "Up Speed"),
        ("SmoothAcceleration", "Up Acceleration"),
    ] {
        for zero in [true, false] {
            let mut p = Project::demo();
            let up = if zero {
                format!("{field}: 0, ")
            } else {
                String::new()
            };
            p.content.get_mut("fixture-1").unwrap()[0] = Some(
                scenic::parse(&format!(
                    "name: Test\nstack:\n  Modify.Value.{key}: {{{up}in: [Create.Value]}}"
                ))
                .unwrap(),
            );
            let mut e = Engine::new(p).unwrap();
            e.tick(0.);
            e.tick(0.1);
            assert_eq!(e.snapshot().fixtures[0].result.value.unwrap() > 0., !zero);
        }
    }
}
#[test]
fn paint_integrate_and_flicker_are_stable_at_frozen_time() {
    for body in [
        "Modify.Color.Paint.AlphaBased: {in: [{Create.Color: {Color: '#ff000080'}}]}",
        "Modify.Color.Flickerize: {in: [Create.Color]}",
        "Modify.Value.Integrate: {in: [{Create.Value: {Value: 0.25}}]}",
    ] {
        let mut p = Project::demo();
        p.content.get_mut("fixture-1").unwrap()[0] =
            Some(scenic::parse(&format!("name: Test\nstack:\n  {body}")).unwrap());
        let mut e = Engine::new(p).unwrap();
        e.tick(0.);
        let first = e.snapshot().fixtures[0].result.clone();
        if body.contains("Paint") {
            assert_eq!(first.colors.as_ref().unwrap()[0], [1., 0., 0., 128. / 255.]);
        }
        e.tick(0.);
        assert_eq!(first.colors, e.snapshot().fixtures[0].result.colors);
        assert_eq!(first.value, e.snapshot().fixtures[0].result.value);
    }
}
