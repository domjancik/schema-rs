use schema_rs::{engine::Engine, model::Project, scenic};
fn run(body: &str) -> serde_json::Value {
    let mut project = Project::demo();
    project.content.get_mut("fixture-1").unwrap()[0] =
        Some(scenic::parse(&format!("name: Native\nstack:\n{body}")).unwrap());
    let mut engine = Engine::new(project).unwrap();
    engine.tick(0.);
    serde_json::to_value(&engine.snapshot().fixtures[0].result).unwrap()
}
#[test]
fn color_can_dim_rgb_from_value_without_consuming_it() {
    let option = "Dim by incoming value";
    let row = scenic::catalog()
        .iter()
        .find(|b| b.key == "Create.Color")
        .unwrap();
    assert_eq!(row.defaults[option], false);
    assert_eq!(row.info["parameter_types"][option], "Boolean");
    for (setting, input, factor) in [
        ("", Some(0.25), 1.),
        ("false", Some(0.), 1.),
        ("true", None, 1.),
        ("true", Some(-1.), 0.),
        ("true", Some(0.25), 0.25),
        ("true", Some(2.), 1.),
    ] {
        let mut body = "  Create.Color:\n    Color: '#ff804040'".to_owned();
        if !setting.is_empty() {
            body.push_str(&format!("\n    {option}: {setting}"));
        }
        if let Some(value) = input {
            body.push_str(&format!(
                "\n    in:\n      - Create.Value: {{Value: {value}}}"
            ));
        }
        let result = run(&body);
        assert_eq!(result["value"].as_f64(), input);
        assert_eq!(
            result["colors"][0],
            serde_json::json!([
                factor,
                128. / 255. * factor,
                64. / 255. * factor,
                64. / 255.
            ])
        );
    }
}
#[test]
fn incoming_color_dimming_survives_scene_and_script_roundtrip() {
    let stack =
        scenic::parse("name: Test\nstack:\n  Create.Color.Color: {Dim by incoming value: true}")
            .unwrap();
    let mut project = Project::demo();
    project.content.get_mut("fixture-1").unwrap()[0] = Some(stack.clone());
    let restored: Project = serde_json::from_slice(&serde_json::to_vec(&project).unwrap()).unwrap();
    let yaml = scenic::encode(restored.content["fixture-1"][0].as_ref().unwrap()).unwrap();
    assert!(yaml.contains("Dim by incoming value: true"));
    assert!(!yaml.contains("Create.Color.Color"));
    assert_eq!(scenic::parse(&yaml).unwrap(), stack);
}
#[test]
fn duration_speed_and_rotation_are_distinct_merged_channels() {
    let result=run("  Combine.Merge:\n    in:\n      - Create.Duration.Constant: {Value: 2.5}\n      - Create.Speed.Constant: {Range: 2, Value: 0.25}\n      - Create.Rotation.PanTilt: {Pan: 0.2, Tilt: 0.7}");
    assert_eq!(result["duration"], 2.5);
    assert_eq!(result["speed"], -0.5);
    assert_eq!(result["rotation"], serde_json::json!([0.2, 0.7, 0.]));
}
#[test]
fn moving_head_slots_do_not_overwrite_other_slots() {
    let result=run("  Combine.Merge:\n    in:\n      - Create.Frost.Value: {Slot: 0, Value: 0.3}\n      - Create.Frost.Value: {Slot: 2, Value: 0.8}\n      - Create.Focus.Value: {Value: 0.4}");
    assert_eq!(result["channels"]["Frost"]["0"], 0.3);
    assert_eq!(result["channels"]["Frost"]["2"], 0.8);
    assert_eq!(result["channels"]["Focus"], 0.4);
}
#[test]
fn comparison_boolean_and_normalized_wave_are_computed() {
    let cmp=run("  Combine.Value.Compare:\n    Operator: 4\n    Epsilon: 0.01\n    in:\n      - Create.Value: {Value: 0.5}\n      - Create.Value: {Value: 0.505}");
    assert_eq!(cmp["value"], 1.);
    let or=run("  Combine.Value.Boolean:\n    And/Or: true\n    in:\n      - Create.Value: {Value: 0}\n      - Create.Value: {Value: 1}");
    assert_eq!(or["value"], 1.);
    let wave =
        run("  Modify.Value.Wave:\n    Shape: 2\n    in:\n      - Create.Value: {Value: 0.25}");
    assert_eq!(wave["value"], 1.);
}
#[test]
fn color_alpha_hue_saturation_and_clamp_are_real_operations() {
    let alpha =
        run("  Modify.Color.Alpha.AsAlpha:\n    in:\n      - Create.Color: {Color: '#4080ff'}");
    assert_eq!(alpha["colors"][0], serde_json::json!([1., 1., 1., 1.]));
    let hue=run("  Modify.Color.Hue.Rotate:\n    Value: 0.5\n    in:\n      - Create.Color: {Color: '#ff0000'}");
    assert_eq!(hue["colors"][0], serde_json::json!([0., 1., 1., 1.]));
    let sat=run("  Modify.Color.Saturation.Set:\n    Value: 0\n    in:\n      - Create.Color: {Color: '#ff0000'}");
    assert_eq!(sat["colors"][0], serde_json::json!([1., 1., 1., 1.]));
}
#[test]
fn native_dim_value_is_supported_without_breaking_legacy_amount() {
    for property in ["Value", "Amount"] {
        let dim=run(&format!("  Modify.Color.Dim:\n    {property}: 0.25\n    in:\n      - Create.Color: {{Color: '#ffffff'}}"));
        assert_eq!(dim["colors"][0], serde_json::json!([0.25, 0.25, 0.25, 1.]));
    }
}

#[test]
fn speed_to_target_uses_two_ordered_values_and_keeps_sign() {
    let result = run("  Convert.Speed.PositionToTarget:\n    in:\n      - Create.Value: {Value: 0.8}\n      - Create.Value: {Value: 0.2}");
    assert!((result["speed"].as_f64().unwrap() + 0.6).abs() < 1e-9);
}
#[test]
fn first_child_generators_do_not_union_later_sibling_banks() {
    let result=run("  Create.Gobo.Constant:\n    Slot: 2\n    in:\n      - Create.Value: {Value: 0.2}\n      - Create.Value: {Value: 0.8}");
    assert_eq!(result["value"], 0.2);
}
