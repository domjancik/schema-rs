use super::*;

#[test]
fn repeat_entrance_keeps_child_lights_and_has_one_undo() {
    let mut s = Studio::new();
    s.load_temple(true).unwrap();
    s.action("builder:add:door");
    let door = s.hierarchy.selected.clone().unwrap();
    s.action("builder:pick:light:l");
    s.action("builder:parent");
    s.action(&format!("builder:pick:object:{door}"));
    s.action(&format!("builder:pick:object:{door}"));
    s.write("hierarchy:p:0", json!(3.)).unwrap();
    s.write("hierarchy:p:2", json!(0.)).unwrap();
    let before = s.doc.project.clone();
    let n = s.undo.len();
    s.action("hierarchy:repeat");
    s.action("hierarchy:repeat:ring");
    s.hierarchy_action("repeat:apply").unwrap();
    let after = s.doc.project.clone();
    assert_eq!(s.undo.len(), n + 1);
    assert_eq!(after.fixtures.len(), before.fixtures.len() + 3);
    for (i, f) in after.fixtures[before.fixtures.len()..].iter().enumerate() {
        assert_eq!(f.output, crate::map_add::NO_OUTPUT);
        let scene = &after.scene;
        let lamp = scene.fixture_node(&f.id).unwrap();
        let parent = scene.nodes[lamp].parent.as_ref().unwrap();
        assert_ne!(parent, &door);
        let [x, _, z] = scene.world(parent).unwrap().position;
        let (u, v) = [(0., -3.), (-3., 0.), (0., 3.)][i];
        assert!((x - u).abs() + (z - v).abs() < 1e-7);
        assert_eq!(
            scene.nodes[lamp].local,
            before.scene.nodes[before.scene.fixture_node("l").unwrap()].local
        );
    }
    let mut reopened = Studio::new();
    reopened
        .open_portable(&s.portable_copy(false).unwrap())
        .unwrap();
    assert_eq!(
        reopened.doc.project.scene.nodes.len(),
        after.scene.nodes.len()
    );
    s.action("undo");
    assert_eq!(s.doc.project, before);
    s.action("redo");
    assert_eq!(s.doc.project, after);
}

fn core() -> Studio {
    let mut s = Studio::new();
    for key in ["schema.builder", "schema.stagehand", "schema.sharing"] {
        s.set_extension_enabled(key, false).unwrap();
    }
    s.action("open:Hierarchy");
    assert!(s.layout.items.values().any(|k| k == "Hierarchy"));
    s
}

#[test]
fn group_operations_without_providers_are_atomic_and_keep_world_poses() {
    let mut s = core();
    let first = s.doc.project.fixtures[0].clone();
    let second = s.doc.project.fixtures[1].clone();
    let before = s.doc.project.clone();
    let n = s.undo.len();
    for id in [&first.id, &second.id] {
        s.action(&format!("hierarchy:mark:light:{id}"));
    }
    s.action("hierarchy:group");
    let root = s.hierarchy.selected.clone().unwrap();
    assert_eq!(n + 1, s.undo.len());
    assert_eq!(s.doc.project.fixtures, before.fixtures);
    let grouped = s.doc.project.clone();
    s.action("undo");
    assert_eq!(s.doc.project, before);
    s.action("redo");
    assert_eq!(s.doc.project, grouped);
    s.action(&format!("hierarchy:pick:object:{root}"));
    s.action("hierarchy:parent");
    assert!(
        s.hierarchy_action(&format!("pick:light:{}", first.id))
            .is_err()
    );
    assert_eq!(s.doc.project, grouped);
    s.action("hierarchy:parent");
    assert!(s.write("hierarchy:s:0", json!(0)).is_err());
    assert_eq!(s.doc.project, grouped);
    let y = s.read("hierarchy:p:1").as_f64().unwrap();
    s.write("hierarchy:p:1", json!(y + 2.)).unwrap();
    for i in 0..2 {
        assert_eq!(
            s.doc.project.fixtures[i].position[1],
            before.fixtures[i].position[1] + 2.
        );
    }
    let moved = s.doc.project.clone();
    s.key("delete", false);
    s.key("delete", false);
    assert!(!s.doc.project.scene.nodes.contains_key(&root));
    assert_eq!(s.doc.project.fixtures, moved.fixtures);
    s.action("undo");
    assert_eq!(s.doc.project, moved);
    s.action(&format!("hierarchy:pick:light:{}", first.id));
    s.action("hierarchy:unparent");
    let scene = &s.doc.project.scene;
    assert!(
        scene.nodes[scene.fixture_node(&first.id).unwrap()]
            .parent
            .is_none()
    );
    assert_eq!(s.doc.project.fixtures, moved.fixtures);
}

