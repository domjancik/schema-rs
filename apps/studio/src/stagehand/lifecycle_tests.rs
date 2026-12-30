use super::*;

#[test]
fn pulse_refinement_preserves_referenced_inputs_and_drivers() {
    let mut s = Studio::new();
    s.stagehand_submit("Make all lights pulse amber").unwrap();
    s.stagehand_action("apply").unwrap();
    std::sync::Arc::make_mut(&mut s.doc.portable_files)
        .insert("vendor.labels/palette.bin".into(), vec![0, 255]);
    let original = s.doc.project.clone();
    let count = s.undo.len();
    s.stagehand_submit("Make it slower").unwrap();
    assert_eq!(s.doc.project, original);
    s.stagehand_action("apply").unwrap();
    assert_eq!(s.undo.len(), count + 1);
    let mut expected = original.content.clone();
    fn slower(n: &mut Node) {
        if n.behavior == "Create.Value.LFO" && n.properties.get("Period") == Some(&json!(3.0)) {
            n.properties.insert("Period".into(), json!(4.5));
        }
        for child in n.children.iter_mut().chain(n.drivers.values_mut()) {
            slower(child);
        }
    }
    for id in original.scene.extensions["schema.effects"]
        .as_object()
        .unwrap()
        .keys()
    {
        let root = original.scene.extensions["schema.effects"][id]["Stagehand pulse"]["root"]
            .as_u64()
            .unwrap();
        slower(
            expected.get_mut(id).unwrap()[0]
                .as_mut()
                .unwrap()
                .root
                .find_mut(root)
                .unwrap(),
        );
    }
    assert_ne!(expected, original.content);
    assert_eq!(s.doc.project.content, expected);
    s.history_step(false);
    assert_eq!(s.doc.project, original);
}

#[test]
fn applied_changes_follow_one_undo_and_refine_the_latest_cue_after_reopen() {
    let mut s = Studio::new();
    s.stagehand_submit("Make all lights pulse amber").unwrap();
    s.stagehand_action("apply").unwrap();
    let original = s.doc.project.clone();
    let depth = s.undo.len();
    s.stagehand_submit("Make all lights chase blue").unwrap();
    s.stagehand_submit("Make it slower").unwrap();
    s.stagehand_action("apply").unwrap();
    assert_eq!(s.undo.len(), depth + 1);
    let last = s
        .stagehand
        .transcript
        .last()
        .unwrap()
        .applied
        .as_ref()
        .unwrap();
    let transaction = last.transaction.clone();
    assert!(s.undo.last().unwrap().1.contains(&transaction[..8]));
    assert_eq!(s.stagehand.transcript[1].status, "Refined");
    assert_eq!(
        last.changes.len(),
        Scope::from_studio(&s).targets(&s.doc).len()
    );
    let context = provider::context(
        &s.doc,
        "check",
        &Scope::from_studio(&s),
        &s.stagehand.transcript,
        false,
    );
    assert!(!context.to_string().contains(&transaction));
    assert!(context["history"][2].get("applied").is_none());
    let applied = s.doc.project.clone();
    s.history_step(false);
    assert_eq!(s.doc.project, original);
    s.history_step(true);
    assert_eq!(s.doc.project, applied);
    let mut restored = Studio::new();
    restored
        .open_portable(&s.portable_copy(true).unwrap())
        .unwrap();
    assert_eq!(
        restored
            .stagehand
            .transcript
            .last()
            .unwrap()
            .applied
            .as_ref()
            .unwrap()
            .transaction,
        transaction
    );
    restored.stagehand_submit("Make it slower").unwrap();
    let cues = managed::cues(restored.stagehand_preview_doc().unwrap());
    let period = |name: &str| {
        cues.iter().find(|v| v["name"] == name).unwrap()["cue"]["period"]
            .as_f64()
            .unwrap()
    };
    assert_eq!(period("Stagehand pulse"), 3.);
    assert_eq!(period("Stagehand chase"), 6.75);
    restored.stagehand_action("cancel").unwrap();
    restored
        .open_portable(&s.portable_copy(false).unwrap())
        .unwrap();
    assert!(restored.stagehand.transcript.is_empty());
    assert!(restored.stagehand_submit("Make it slower").is_err());
    assert!(!restored.stagehand_busy());
}

