use super::*;
#[test]
fn scene_parent_and_child_pose_undo_as_one_edit_even_without_a_provider() {
    use schema_rs::scene::{Node as SceneNode, Transform};
    let mut s = Studio::new();
    let mut doc = s.doc.clone();
    let fid = doc.project.fixtures[0].id.clone();
    let p = doc.project.fixtures[0].position;
    let object =
        doc.project
            .scene
            .insert(SceneNode::new("Rail", "test.rail", Transform::default()));
    let lamp = doc.project.ensure_fixture_node(&fid).unwrap();
    doc.project
        .scene
        .reparent(&lamp, Some(&object), true)
        .unwrap();
    *doc.project.scene.extension_mut("test.future", 5).unwrap() = json!({"rail":object});
    s.commit(doc, "Add rail").unwrap();
    let baseline = s.doc.project.clone();
    s.edit("Move rail", |d| {
        d.project
            .scene
            .nodes
            .get_mut(&object)
            .unwrap()
            .local
            .position[0] += 3.;
        Ok(())
    })
    .unwrap();
    assert_eq!(s.timeline().unwrap().undo_depth(), 2);
    let moved = s.doc.project.clone();
    assert_eq!(moved.fixtures[0].position[0], p[0] + 3.);
    s.history_step(false);
    assert_eq!(s.doc.project, baseline);
    let mut resumed = Studio::new();
    resumed
        .rehydrate(&s.doc, s.steps(false, 10), s.steps(true, 10), vec![])
        .unwrap();
    resumed.doc = s.doc.clone();
    resumed.history_step(true);
    assert_eq!(resumed.doc.project, moved);
    assert!(
        resumed
            .doc
            .project
            .scene
            .extension("test.future", 1)
            .is_err()
    );
}
#[test]
fn local_snapshots_restore_program_and_structure_from_engine() {
    let mut s = Studio::new();
    s.desk_action("capture").unwrap();
    s.edit("LED recipe", |d| {
        d.led.insert(d.fixture.clone(), Default::default());
        Ok(())
    })
    .unwrap();
    let original = s.doc.clone();
    s.checkpoint_local("Tuned").unwrap();
    assert!(s.checkpoint_local("Tuned").is_err());
    assert_eq!(s.author.as_ref().unwrap().checkpoint().checkpoints.len(), 1);
    let exported = s.doc.bundle().unwrap();
    let parsed = Doc::new(serde_json::from_value(exported["project"].clone()).unwrap());
    assert_eq!(parsed.show, original.show);
    assert!(parsed.led == original.led);
    s.edit("New version", |d| {
        d.show = Default::default();
        d.led.clear();
        d.project.name = "Other".into();
        Ok(())
    })
    .unwrap();
    let mut fresh = Studio::new();
    fresh
        .rehydrate(&s.doc, s.steps(false, 12), vec![], s.marks())
        .unwrap();
    fresh.doc = s.doc.clone();
    fresh.restore_local(0).unwrap();
    assert_eq!(fresh.doc.show, original.show);
    assert!(fresh.doc.led == original.led);
    assert_eq!(fresh.doc.project, original.project);
    fresh.history_step(false);
    assert_eq!(fresh.doc.project.name, "Other");
    fresh.history_step(true);
    assert_eq!(fresh.doc.project, original.project);
}
#[test]
fn imported_duplicate_names_are_recoverable_and_keep_extensions() {
    let mut s = Studio::new();
    let mut a = s.doc.clone();
    a.project.authoring = Some(
        serde_json::from_value(
            json!({"version":1,"show":{"custom":4},"extensions":{"video":{"timing":1}},"led":{}}),
        )
        .unwrap(),
    );
    a.read_authoring().unwrap();
    a.show.next_control = 7;
    a.validate().unwrap();
    let p = a.authored().unwrap();
    let value = json!(p.authoring.as_ref().unwrap());
    assert_eq!(value["show"]["custom"], 4);
    assert_eq!(value["extensions"]["video"]["timing"], 1);
    s.rehydrate(
        &a,
        vec![],
        vec![],
        vec![("old".into(), a.clone()), ("old".into(), a.clone())],
    )
    .unwrap();
    assert_eq!(s.legacy_marks.len(), 1);
    assert_eq!(s.marks().len(), 2);
}
#[test]
fn one_gesture_is_one_transaction_and_no_op_does_not_record() {
    let mut s = Studio::new();
    let before = s.doc.project.clone();
    s.preview = true;
    for i in 0..50 {
        s.edit("Adjust", |d| {
            d.project.fixtures[0].dimmer = i as f64 / 100.;
            Ok(())
        })
        .unwrap()
    }
    s.preview = false;
    assert!(s.undo.is_empty());
    s.edit("Adjust", |d| {
        d.project.fixtures[0].dimmer = 0.49;
        Ok(())
    })
    .unwrap();
    s.commit(s.doc.clone(), "No change").unwrap();
    assert_eq!(s.timeline().unwrap().undo_depth(), 1);
    s.history_step(false);
    assert_eq!(s.doc.project, before);
}
