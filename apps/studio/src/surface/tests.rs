use super::*;
use schema_rs::{
    bindings,
    parameters::{Definition, ParameterEdit, ParameterRef},
};

fn render(s: &mut Studio, width: f32) {
    let mut c = Canvas::default();
    s.event_panel(&mut c, rect(0., 0., width, 1400.), 0.);
    s.canvas = c;
}
fn hit(s: &Studio, key: &str) -> Box2 {
    s.canvas
        .hits
        .iter()
        .find(|h| h.key.starts_with(key))
        .unwrap()
        .r
}
fn speed(s: &Studio) -> f64 {
    catalogue(&s.doc.project)[0].value.unwrap()
}

#[test]
fn surface_pointer_replay() {
    let mut s = Studio::new();
    s.doc = Doc::new(Project::demo());
    s.publish(true);
    let root = &s.doc.project.content["fixture-1"][0].as_ref().unwrap().root;
    let reference = ParameterRef {
        instance: "wash-a".into(),
        parameter: "speed".into(),
    };
    let edit = ParameterEdit::Expose {
        reference: reference.clone(),
        fixture: "fixture-1".into(),
        layer: 0,
        owner: root.id,
        node: root.drivers["Value"].children[0].children[0].id,
        definition: Definition::breathing_speed(),
    };
    s.command_edit(s.doc.clone(), "Expose", Command::Parameter { edit })
        .unwrap();
    s.event_action("surface:toggle").unwrap();
    s.event_action("surface:create").unwrap();
    render(&mut s, 480.);
    let slider = hit(&s, "instrument:widget:4");
    let count = s.undo.len();
    s.down(slider.center(), false);
    s.motion(slider.end());
    s.abort_drag();
    assert_eq!(speed(&s), 0.25);
    assert_eq!(s.undo.len(), count);
    s.down(slider.center(), false);
    s.up(slider.center());
    s.wait_for_parameter(count);
    assert!((speed(&s) - 0.02_f64.sqrt()).abs() < 1e-6);
    assert_eq!(s.undo.len(), count + 1);
    let button = hit(&s, "instrument:widget:6");
    s.down(button.center(), false);
    s.up(button.center());
    s.wait_for_parameter(count + 1);
    assert_eq!(speed(&s), 0.25);
    s.surface_action("page:1").unwrap();
    render(&mut s, 480.);
    let parameter = hit(&s, "instrument:parameter:");
    let knob = hit(&s, "instrument:control:K1");
    s.down(parameter.center(), false);
    s.up(knob.center());
    let project = s.doc.authored().unwrap();
    let mut b = bindings::assignments(&project).unwrap().remove(0);
    assert_eq!(b.source.control, "K1");
    assert_eq!(b.target, bindings::Target::Public(reference.clone()));
    b.range = Some([0.1, 0.8]);
    s.save_instrument_metadata(bindings::assign(&project, b).unwrap(), "Restrict range")
        .unwrap();
    render(&mut s, 320.);
    let knob = hit(&s, "instrument:control:K1");
    let bottom = p(knob.center().x, knob.end().y - 1.);
    let top = p(knob.center().x, knob.y + 1.);
    let count = s.undo.len();
    s.down(bottom, false);
    s.motion(top);
    assert_eq!(speed(&s), 0.25);
    s.up(knob.center());
    s.wait_for_parameter(count);
    assert!((speed(&s) - 0.08_f64.sqrt()).abs() < 1e-6);
    assert_eq!(s.undo.len(), count + 1);
    s.command_edit(
        s.doc.clone(),
        "External edit",
        Command::Parameter {
            edit: ParameterEdit::Set {
                reference,
                value: 1.2,
            },
        },
    )
    .unwrap();
    let count = s.undo.len();
    s.down(bottom, false);
    s.motion(top);
    assert_eq!(
        s.tools.surface.pointer.pickup,
        Some(bindings::Effect::Unreachable)
    );
    s.up(top);
    assert_eq!(speed(&s), 1.2);
    assert_eq!(s.undo.len(), count);
}

