use super::*;
fn permissions() -> Scope {
    Scope {
        lighting: true,
        emitters: true,
        lights: false,
        scene: false,
        selected_only: false,
        fixtures: Default::default(),
        object: None,
    }
}
#[test]
fn color_keeps_drivers_and_secondary_layers() {
    let doc = Doc::new(seed());
    let (next, changes) = edits::candidate(
        &doc,
        &[json!({"op":"color","ids":"all","color":"#fe0077"})],
        &permissions(),
    )
    .unwrap();
    assert_eq!(changes.len(), doc.project.fixtures.len());
    for (key, layers) in &doc.project.content {
        let mut expected = layers.clone();
        expected[0]
            .as_mut()
            .unwrap()
            .root
            .find_mut(7)
            .unwrap()
            .properties
            .insert("Color".into(), json!("#fe0077"));
        assert_eq!(&next.project.content[key], &expected);
    }
}
#[test]
fn protect_selected_and_disallow_implicit_receiver_cleanup() {
    let doc = Doc::new(seed());
    let mut perm = permissions();
    let lamp = doc.fixture.clone();
    let spatial = json!({"op":"spatial","ids":"all","name":"Glow","color":"#00ff80","points":[[0,0,0],[0,0,0],[0,0,0],[0,0,0]],"radius":15,"radiusFrom":0,"duration":6,"intensity":0.8,"ping":false});
    let (next, _) = edits::candidate(&doc, &[spatial], &perm).unwrap();
    let source = next.project.fixtures.last().unwrap();
    assert_eq!(next.project.fixtures.len(), doc.project.fixtures.len() + 1);
    let node = &next.project.content[&source.id][0].as_ref().unwrap().root;
    assert!(node.drivers.contains_key("Range"));
    let remove = json!({"op":"removeSources","sources":[source.id]});
    perm.lighting = false;
    assert!(edits::candidate(&next, std::slice::from_ref(&remove), &perm).is_err());
    perm.lighting = true;
    let (clean, _) = edits::candidate(&next, &[remove], &perm).unwrap();
    assert_eq!(doc.project.content, clean.project.content);
    perm.selected_only = true;
    perm.fixtures.insert(lamp);
    let other = &doc.project.fixtures[1].id;
    assert!(
        edits::candidate(
            &doc,
            &[json!({"op":"color","ids":[other],"color":"#ff0000"})],
            &perm
        )
        .is_err()
    );
}
#[test]
fn protected_parent_cannot_move_child_lamp() {
    let mut doc = Doc::new(seed());
    let parent = doc.project.scene.insert(schema_rs::scene::Node::new(
        "Test",
        "box",
        Default::default(),
    ));
    let child = doc.project.ensure_fixture_node(&doc.fixture).unwrap();
    doc.project
        .scene
        .reparent(&child, Some(&parent), true)
        .unwrap();
    let mut perm = permissions();
    perm.scene = true;
    let change = json!({"op":"object","id":parent,"position":[5,0,0]});
    assert!(edits::candidate(&doc, std::slice::from_ref(&change), &perm).is_err());
    perm.lights = true;
    let (next, _) = edits::candidate(&doc, &[change], &perm).unwrap();
    assert_eq!(
        next.project.fixtures[0].position[0],
        doc.project.fixtures[0].position[0] + 5.
    );
}
#[test]
fn preview_then_refine_then_apply_is_one_history_edit() {
    let mut s = Studio::new();
    let original = s.doc.project.clone();
    let depth = s.undo.len();
    s.stagehand_submit("Make all lights pulse blue").unwrap();
    s.stagehand_submit("slower").unwrap();
    assert_eq!(s.undo.len(), depth);
    assert_eq!(s.doc.project, original);
    assert!(s.stagehand_preview_doc().is_some());
    s.stagehand_action("apply").unwrap();
    assert_eq!(s.undo.len(), depth + 1);
    assert_ne!(s.doc.project, original);
    s.history_step(false);
    assert_eq!(s.doc.project, original);
    assert!(s.stagehand.transcript.is_empty());
    s.history_step(true);
    assert_eq!(s.stagehand.transcript.len(), 2);
}
#[test]
fn action_escaping_grants_is_all_or_nothing() {
    let doc = Doc::new(seed());
    let before = doc.project.clone();
    let result = edits::candidate(
        &doc,
        &[
            json!({"op":"color","color":"#ffee00","ids":"all"}),
            json!({"op":"place","kind":"box"}),
        ],
        &permissions(),
    );
    assert!(result.is_err());
    assert_eq!(doc.project, before);
}

