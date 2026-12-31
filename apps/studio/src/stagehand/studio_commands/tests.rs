use super::*;

fn propose(s: &mut Studio, prompt: &str, actions: Vec<Value>) -> Result<(), String> {
    s.stagehand_finish(
        prompt.into(),
        Scope::from_studio(s),
        Plan {
            actions,
            reply: "Preview".into(),
        },
    )
}

#[test]
fn natural_language_plan_captures_original_look_before_underwater_and_shared_master() {
    let mut s = Studio::new();
    let before = s.doc.clone();
    let count = before.show.cues.len();
    propose(
        &mut s,
        "Store this animation as a Look",
        vec![json!({"op":"studio", "command":"look.capture", "name":"Original animation"})],
    )
    .unwrap();
    assert_eq!(
        s.stagehand_preview_doc().unwrap().show.cues.len(),
        count + 1
    );
    propose(
        &mut s,
        "Make it underwater",
        vec![json!({"op":"tint", "ids":"all", "color":"#087cab"})],
    )
    .unwrap();
    let underwater = s.stagehand_preview_doc().unwrap().project.content.clone();
    assert_ne!(underwater, before.project.content);
    propose(
        &mut s,
        "way darker, expose a global parameter for me to tweak the brightness",
        vec![json!({"op":"studio", "command":"dimming.master", "value":0.12})],
    )
    .unwrap();
    let doc = s.stagehand_preview_doc().unwrap();
    assert_eq!(doc.project.content, underwater);
    assert_eq!(doc.project.dimming.master, 0.12);
    assert!(s.stagehand.parameters_open);
    assert_eq!(
        s.stagehand.control_command.as_ref().unwrap()["command"],
        "dimming.master"
    );
    let saved = &doc.show.cues[count];
    for (id, item) in &saved.items {
        let crate::operator::CueTarget::Layers { layers, .. } = item else {
            panic!("expected all layers")
        };
        assert_eq!(layers.as_ref(), before.project.content[id].as_slice());
    }
    assert_eq!(s.doc.project, before.project);
    assert_eq!(s.doc.show, before.show);
    s.stagehand_action("apply").unwrap();
    assert_eq!(s.doc.project.dimming.master, 0.12);
    assert_eq!(s.doc.show.cues[count].name, "Original animation");
    assert_eq!(s.doc.project.content, underwater);
    s.stagehand_action("undo").unwrap();
    assert_eq!(s.doc.project.content, before.project.content);
    assert_eq!(s.doc.project.dimming, before.project.dimming);
    assert_eq!(s.doc.show, before.show);
}

#[test]
fn global_controls_require_full_scope_and_recheck_access_at_apply() {
    let mut s = Studio::new();
    let before = s.doc.clone();
    let master = json!({"op":"studio","command":"dimming.master","value":0.12});
    s.stagehand_action("selected").unwrap();
    for action in [
        master.clone(),
        json!({"op":"studio","command":"look.capture","name":"No"}),
    ] {
        assert!(propose(&mut s, "Only selection", vec![action]).is_err());
    }
    s.stagehand_action("all").unwrap();
    s.stagehand_action("lighting").unwrap();
    propose(&mut s, "Darken", vec![master]).unwrap();
    assert!(s.stagehand.draft.as_ref().unwrap().awaiting);
    assert!(s.stagehand_preview_doc().is_none());
    assert!(s.stagehand_action("apply").is_err());
    s.stagehand_action("once").unwrap();
    s.desk.play_requested = true;
    assert!(s.stagehand_action("apply").is_err());
    s.stagehand_action("cancel").unwrap();
    assert!(s.stagehand.control_command.is_none());
    assert_eq!(s.doc.project, before.project);
    assert_eq!(s.doc.show, before.show);
}

#[test]
fn invalid_last_command_rejects_entire_plan_and_master_show_only_needs_no_apply() {
    let mut s = Studio::new();
    let before = s.doc.clone();
    for bad in [
        json!({"op":"studio","command":"dimming.master","value":1.2}),
        json!({"op":"studio","command":"dimming.master","value":0.1,"ids":["some"]}),
        json!({"op":"studio","command":"output.enable"}),
    ] {
        assert!(
            propose(
                &mut s,
                "Capture and dim",
                vec![
                    json!({"op":"studio","command":"look.capture","name":"Original"}),
                    bad
                ]
            )
            .is_err()
        );
        assert!(s.stagehand.draft.is_none());
    }
    propose(
        &mut s,
        "Show brightness",
        vec![
            json!({"op":"studio","command":"dimming.master","value":before.project.dimming.master}),
        ],
    )
    .unwrap();
    assert!(s.stagehand.parameters_open);
    assert!(s.stagehand.draft.is_none());
    assert_eq!(s.doc.project, before.project);
    assert_eq!(s.doc.show, before.show);
}