#[test]
fn surface_edits_follow_project_history() {
    let mut s = Studio::new();
    s.event_action("surface:toggle").unwrap();
    s.event_action("surface:create").unwrap();
    let original = s.surface_stack().unwrap().unwrap();
    s.surface_action("select:4").unwrap();
    s.surface_action("duplicate").unwrap();
    let edited = s.surface_stack().unwrap().unwrap();
    assert_eq!(
        surface::layout(&edited, [640., 320.], |_| None)
            .unwrap()
            .len(),
        4
    );
    assert_ne!(original, edited);
    s.history_step(false);
    assert_eq!(s.surface_stack().unwrap().unwrap(), original);
    s.history_step(true);
    let saved = s.doc.authored().unwrap();
    let reopened = Doc::new(serde_json::from_value(json!(saved)).unwrap());
    assert_eq!(
        surface::load(reopened.source.as_deref()).unwrap(),
        Some(edited)
    );
    let mut c = Canvas::default();
    s.surface_action("page:2").unwrap();
    s.event_panel(&mut c, rect(0., 0., 320., 720.), 0.);
    assert!(c.hits.iter().any(|h| h.key == "event:surface:select:4"));
}

#[test]
fn surface_reassignment_keeps_bank_id_and_one_undo() {
    let mut s = Studio::new();
    let mut project = Project::demo();
    let mut authoring = surface::store(None, surface::parse(surface::EXAMPLE).unwrap()).unwrap();
    authoring
        .extra
        .insert("instrument_banks".into(), json!({"version":1,"devices":{"mpd218":{"pins":{"K1":"slot-id"},"banks":[{"id":"a","controls":{}}]}}}));
    project.authoring = Some(authoring);
    let root = &project.content["fixture-1"][0].as_ref().unwrap().root;
    let reference = ParameterRef {
        instance: "wash-a".into(),
        parameter: "speed".into(),
    };
    let edit = ParameterEdit::Expose {
        reference: reference.clone(),
        fixture: "fixture-1".into(),
        layer: 0,
        owner: root.id,
        node: root.drivers["Value"].children[0].children[0].id,
        definition: Definition::breathing_speed(),
    };
    s.doc = Doc::new(project);
    s.command_edit(s.doc.clone(), "Expose", Command::Parameter { edit })
        .unwrap();
    let old = bindings::Binding {
        id: "slot-id".into(),
        source: play::source(&crate::controller_bindings::profile(None).unwrap(), "K1"),
        target: bindings::Target::Public(ParameterRef {
            instance: "lost".into(),
            parameter: "old".into(),
        }),
        range: Some([0.1, 0.8]),
        log: Some(true),
    };
    s.save_instrument_metadata(
        bindings::store(&s.doc.authored().unwrap(), vec![old.clone()]).unwrap(),
        "Missing assignment",
    )
    .unwrap();
    s.event_action("surface:toggle").unwrap();
    s.surface_action("page:1").unwrap();
    render(&mut s, 480.);
    let count = s.undo.len();
    let parameter = hit(&s, "instrument:parameter:");
    let knob = hit(&s, "instrument:control:K1");
    s.down(parameter.center(), false);
    s.up(knob.center());
    let saved = s.doc.authored().unwrap();
    let bindings = bindings::assignments(&saved).unwrap();
    assert_eq!(bindings.len(), 1);
    assert_eq!(bindings[0].id, old.id);
    assert_eq!(bindings[0].range, old.range);
    assert_eq!(bindings[0].target, bindings::Target::Public(reference));
    assert_eq!(
        saved.authoring.unwrap().extra["instrument_banks"]["devices"]["mpd218"]["pins"]["K1"],
        old.id
    );
    assert_eq!(s.undo.len(), count + 1);
    s.history_step(false);
    assert_eq!(
        bindings::assignments(&s.doc.authored().unwrap()).unwrap(),
        [old]
    );
}

#[cfg(target_os = "windows")]
#[test]
fn surface_clipboard_is_script_and_invalid_paste_is_atomic() {
    let mut s = Studio::new();
    s.surface_action("create").unwrap();
    s.surface_action("copy").unwrap();
    let text = bridge::paste().unwrap();
    let original = s.surface_stack().unwrap().unwrap();
    assert_eq!(surface::parse(&text).unwrap(), original);
    s.surface_action("select:4").unwrap();
    s.surface_action("duplicate").unwrap();
    s.surface_action("paste").unwrap();
    assert_eq!(s.surface_stack().unwrap().unwrap(), original);
    bridge::copy_text("name: Invalid");
    assert!(s.surface_action("paste").is_err());
    assert_eq!(s.surface_stack().unwrap().unwrap(), original);
}

