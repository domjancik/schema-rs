use super::*;
use schema_rs::scene::Node as SceneNode;

#[test]
fn detached_door_preserves_world_pose_and_owns_an_unpatched_light() {
    let mut studio = Studio::new();
    let mut source = studio.doc.clone();
    let outer = source.project.scene.insert(SceneNode::new(
        "Outside",
        "group",
        Transform {
            position: [3., 0., 2.],
            ..Default::default()
        },
    ));
    let mut door = SceneNode::new("Door", "door", Transform::default());
    door.parent = Some(outer);
    let door = source.project.scene.insert(door);
    let lamp = crate::builder::add_spot(&mut source, [3., 2., 2.]).unwrap();
    let child = source.project.ensure_fixture_node(&lamp).unwrap();
    source
        .project
        .scene
        .reparent(&child, Some(&door), true)
        .unwrap();
    let program = source.project.content[&lamp][0].clone().unwrap();
    source.show.manual.insert(lamp.clone(), program.clone());
    source.led.insert(lamp.clone(), Default::default());
    source.temple_pack = Some(Arc::from(
        include_bytes!("../../../assets/temple/temple.glb").as_slice(),
    ));

    // Deliberate name, scene ID and lamp ID collisions with different content.
    let mut original = studio.doc.clone();
    original
        .project
        .scene
        .insert(SceneNode::new("Door", "group", Transform::default()));
    assert_eq!(
        crate::builder::add_spot(&mut original, [0.; 3]).unwrap(),
        lamp
    );
    studio.commit(original, "Prepare destination").unwrap();
    let before = studio.doc.project.clone();
    let mut draft = studio.doc.clone();
    let id = import_branch(&source, &mut draft, &door, &studio.providers).unwrap();
    let scene = &draft.project.scene;
    assert_eq!(scene.nodes.len(), before.scene.nodes.len() + 2);
    assert_ne!(scene.nodes[&id].name, "Door");
    assert!(scene.nodes[&id].parent.is_none());
    assert_eq!(
        scene.world(&id).unwrap(),
        source.project.scene.world(&door).unwrap()
    );
    let new = draft.project.fixtures.last().unwrap();
    assert_ne!(new.id, lamp);
    assert_eq!(new.output, crate::map_add::NO_OUTPUT);
    assert_eq!((new.universe, new.address), (0, 1));
    assert_eq!(new.position, [3., 2., 2.]);
    let light = scene.fixture_node(&new.id).unwrap();
    assert_eq!(scene.nodes[light].parent.as_ref(), Some(&id));
    assert_eq!(
        draft.project.content[&new.id],
        source.project.content[&lamp]
    );
    assert_eq!(draft.show.manual[&new.id], program);
    assert!(draft.led[&new.id] == source.led[&lamp]);
    assert!(draft.show.managed.contains(&new.id));
    assert_eq!(draft.project.content[&lamp], before.content[&lamp]);
    let depth = studio.undo.len();
    studio.commit(draft, "Import assembly").unwrap();
    assert_eq!(studio.undo.len(), depth + 1);
    let mut reopened = Studio::new();
    reopened
        .open_portable(&studio.portable_copy(false).unwrap())
        .unwrap();
    assert_eq!(reopened.doc.project.scene, studio.doc.project.scene);
    studio.history_step(false);
    assert_eq!(studio.doc.project, before);
}

#[test]
fn import_only_referenced_mesh_once_and_reject_damaged_source() {
    let studio = Studio::new();
    let mut source = studio.doc.clone();
    let bytes: Arc<[u8]> = Arc::from(include_bytes!("../../../Examples/Steps.glb").as_slice());
    let key = format!(
        "schema.builder/{}.glb",
        schema_rs::project_folder::archive::digest(&bytes)
    );
    let mut mesh = SceneNode::new("Steps", "glb", Transform::default());
    mesh.data = json!({"resource":key,"size":[1.,1.,1.]});
    let root = source.project.scene.insert(mesh);
    source.modules.insert(key.clone(), bytes.clone());
    source.modules.insert("unused.glb".into(), bytes.clone());
    let mut draft = studio.doc.clone();
    for _ in 0..2 {
        import_branch(&source, &mut draft, &root, &studio.providers).unwrap();
        assert_eq!(draft.modules.len(), 1);
        assert!(Arc::ptr_eq(&draft.modules[&key], &bytes));
    }
    source.modules.insert(key, Arc::from([0u8; 4]));
    assert!(
        import_branch(&source, &mut draft, &root, &studio.providers)
            .unwrap_err()
            .contains("checksum")
    );
}

#[test]
fn import_cannot_silently_join_an_existing_group() {
    let studio = Studio::new();
    let mut source = studio.doc.clone();
    let lamp = crate::builder::add_spot(&mut source, [0.; 3]).unwrap();
    let root = source.project.ensure_fixture_node(&lamp).unwrap();
    source
        .project
        .fixtures
        .last_mut()
        .unwrap()
        .groups
        .push("Arc".into());
    let mut draft = studio.doc.clone();
    draft.project.fixtures[0].groups.push("Arc".into());
    assert!(
        import_branch(&source, &mut draft, &root, &studio.providers)
            .unwrap_err()
            .contains("Group Arc")
    );
}