#[test]
fn builder_pose_parent_and_copy_respect_permissions() {
    let mut doc = Doc::new(seed());
    let mut scope = permissions();
    scope.scene = true;
    scope.lights = true;
    let root = doc.project.scene.insert(schema_rs::scene::Node::new(
        "Arch",
        "door",
        Default::default(),
    ));
    let (doc, _) = edits::candidate(
        &doc,
        &[json!({"op":"addLight","name":"Focus","rotation":[0.1,0.2,0.3],"angle":71})],
        &scope,
    )
    .unwrap();
    let spot = doc.project.fixtures.last().unwrap();
    assert_eq!(spot.name, "Focus");
    assert_eq!(spot.rotation, [0.1, 0.2, 0.3]);
    assert_eq!(crate::builder::angle(&doc.project, &spot.id), 71.);
    let (grouped, _) = edits::candidate(
        &doc,
        &[json!({"op":"parent","id":spot.id,"parent":root})],
        &scope,
    )
    .unwrap();
    let copy = json!({"op":"duplicateObject","id":root});
    let (copied, _) = edits::candidate(&grouped, std::slice::from_ref(&copy), &scope).unwrap();
    assert_eq!(
        copied.project.fixtures.len(),
        grouped.project.fixtures.len() + 1
    );
    scope.lights = false;
    assert!(edits::candidate(&grouped, &[copy], &scope).is_err());
    assert!(edits::candidate(&grouped, &[json!({"op":"removeObject","id":root})], &scope).is_err());
}

#[test]
fn temple_blue_wash_changes_all_nine_evaluated_lamps_and_keeps_dimming() {
    let mut s = Studio::new();
    s.load_temple(true).unwrap();
    let original = s.doc.project.clone();
    s.stagehand_action("example:1").unwrap();
    s.stagehand_action("apply").unwrap();
    // Temple consumes bundled global inputs, just like the Studio mixer.
    let load = |project: &Project| {
        let mut engine = schema_rs::engine::Engine::new(project.clone()).unwrap();
        let mut bundle = s.doc.engine_bundle().unwrap();
        bundle.project = project.clone();
        let prepared =
            schema_rs::engine::Engine::prepare_bundle(engine.checkpoint(), bundle).unwrap();
        engine.install_bundle(prepared).unwrap();
        engine
    };
    let mut warm = load(&original);
    let mut blue = load(&s.doc.project);
    // Animated lamps pass through black. Check every frame, and require
    // each physical light to contribute a visible blue capture sample.
    let mut seen = BTreeSet::new();
    for _ in 0..160 {
        warm.tick(0.05);
        blue.tick(0.05);
        let snapshot = blue.snapshot();
        for (before, after) in warm.snapshot().fixtures.iter().zip(&snapshot.fixtures) {
            if before.fixture.pixel_positions.is_empty() {
                continue;
            }
            let id = &before.fixture.id;
            let a = before.result.colors.as_ref().unwrap()[0];
            let b = after.result.colors.as_ref().unwrap()[0];
            if b[2] > 0. {
                assert!(b[2] > b[1] && b[1] > b[0], "{id} {a:?} -> {b:?}");
            }
            assert!(
                (a[0].max(a[1]).max(a[2]) - b[2]).abs() < 1e-6,
                "{id} {a:?} -> {b:?}"
            );
            assert_eq!(before.result.value, after.result.value);
            let layers = &s.doc.project.content[id];
            assert_eq!(
                layers[0].as_ref().unwrap().root.children[0].children[0],
                original.content[id][0].as_ref().unwrap().root
            );
            assert_eq!(layers[1..], original.content[id][1..]);
            let lamp = crate::capture::Light::read(&s.doc.project, &snapshot, after, None);
            let rgb = lamp.rgb[0];
            if rgb[2] > rgb[1] && rgb[2] > rgb[0] {
                seen.insert(id.clone());
            }
        }
        if seen.len() == 9 {
            break;
        }
    }
    assert_eq!(seen.len(), 9, "visible blue lamps: {seen:?}");
}

#[test]
fn temple_recipes_use_existing_physical_lamps() {
    let mut s = Studio::new();
    s.load_temple(true).unwrap();
    let before = s.doc.project.clone();
    for key in ["example:1", "example:0", "example:2"] {
        s.stagehand_action(key).unwrap();
        let preview = s.stagehand_preview_doc().unwrap();
        assert_eq!(
            preview
                .project
                .fixtures
                .iter()
                .filter(|f| !f.pixel_positions.is_empty())
                .count(),
            9
        );
        assert_eq!(
            preview.project.fixtures.len(),
            before.fixtures.len() + usize::from(key == "example:2")
        );
        assert_eq!(s.doc.project, before);
        s.stagehand_action("cancel").unwrap();
    }
}