#[test]
fn touch_pad_releases_without_history_or_surface_document() {
    use winit::event::TouchPhase;
    let mut s = Studio::new();
    s.event_action("surface:toggle").unwrap();
    let b = bindings::Binding {
        id: "momentary".into(),
        source: play::source(&crate::controller_bindings::profile(None).unwrap(), "P1"),
        target: bindings::Target::Live(bindings::Live::Pad { index: 7 }),
        range: None,
        log: None,
    };
    let command = bindings::assign(&s.doc.authored().unwrap(), b).unwrap();
    s.save_instrument_metadata(command, "Map virtual pad")
        .unwrap();
    let count = s.undo.len();
    s.surface_action("page:1").unwrap();
    render(&mut s, 380.);
    let q = hit(&s, "instrument:control:P1").center();
    let mut contacts = touch::Contacts::default();
    for phase in [TouchPhase::Cancelled, TouchPhase::Ended] {
        contacts.contact(&mut s, 1, TouchPhase::Started, q, 0.);
        assert_eq!(s.tools.surface.pointer.physical, Some(1.));
        contacts.contact(&mut s, 1, phase, q, 0.1);
        assert_eq!(s.tools.surface.pointer.physical, None);
        assert_eq!(s.undo.len(), count);
    }
}

#[test]
fn instrument_export_and_reopen_after_surface_edit() {
    use schema_rs::instrument_package::{Instrument, breathing_demo, firefly_demo};
    for demo in [breathing_demo, firefly_demo] {
        let mut s = Studio::new();
        s.write("bundle", json!(demo().unwrap())).unwrap();
        let project = s.doc.authored().unwrap();
        let items = catalogue(&project);
        assert!(items.len() >= 4);
        let first = items
            .iter()
            .find(|d| d.reference.instance == "wash-a")
            .unwrap();
        s.command_edit(
            s.doc.clone(),
            "Rename",
            Command::Parameter {
                edit: ParameterEdit::Rename {
                    reference: first.reference.clone(),
                    label: "Test control".into(),
                },
            },
        )
        .unwrap();
        let package = Instrument::from_editable(&s.doc.authored().unwrap(), "wash-a").unwrap();
        let pair = Instrument::decode(&package.encode().unwrap())
            .unwrap()
            .editable_pair()
            .unwrap();
        assert!(!pair.output.enabled);
        assert_eq!(
            catalogue(&pair)
                .iter()
                .filter(|d| d.label == "Test control")
                .count(),
            2
        );
        s.surface_action("generate").unwrap();
        s.surface_action("add:xy").unwrap();
        let id = s.tools.surface.selected.unwrap();
        s.surface_action(&format!("bind:{id}:X:{}", json!(items[2].reference)))
            .unwrap();
        let saved = s.doc.authored().unwrap();
        let reopened = Doc::new(saved);
        assert_eq!(
            s.surface_stack().unwrap(),
            surface::load(reopened.source.as_deref()).unwrap()
        );
    }
}

#[test]
fn banked_demo_live_drag_does_not_touch_other_instance() {
    let mut s = Studio::new();
    s.action("breathing_pair");
    let count = s.undo.len();
    render(&mut s, 400.);
    let q = hit(&s, "instrument:control:K1");
    let top = p(q.center().x, q.y + 1.);
    s.down(p(q.center().x, q.end().y - 1.), false);
    s.motion(top);
    let value = |s: &Studio, id: &str| {
        s.rig
            .parameters
            .iter()
            .find(|d| d.reference.instance == id && d.reference.parameter == "speed")
            .and_then(|d| d.value)
            .unwrap_or_default()
    };
    for _ in 0..150 {
        s.time += 0.01;
        if let Some(r) = s.link.poll() {
            s.ingest(r)
        }
        if value(&s, "wash-a") > 0.7 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10))
    }
    assert!(
        value(&s, "wash-a") > 0.7,
        "{} / {:?}",
        s.rig.message,
        s.rig.parameters
    );
    assert_eq!(value(&s, "wash-b"), 0.25);
    assert_eq!(s.undo.len(), count);
    s.up(top);
    s.wait_for_parameter(count);
    assert_eq!(s.undo.len(), count + 1);
    s.history_step(false);
    let descriptors = catalogue(&s.doc.project);
    assert_eq!(
        descriptors
            .iter()
            .filter(|d| d.reference.parameter == "speed" && d.value == Some(0.25))
            .count(),
        2
    );
}

