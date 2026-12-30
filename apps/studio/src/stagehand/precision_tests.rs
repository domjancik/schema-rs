use super::*;

fn rig() -> (Studio, Vec<(String, u64)>) {
    let mut s = Studio::new();
    s.set_extension_enabled("schema.builder", false).unwrap();
    s.set_extension_enabled("schema.sharing", false).unwrap();
    let mut project = seed();
    let lamp = project.fixtures[0].clone();
    let program = project.content[&lamp.id][0].clone().unwrap();
    project.fixtures.clear();
    project.content.clear();
    let mut targets = Vec::new();
    let boxes = [0, 1].map(|i| {
        project.scene.insert(schema_rs::scene::Node::new(
            &format!("Box {}", i + 1),
            "open-box",
            schema_rs::scene::Transform {
                position: [1., -0.5, 4. * f64::from(i)],
                scale: [3.; 3],
                ..Default::default()
            },
        ))
    });
    for i in 0..18 {
        let mut f = lamp.clone();
        f.id = format!("lamp-{i}");
        f.name = format!("Light {i}");
        f.address = 1 + i * 3;
        f.position = [
            f64::from(i % 3),
            f64::from((i / 3) % 3),
            f64::from(i / 9) * 4.,
        ];
        f.groups = vec![format!("Box {}", 1 + i / 9)];
        f.dimmer = 0.4 + f64::from(i) / 40.;
        let mut stack = program.clone();
        stack.root.reidentify(&mut (100 + u64::from(i) * 20));
        let base = &mut stack.root.children[0];
        base.properties.insert("Color".into(), json!("#ff0000"));
        targets.push((f.id.clone(), base.id));
        project
            .content
            .insert(f.id.clone(), vec![Some(stack), Some(program.clone()), None]);
        project.fixtures.push(f);
        let child = project
            .ensure_fixture_node(&targets.last().unwrap().0)
            .unwrap();
        project
            .scene
            .reparent(&child, Some(&boxes[usize::from(i / 9)]), true)
            .unwrap();
    }
    let mut doc = Doc::new(project);
    let effect = json!({"op":"spatial","ids":"all","name":"Bloom","color":"#00ff80","points":[[0,0,0],[0,0,0],[0,0,0],[0,0,0]],"radius":15,"radiusFrom":0,"duration":6,"intensity":0.8,"ping":true});
    doc = edits::candidate(&doc, &[effect], &Scope::from_studio(&s))
        .unwrap()
        .0;
    doc.switch(targets[0].0.clone(), 0);
    doc.selection = targets[0].1;
    s.doc = doc;
    (s, targets)
}

fn blue_project(before: &Project, targets: &[(String, u64)]) -> Project {
    let mut expected = before.clone();
    for (id, node) in targets {
        let stack = expected.content.get_mut(id).unwrap()[0].as_mut().unwrap();
        let n = stack.root.find_mut(*node).unwrap();
        assert_eq!(n.properties["Color"], "#ff0000");
        n.properties.insert("Color".into(), json!("#366cff"));
    }
    expected
}

