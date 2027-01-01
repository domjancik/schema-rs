use super::*;

#[test]
fn boolean_stack_reference_writes_real_values_to_all_five_lights() {
    let mut s = Studio::new();
    let mut p = Project::demo();
    let property = "Dim by incoming value";
    p.content.get_mut("fixture-1").unwrap()[0]
        .as_mut()
        .unwrap()
        .root = schema_rs::scenic::new_node("Create.Color", 1).unwrap();
    s.doc = Doc::new(p);
    let before = s.doc.clone();
    let targets: Vec<_> = (1..=5)
        .map(|i| json!({"fixture":format!("fixture-{i}"),"layer":1}))
        .collect();
    let anchor = json!({"id":"fixture-1","layer":1,"node":1,"property":property});
    let action = json!({"op":"studio","command":"surface.shared","name":"Dim","targets":[anchor]});
    propose(&mut s,"One real dim toggle on five lights",vec![
        json!({"op":"studio","command":"parameter.expose","id":"fixture-1","layer":1,"node":1,"property":property}),
        json!({"op":"studio","command":"saved.share","name":"Wash","targets":targets}),
        action.clone()]).unwrap();
    let draft = s.stagehand_preview_doc().unwrap();
    let spec = surfaces::find_shared(draft, &action).unwrap();
    assert!(spec.definition.is_some() && spec.states.is_none());
    for on in [true, false, true] {
        let click = format!(
            "shared-typed:{}",
            json!([s.serial, spec, !on, if on { "On" } else { "Off" }])
        );
        s.stagehand_action(&click).unwrap();
        let next = s.stagehand_preview_doc().unwrap();
        for i in 1..=5 {
            assert_eq!(
                next.project.content[&format!("fixture-{i}")][0]
                    .as_ref()
                    .unwrap()
                    .root
                    .properties[property],
                json!(on)
            );
        }
    }
    let next = s.stagehand_preview_doc().unwrap();
    assert!(next.adjust_shared_typed(&spec, json!(1)).is_err());
    let mut restricted = Scope::from_studio(&s);
    restricted.selected_only = true;
    restricted.fixtures = ["fixture-1".into()].into_iter().collect();
    assert!(control_preview::impact(&before, next, &restricted).is_err());
    s.stagehand_action("apply").unwrap();
    assert_eq!(
        s.doc.project.content["fixture-5"][0]
            .as_ref()
            .unwrap()
            .root
            .properties[property],
        true
    );
    let (reopened, _) = Studio::decode_portable(&s.portable_copy(false).unwrap()).unwrap();
    let binding = surfaces::find_shared(&reopened, &action).unwrap();
    assert_eq!(
        reopened.shared_typed_current(&binding).unwrap(),
        json!(true)
    );
    let mut local = reopened
        .adjust_shared_typed(&binding, json!(false))
        .unwrap();
    let id = &binding.definition.as_ref().unwrap()[0];
    local.saved_edit(&json!({"action":"override","id":id,"targets":[{"fixture":"fixture-1","layer":0}],"path":"","property":property,"value":true})).unwrap();
    assert_eq!(local.shared_typed_current(&binding).unwrap(), json!(false));
    assert_eq!(
        local.project.content["fixture-1"][0]
            .as_ref()
            .unwrap()
            .root
            .properties[property],
        true
    );
    assert_eq!(
        local.project.content["fixture-5"][0]
            .as_ref()
            .unwrap()
            .root
            .properties[property],
        false
    );
    s.stagehand_action("undo").unwrap();
    assert_eq!(s.doc.project, before.project);
    assert_eq!(s.doc.source, before.source);
}