#[test]
fn controller_float_keeps_pickup_assignment_and_first_source_together() {
    let mut s = Studio::new();
    s.action("breathing_pair");
    for (width, height) in [(426., 476.), (355., 570.), (796., 558.)] {
        let paint = |s: &mut Studio| {
            let mut c = Canvas::default();
            c.clip(rect(0., 0., width, height));
            s.event_panel(&mut c, rect(0., 0., width, height), 0.);
            c.pop();
            s.canvas = c;
        };
        paint(&mut s);
        let knob = hit(&s, "instrument:control:K3");
        let at = knob.center();
        s.down(at, false);
        s.up(at);
        paint(&mut s);
        assert_eq!(knob.center(), hit(&s, "instrument:control:K3").center());
        assert!(hit(&s, "event:surface:replica:assign").h >= 30.);
        assert!(hit(&s, "instrument:parameter:").h >= 30.);
    }
}

#[test]
fn controller_drop_distinguishes_pads_and_banked_unassign_is_undoable() {
    let mut s = Studio::new();
    s.action("breathing_pair");
    let r = catalogue(&s.doc.project)[0].reference.clone();
    s.replica_assign("P1", r.clone()).unwrap();
    assert!(
        s.popup
            .take()
            .unwrap()
            .rows
            .iter()
            .any(|r| r.0.ends_with("button:hold"))
    );
    s.replica_assign("K3", r.clone()).unwrap();
    assert_eq!(
        s.replica_binding("K3").unwrap().unwrap().target,
        bindings::Target::Public(r)
    );
    s.replica_action("unbind").unwrap();
    assert!(s.replica_binding("K3").unwrap().is_none());
    s.history_step(false);
    assert!(s.replica_binding("K3").unwrap().is_some());
    assert!(s.tools.surface.pointer.pickup.is_none());
}

#[test]
fn inline_and_quick_expose_current_speed_on_owner_and_source() {
    let mut s = Studio::new();
    s.action("breathing_pair");
    let d = catalogue(&s.doc.project)[0].clone();
    s.doc.switch(d.fixture.clone(), d.layer);
    for id in [d.owner, d.node.unwrap()] {
        s.doc.navigate(id);
        let n = s.doc.node().unwrap();
        for float in [false, true] {
            let mut c = Canvas::default();
            s.parameter_rows(&mut c, rect(0., 0., 346., 150.), n, MINT, 1, 0, float);
            let h = c
                .hits
                .iter()
                .find(|h| h.key.contains(":slider:public:"))
                .unwrap();
            assert!(
                h.label.contains("Breathing speed") && h.label.contains("0.25"),
                "{}",
                h.label
            );
        }
    }
}

#[test]
fn learn_respects_lock_and_stale_revision() {
    let mut s = Studio::new();
    s.action("breathing_pair");
    let reference = catalogue(&s.doc.project)[0].reference.clone();
    s.desk.open = true;
    s.desk.locked = true;
    assert!(s.arm_learn(reference.clone()).is_err());
    s.desk.open = false;
    s.arm_learn(reference).unwrap();
    let before = s.undo.len();
    s.serial += 1;
    assert!(
        s.start_instrument(
            "instrument:control:stale",
            rect(0., 0., 40., 40.),
            p(10., 10.)
        )
        .is_err()
    );
    assert!(s.tools.surface.learn.is_none());
    assert_eq!(s.undo.len(), before);
}

fn current_profile(s: &Studio) -> bindings::Profile {
    bindings::active_profile(s.doc.source.as_deref()).unwrap()
}
fn desk_json() -> Value {
    json!({"version":1,"id":"desk:ø","label":"Side desk","extent":[4,2],"matches":["Desk input"],"controls":[
        {"id":"K1","label":"Rate","xy":[0,0],"size":[2,2],"channel":16,"message":{"absolute":71}},
        {"id":"a:b","label":"Travel","xy":[2,1],"size":[2,1],"message":"axis","axis":3},
        {"id":"tap","label":"Flash","xy":[3,0],"message":{"note":40}}
    ]})
}

