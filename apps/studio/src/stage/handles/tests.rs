use super::*;

fn path() -> Node {
    serde_json::from_value(json!({
        "id":1,"behavior":"Light.Emitter","properties":{"Range":3.,"Intensity":0.33},
        "children":[{"id":2,"behavior":"Create.Position.Bezier","properties":{
            "P0":[0.,0.,0.],"P1":[1.,0.,1.],"P2":[1.,2.,1.],"P3":[3.,2.,4.],"Duration":8.
        }}]
    }))
    .unwrap()
}

#[test]
fn moving_one_tangent_preserves_the_other_points_and_receiver_routing() {
    let mut emitter = path();
    let before = emitter.clone();
    let mut points = Path::read(&emitter).unwrap();
    points.translate("p1", V::Y).unwrap();
    points.write(&mut emitter).unwrap();
    let mut expected = before;
    expected.children[0]
        .properties
        .insert("P1".into(), json!([1., 1., 1.]));
    assert_eq!(emitter, expected);
}

#[test]
fn range_endpoint_keeps_the_original_driver_and_rejects_implicit_mappings() {
    let mut emitter = path();
    let driver: Node = serde_json::from_value(
        json!({"id":3,"behavior":"Create.Value.Bezier","properties":{"Control1":0.2}}),
    )
    .unwrap();
    emitter.drivers.insert("Range".into(), driver.clone());
    assert_eq!(radius(&emitter), None);
    emitter.driver_ranges.insert("Range".into(), [0.1, 4.]);
    set_radius(&mut emitter, 6.).unwrap();
    assert_eq!(emitter.driver_ranges["Range"], [0.1, 6.]);
    assert_eq!(emitter.drivers["Range"], driver);
    assert_eq!(emitter.properties["Range"], 3.);
}

#[test]
fn projection_drag_preserves_capture_depth_in_both_camera_modes() {
    for ortho in [false, true] {
        let cam = Camera {
            ortho,
            ..Default::default()
        };
        let r = rect(0., 0., 900., 500.);
        let m = cam.frame(r.size()).1;
        let a = v(2., 3., -1.);
        let moved = a + offset(cam, r, a, p(40., -20.)).unwrap();
        let delta = project(m, moved, r.size()).unwrap() - project(m, a, r.size()).unwrap();
        assert!(delta.distance(p(40., -20.)) < 0.01);
    }
}

#[test]
fn beam_handle_drags_with_one_undo_and_never_writes_in_clean_view() {
    let mut s = Studio::new();
    s.build_layout();
    let size = p(1600., 960.);
    s.frame(size);
    s.action("builder:add:fixture");
    s.frame(size);
    let id = s.doc.fixture.clone();
    let count = s.undo.len();
    let previous = crate::builder::angle(&s.doc.project, &id);
    let knob = s
        .canvas
        .hits
        .iter()
        .find(|h| h.key.starts_with("spatial:angle:"))
        .expect("beam handle");
    let start = knob.r.center();
    assert_eq!(s.canvas.find(start).unwrap().key, knob.key);
    s.down(start, false);
    let end = start + p(30., 0.);
    s.motion(end);
    assert_eq!(previous, crate::builder::angle(&s.doc.project, &id));
    s.up(end);
    assert!(crate::builder::angle(&s.doc.project, &id) > previous);
    assert_eq!(s.undo.len(), count + 1);
    s.history_step(false);
    assert_eq!(crate::builder::angle(&s.doc.project, &id), previous);
    s.stage_layers.clean = true;
    assert!(!s.spatial_enabled());
}