fn diagnostics(project: &Project) -> Vec<String> {
    EngineSession::new(project.clone())
        .unwrap()
        .advance(1. / 60.)
        .unwrap()
        .snapshot
        .diagnostics
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn paired_api_matches_the_two_box_inspector_and_stagehand_transaction() {
    let (mut desktop, targets) = rig();
    let expected = blue_project(&desktop.doc.project, &targets);
    let batch = |color: &str| Command::Batch {
        commands: targets
            .iter()
            .map(|(fixture, node)| Command::SetProperty {
                fixture: fixture.clone(),
                layer: 0,
                node: *node,
                key: "Color".into(),
                value: json!(color),
            })
            .collect(),
    };
    crate::node::sharing::assert_paired_batch(
        &mut desktop,
        batch("#366cff"),
        batch("#ff0000"),
        &expected,
        diagnostics(&expected),
    );
}

#[test]
fn local_target_words_narrow_the_recipe_without_changing_the_panel_scope() {
    let (mut s, targets) = rig();
    s.group = targets[..2].iter().map(|(id, _)| id.clone()).collect();
    let before = s.doc.project.clone();
    let undo = s.undo.len();
    for prompt in [
        "don't make these lights blue",
        "don’t make all lights red",
        "only the left lights teal",
        "make light 4 blue",
        "make the door blue",
        "make Box 2 amber",
        "change amber base to blue",
        "make these lights slower",
    ] {
        assert!(s.stagehand_submit(prompt).is_err(), "{prompt}");
        assert!(s.stagehand_preview_doc().is_none());
        assert_eq!(s.doc.project, before);
    }
    for prompt in [
        "make only these lights blue",
        "pulse those lights amber",
        "make selection blue",
        "tint just the selected fixtures teal",
    ] {
        s.stagehand_submit(prompt).unwrap();
        let preview = &s.stagehand_preview_doc().unwrap().project;
        for (i, (id, _)) in targets.iter().enumerate() {
            assert_eq!(
                preview.content[id] != before.content[id],
                i < 2,
                "{id} {prompt}"
            );
        }
        s.stagehand_action("cancel").unwrap();
    }
    s.stagehand_submit("Change the red base on these lights to blue")
        .unwrap();
    assert_eq!(
        s.stagehand_preview_doc().unwrap().project,
        blue_project(&before, &targets[..2])
    );
    assert!(!s.stagehand.selected_only);
    s.stagehand_action("apply").unwrap();
    assert_eq!(s.undo.len(), undo + 1);
    s.action("undo");
    assert_eq!(s.doc.project, before);
}

#[test]
fn two_boxes_only_eighteen_existing_values_change_and_reopen() {
    let (mut s, targets) = rig();
    let before = s.doc.project.clone();
    let expected = blue_project(&before, &targets);
    let history = s.undo.len();
    s.stagehand_submit("Change the red base to blue on all lights")
        .unwrap();
    assert_eq!(s.doc.project, before);
    assert_eq!(s.stagehand_preview_doc().unwrap().project, expected);
    s.stagehand_action("apply").unwrap();
    assert_eq!(s.undo.len(), history + 1);
    assert_eq!(diagnostics(&s.doc.project), diagnostics(&expected));
    let mut applied = s.doc.project.clone();
    assert!(applied.scene.remove_extension(KEY, 1).unwrap().is_some());
    assert_eq!(applied, expected);
    s.action("undo");
    assert_eq!(s.doc.project, before);
    s.set_extension_enabled(KEY, false).unwrap();
    s.action("basecolors");
    let f = s.field.as_mut().unwrap();
    assert_eq!(f.base.as_ref().unwrap().pins.len(), 18);
    f.text = "#366cff".into();
    s.sync_audition();
    assert!(s.audition.is_some());
    assert_eq!(s.doc.project, before);
    s.key("enter", false);
    assert_eq!(s.undo.len(), history + 1);
    assert_eq!(diagnostics(&s.doc.project), diagnostics(&expected));
    assert_eq!(s.doc.project, expected);
    let mut reopened = Studio::new();
    reopened
        .set_extension_enabled("schema.builder", false)
        .unwrap();
    reopened.write("bundle", s.doc.bundle().unwrap()).unwrap();
    assert_eq!(reopened.doc.project, expected);
    s.action("undo");
    assert_eq!(s.doc.project, before);
}

#[test]
fn ambiguous_base_is_not_a_first_match_or_partial_update() {
    let (mut s, targets) = rig();
    let stack = s.doc.project.content.get_mut(&targets[17].0).unwrap()[0]
        .as_mut()
        .unwrap();
    stack.root.children.push(
        serde_json::from_value(
            json!({"id":9999,"behavior":"Create.Color","properties":{"Color":"#ff0000"}}),
        )
        .unwrap(),
    );
    let before = s.doc.project.clone();
    let err = s.stagehand_submit("Make the base blue").unwrap_err();
    assert!(err.contains("lamp-17") && err.contains("multiple"), "{err}");
    assert!(s.stagehand_preview_doc().is_none());
    assert_eq!(before, s.doc.project);
}

#[test]
fn explicit_old_color_checks_every_light_before_preview() {
    let (mut s, targets) = rig();
    let (id, node) = &targets[17];
    s.doc.project.content.get_mut(id).unwrap()[0]
        .as_mut()
        .unwrap()
        .root
        .find_mut(*node)
        .unwrap()
        .properties
        .insert("Color".into(), json!("#ffffff"));
    let original = s.doc.project.clone();
    for prompt in [
        "Change the red base to blue",
        "Change base #ff0000 to #0000ff",
    ] {
        let err = s.stagehand_submit(prompt).unwrap_err();
        assert!(err.contains(id), "{err}");
        assert!(s.stagehand_preview_doc().is_none());
        assert_eq!(s.doc.project, original);
    }
}

#[test]
fn inspector_rechecks_selection_and_revision_before_writing() {
    let (mut s, targets) = rig();
    s.group = targets.iter().take(4).map(|(id, _)| id.clone()).collect();
    s.action("basecolors");
    let before = s.doc.project.clone();
    assert_eq!(
        s.field.as_ref().unwrap().base.as_ref().unwrap().pins.len(),
        4
    );
    s.field.as_mut().unwrap().text = "#008800".into();
    s.group.clear();
    s.key("enter", false);
    assert_eq!(s.doc.project, before);
    assert!(s.info.contains("changed"));
    s.key("escape", false);
    s.action("basecolors");
    s.field.as_mut().unwrap().text = "#008800".into();
    s.serial += 1;
    s.key("enter", false);
    assert_eq!(s.doc.project, before);
}
