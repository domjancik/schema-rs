use schema_rs::{
    engine::Engine,
    model::{Project, Stack},
    scenic,
};

#[test]
fn merge_alias_normalizes_in_scenic_and_json_without_changing_order() {
    let yaml = "name: Merge\nstack:\n  Tool.Merge:\n    in:\n      - Create.Value: {Value: 0.2}\n      - Create.Color: {Color: '#ff0000'}\n      - Create.Value: {Value: 0.7}";
    let stack = scenic::parse(yaml).unwrap();
    assert_eq!(stack.root.behavior, "Combine.Merge");
    assert_eq!(
        scenic::parse(&scenic::encode(&stack).unwrap()).unwrap(),
        stack
    );
    let json = serde_json::to_string(&stack)
        .unwrap()
        .replace("Combine.Merge", "Tool.Merge");
    assert_eq!(serde_json::from_str::<Stack>(&json).unwrap(), stack);
    assert!(scenic::new_node("Tool.Merge", 1).is_err());
    assert!(scenic::catalog()
        .iter()
        .any(|row| row.key == "Combine.Merge"));
    let mut project = Project::demo();
    project.content.get_mut("fixture-1").unwrap()[0] = Some(stack);
    let mut engine = Engine::new(project).unwrap();
    engine.tick(0.);
    let result = &engine.snapshot().fixtures[0].result;
    assert_eq!(result.value, Some(0.7));
    assert_eq!(result.colors.as_ref().unwrap()[0], [1., 0., 0., 1.]);
}

#[test]
fn retired_index_tools_still_run_in_imports_and_restore_their_state() {
    let counter =
        scenic::parse("name: Index\nstack:\n  Tool.Deprecated.Index.Counter: {Period: 0}").unwrap();
    let pick = scenic::parse("name: Pick\nstack:\n  Tool.Deprecated.Pick.Index:\n    in:\n      - Create.Value: {Value: 0.1}\n      - Create.Value: {Value: 0.9}\n      - Tool.Deprecated.Index.Counter: {Period: 0}").unwrap();
    for stack in [&counter, &pick] {
        assert!(scenic::new_node(&stack.root.behavior, 1).is_err());
        assert_eq!(
            scenic::parse(&scenic::encode(stack).unwrap()).unwrap(),
            *stack
        );
    }
    assert!(!scenic::catalog()
        .iter()
        .any(|row| row.key.starts_with("Tool.Deprecated.")));
    let mut project = Project::demo();
    project.content.get_mut("fixture-1").unwrap()[0] = Some(pick);
    let mut engine = Engine::new(project).unwrap();
    engine.tick(0.);
    let mut restored = Engine::from_session(engine.checkpoint()).unwrap();
    for expected in [None, Some(0.1), Some(0.9)] {
        engine.tick(0.01);
        restored.tick(0.01);
        assert_eq!(engine.snapshot().fixtures[0].result.value, expected);
        assert_eq!(restored.snapshot().fixtures[0].result.value, expected);
    }
}
