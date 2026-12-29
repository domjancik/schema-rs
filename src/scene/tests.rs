use super::*;
use crate::{engine::Command, project_folder::Folder, runtime::EngineSession};
use serde_json::json;

fn close(a: [f64; 3], b: [f64; 3]) {
    assert!(
        a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-8),
        "{a:?} != {b:?}"
    );
}

fn group(scene: &mut Scene, x: f64) -> String {
    scene.insert(Node::new(
        "Pivot",
        "group",
        Transform {
            position: [x, 0., 0.],
            ..Default::default()
        },
    ))
}

#[test]
fn nested_parenting_keeps_world_and_a_rejected_cycle_preserves_the_document() {
    let mut scene = Scene::default();
    let a = group(&mut scene, 2.);
    let b = group(&mut scene, 3.);
    let c = group(&mut scene, 5.);
    scene.reparent(&b, Some(&a), true).unwrap();
    scene.reparent(&c, Some(&b), true).unwrap();
    close(scene.world(&c).unwrap().position, [5., 0., 0.]);
    scene.nodes.get_mut(&a).unwrap().local.rotation[1] = 0.25;
    close(scene.world(&c).unwrap().position, [2., 0., -3.]);
    let original = scene.clone();
    assert!(scene.reparent(&a, Some(&c), false).is_err());
    assert_eq!(scene, original);
    let copy = scene.duplicate(&b).unwrap();
    assert!(scene
        .nodes
        .values()
        .any(|n| n.parent.as_ref() == Some(&copy)));
    scene.remove(&b).unwrap();
    assert_eq!(scene.nodes[&c].parent.as_ref(), Some(&a));
    close(scene.world(&c).unwrap().position, [2., 0., -3.]);
    scene.reparent(&c, None, true).unwrap();
    close(scene.world(&c).unwrap().position, [2., 0., -3.]);
    let fresh = group(&mut scene, 9.);
    assert_ne!(fresh, b);
}

#[test]
fn grouping_nested_selection_keeps_the_shared_frame_and_moves_each_branch_once() {
    let mut scene = Scene::default();
    let a = group(&mut scene, 3.);
    let b = group(&mut scene, 5.);
    let c = group(&mut scene, 7.);
    let d = group(&mut scene, 9.);
    scene.reparent(&b, Some(&a), true).unwrap();
    scene.reparent(&c, Some(&b), true).unwrap();
    scene.reparent(&d, Some(&a), true).unwrap();
    let original = scene.clone();
    assert!(scene.group(&[b.clone(), "gone".into()], "Bad").is_err());
    assert_eq!(scene, original);
    let root = scene
        .group(&[b.clone(), c.clone(), d.clone(), b.clone()], "Rig")
        .unwrap();
    assert_eq!(scene.nodes[&root].parent.as_ref(), Some(&a));
    assert_eq!(scene.nodes[&c].parent.as_ref(), Some(&b));
    close(scene.world(&root).unwrap().position, [7., 0., 0.]);
    scene.nodes.get_mut(&root).unwrap().local.position[1] += 2.;
    for (id, x) in [(&b, 5.), (&c, 7.), (&d, 9.)] {
        close(scene.world(id).unwrap().position, [x, 2., 0.]);
    }
    scene.remove(&root).unwrap();
    close(scene.world(&c).unwrap().position, [7., 2., 0.]);
}
#[test]
fn rotation_inverse_handles_gimbal_lock_and_rejects_unrepresentable_shear() {
    let mut scene = Scene::default();
    let a = group(&mut scene, 4.);
    let b = group(&mut scene, 7.);
    for y in [0.05, 0.25, -0.25, 0.49] {
        let mut pose = scene.world(&a).unwrap();
        pose.rotation = [0.12, y, -0.14];
        pose.scale = [2.; 3];
        scene.set_world(&a, pose).unwrap();
        scene.reparent(&b, Some(&a), true).unwrap();
        close(scene.world(&b).unwrap().position, [7., 0., 0.]);
        close(
            crate::lighting::world_point([1., 2., 3.], [0.; 3], scene.world(&b).unwrap().rotation),
            [1., 2., 3.],
        );
        scene.reparent(&b, None, true).unwrap();
    }
    let mut pose = scene.world(&a).unwrap();
    pose.scale = [1., 2., 1.];
    scene.set_world(&a, pose).unwrap();
    assert!(scene.reparent(&b, Some(&a), true).is_err());
    pose.scale[0] = 0.;
    assert!(scene.set_world(&a, pose).is_err());
}

