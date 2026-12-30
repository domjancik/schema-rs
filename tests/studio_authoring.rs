//! Shared authoring APIs must work without Studio or a network host.
use schema_rs::{
    engine::{edit_parameter, Command, Engine},
    inputs::Event,
    model::Project,
    runtime::EngineSession,
};
use serde_json::json;

#[test]
fn draft_commit_projection_and_checkpoint_keep_one_history() {
    let p = Project::demo();
    let mut draft = p.clone();
    let node = p.content["fixture-1"][0].as_ref().unwrap().root.children[0].id;
    let change = || Command::SetProperty {
        fixture: "fixture-1".into(),
        layer: 0,
        node,
        key: "Color".into(),
        value: json!("#112233"),
    };
    assert!(edit_parameter(&mut draft, Command::Undo).is_err());
    assert_eq!(draft, p);
    edit_parameter(&mut draft, change()).unwrap();
    assert_ne!(p, draft);
    let mut author = Engine::new(p.clone()).unwrap();
    author
        .apply(Command::SaveCheckpoint {
            name: "before".into(),
        })
        .unwrap();
    author.apply(change()).unwrap();
    assert_eq!(author.project(), &draft);
    assert_eq!(author.named("before"), Some(&p));
    assert_eq!(author.previous(0, false), Some(&p));
    assert_eq!(author.undo_depth(), 1);
    author.apply(Command::Undo).unwrap();
    assert_eq!(author.previous(0, true), Some(&draft));
    author.apply(Command::Redo).unwrap();
    let mut projected = EngineSession::new(p).unwrap();
    let first = projected.revision();
    let next = projected.playback_edit(change(), first).unwrap();
    assert!(next > first);
    assert!(projected.playback_edit(change(), first).is_err());
    assert_eq!(projected.publication().project, draft);
    assert_eq!(projected.history()["entries"].as_array().unwrap().len(), 1);
    draft.name = "Runtime projection".into();
    author.reconcile_current(draft.clone()).unwrap();
    assert_eq!(author.project(), &draft);
    assert_eq!(author.undo_depth(), 1);
    let revision = author.revision();
    author.reconcile_current(draft).unwrap();
    assert_eq!(author.revision(), revision);
}

#[test]
fn inspection_names_exclude_values_and_drivers_remain_latched() {
    let p = Project::demo();
    let node = p.content["fixture-1"][0].as_ref().unwrap().root.id;
    let mut s = EngineSession::new(p).unwrap();
    s.command(
        Command::Input {
            event: Event::Osc {
                address: "/lamp".into(),
                arguments: vec![json!(1234)],
            },
        },
        None,
    )
    .unwrap();
    let frame = s.advance(0.1).unwrap();
    assert_eq!(frame.reference_names()["OSC"], ["/lamp"]);
    assert!(s.driven_property("fixture-1", 0, node, "Value").is_some());
    assert!(s.driven_property("fixture-1", 0, node, "Unknown").is_none());
    assert_eq!(s.revision(), frame.snapshot.revision);
}
