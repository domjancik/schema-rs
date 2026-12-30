//! End-to-end proposal coverage with independent, unpatched fixture stacks.
use super::*;

fn rig(count: usize) -> Studio {
    let mut s = Studio::new();
    let mut project = seed();
    project.output.enabled = false;
    let template = project.fixtures[0].clone();
    project.fixtures.clear();
    project.content.clear();
    let stack = scenic::parse("name: Base\nstack:\n  Create.Color: {Color: '#ffffff'}").unwrap();
    for i in 0..count {
        let mut lamp = template.clone();
        lamp.id = format!("lamp-{i}");
        lamp.name = format!("Lamp {i}");
        lamp.output = schema_rs::output_patch::NO_OUTPUT.into();
        project.content.insert(
            lamp.id.clone(),
            vec![Some(stack.clone()), Some(stack.clone()), None],
        );
        project.fixtures.push(lamp);
    }
    s.doc = Doc::new(project);
    s.doc.switch("lamp-0".to_owned(), 0);
    s.doc.validate().unwrap();
    assert!(!s.doc.project.output.enabled);
    s
}

fn propose(s: &mut Studio, actions: Vec<Value>) -> Result<(), String> {
    let scope = Scope::from_studio(s);
    s.stagehand_finish(
        "Recolor the rig".into(),
        scope,
        Plan {
            actions,
            reply: "Preview the new colors".into(),
        },
    )
}

fn distinct(count: usize) -> Vec<Value> {
    (0..count)
        .map(|i| json!({"op":"tint","ids":[format!("lamp-{i}")],"color":format!("#ff{i:04x}")}))
        .collect()
}

fn check_colors(p: &Project, before: &Project, expected: impl Fn(usize) -> String) {
    assert_eq!(p.fixtures, before.fixtures);
    assert_eq!(p.content.len(), before.content.len());
    for (i, lamp) in before.fixtures.iter().enumerate() {
        let layers = &p.content[&lamp.id];
        let original = &before.content[&lamp.id];
        let root = &layers[0].as_ref().unwrap().root;
        assert!(edits::is_tint(root), "missing tint for {}", lamp.id);
        assert_eq!(root.children[1].properties["Color"], json!(expected(i)));
        assert_eq!(
            root.children[0].children[0],
            original[0].as_ref().unwrap().root
        );
        assert_eq!(&layers[1..], &original[1..]);
    }
}

#[test]
fn bulk_300_and_two_refinements_have_one_apply_and_one_undo() {
    let mut s = rig(300);
    let original = s.doc.project.clone();
    let history = s.undo.len();
    propose(
        &mut s,
        vec![json!({"op":"tint","ids":"all","color":"#ffee00"})],
    )
    .unwrap();
    check_colors(
        &s.stagehand_preview_doc().unwrap().project,
        &original,
        |_| "#ffee00".into(),
    );
    for (i, color) in [(0, "#ff00ff"), (299, "#00ffff")] {
        propose(
            &mut s,
            vec![json!({"op":"tint","ids":[format!("lamp-{i}")],"color":color})],
        )
        .unwrap();
        assert_eq!(s.doc.project, original);
        assert_eq!(s.undo.len(), history);
    }
    let expected = |i| match i {
        0 => "#ff00ff".to_owned(),
        299 => "#00ffff".to_owned(),
        _ => "#ffee00".to_owned(),
    };
    check_colors(
        &s.stagehand_preview_doc().unwrap().project,
        &original,
        expected,
    );
    s.stagehand_action("apply").unwrap();
    check_colors(&s.doc.project, &original, expected);
    assert_eq!(s.undo.len(), history + 1);
    assert_eq!(s.stagehand.transcript.len(), 3);
    assert_eq!(
        s.stagehand
            .transcript
            .iter()
            .filter(|turn| turn.applied.is_some())
            .count(),
        1
    );
    s.stagehand_action("undo").unwrap();
    assert_eq!(s.doc.project, original);
    assert_eq!(s.undo.len(), history);
}

#[test]
fn distinct_targets_at_64_and_65_preserve_prior_preview_on_late_failure() {
    for count in [64, 65] {
        let mut s = rig(count);
        let original = s.doc.project.clone();
        let history = s.undo.len();
        propose(&mut s, distinct(count)).unwrap();
        let draft = s.stagehand_preview_doc().unwrap().project.clone();
        check_colors(&draft, &original, |i| format!("#ff{i:04x}"));
        let mut invalid = distinct(count);
        for action in &mut invalid {
            action["color"] = json!("#1122ff");
        }
        invalid[count - 1]["color"] = json!("invalid");
        assert!(propose(&mut s, invalid).unwrap_err().contains("hex color"));
        assert_eq!(s.stagehand_preview_doc().unwrap().project, draft);
        assert_eq!(s.stagehand.transcript.len(), 1);
        assert_eq!(s.doc.project, original);
        assert_eq!(s.undo.len(), history);
        s.stagehand_action("apply").unwrap();
        check_colors(&s.doc.project, &original, |i| format!("#ff{i:04x}"));
        assert_eq!(s.undo.len(), history + 1);
        s.stagehand_action("undo").unwrap();
        assert_eq!(s.doc.project, original);
    }
}