#[test]
fn recent_spatial_refinement_keeps_other_cues_unchanged() {
    let mut s = Studio::new();
    s.stagehand_submit("Make all lights pulse amber").unwrap();
    s.stagehand_action("apply").unwrap();
    s.stagehand_submit("Create an expanding cyan sphere")
        .unwrap();
    s.stagehand_action("apply").unwrap();
    let before = managed::cues(&s.doc);
    s.stagehand_submit("Make it slower").unwrap();
    let preview = s.stagehand_preview_doc().unwrap();
    assert_eq!(managed::cues(preview), before);
    assert_eq!(spatial::paths(preview)[0]["curve"]["Duration"], 9.);
}

#[test]
fn one_time_access_is_limited_to_one_reviewed_proposal() {
    let mut s = Studio::new();
    s.build_layout();
    s.action("builder:add:box");
    let id = s.hierarchy.selected.clone().unwrap();
    let original = s.doc.project.clone();
    let history = s.undo.len();
    let plan = || Plan {
        actions: vec![json!({"op":"addLight","topOf":id,"follow":true})],
        reply: "Parent a lamp to this box.".into(),
    };
    let scope = Scope::from_studio(&s);
    s.stagehand_finish("Add one light".into(), scope.clone(), plan())
        .unwrap();
    let draft = s.stagehand.draft.as_ref().unwrap();
    assert_eq!(draft.once, BTreeSet::from(["Lights", "Scene"]));
    assert!(draft.awaiting);
    assert!(s.stagehand_preview_doc().is_none());
    for key in ["apply", "preview", "original"] {
        assert!(s.stagehand_action(key).is_err());
    }
    assert_eq!(s.doc.project, original);
    assert_eq!(s.undo.len(), history);
    s.stagehand_action("once").unwrap();
    assert!(s.stagehand_preview_doc().is_some());
    assert_eq!(scope, Scope::from_studio(&s));
    assert!(s.stagehand_action("once").is_err());
    s.stagehand_submit("Make all lights pulse amber").unwrap();
    assert!(s.stagehand_preview_doc().is_none());
    assert!(s.stagehand_action("apply").is_err());
    s.stagehand_action("once").unwrap();
    s.stagehand_action("apply").unwrap();
    assert_eq!(s.undo.len(), history + 1);
    assert_eq!(s.doc.project.fixtures.len(), original.fixtures.len() + 1);
    assert!(!s.stagehand.lights && !s.stagehand.scene);
    s.action("undo");
    assert_eq!(s.doc.project, original);
}

#[test]
fn one_time_review_never_widens_selection_or_survives_revocation() {
    let mut s = Studio::new();
    let before = s.doc.project.clone();
    s.stagehand_submit("Add a spotlight").unwrap();
    assert!(s.stagehand.draft.as_ref().unwrap().awaiting);
    s.stagehand_action("selected").unwrap();
    assert!(s.stagehand_action("once").is_err());
    assert!(s.stagehand_submit("Add a spotlight").is_err());
    assert!(!s.stagehand_busy());
    s.stagehand_action("all").unwrap();
    s.stagehand_submit("Add a spotlight").unwrap();
    s.publish(true);
    assert!(s.stagehand_action("once").is_err());
    assert!(!s.stagehand_busy());
    assert_eq!(before, s.doc.project);
}

#[test]
fn unavailable_provider_refuses_mixed_deletion_before_preview() {
    let mut s = Studio::new();
    s.action("builder:add:box");
    let id = s.hierarchy.selected.clone().unwrap();
    *s.doc.project.scene.extension_mut("vendor.rig", 1).unwrap() = json!({"anchor":id});
    s.stagehand_action("scene").unwrap();
    let scope = Scope::from_studio(&s);
    let before = s.doc.project.clone();
    let depth = s.undo.len();
    let plan = Plan {
        actions: vec![
            json!({"op":"color","ids":"all","color":"#0055ff"}),
            json!({"op":"removeObject","id":id}),
        ],
        reply: "Remove box and recolor.".into(),
    };
    let error = s.stagehand_finish("Mixed".into(), scope, plan).unwrap_err();
    assert!(error.contains("vendor.rig"), "{error}");
    assert!(!s.stagehand_busy());
    assert_eq!(s.doc.project, before);
    assert_eq!(s.undo.len(), depth);
}