#[test]
fn profile_import_geometry_matching_assignment_and_history() {
    let mut s = Studio::new();
    s.action("breathing_pair");
    let before = s.doc.authored().unwrap();
    let previous = current_profile(&s);
    let previous_binding = s.replica_binding("K1").unwrap().unwrap();
    let n = s.undo.len();
    s.write("profile:import", json!(desk_json().to_string()))
        .unwrap();
    assert_eq!(s.undo.len(), n + 1);
    assert_eq!(current_profile(&s).id, "desk:ø");
    assert!(s.replica_binding("K1").unwrap().is_none());
    render(&mut s, 390.);
    let full = hit(&s, "instrument:control:K1");
    let half = hit(&s, "instrument:control:a:b");
    assert!((full.w - half.w).abs() < 0.01 && full.h > half.h * 1.9);
    assert!(
        s.canvas
            .hits
            .iter()
            .any(|h| h.key == "instrument:control:K1" && h.label.contains("Rate"))
    );
    s.history_step(false);
    assert_eq!(s.doc.authored().unwrap(), before);
    s.history_step(true);
    let reference = catalogue(&s.doc.project)[0].reference.clone();
    s.surface_action(&format!("put:{}", json!(["a:b", reference])))
        .unwrap();
    let axis = s.replica_binding("a:b").unwrap().unwrap();
    assert_eq!(axis.source.device, "desk:ø");
    s.replica_assign("tap", reference.clone()).unwrap();
    assert!(s.popup.take().is_some());
    s.replica_assign("K1", reference).unwrap();
    s.write_profile("label", "Pulse").unwrap();
    let saved = s.doc.authored().unwrap();
    let mut reopened = Studio::new();
    reopened.doc = Doc::new(serde_json::from_str(&serde_json::to_string(&saved).unwrap()).unwrap());
    assert_eq!(current_profile(&reopened).controls[0].label, "Pulse");
    assert_eq!(reopened.replica_binding("a:b").unwrap().unwrap(), axis);
    reopened
        .surface_action(&format!("profile:select:{}", previous.id))
        .unwrap();
    assert_eq!(
        reopened.replica_binding("K1").unwrap().unwrap(),
        previous_binding
    );
    reopened.write_profile("match", " dEsK InPuT ").unwrap();
    assert_eq!(current_profile(&reopened).id, "desk:ø");
    assert!(reopened.surface_action("profile:delete:desk:ø").is_err());
    assert!(reopened.write_profile("match", "not connected").is_err());
    assert_eq!(reopened.doc.authored().unwrap(), saved);
}

#[test]
fn profile_copy_lock_ambiguity_and_invalid_json_are_atomic() {
    let mut s = Studio::new();
    s.action("breathing_pair");
    let original = current_profile(&s);
    assert!(s.write_profile("rename", "No").is_err());
    s.write_profile("copy", "My rig").unwrap();
    let copy = current_profile(&s);
    assert_ne!(copy.id, original.id);
    assert!(copy.matches.is_empty());
    assert_eq!(copy.controls, original.controls);
    let history = s.undo.len();
    let mut bad = desk_json();
    bad["controls"][1]["xy"] = json!([0, 0]);
    assert!(s.write_profile("import", &bad.to_string()).is_err());
    assert!(s.write_profile("edit", &desk_json().to_string()).is_err());
    assert!(s.write_profile("import", "{").is_err());
    s.desk.open = true;
    s.desk.locked = true;
    assert!(s.surface_action("profile:auto").is_err());
    assert_eq!(s.undo.len(), history);
    assert_eq!(current_profile(&s), copy);
    s.desk.open = false;
    s.replica_action("add").unwrap();
    let with_plan = s.doc.authored().unwrap();
    s.surface_action(&format!("profile:delete:{}", copy.id))
        .unwrap();
    assert_eq!(current_profile(&s), original);
    assert!(s.replica_binding("K1").unwrap().is_some());
    s.history_step(false);
    assert_eq!(s.doc.authored().unwrap(), with_plan);
    s.history_step(true);
    let mut ambiguous = desk_json();
    ambiguous["matches"] = json!(original.matches);
    s.write_profile("import", &ambiguous.to_string()).unwrap();
    assert!(s.write_profile("match", &original.matches[0]).is_err());
    assert_eq!(current_profile(&s).id, "desk:ø");
}

