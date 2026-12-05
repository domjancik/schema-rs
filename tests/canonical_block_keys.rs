use schema_rs::{
    engine::{Command, Engine},
    model::Stack,
    scenic,
};
use serde_json::json;

const RENAMES: [(&str, &str); 4] = [
    ("Create.Color.Color", "Create.Color"),
    ("Create.Value.Constant", "Create.Value"),
    ("Create.Position.Constant", "Create.Position"),
    ("Create.Color.Constant", "Create.Color.Grayscale"),
];

#[test]
fn old_scenic_keys_import_but_only_canonical_keys_are_registered_and_written() {
    let mut stack = scenic::parse("name: Legacy\nstack:\n  Create.Color.Color:\n    Color: '#72dec2'\n    in:\n      - Create.Position.Constant:\n          Position: [1, 2, 3]\n      - Create.Color.Constant:\n          Value:\n            Create.Value.Constant: {Value: 0.25}").unwrap();
    assert_eq!(stack.root.behavior, "Create.Color");
    assert_eq!(stack.root.children[0].behavior, "Create.Position");
    assert_eq!(
        stack.root.children[1].drivers["Value"].behavior,
        "Create.Value"
    );
    let encoded = scenic::encode(&stack).unwrap();
    for (old, new) in RENAMES {
        assert!(encoded.contains(&format!("{new}:")));
        assert!(!encoded.contains(old));
        assert!(scenic::new_node(old, 1).is_err());
        assert!(scenic::new_node(new, 1).is_ok());
    }
    assert_eq!(scenic::parse(&encoded).unwrap(), stack);

    // Serialized nodes also occur inside projects, histories, and portable bundles.
    stack.root.behavior = RENAMES[0].0.into();
    stack.root.children[0].behavior = RENAMES[2].0.into();
    stack.root.children[1].behavior = RENAMES[3].0.into();
    stack.root.children[1]
        .drivers
        .get_mut("Value")
        .unwrap()
        .behavior = RENAMES[1].0.into();
    let imported: Stack = serde_json::from_value(json!(stack)).unwrap();
    assert_eq!(imported, scenic::parse(&encoded).unwrap());
}

#[test]
fn legacy_session_preserves_history_and_current_keys_on_resave() {
    let mut e = Engine::new(schema_rs::model::Project::demo()).unwrap();
    e.apply(Command::SetDimmer {
        fixture: "fixture-1".into(),
        value: 0.5,
    })
    .unwrap();
    let saved = serde_json::to_string(&e.checkpoint()).unwrap();
    let legacy = saved
        .replace(
            "\"behavior\":\"Create.Color\"",
            "\"behavior\":\"Create.Color.Color\"",
        )
        .replace(
            "\"behavior\":\"Create.Value\"",
            "\"behavior\":\"Create.Value.Constant\"",
        );
    assert!(legacy.contains("Create.Color.Color") || legacy.contains("Create.Value.Constant"));
    let mut restored = Engine::from_session(serde_json::from_str(&legacy).unwrap()).unwrap();
    restored.apply(Command::Undo).unwrap();
    restored.apply(Command::Redo).unwrap();
    let resaved = serde_json::to_string(&restored.checkpoint()).unwrap();
    for (old, _) in RENAMES {
        assert!(!resaved.contains(old));
    }
}
