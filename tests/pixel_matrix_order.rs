use schema_rs::{engine::Engine, model::Project, scenic};

fn project(columns: &str, layout: &str) -> Result<Project, String> {
    let scene = scenic::parse(&format!(
        "name: Matrix cable order\nstack:\n  Modify.Color.Pixel.MatrixOrder:\n    Columns: {columns}\n    Layout: {layout}\n    in:\n      - Script.Pixel:\n          Code: '[(pixel+1)/255,0,0]'\n"
    ))?;
    let mut project = Project::demo();
    project.fixtures.truncate(1);
    project.content.retain(|id, _| id == "fixture-1");
    project.fixtures[0].pixel_positions = vec![[0.; 3]; 6];
    project.content.get_mut("fixture-1").unwrap()[0] = Some(scene);
    project.output.enabled = false;
    Ok(project)
}

#[test]
fn maps_row_major_banks_to_each_wiring_order() {
    for (layout, expected) in [
        ("Rows", [1, 2, 3, 4, 5, 6]),
        ("Serpentine rows", [1, 2, 3, 6, 5, 4]),
        ("Columns", [1, 4, 2, 5, 3, 6]),
        ("Serpentine columns", [1, 4, 5, 2, 3, 6]),
    ] {
        let project = project("3", layout).unwrap();
        let scenic = scenic::encode(project.content["fixture-1"][0].as_ref().unwrap()).unwrap();
        assert_eq!(
            scenic,
            scenic::encode(&scenic::parse(&scenic).unwrap()).unwrap()
        );
        let mut engine = Engine::new(project).unwrap();
        engine.tick(0.);
        let snapshot = engine.snapshot();
        assert!(
            snapshot.diagnostics.is_empty(),
            "{:?}",
            snapshot.diagnostics
        );
        let actual: Vec<u8> = snapshot.universes[&0][..18]
            .iter()
            .step_by(3)
            .copied()
            .collect();
        assert_eq!(actual, expected, "{layout}");
    }
}

#[test]
fn invalid_dimensions_do_not_send_unmapped_pixels() {
    assert!(project("0", "Rows").is_err());
    assert!(project("262145", "Rows").is_err());
    assert!(project("3.5", "Rows").is_err());
    let mut engine = Engine::new(project("4", "Serpentine rows").unwrap()).unwrap();
    engine.tick(0.);
    let snapshot = engine.snapshot();
    assert!(snapshot
        .diagnostics
        .iter()
        .any(|message| message.contains("Matrix Order")));
    assert!(snapshot.universes[&0].iter().all(|&byte| byte == 0));
    assert!(!engine.project().output.enabled);
}