#[test]
fn profile_switch_releases_drag_and_rejects_prior_device() {
    let mut s = Studio::new();
    s.action("breathing_pair");
    let original = s.doc.authored().unwrap();
    let old = current_profile(&s);
    let b = s.replica_binding("K1").unwrap().unwrap();
    let mut host = crate::engine::Mixer::new(original);
    let packet = |phase: &str, value: f64| json!({"action":"replica","device":old.id,"binding":b.id,"control":"K1","phase":phase,"value":value});
    host.change(crate::engine::Job {
        performance: vec![packet("begin", 0.)],
        ..Default::default()
    })
    .unwrap();
    host.change(crate::engine::Job {
        performance: vec![packet("update", 1.)],
        ..Default::default()
    })
    .unwrap();
    let accepted = |host: &mut crate::engine::Mixer| {
        host.frame(None, 0.)
            .parameters
            .iter()
            .find(|d| d.reference.instance == "wash-a" && d.reference.parameter == "speed")
            .unwrap()
            .value
            .unwrap()
    };
    assert!(accepted(&mut host) > 0.7);
    let target = catalogue(&s.doc.project)[0].reference.clone();
    s.arm_learn(target).unwrap();
    s.write_profile("import", &desk_json().to_string()).unwrap();
    assert!(s.tools.surface.learn.is_none());
    assert!(s.tools.surface.pointer.control.is_empty());
    assert!(s.tools.surface.replica.bank.is_none());
    host.change(crate::engine::Job {
        project: Some(s.doc.playback_project()),
        ..Default::default()
    })
    .unwrap();
    assert_eq!(accepted(&mut host), 0.25);
    assert!(
        host.change(crate::engine::Job {
            performance: vec![packet("end", 0.)],
            ..Default::default()
        })
        .is_err()
    );
    assert!(
        host.change(crate::engine::Job {
            performance: vec![packet("begin", 0.)],
            ..Default::default()
        })
        .is_err()
    );
    assert_eq!(speed(&s), 0.25);
}