#[test]
fn linked_fixture_edits_use_one_revision_and_survive_undo_and_redo() {
    let mut project = Project::demo();
    let lamp = project.fixtures[0].id.clone();
    let root = group(&mut project.scene, 0.);
    let node = project.ensure_fixture_node(&lamp).unwrap();
    assert_eq!(node, project.ensure_fixture_node(&lamp).unwrap());
    project.scene.reparent(&node, Some(&root), true).unwrap();
    let mut session = EngineSession::new(project.clone()).unwrap();
    let mut scene = project.scene.clone();
    scene.nodes.get_mut(&root).unwrap().local.position[0] += 1.;
    let cmd = Command::SetScene {
        scene: Box::new(scene),
    };
    assert!(session.command(cmd.clone(), Some(1)).is_err());
    assert_eq!(session.command(cmd, Some(0)).unwrap(), 1);
    let changed = session.publication().project;
    assert_eq!(
        changed.fixtures[0].position[0],
        project.fixtures[0].position[0] + 1.
    );
    session.command(Command::Undo, Some(1)).unwrap();
    assert_eq!(session.publication().project, project);
    session.command(Command::Redo, Some(2)).unwrap();
    assert_eq!(session.publication().project, changed);
    session
        .command(
            Command::MoveFixture {
                fixture: lamp.clone(),
                position: [4., 2., 1.],
            },
            Some(3),
        )
        .unwrap();
    let p = session.publication().project;
    close(p.scene.nodes[&node].local.position, [3., 2., 1.]);
    assert_eq!(p.scene.nodes[&node].parent.as_ref(), Some(&root));
    session
        .command(Command::RemoveFixture { fixture: lamp }, Some(4))
        .unwrap();
    assert!(!session
        .publication()
        .project
        .scene
        .nodes
        .contains_key(&node));
}

#[test]
fn evaluated_parent_moves_descendants_without_authoring_samples_or_physical_channels() {
    let mut project = Project::demo();
    let parent = project.ensure_fixture_node("fixture-2").unwrap();
    let child = project.ensure_fixture_node("fixture-1").unwrap();
    let pivot = group(&mut project.scene, 0.);
    project.scene.reparent(&pivot, Some(&parent), true).unwrap();
    project.scene.reparent(&child, Some(&pivot), true).unwrap();
    project.content.get_mut("fixture-2").unwrap()[0] = Some(
        crate::scenic::parse("name: Move\nstack:\n  Create.Position.XYZ: {X: 4, Y: 3, Z: 2}\n")
            .unwrap(),
    );
    let mut engine = crate::engine::Engine::new(project.clone()).unwrap();
    engine.tick(0.1);
    let snapshot = engine.snapshot();
    let lamp = &snapshot.fixtures[0];
    close(lamp.fixture.position, [2., 3., 2.]);
    assert!(lamp.result.position.is_none() && lamp.result.rotation.is_none());
    assert_eq!(engine.project(), &project);
    let pos = project
        .scene
        .evaluated_world(&child, |id| {
            if id == "fixture-2" {
                (Some([4., 3., 2.]), Some([0., 0.25, 0.]))
            } else {
                (None, None)
            }
        })
        .unwrap();
    close(pos.position, [4., 3., 4.]);
}

#[test]
fn old_folders_stay_unchanged_and_unknown_extension_data_survives() {
    let project = Project::demo();
    assert!(json!(project).get("scene").is_none());
    let mut folder = Folder {
        id: crate::project_folder::uuid([11; 16]),
        bundle: crate::bundle::Bundle::from_session(
            &crate::engine::Engine::new(project).unwrap().checkpoint(),
        ),
        extras: Default::default(),
    };
    let legacy = folder.files().unwrap();
    assert!(!legacy.contains_key("config/scene.json"));
    assert_eq!(
        Folder::from_files(&legacy).unwrap().files().unwrap(),
        legacy
    );
    let scene = &mut folder.bundle.project.scene;
    group(scene, 1.);
    scene.extensions.insert(
        "test.future".into(),
        json!({"version":42,"objects":[1,{"unknown":true}]}),
    );
    scene.extension_versions.insert("test.future".into(), 42);
    assert!(scene.extension_mut("test.future", 1).is_err());
    assert!(scene.extension_mut("../bad", 1).is_err());
    scene.extension_mut("test.current", 1).unwrap()["visible"] = json!(false);
    let mut files = folder.files().unwrap();
    assert!(files.contains_key("config/scene.json"));
    assert!(files.contains_key("extensions/test.future/state.json"));
    assert!(files.contains_key("extensions/test.current/state.json"));
    let opened = Folder::from_files(&files).unwrap();
    assert_eq!(opened.bundle.project, folder.bundle.project);
    assert_eq!(opened.files().unwrap(), files);
    let mut corrupted = files.clone();
    corrupted.remove("extensions/test.future/state.json");
    assert!(Folder::from_files(&corrupted).is_err());
    files.remove("config/scene.json");
    assert!(Folder::from_files(&files).is_err());
}