#[test]
fn draft_beam_gesture_is_scoped_and_discardable() {
    let mut s = Studio::new();
    s.build_layout();
    let size = p(1600., 960.);
    s.frame(size);
    s.action("builder:add:fixture");
    let id = s.doc.fixture.clone();
    let before = s.doc.project.clone();
    let count = s.undo.len();
    let old = crate::builder::angle(&before, &id);
    for allowed in [false, true] {
        if allowed {
            s.stagehand_action("lights").unwrap();
        }
        s.stagehand_submit("Make all lights pulse amber").unwrap();
        s.frame(size);
        let knob = s
            .canvas
            .hits
            .iter()
            .find(|h| h.key.starts_with("spatial:angle:"));
        assert_eq!(knob.is_some(), allowed);
        if let Some(handle) = knob {
            let start = handle.r.center();
            s.down(start, false);
            s.up(start + p(22., 0.));
            assert_eq!(
                crate::builder::angle(&s.stagehand_preview_doc().unwrap().project, &id),
                old + 11.
            );
        }
        s.stagehand_action("cancel").unwrap();
        assert_eq!(s.doc.project.scene.nodes, before.scene.nodes);
        assert_eq!(s.undo.len(), count);
    }
}

#[test]
fn tempo_followup_keeps_the_edited_radius_endpoint() {
    let mut s = Studio::new();
    s.stagehand_submit("Create an expanding cyan sphere")
        .unwrap();
    let version = s.stagehand_draft_version().unwrap();
    let source = s
        .stagehand_preview_doc()
        .unwrap()
        .project
        .content
        .keys()
        .find(|k| !s.doc.project.content.contains_key(*k))
        .unwrap()
        .clone();
    s.stagehand_edit_draft(version, "Set emitter radius", |d| {
        Change::Radius(7.).apply(d, &source, 0)
    })
    .unwrap();
    s.stagehand_submit("Make it slower").unwrap();
    let next = &s.stagehand_preview_doc().unwrap().project.content[&source][0]
        .as_ref()
        .unwrap()
        .root;
    assert_eq!(next.driver_ranges["Range"], [0.1, 7.]);
    assert!(next.children[0].properties["Duration"].as_f64().unwrap() > 6.);
    assert!(!s.doc.project.content.contains_key(&source));
}

#[test]
fn draft_radius_drag_changes_only_the_proposed_endpoint_before_apply() {
    let mut s = Studio::new();
    s.load_temple(true).unwrap();
    s.build_layout();
    let size = p(1600., 960.);
    s.frame(size);
    let previous = s.doc.project.clone();
    let count = s.undo.len();
    s.stagehand_submit("Create an expanding cyan sphere")
        .unwrap();
    s.frame(size);
    let subject = s.spatial_subject().expect("editable draft");
    let source = subject.id.to_string();
    let version = subject.version.unwrap();
    let mut expected = subject.doc.project.clone();
    expected.content.get_mut(&source).unwrap()[0]
        .as_mut()
        .unwrap()
        .root
        .driver_ranges
        .get_mut("Range")
        .unwrap()[1] = 12.;
    let knob = s
        .canvas
        .hits
        .iter()
        .find(|h| h.key.starts_with("spatial:range:"))
        .expect("range handle");
    let start = knob.r.center();
    assert_eq!(s.canvas.find(start).unwrap().key, knob.key);
    s.down(start, false);
    let end = start + p(20., 0.);
    s.motion(end);
    s.up(end);
    assert_eq!(s.doc.project, previous);
    assert_eq!(s.undo.len(), count);
    assert_ne!(s.stagehand_draft_version(), Some(version));
    assert_eq!(s.stagehand_preview_doc().unwrap().project, expected);
    s.stagehand_action("apply").unwrap();
    assert_eq!(s.undo.len(), count + 1);
    // Apply also saves the conversation under the Stagehand extension.
    assert_eq!(s.doc.project.content, expected.content);
    assert_eq!(s.doc.project.fixtures, expected.fixtures);
    assert_eq!(s.doc.project.scene.nodes, expected.scene.nodes);
    s.stagehand_action("undo").unwrap();
    assert_eq!(s.doc.project.content, previous.content);
    assert_eq!(s.doc.project.fixtures, previous.fixtures);
    assert_eq!(s.doc.project.scene.nodes, previous.scene.nodes);
}