#[test]
fn instrument_expose_untouched_default_from_each_editor_in_one_undo() {
    for mode in ["inspector", "inline", "quick"] {
        let mut s = Studio::new();
        s.doc.switch("fixture-1".into(), 0);
        let n = &s.doc.stack().unwrap().root.drivers["Value"].children[0].children[0].children[0];
        let id = n.id;
        s.doc.navigate(id);
        s.doc
            .root_mut()
            .unwrap()
            .find_mut(id)
            .unwrap()
            .properties
            .remove("Period");
        let before = s.doc.project.clone();
        let old = s.undo.len();
        let n = s.doc.node().unwrap();
        let default = prop(n, "Period").as_f64().unwrap();
        let mut c = Canvas::default();
        let area = rect(0., 0., 310., 1100.);
        let prefix = if mode == "inspector" {
            s.inspector_panel(&mut c, 0, area, "Inspector", 0.);
            String::new()
        } else {
            s.parameter_rows(&mut c, area, n, MINT, 25, 0, mode == "quick");
            format!("inline:{id}:")
        };
        let button = format!("{prefix}instrument:expose:Period");
        let hit = c
            .hits
            .iter()
            .find(|h| h.key == button)
            .expect("Expose next to Period");
        assert!(hit.label.contains("Hz"));
        let slider = c
            .hits
            .iter()
            .find(|h| h.key == format!("{prefix}slider:prop:Period"))
            .unwrap();
        assert!(slider.r.w > 80. && slider.r.end().x <= hit.r.x);
        assert!(!c.hits.iter().any(|h| h.key == "instrument:choose"));
        assert!(
            c.hits
                .iter()
                .any(|h| h.key.ends_with("instrument:expose:Type"))
        );
        s.action(&button);
        assert_eq!(s.undo.len(), old + 1, "{mode} {}", s.info);
        assert_eq!(s.doc.selection, id);
        assert_eq!(prop(s.doc.node().unwrap(), "Period"), json!(default));
        let exposed = s.inspected_parameters();
        assert_eq!(exposed.len(), 1);
        assert_eq!(exposed[0].value, Some(default.recip()));
        assert!(s.instrument_action("expose:Period").is_err());
        s.history_step(false);
        assert_eq!(s.doc.project, before);
        s.history_step(true);
        assert_eq!(s.inspected_parameters().len(), 1);
    }
}
#[test]
fn generated_surface_uses_boolean_enum_and_color_controls() {
    for (block, property, expected) in [
        ("Create.Color", "Dim by incoming value", json!(true)),
        ("Create.Value.LFO", "Type", json!(2)),
        ("Create.Color", "Color", json!("#551122")),
    ] {
        let mut s = Studio::new();
        s.doc.switch("fixture-1".into(), 0);
        s.doc
            .set_root(Some(scenic::new_node(block, 1).unwrap()))
            .unwrap();
        s.doc.navigate(1);
        s.publish(true);
        s.instrument_action(&format!("expose:{property}")).unwrap();
        let before = s.inspected_parameters().remove(0);
        s.tools.surface.open = true;
        s.surface_action("generate").unwrap();
        render(&mut s, 390.);
        let widget = s.surface_stack().unwrap().unwrap().root.children[0].id;
        let point = hit(&s, &format!("instrument:widget:{widget}")).center();
        let count = s.undo.len();
        let serial = s.serial;
        s.down(point, false);
        assert_eq!(s.undo.len(), count);
        s.up(point);
        match before.kind.as_str() {
            "bool" => {}
            "enum" => {
                assert!(s.popup.is_some());
                s.surface_action(&format!("choice:{serial}:{widget}:2"))
                    .unwrap()
            }
            "color" => {
                let field = s.field.take().unwrap();
                assert!(field.color.is_some());
                s.write(&field.key, expected.clone()).unwrap()
            }
            _ => unreachable!(),
        }
        assert_eq!(s.undo.len(), count + 1);
        assert_eq!(
            s.inspected_parameters()[0].typed_value.as_ref(),
            Some(&expected)
        );
        assert!(
            s.surface_action(&format!("choice:{serial}:{widget}:0"))
                .is_err()
        );
        s.history_step(false);
        assert_eq!(s.inspected_parameters()[0].typed_value, before.typed_value);
    }
}
#[test]
fn instrument_typed_edit_roundtrips() {
    for (block, property, kind, expected) in [
        ("Create.Color", "Dim by incoming value", "bool", json!(true)),
        ("Create.Value.LFO", "Type", "enum", json!(2)),
        ("Create.Value.Counter", "Maximum", "integer", json!(9)),
        ("Create.Color", "Color", "color", json!("#55001188")),
        ("Create.Position", "Position", "vector", json!([0, 3., 0])),
        ("Script.Value", "Code", "string", json!("0.5")),
        ("Spatial.System.Fire", "Emitters", "json", json!(["fire"])),
    ] {
        let mut s = Studio::new();
        s.doc.switch("fixture-1".into(), 0);
        s.doc
            .set_root(Some(scenic::new_node(block, 1).unwrap()))
            .unwrap();
        s.doc.navigate(1);
        s.publish(true);
        s.instrument_action(&format!("expose:{property}")).unwrap();
        let d = s.inspected_parameters().remove(0);
        assert_eq!(d.kind, kind);
        let key = instruments::token(&d.reference);
        let count = s.undo.len();
        match kind {
            "bool" => s.instrument_action(&format!("value:{key}")),
            "enum" => s.instrument_action(&format!("option:2:{key}")),
            "vector" => s.write_typed("publicaxis", &format!("1:{key}"), "3"),
            "integer" => s.write_public("public", &key, json!(9.)),
            "string" => s.write_typed("publictext", &key, "0.5"),
            "color" => s.write_typed("publiccolor", &key, "#55001188"),
            _ => s.write_typed("publicjson", &key, "[\"fire\"]"),
        }
        .unwrap();
        let after = s.inspected_parameters().remove(0);
        assert_eq!(after.typed_value, Some(expected), "{kind}");
        assert_eq!(s.undo.len(), count + 1);
        s.history_step(false);
        assert_eq!(s.inspected_parameters()[0].typed_value, d.typed_value);
    }
}