#[test]
fn offline_temple_round_trip_through_core_keeps_parent_lamp_and_extension_data() {
    let mut a = Studio::new();
    a.load_temple(true).unwrap();
    a.action("builder:add:door");
    let door = a.hierarchy.selected.clone().unwrap();
    a.action("builder:pick:light:l");
    a.action("builder:parent");
    a.action(&format!("builder:pick:object:{door}"));
    a.stagehand_action("example:1").unwrap();
    a.stagehand_action("apply").unwrap();
    a.refresh_geometry().unwrap();
    let triangles = a.scenery.model.as_ref().unwrap().indices.len();
    let original = a.portable_copy(true).unwrap();
    let mut b = core();
    b.open_portable(&original).unwrap();
    b.extensions_tick();
    assert!(b.scenery.model.is_none());
    assert!(!b.extension_enabled("schema.builder"));
    assert!(!b.extension_enabled("schema.stagehand"));
    let document = b.doc.project.clone();
    assert!(document.scene.extensions.contains_key("schema.stagehand"));
    let light = document.scene.fixture_node("l").unwrap();
    assert_eq!(document.scene.nodes[light].parent.as_ref(), Some(&door));
    let start = document.scene.world(light).unwrap().position;
    b.action(&format!("hierarchy:pick:object:{door}"));
    let x = b.read("hierarchy:p:0").as_f64().unwrap();
    b.write("hierarchy:p:0", json!(x + 2.)).unwrap();
    assert!((b.doc.project.scene.world(light).unwrap().position[0] - start[0] - 2.).abs() < 1e-8);
    b.action("hierarchy:pick:light:l");
    b.write("hierarchy:p:1", json!(start[1] + 1.)).unwrap();
    b.project_action("copy").unwrap();
    b.load().unwrap();
    let saved = b.portable_copy(true).unwrap();
    let archive = |raw: &str| {
        schema_rs::project_folder::Folder::from_archive(raw, None)
            .unwrap()
            .0
    };
    let first = archive(&original);
    let second = archive(&saved);
    assert_ne!(first.id, second.id);
    assert!(!first.bundle.resources.is_empty());
    assert!(first.bundle.resources == second.bundle.resources);
    assert_eq!(
        first.bundle.project.scene.extensions,
        second.bundle.project.scene.extensions
    );
    assert_eq!(first.bundle.project.content, second.bundle.project.content);
    assert_eq!(
        serde_json::to_value(first.bundle.assets).unwrap(),
        serde_json::to_value(second.bundle.assets).unwrap()
    );
    let mut c = Studio::new();
    c.open_portable(&saved).unwrap();
    c.extensions_tick();
    assert_eq!(c.doc.project.scene, b.doc.project.scene);
    assert_eq!(c.doc.project.content, b.doc.project.content);
    let lamp = c.doc.project.fixtures.iter().find(|f| f.id == "l").unwrap();
    assert!((lamp.position[0] - start[0] - 2.).abs() < 1e-8);
    assert!((lamp.position[1] - start[1] - 1.).abs() < 1e-8);
    let model = c.scenery.model.as_ref().unwrap();
    assert_eq!(model.indices.len(), triangles);
    assert_eq!(model.images.len(), 3);
    assert!(!c.doc.project.output.enabled);
    // Compare a real Windows Save copy against this platform's independent
    // authoring run. IDs of the two project folders are intentionally distinct.
    if let Some(path) = std::env::var_os("STUDIO_TEST_WINDOWS_COPY") {
        let raw = std::fs::read_to_string(path).unwrap();
        let mut recipient = Studio::new();
        recipient.open_portable(&raw).unwrap();
        recipient.extensions_tick();
        let restored = recipient.scenery.model.as_ref().unwrap();
        assert_eq!(restored.indices.len(), triangles);
        assert_eq!(restored.images.len(), 3);
        assert_eq!(recipient.doc.project.scene, c.doc.project.scene);
        assert_eq!(recipient.doc.project.content, c.doc.project.content);
        let edited = recipient
            .doc
            .project
            .fixtures
            .iter()
            .find(|f| f.id == "l")
            .unwrap();
        assert_eq!(edited.position, lamp.position);
        assert!(!recipient.doc.project.output.enabled);
        eprintln!("Windows copy restored with matching geometry, conversation, stacks and lamp");
    }
    if let Some(path) = std::env::var_os("STUDIO_TEST_TRANSFER_FILE") {
        use std::io::Write;
        std::fs::File::create_new(path)
            .unwrap()
            .write_all(saved.as_bytes())
            .unwrap();
        eprintln!(
            "Transferred {} triangles, lamp at {:?}",
            triangles / 3,
            lamp.position
        );
    }
}