fn selected_four() -> Studio {
    let mut s = Studio::new();
    s.group = s
        .doc
        .project
        .fixtures
        .iter()
        .take(4)
        .map(|f| f.id.clone())
        .collect();
    assert_eq!(s.group.len(), 4);
    s.stagehand_action("selected").unwrap();
    s
}

fn wait_for_plan(s: &mut Studio) -> std::sync::mpsc::Sender<Result<Plan, String>> {
    let (tx, rx) = std::sync::mpsc::channel();
    s.stagehand.pending = Some(Pending {
        scope: Scope::from_studio(s),
        revision: s.serial,
        prompt: "Refine the selected wash".into(),
        rx,
    });
    tx
}

#[test]
fn draft_answers_follow_the_proposal_and_discarded_text_never_reaches_a_later_commit() {
    let mut s = Studio::new();
    let answer = |s: &mut Studio, text: &str| {
        s.stagehand_finish(
            "Explain this".into(),
            Scope::from_studio(s),
            Plan {
                actions: vec![],
                reply: text.into(),
            },
        )
        .unwrap();
    };
    let payload = |s: &Studio, pending| {
        provider::context(
            &s.doc,
            "next",
            &Scope::from_studio(s),
            &s.stagehand.transcript,
            pending,
        )["history"]
            .to_string()
    };
    answer(&mut s, "Ordinary answer");
    s.stagehand_submit("Make all lights pulse amber").unwrap();
    answer(&mut s, "Private preview details");
    assert!(payload(&s, true).contains("Private preview details"));
    let mut exported = s.doc.project.clone();
    s.include_session_chat(&mut exported).unwrap();
    let messages = &exported.scene.extension(KEY, 1).unwrap().unwrap()["messages"];
    assert_eq!(messages.as_array().unwrap().len(), 1);
    assert_eq!(messages[0]["reply"], "Ordinary answer");
    s.stagehand_action("cancel").unwrap();
    assert!(!payload(&s, false).contains("Private preview details"));
    s.stagehand_submit("Wash the lights in blue").unwrap();
    assert!(!payload(&s, true).contains("pulse amber"));
    answer(&mut s, "Approved explanation");
    s.stagehand_action("apply").unwrap();
    let saved = s.doc.project.scene.extension(KEY, 1).unwrap().unwrap();
    assert!(!saved.to_string().contains("pulse amber"));
    assert!(!saved.to_string().contains("Private preview details"));
    assert_eq!(saved["messages"][1]["status"], "Applied");
    assert_eq!(saved["messages"][2]["reply"], "Approved explanation");
    assert_eq!(saved["messages"][2]["status"], "Answer");
    let mut reopened = Studio::new();
    reopened
        .open_portable(&s.portable_copy(true).unwrap())
        .unwrap();
    assert_eq!(reopened.stagehand.transcript.len(), 3);
    assert_eq!(
        reopened.stagehand.transcript[2].reply,
        "Approved explanation"
    );
    s.history_step(false);
    assert!(s.doc.project.scene.extension(KEY, 1).unwrap().is_none());
    s.history_step(true);
    assert_eq!(s.stagehand.transcript.len(), 3);
}