fn accepted(s: &mut Studio, reference: &ParameterRef, expected: f64) {
    for _ in 0..150 {
        if let Some(r) = s.link.poll() {
            s.ingest(r);
        }
        if s.rig.parameters.iter().any(|d| {
            &d.reference == reference && d.value.is_some_and(|v| (v - expected).abs() < 1e-6)
        }) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!(
        "Missing accepted {expected}, {} / {}",
        s.info, s.rig.message
    );
}
#[test]
fn continuous_surface_hold_cancel_toggle_and_step_pair() {
    let mut s = Studio::new();
    s.action("breathing_pair");
    let r = catalogue(&s.doc.project)[0].reference.clone();
    s.surface_action("page:0").unwrap();
    s.surface_action(&format!("button:new:{}", json!(r)))
        .unwrap();
    s.popup.take();
    s.button_input("hold", "0.7").unwrap();
    let id = s.tools.surface.selected.unwrap();
    render(&mut s, 480.);
    let b = hit(&s, &format!("instrument:widget:{id}")).center();
    let count = s.undo.len();
    for abort in [true, false] {
        s.down(b, false);
        accepted(&mut s, &r, 0.7);
        assert_eq!(speed(&s), 0.25);
        if abort {
            s.abort_drag()
        } else {
            s.up(b)
        }
        accepted(&mut s, &r, 0.25);
        assert_eq!(s.undo.len(), count);
    }
    s.surface_action(&format!("button:change:{id}")).unwrap();
    s.popup.take();
    s.button_input("a", "0.2").unwrap();
    s.field.take();
    assert!(s.button_input("b", "0.2").is_err());
    s.button_input("b", "0.8").unwrap();
    let press = |s: &mut Studio, id: u64, expected: f64| {
        render(s, 480.);
        let q = hit(s, &format!("instrument:widget:{id}")).center();
        let count = s.undo.len();
        s.down(q, false);
        s.up(q);
        s.wait_for_parameter(count);
        assert!((speed(s) - expected).abs() < 1e-6, "{}", speed(s));
        assert_eq!(s.undo.len(), count + 1);
    };
    press(&mut s, id, 0.2);
    press(&mut s, id, 0.8);
    s.surface_action(&format!("button:pair:{}", json!(r)))
        .unwrap();
    s.field.take();
    assert!(s.button_input("pair", "0").is_err());
    s.button_input("pair", "0.1").unwrap();
    let stack = s.surface_stack().unwrap().unwrap();
    let row = stack.root.find(s.tools.surface.selected.unwrap()).unwrap();
    assert_eq!(row.behavior, "Row");
    press(&mut s, row.children[0].id, 0.7);
    press(&mut s, row.children[1].id, 0.8);
    s.history_step(false);
    assert!((speed(&s) - 0.7).abs() < 1e-6);
}

#[test]
fn surface_typed_actions_keep_other_axes_and_roundtrip_authoring() {
    for (block, property, axis, expected) in [
        ("Create.Color", "Dim by incoming value", None, json!(true)),
        ("Create.Value.LFO", "Type", None, json!(1)),
        ("Create.Color", "Color", Some(3), json!("#FFFFFF80")),
        ("Create.Position", "Position", Some(1), json!([0., 0.5, 0.])),
    ] {
        let mut s = Studio::new();
        s.doc.switch("fixture-1".into(), 0);
        s.doc
            .set_root(Some(scenic::new_node(block, 1).unwrap()))
            .unwrap();
        s.doc.navigate(1);
        s.publish(true);
        s.instrument_action(&format!("expose:{property}")).unwrap();
        let d = s.inspected_parameters().remove(0);
        s.event_action("surface:toggle").unwrap();
        s.surface_action("page:0").unwrap();
        s.surface_action(&format!("button:new:{}", json!(d.reference)))
            .unwrap();
        s.popup.take();
        if let Some(i) = axis {
            s.surface_action(&format!("button:component:{i}")).unwrap();
            s.popup.take();
            s.button_input(if i == 3 { "minus" } else { "plus" }, "0.5")
                .unwrap();
        } else {
            s.surface_action("button:cycle").unwrap();
        }
        let project: Project = serde_json::from_value(json!(s.doc.authored().unwrap())).unwrap();
        assert_eq!(
            surface::load(project.authoring.as_ref()).unwrap(),
            s.surface_stack().unwrap()
        );
        let count = s.undo.len();
        render(&mut s, 365.);
        let q = hit(&s, "instrument:widget:").center();
        s.down(q, false);
        s.up(q);
        s.wait_for_parameter(count);
        let v = catalogue(&s.doc.project).remove(0).typed_value.unwrap();
        if block == "Create.Position" {
            assert_eq!(
                scenic::vector(&v).unwrap(),
                scenic::vector(&expected).unwrap()
            );
        } else {
            assert_eq!(v, expected);
        }
        s.history_step(false);
        assert_eq!(s.inspected_parameters()[0].typed_value, d.typed_value);
    }
}