#[test]
fn palette_reference_switch_drives_five_then_six_with_one_binding() {
    let mut s = Studio::new();
    let mut p = Project::demo();
    p.content.get_mut("fixture-1").unwrap()[0]
        .as_mut()
        .unwrap()
        .root = serde_json::from_value(json!({
    "id":1,"behavior":"Combine.Crossfade","properties":{"Fader":0.0},
    "children":[{"id":2,"behavior":"Create.Color","properties":{"Color":"#ffb466"}},
    {"id":3,"behavior":"Create.Color","properties":{"Color":"#ff0000"}}]
    }))
    .unwrap();
    s.doc = Doc::new(p);
    let targets: Vec<_> = (1..=5)
        .map(|i| json!({"fixture":format!("fixture-{i}"),"layer":1}))
        .collect();
    let anchor = json!({"id":"fixture-1","layer":1,"node":1,"property":"Fader"});
    let action = json!({"op":"studio","command":"surface.shared","name":"Palette","targets":[anchor],
 "states":[{"label":"Warm","value":0},{"label":"Red","value":1}]});
    propose(&mut s,"Give five lights one shared Warm or Red palette",vec![
 json!({"op":"studio","command":"parameter.expose","id":"fixture-1","layer":1,"node":1,"property":"Fader"}),
 json!({"op":"studio","command":"saved.share","name":"Palette","targets":targets}),
 action.clone()]).unwrap();
    let spec = surfaces::find_shared(s.stagehand_preview_doc().unwrap(), &action).unwrap();
    let id = spec.definition.as_ref().unwrap()[0].clone();
    assert_eq!(spec.targets.len(), 1);
    s.stagehand_set_level("stagehand:shared", 1.).unwrap();
    let draft = s.stagehand_preview_doc().unwrap();
    let check = |doc: &Doc, count: usize, v: f64| {
        for i in 1..=count {
            assert_eq!(
                doc.project.content[&format!("fixture-{i}")][0]
                    .as_ref()
                    .unwrap()
                    .root
                    .properties["Fader"]
                    .as_f64(),
                Some(v)
            );
        }
    };
    check(draft, 5, 1.);
    let mut scope = Scope::from_studio(&s);
    scope.selected_only = true;
    scope.fixtures = ["fixture-1".into()].into_iter().collect();
    assert!(surfaces::share(draft, &action, &scope).is_err());
    s.stagehand_action("apply").unwrap();
    let mut next = s.doc.clone();
    next.saved_edit(
        &json!({"action":"link","id":id,"targets":[{"fixture":"fixture-6","layer":0}]}),
    )
    .unwrap();
    check(&next, 6, 1.);
    check(&next.adjust_definition(&spec, 0.).unwrap(), 6, 0.);
}

#[test]
fn shared_switch_checks_every_owner_and_previews_all_parameters_as_one_undo() {
    use schema_rs::parameters::catalogue;
    let mut s = Studio::new();
    s.write(
        "bundle",
        json!(schema_rs::instrument_package::breathing_demo().unwrap()),
    )
    .unwrap();
    let before = s.doc.clone();
    let rows: Vec<_> = catalogue(&before.project)
        .into_iter()
        .filter(|d| d.reference.parameter == "speed")
        .collect();
    assert!(rows.len() >= 2);
    let targets: Vec<_> = rows
        .iter()
        .map(|d| json!({"id":d.fixture,"layer":d.layer+1,"node":d.node,"property":d.key}))
        .collect();
    let action = json!({"op":"studio","command":"surface.shared","name":"Palette","targets":targets,
        "states":[{"label":"Warm","value":rows[0].min},{"label":"Red","value":rows[0].max}]});
    let mut restricted = Scope::from_studio(&s);
    restricted.selected_only = true;
    restricted.fixtures = [rows[0].fixture.clone()].into_iter().collect();
    assert!(surfaces::share(&before, &action, &restricted).is_err());
    let history = s.undo.len();
    propose(
        &mut s,
        "Give me one Warm / Red switch",
        vec![action.clone()],
    )
    .unwrap();
    let preview = s.stagehand_preview_doc().unwrap();
    assert!(control_preview::impact(&before, preview, &restricted).is_err());
    assert!(surfaces::find_shared(preview, &action).is_some());
    assert_eq!(
        surfaces::share(preview, &action, &Scope::from_studio(&s))
            .unwrap()
            .source,
        preview.source
    );
    for (level, expected) in [(0.49, rows[0].min), (0.51, rows[0].max)] {
        s.stagehand_set_level("stagehand:shared", level).unwrap();
        let items = catalogue(&s.stagehand_preview_doc().unwrap().project);
        for row in &rows {
            assert_eq!(
                items
                    .iter()
                    .find(|d| d.reference == row.reference)
                    .unwrap()
                    .value,
                Some(expected)
            );
        }
        assert_eq!(s.doc.project, before.project);
    }
    s.stagehand_action("apply").unwrap();
    assert_eq!(s.undo.len(), history + 1);
    s.stagehand_action("undo").unwrap();
    assert_eq!(s.doc.project, before.project);
    assert_eq!(s.doc.source, before.source);
}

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

