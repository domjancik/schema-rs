use schema_rs::{engine::Engine, model::Project, output_patch};

#[test]
fn studio_unpatched_lamps_evaluate_without_claiming_slots_or_routes() {
    let wired = Project::demo();
    assert!(!wired.output.enabled);
    let mut reference = Engine::new(wired.clone()).unwrap();
    reference.tick(0.25);
    let mut project = wired.clone();
    for f in &mut project.fixtures[1..] {
        f.output = ":none".into();
        f.address = 1;
    }
    let plan = output_patch::plan_repatch(&wired, &project).unwrap();
    assert_eq!(plan.vacated.len(), 1);
    assert_eq!((plan.vacated[0].start, plan.vacated[0].length), (3, 21));
    assert!(output_patch::plan_repatch(&project, &wired)
        .unwrap()
        .vacated
        .is_empty());
    let saved = serde_json::to_vec(&project).unwrap();
    let mut engine = Engine::new(serde_json::from_slice(&saved).unwrap()).unwrap();
    engine.tick(0.25);
    let frame = engine.snapshot();
    let expected = &reference.snapshot().universes[&0];
    assert!(frame.diagnostics.is_empty());
    assert!(frame.destination_universes.is_empty());
    assert_eq!(frame.universes.len(), 1);
    assert_eq!(frame.universes[&0][..3], expected[..3]);
    assert!(frame.universes[&0][3..].iter().all(|&x| x == 0));
    assert_eq!(frame.unpatched_preview.len(), 7);
    for (i, f) in project.fixtures.iter().enumerate().skip(1) {
        assert_eq!(frame.unpatched_preview[&f.id], expected[3 * i..3 * i + 3]);
    }
    assert!(expected[3..24].iter().any(|&x| x != 0));
    assert!(serde_json::to_value(frame)
        .unwrap()
        .get("unpatched_preview")
        .is_none());
}

#[test]
fn unpatched_does_not_bypass_address_or_model_validation() {
    let mut p = Project::demo();
    p.fixtures[0].output = ":none".into();
    p.validate().unwrap();
    p.fixtures[0].universe = 1;
    assert!(p.validate().is_err());
    p.fixtures[0].universe = 0;
    p.fixtures[0].address = 2;
    assert!(p.validate().is_err());
    p.fixtures[0].address = 1;
    p.fixtures[0].dmx_model = Some("missing".into());
    assert!(p.validate().unwrap_err().contains("Unknown DMX model"));
    p.fixtures[0].dmx_model = None;
    p.fixtures[0].output = ":unknown".into();
    assert!(p
        .validate()
        .unwrap_err()
        .contains("Unknown output destination"));
}
