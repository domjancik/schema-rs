use super::*;
use crate::hierarchy::{Target, branches};
use schema_rs::scene::{Node, Transform};
fn mixed() -> (Studio, String, String, String) {
    let mut s = Studio::new();
    let mut modules = MODULES.to_vec();
    modules.push(Extension {
        id: "example.signage",
        title: "Signs",
        command: "example.signage",
        objects: &[ObjectRule {
            kinds: &["sign"],
            node_fields: &["support"],
            fixture_fields: &["lamp"],
            reflect_mesh: false,
        }],
        ..BASE
    });
    s.providers = Host::discover(&modules);
    let mut d = s.doc.clone();
    let door = d.project.scene.insert(Node::new(
        "Arch",
        "door",
        Transform {
            position: [3., 0., 2.],
            rotation: [0., 0.125, 0.],
            ..Default::default()
        },
    ));
    let lamp = crate::builder::add_spot(&mut d, [4., 2., 1.]).unwrap();
    let node = d.project.ensure_fixture_node(&lamp).unwrap();
    d.project.scene.reparent(&node, Some(&door), true).unwrap();
    let mut sign = Node::new(
        "Entry",
        "sign",
        Transform {
            position: [0.2, 0.4, 0.6],
            ..Default::default()
        },
    );
    sign.parent = Some(node);
    sign.data = json!({"support":door,"lamp":lamp,"caption":door});
    let sign = d.project.scene.insert(sign);
    s.commit(d, "Build sign").unwrap();
    s.choose_target(Target::Object(door.clone()));
    (s, door, lamp, sign)
}
#[test]
fn branch_remaps_provider_links_poses_and_history_as_one() {
    for mirror in [false, true] {
        let (mut s, door, lamp, sign) = mixed();
        let original = s.doc.project.clone();
        let depth = s.undo.len();
        s.hierarchy_action(if mirror { "mirror" } else { "copy" })
            .unwrap();
        let copy = s.hierarchy.selected.clone().unwrap();
        let ids = branches::branch(&s.doc, &copy).unwrap();
        let p = &s.doc.project;
        assert_eq!(ids.len(), 3);
        let new = p.fixtures.last().unwrap();
        assert_ne!(new.id, lamp);
        assert_eq!(new.output, crate::map_add::NO_OUTPUT);
        assert_eq!(p.scene.nodes[&ids[1]].fixture.as_ref(), Some(&new.id));
        let note = &p.scene.nodes[&ids[2]];
        assert_eq!(note.parent.as_ref(), Some(&ids[1]));
        assert_eq!(
            note.data,
            json!({"support":copy,"lamp":new.id,"caption":door})
        );
        assert_eq!(p.scene.nodes[&sign], original.scene.nodes[&sign]);
        assert_eq!(p.scene.nodes[&copy].data["mirrorX"] == true, mirror);
        for (from, to) in branches::branch(&s.doc, &door).unwrap().iter().zip(&ids) {
            let mut expected = original.scene.world(from).unwrap().position;
            expected[0] = if mirror {
                -expected[0]
            } else {
                expected[0] + 1.2
            };
            for (x, y) in expected
                .into_iter()
                .zip(p.scene.world(to).unwrap().position)
            {
                assert!((x - y).abs() < 1e-8)
            }
        }
        assert_eq!(s.undo.len(), depth + 1);
        let copied = p.clone();
        s.history_step(false);
        assert_eq!(s.doc.project, original);
        s.history_step(true);
        assert_eq!(s.doc.project, copied);
        s.choose_target(Target::Object(copy.clone()));
        assert!(s.hierarchy_action(&format!("delete:{copy}")).is_err());
        assert_eq!(s.doc.project, copied);
        assert!(
            s.hierarchy_action(&format!("confirm-branch:0:{copy}"))
                .is_err()
        );
        s.hierarchy_action(&format!("confirm-branch:{}:{copy}", s.serial))
            .unwrap();
        assert_eq!(s.undo.len(), depth + 2);
        assert_eq!(s.doc.project.scene.nodes, original.scene.nodes);
        assert_eq!(s.doc.project.fixtures, original.fixtures);
        assert_eq!(s.doc.project.content, original.content);
        s.history_step(false);
        assert_eq!(s.doc.project, copied);
    }
}
#[test]
fn external_link_does_not_silently_target_the_original() {
    let (mut s, _, _, sign) = mixed();
    s.choose_target(Target::Object(sign));
    let before = s.doc.project.clone();
    let depth = s.undo.len();
    assert!(s.hierarchy_action("copy").unwrap_err().contains("outside"));
    assert_eq!(s.doc.project, before);
    assert_eq!(s.undo.len(), depth);
}