#[test]
fn mixed_cards_keep_order_and_undo_redo_with_a_single_edit() {
    let mut s = Studio::new();
    let before = s.doc.clone();
    let history = s.undo.len();
    let id = before.fixture.clone();
    let master = json!({"op":"studio","command":"dimming.master","value":0.25});
    let group =
        json!({"op":"studio","command":"control.group","ids":[id],"name":"Front","value":0.5});
    let block = surfaces::local_command(&before, "parameter.show");
    propose(
        &mut s,
        "Offer both levels and the block",
        vec![master.clone(), group, block, master],
    )
    .unwrap();
    assert_eq!(s.stagehand.cards.len(), 3);
    assert_eq!(s.stagehand.cards[0]["command"], "dimming.master");
    assert_eq!(s.stagehand.cards[1]["name"], "Front");
    assert_eq!(s.stagehand.cards[2]["node"], before.selection);
    s.stagehand_action("card:1").unwrap();
    s.write("stagehand:group", json!(0.33)).unwrap();
    s.stagehand_action("card:0").unwrap();
    s.write("stagehand:master", json!(0.1)).unwrap();
    s.stagehand_action("card:2").unwrap();
    assert_eq!(s.doc.project, before.project);
    assert_eq!(s.undo.len(), history);
    s.stagehand_action("apply").unwrap();
    assert_eq!(s.undo.len(), history + 1);
    let after = s.doc.project.clone();
    s.stagehand_action("undo").unwrap();
    assert_eq!(s.doc.project, before.project);
    s.stagehand_action("redo").unwrap();
    assert_eq!(s.doc.project, after);
    assert!(s.stagehand.parameters_open);
    s.stagehand_action("card:1").unwrap();
    assert!((s.stagehand_level("stagehand:group").unwrap() - 0.33).abs() < 1e-6);
    s.stagehand_action("card:0").unwrap();
    assert_eq!(s.read("stagehand:master"), json!(0.1));
    s.stagehand_action("selected").unwrap();
    assert!(s.stagehand_level("stagehand:master").is_none());
    assert!(s.write("stagehand:master", json!(0.9)).is_err());
}

#[test]
fn several_unchanged_cards_are_presentable_without_an_edit() {
    let mut s = Studio::new();
    let history = s.undo.len();
    let mut a = surfaces::local_command(&s.doc, "parameter.show");
    let m = json!({"op":"studio","command":"dimming.master","value":s.doc.project.dimming.master});
    propose(&mut s, "Show available controls", vec![m, a.clone()]).unwrap();
    assert_eq!(s.stagehand.cards.len(), 2);
    assert!(s.stagehand.draft.is_none());
    assert_eq!(s.undo.len(), history);
    for cmd in ["parameter.expose", "surface.generate"] {
        a["command"] = json!(cmd);
        assert!(can_present(&[a.clone()]));
    }
    assert!(!can_present(&[]));
    assert!(!can_present(&[
        a,
        json!({"op":"studio","command":"look.capture"})
    ]));
    s.stagehand_action("close-parameters").unwrap();
    assert!(s.stagehand.cards.is_empty());
}

#[test]
fn inline_expose_and_drag_are_bound_to_one_property_and_one_undo() {
    let mut s = Studio::new();
    s.doc = Doc::new(Project::demo());
    s.doc.switch("fixture-1".into(), 0);
    let node = s.doc.stack().unwrap().root.drivers["Value"].children[0].children[0].id;
    s.doc.navigate(node);
    let original = s.doc.project.clone();
    let history = s.undo.len();
    s.stagehand_submit("/parameters").unwrap();
    let hit = |s: &Studio, prefix: &str| {
        let mut c = Canvas::default();
        s.stagehand_panel(&mut c, rect(0., 0., 310., 1400.), 0.);
        c.hits
            .into_iter()
            .find(|h| {
                h.key.starts_with(prefix)
                    && (!prefix.contains("expose-property") || h.key.contains("Period"))
            })
            .unwrap()
            .key
    };
    let expose = hit(&s, "stagehand:expose-property:");
    s.stagehand_action(expose.strip_prefix("stagehand:").unwrap())
        .unwrap();
    assert!(
        s.stagehand_action(expose.strip_prefix("stagehand:").unwrap())
            .is_err()
    );
    let exposed = schema_rs::parameters::catalogue(&s.stagehand_preview_doc().unwrap().project);
    assert_eq!(exposed.len(), 1);
    assert_eq!(exposed[0].key, "Period");
    let slider = hit(&s, "slider:stagehand:param:");
    let key = slider.strip_prefix("slider:").unwrap();
    s.write(key, json!(0.63)).unwrap();
    assert!(s.write(key, json!(0.2)).is_err());
    let edited = schema_rs::parameters::catalogue(&s.stagehand_preview_doc().unwrap().project);
    assert!((schema_rs::surface::level(&edited[0]).unwrap() - 0.63).abs() < 1e-5);
    assert_eq!(s.doc.project, original);
    assert_eq!(s.undo.len(), history);
    s.stagehand_action("apply").unwrap();
    assert_eq!(s.undo.len(), history + 1);
    s.stagehand_action("undo").unwrap();
    assert_eq!(s.doc.project, original);
    s.stagehand_action("redo").unwrap();
    assert!(s.stagehand.parameters_open);
    hit(&s, "slider:stagehand:param:");
}