#[test]
fn outgoing_chat_masks_access_links_without_mutating_the_editor() {
    let mut s = Studio::new();
    let token = "z_1-".repeat(8);
    let prompt = format!("אור #project={token}&edit={token} 🌕");
    let reply = format!(
        "#classic={token} INVITE={token} sk-proj-{token} mytoken={}",
        "a".repeat(32)
    );
    s.stagehand_finish(
        prompt.clone(),
        Scope::from_studio(&s),
        Plan {
            actions: vec![],
            reply: reply.clone(),
        },
    )
    .unwrap();
    let request = provider::context(
        &s.doc,
        &prompt,
        &Scope::from_studio(&s),
        &s.stagehand.transcript,
        false,
    );
    assert!(!request.to_string().contains(&token));
    assert_eq!(request["prompt"], "אור #project=[hidden]&edit=[hidden] 🌕");
    assert_eq!(
        request["history"][0]["reply"],
        format!(
            "#classic=[hidden] INVITE=[hidden] [hidden] mytoken={}",
            "a".repeat(32)
        )
    );
    let mut recipient = Studio::new();
    recipient
        .open_portable(&s.portable_copy(true).unwrap())
        .unwrap();
    assert_eq!(recipient.stagehand.transcript[0].prompt, request["prompt"]);
    assert_eq!(
        recipient.stagehand.transcript[0].reply,
        request["history"][0]["reply"]
    );
    assert_eq!(s.stagehand.transcript[0].prompt, prompt);
    assert_eq!(s.stagehand.transcript[0].reply, reply);
    let mut restored = s.doc.project.clone();
    s.copy_session_chat(&mut restored).unwrap();
    s.stagehand.transcript.clear();
    s.include_session_chat(&mut restored).unwrap();
    assert!(
        !restored
            .scene
            .extension(KEY, 1)
            .unwrap()
            .unwrap()
            .to_string()
            .contains(&token)
    );
}

#[test]
fn explicit_chat_save_includes_answers_after_the_last_edit() {
    let mut s = Studio::new();
    let before = s.doc.project.clone();
    s.stagehand_finish(
        "What can I change?".into(),
        Scope::from_studio(&s),
        Plan {
            reply: "Lighting".into(),
            actions: vec![],
        },
    )
    .unwrap();
    let mut copy = before.clone();
    s.include_session_chat(&mut copy).unwrap();
    let record = copy.scene.extension(KEY, 1).unwrap().unwrap();
    assert_eq!(record["messages"][0]["status"], "Answer");
    assert_eq!(record["messages"][0]["reply"], "Lighting");
    assert_eq!(s.doc.project, before);
    assert!(s.undo.is_empty());
}

#[test]
fn fork_cancels_approved_drafts_and_late_replies_but_keeps_applied_chat() {
    let mut s = Studio::new();
    s.build_layout();
    s.stagehand_submit("Make all lights pulse amber").unwrap();
    s.stagehand_action("apply").unwrap();
    let original = s.doc.project.clone();
    let history = s.undo.len();
    s.stagehand_submit("Add a spotlight").unwrap();
    s.stagehand_action("once").unwrap();
    assert!(s.stagehand_preview_doc().is_some());
    s.save().unwrap();
    assert!(s.stagehand_preview_doc().is_some());
    s.project_action("copy").unwrap();
    assert!(!s.stagehand_busy());
    assert!(s.stagehand_action("apply").is_err());
    assert_eq!(s.doc.project, original);
    assert_eq!(s.undo.len(), history);
    assert_eq!(s.stagehand.transcript.len(), 1);
    assert!(s.full_export_label().contains("with chat"));
    let tx = wait_for_plan(&mut s);
    s.project_action("copy").unwrap();
    assert!(tx.send(Err("late response".into())).is_err());
    assert!(!s.stagehand_busy());
}

#[test]
fn selection_rejects_an_escaping_action_and_revocation_ends_the_preview() {
    let mut s = selected_four();
    let before = s.doc.bundle().unwrap();
    let outside = s.doc.project.fixtures[4].id.clone();
    let depth = s.undo.len();
    let scope = Scope::from_studio(&s);
    let plan = Plan {
        actions: vec![
            json!({"op":"color", "ids":"selected", "color":"#0088ff"}),
            json!({"op":"tint", "ids":[outside],"color":"#ff9955"}),
        ],
        reply: "A broader change".into(),
    };
    let error = s.stagehand_finish("Mixed".into(), scope, plan).unwrap_err();
    assert!(error.contains(&outside) && error.contains("selection"));
    assert!(!s.stagehand_busy());
    assert_eq!(s.doc.bundle().unwrap(), before);
    s.stagehand_submit("Wash the lights in blue").unwrap();
    let changes = &s.stagehand_preview_doc().unwrap().project.content;
    for (id, layers) in &s.doc.project.content {
        assert_eq!(changes[id] != *layers, s.group.contains(id));
    }
    s.stagehand_action("lighting").unwrap();
    assert!(!s.stagehand.lighting && !s.stagehand_busy());
    assert!(s.stagehand.error.contains("Lighting"));
    assert!(s.stagehand_action("apply").is_err());
    assert_eq!(s.undo.len(), depth);
    assert_eq!(s.doc.bundle().unwrap(), before);
}

