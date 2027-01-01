use super::*;

#[test]
fn applied_pieces_can_be_recovered_without_sharing_device_history() {
    let mut s = initial();
    capture(&mut s);
    let mut next = s.doc.clone();
    next.project.content.get_mut("fixture-1").unwrap()[0]
        .as_mut()
        .unwrap()
        .name = "Session pulse".into();
    s.commit(next, "Stagehand · generated · 12345678").unwrap();
    let recent = &s.saved_storage_catalog()["recent"][0];
    assert_eq!(recent["name"], "Session pulse");
    let id = recent["id"].as_str().unwrap();
    assert!(!s.portable_copy(false).unwrap().contains(id));
    assert!(
        !serde_json::to_string(&s.hosted_bundle().unwrap())
            .unwrap()
            .contains(id)
    );
    let previous = s.doc.saved_catalog()["items"][0].clone();
    s.saved_storage_action(&format!("recent:{id}")).unwrap();
    let catalog = s.doc.saved_catalog();
    let items = catalog["items"].as_array().unwrap();
    assert_eq!(items.len(), 2);
    assert!(items.contains(&previous));
    assert!(items.iter().any(|item| item["name"] == "Session pulse"));
    s.action("undo");
    assert_eq!(s.doc.saved_catalog()["items"], json!([previous]));
    s.extensions_reset();
    assert_eq!(s.saved_storage_catalog()["recent"], json!([]));
}

fn initial() -> Studio {
    let mut s = Studio::new();
    s.doc.switch("fixture-1".into(), 0);
    assert!(s.doc.stack().is_some());
    s
}

fn capture(s: &mut Studio) {
    let mut d = s.doc.clone();
    d.saved_edit(&json!({"action":"save","name":"First pulse",
        "targets":[{"fixture":"fixture-1","layer":0}]}))
        .unwrap();
    s.commit(d, "Saved stack").unwrap();
}

#[test]
fn unused_stack_survives_portable_and_hosted_saves() {
    let mut s = initial();
    let before = s.revision_codes();
    let content = s.doc.project.content.clone();
    capture(&mut s);
    let after = s.revision_codes();
    assert_ne!(before.0, after.0);
    assert_ne!(before.1, after.1);
    assert_eq!(content, s.doc.project.content);
    let catalog = s.doc.saved_catalog();
    assert_eq!(catalog["items"][0]["name"], "First pulse");
    let hosted = s.hosted_bundle().unwrap();
    assert_eq!(schema_rs::saved::catalog(&hosted.project), catalog);
    let (reopened, _) = Studio::decode_portable(&s.portable_copy(false).unwrap()).unwrap();
    assert_eq!(reopened.saved_catalog(), catalog);
    s.action("undo");
    assert_eq!(s.revision_codes(), before);
    assert_eq!(s.doc.saved_catalog()["items"], json!([]));
}

#[test]
fn import_is_explicit_and_invalid_files_leave_history_untouched() {
    let mut s = initial();
    capture(&mut s);
    let id = s.doc.saved_catalog()["items"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let package = s.doc.saved_package(&id).unwrap();
    let mut other = initial();
    let before = other.revision_codes();
    assert!(other.import_saved_stack("{}").is_err());
    assert_eq!(before, other.revision_codes());
    other.import_saved_stack(&package.to_string()).unwrap();
    assert_eq!(other.doc.saved_catalog()["items"][0]["name"], "First pulse");
    assert_eq!(other.undo.len(), 1);
}
