use super::*;

fn wash() -> Vec<Value> {
    (0..65)
        .map(|i| json!({"op":"tint","ids":"all","color":format!("#ff00{i:02x}")}))
        .collect()
}

#[test]
fn one_preview_and_one_undo_across_a_batch_boundary() {
    let mut s = Studio::new();
    let before = s.doc.project.clone();
    let scope = Scope::from_studio(&s);
    s.stagehand_finish(
        "Wash".into(),
        scope,
        Plan {
            actions: wash(),
            reply: "All layers reviewed".into(),
        },
    )
    .unwrap();
    let preview = s.stagehand_preview_doc().unwrap().project.clone();
    assert_ne!(preview, before);
    assert_eq!(before, s.doc.project);
    assert_eq!(s.stagehand.transcript.len(), 1);
    s.stagehand_action("apply").unwrap();
    assert_ne!(s.doc.project, before);
    s.stagehand_action("undo").unwrap();
    assert_eq!(s.doc.project, before);
}

#[test]
fn invalid_suffix_discards_the_prefix_and_reports_the_absolute_index() {
    let s = Studio::new();
    let before = s.doc.project.clone();
    let scope = Scope::from_studio(&s);
    let mut actions = wash();
    actions[64]["color"] = json!("invalid");
    let error = candidate_checked(&s.doc, &actions, &scope, &s.providers)
        .err()
        .unwrap();
    assert_eq!(error.action_index, Some(64));
    assert_eq!(s.doc.project, before);
    let too_many = vec![Value::Null; MAX_DRAFT_ACTIONS + 1];
    let limit = candidate_checked(&s.doc, &too_many, &scope, &s.providers)
        .err()
        .unwrap();
    assert_eq!(limit.code, "action_count");
}