#[test]
fn late_plans_cannot_survive_scope_or_revision_changes() {
    let mut s = selected_four();
    let before = s.doc.project.clone();
    let tx = wait_for_plan(&mut s);
    s.stagehand_action("lighting").unwrap();
    s.stagehand_action("lighting").unwrap();
    assert!(tx.send(Err("late response".into())).is_err());
    assert!(!s.stagehand_busy());
    let tx = wait_for_plan(&mut s);
    let group = s.group.clone();
    s.group.clear();
    s.stagehand_poll();
    assert!(s.stagehand.error.contains("selection"));
    s.group = group;
    assert!(tx.send(Err("too late".into())).is_err());
    let tx = wait_for_plan(&mut s);
    s.publish(true);
    assert!(
        tx.send(Ok(Plan {
            actions: vec![json!({"op":"color", "ids":"selected", "color":"#0088ff"})],
            reply: "Stale".into(),
        }))
        .is_ok()
    );
    s.stagehand_poll();
    assert!(!s.stagehand_busy());
    assert!(s.stagehand.error.contains("project changed"));
    assert_eq!(s.doc.project, before);
    s.stagehand_submit("Wash the lights in blue").unwrap();
    s.publish(true);
    assert!(s.stagehand_action("apply").is_err());
    assert!(!s.stagehand_busy());
    assert_eq!(s.doc.project, before);
}

#[test]
fn mixed_preview_refinement_and_compare_are_transient_until_one_apply() {
    let mut s = Studio::new();
    s.stagehand_action("scene").unwrap();
    let before = s.doc.bundle().unwrap();
    let original = s.doc.project.clone();
    let fixture = s.doc.fixture.clone();
    let selection = s.doc.selection;
    let depth = s.undo.len();
    for cancel in [true, false] {
        let scope = Scope::from_studio(&s);
        let plan = Plan {
            actions: vec![
                json!({"op":"place","kind":"box","position":[0,1,0]}),
                json!({"op":"color","ids":"all","color":"#0055ff"}),
            ],
            reply: "Place the enclosure and edit the lamps.".into(),
        };
        s.stagehand_finish("Add box and color".into(), scope, plan)
            .unwrap();
        let first = s.stagehand_preview_doc().unwrap().project.clone();
        assert_eq!(first.scene.nodes.len(), original.scene.nodes.len() + 1);
        assert_ne!(first.content, original.content);
        s.stagehand_submit("Set the base color to amber").unwrap();
        let refined = s.stagehand_preview_doc().unwrap().project.clone();
        assert_ne!(refined.content, first.content);
        assert_eq!(refined.scene.nodes, first.scene.nodes);
        s.stagehand_action("original").unwrap();
        assert!(s.stagehand_preview_doc().is_none());
        assert!(s.stagehand_busy());
        assert_eq!(s.doc.bundle().unwrap(), before);
        s.stagehand_action("preview").unwrap();
        assert_eq!(s.stagehand_preview_doc().unwrap().project, refined);
        assert_eq!(s.doc.bundle().unwrap(), before);
        assert_eq!(s.undo.len(), depth);
        assert!(!s.output_state().busy() && !s.doc.project.output.enabled);
        if cancel {
            s.stagehand_action("cancel").unwrap();
            assert!(!s.stagehand_busy());
            assert_eq!(s.doc.bundle().unwrap(), before);
            assert_eq!(s.doc.fixture, fixture);
            assert_eq!(s.doc.selection, selection);
            assert_eq!(s.undo.len(), depth);
        } else {
            s.stagehand_action("apply").unwrap();
            assert!(!s.stagehand_busy());
            assert_eq!(s.doc.project.scene.nodes, refined.scene.nodes);
            assert_eq!(s.doc.project.content, refined.content);
            assert_eq!(s.undo.len(), depth + 1);
            s.history_step(false);
            assert_eq!(s.doc.project, original);
            s.history_step(true);
            assert_eq!(s.doc.project.content, refined.content);
            assert_eq!(s.doc.project.scene.nodes, refined.scene.nodes);
        }
    }
}
