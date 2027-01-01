use super::*;
#[path = "driver_tests.rs"]
mod driver_tests;
#[path = "precision_tests.rs"]
mod precision_tests;

#[test]
fn stagehand_alone_preserves_kit_state_and_edits_lighting_and_fixtures() {
    let mut s = Studio::new();
    s.doc.project.scene.insert(schema_rs::scene::Node::new(
        "Preserved arch",
        "door",
        Default::default(),
    ));
    s.stagehand_action("scene").unwrap();
    s.stagehand_submit("Place a column").unwrap();
    assert!(s.stagehand_preview_doc().is_some());
    let before = s.doc.project.clone();
    s.set_extension_enabled("schema.builder", false).unwrap();
    s.set_extension_enabled("schema.sharing", false).unwrap();
    assert!(s.stagehand_preview_doc().is_none());
    assert!(s.stagehand_action("apply").is_err());
    assert!(!s.stagehand.scene);
    let mut c = Canvas::default();
    s.stagehand_panel(&mut c, rect(0., 0., 400., 1000.), 0.);
    assert!(c.hits.iter().any(|h| h.key == "stagehand:example:4"));
    assert!(c.hits.iter().any(|h| h.key == "stagehand:scene"));
    assert!(
        c.hits
            .iter()
            .any(|h| h.key == "stagehand:example:5" && h.label == "Add group")
    );
    s.stagehand_action("scene").unwrap();
    assert!(
        s.stagehand_submit("Place a door")
            .unwrap_err()
            .contains("Builder")
    );
    let scope = Scope::from_studio(&s);
    let data = provider::context(&s.doc, "inspect", &scope, &[], false);
    assert_eq!(data["context"]["permissions"]["builder"], false);
    assert_eq!(data["context"]["objects"], json!([]));
    assert!(!data.to_string().contains("Preserved arch"));
    let plan = Plan {
        reply: "".into(),
        actions: vec![
            json!({"op":"tint","ids":"all","color":"#1234ff"}),
            json!({"op":"place","kind":"column"}),
        ],
    };
    assert!(s.stagehand_finish("change".into(), scope, plan).is_err());
    assert!(s.stagehand_preview_doc().is_none());
    assert_eq!(s.doc.project, before);
    s.stagehand_submit("Make all lights pulse blue").unwrap();
    s.stagehand_submit("slower").unwrap();
    s.stagehand_action("apply").unwrap();
    assert_ne!(s.doc.project.content, before.content);
    assert_eq!(s.doc.project.scene.nodes, before.scene.nodes);
    s.stagehand_action("lights").unwrap();
    s.stagehand_action("example:4").unwrap();
    s.stagehand_action("apply").unwrap();
    assert_eq!(s.doc.project.fixtures.len(), before.fixtures.len() + 1);
    assert!(!s.doc.project.output.enabled);
}

#[test]
fn disabled_stagehand_cannot_restore_history_submit_or_commit_a_late_plan() {
    let mut s = Studio::new();
    s.stagehand_submit("Make all lights pulse blue").unwrap();
    s.stagehand_action("apply").unwrap();
    let saved = s.doc.project.clone();
    s.stagehand_submit("slower").unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    s.stagehand.pending = Some(Pending {
        scope: Scope::from_studio(&s),
        revision: s.serial,
        prompt: "late".into(),
        rx,
    });
    s.set_extension_enabled(KEY, false).unwrap();
    assert!(tx.send(Err("late".into())).is_err());
    s.stagehand_restore_history();
    assert!(s.stagehand.transcript.is_empty());
    assert!(s.stagehand_preview_doc().is_none());
    assert!(s.stagehand_submit("Make all lights pulse amber").is_err());
    assert!(s.stagehand_action("apply").is_err());
    assert_eq!(s.doc.project, saved);
    s.set_extension_enabled(KEY, true).unwrap();
    assert_eq!(s.stagehand.transcript.len(), 1);
    assert_eq!(s.stagehand.transcript[0].status, "Applied");
}

#[test]
fn inline_chat_keeps_the_stage_open_and_reuses_messages() {
    let mut s = Studio::new();
    s.build_layout();
    let size = p(1440., 900.);
    s.frame(size);
    let area = s
        .canvas
        .hits
        .iter()
        .find(|h| h.key == "stagehand:prompt")
        .unwrap()
        .r;
    let at = area.at() + p(14., 10.);
    s.down(at, false);
    s.up(at);
    s.frame(size);
    assert!(s.field.is_none());
    assert!(s.stagehand.composing);
    assert!(s.canvas.hits.iter().any(|h| h.key == "orbit"));
    let edit = s.canvas.text_area.as_ref().unwrap().r;
    assert!(area.has(edit.at() + p(1., 1.)));
    s.commit_text("Make all lights pulse amber");
    s.key_event("arrowleft", true, true, false, false);
    s.commit_text("blue");
    assert_eq!(s.stagehand.prompt, "Make all lights pulse blue");
    s.key_event("enter", false, true, false, false);
    assert!(s.stagehand.prompt.ends_with('\n'));
    s.key("z", true);
    assert_eq!(s.stagehand.prompt, "Make all lights pulse blue");
    s.key("escape", false);
    assert!(!s.stagehand.composing);
    assert!(s.stagehand.draft.is_none());
    s.action("stagehand:prompt");
    s.key("enter", false);
    assert!(s.stagehand_preview_doc().is_some());
    assert!(s.stagehand.prompt.is_empty());
    s.action("stagehand:reuse:0");
    assert_eq!(s.stagehand.prompt, "Make all lights pulse blue");
    s.key("a", true);
    s.commit_text("slower");
    s.action("stagehand:send");
    assert_eq!(s.stagehand.transcript.len(), 2);
    assert!(s.field.is_none());
    assert!(!s.stagehand.composing);
}

#[test]
fn scope_readout_tracks_the_rig_independently_of_edit_permissions() {
    let mut s = Studio::new();
    s.load_temple(true).unwrap();
    s.group = Scope::from_studio(&s)
        .targets(&s.doc)
        .into_iter()
        .take(2)
        .collect();
    let paint = |s: &Studio, height| {
        let mut c = Canvas::default();
        s.stagehand_panel(&mut c, rect(0., 0., 340., height), 0.);
        c
    };
    let shown = |s: &Studio, height, text: &str| {
        paint(s, height)
            .ops
            .iter()
            .any(|op| matches!(op, Shape::Text(_, t, ..) if t == text))
    };
    assert!(shown(&s, 800., "All"));
    assert!(shown(&s, 270., "All"));
    s.stagehand_action("selected").unwrap();
    assert!(shown(&s, 800., "2 of 9"));
    assert!(shown(&s, 270., "2 of 9"));
    s.stagehand_action("lighting").unwrap();
    assert!(shown(&s, 800., "2 of 9"));
    let c = paint(&s, 800.);
    assert!(c.hits.iter().any(
        |h| h.key == "stagehand:lighting" && h.label == "Lighting · Off · Color and animation"
    ));
    s.stagehand_action("all").unwrap();
    assert!(!s.stagehand.lighting);
    assert!(shown(&s, 800., "All"));
    s.group = s
        .doc
        .project
        .fixtures
        .iter()
        .filter(|f| f.pixel_positions.is_empty())
        .take(1)
        .map(|f| f.id.clone())
        .collect();
    s.stagehand_action("selected").unwrap();
    assert!(shown(&s, 800., "Virtual"));
    s.stagehand_action("all").unwrap();
    s.hierarchy.selected = Some("door".into());
    s.stagehand_action("selected").unwrap();
    assert!(shown(&s, 800., "Object"));
    assert!(shown(&s, 270., "Object"));
}

#[test]
fn chat_places_controls_below_the_editor_and_animates_into_a_tool_preview() {
    let mut s = Studio::new();
    let pane = rect(10., 20., 370., 800.);
    let paint = |s: &Studio| {
        let mut c = Canvas::default();
        s.stagehand_panel(&mut c, pane, 0.);
        c
    };
    let initial = paint(&s);
    let hit = |key: &str| initial.hits.iter().find(|h| h.key == key).unwrap().r;
    let prompt = hit("stagehand:prompt");
    assert!(prompt.h >= 40., "Empty editor must contain its send arrow");
    for (key, name) in [
        ("stagehand:local", "Local recipes"),
        ("stagehand:ai", "AI assistant"),
        ("stagehand:all", "Entire scene"),
        ("stagehand:selected", "Selected only"),
    ] {
        assert!(initial.hits.iter().any(|h| h.key == key && h.label == name));
    }
    assert!(prompt.w >= pane.w - 88.);
    for control in [
        "undo", "redo", "lighting", "emitters", "lights", "scene", "local", "ai", "all", "selected",
    ] {
        assert!(hit(&format!("stagehand:{control}")).y >= prompt.end().y + 5.);
    }
    let local = hit("stagehand:local");
    assert_eq!(local.y, prompt.end().y + 5.);
    assert_eq!(hit("stagehand:ai").y, local.y);
    assert!(hit("stagehand:all").y > local.end().y);
    assert!(hit("stagehand:scene").end().y >= pane.end().y - 16.);
    for label in ["Local recipes", "AI assistant"] {
        assert!(
            initial
                .ops
                .iter()
                .any(|op| matches!(op, Shape::Text(_, text, ..) if text == label))
        );
    }
    s.stagehand.set_prompt("keep this draft".into());
    s.stagehand_action("ai").unwrap();
    assert!(s.stagehand.ai);
    assert_eq!(s.stagehand.prompt, "keep this draft");
    s.stagehand_action("local").unwrap();
    assert!(!s.stagehand.ai);
    assert_eq!(s.stagehand.prompt, "keep this draft");
    s.stagehand.set_prompt("Full width text ".repeat(40));
    assert!(
        paint(&s)
            .hits
            .iter()
            .find(|h| h.key == "stagehand:prompt")
            .unwrap()
            .r
            .h
            > prompt.h
    );
    s.stagehand_submit("Blue wash").unwrap();
    let message = |s: &Studio| {
        let c = paint(s);
        assert!(
            c.ops
                .iter()
                .any(|op| matches!(op, Shape::Icon(_, "lamp-ceiling", ..)))
        );
        assert!(
            c.ops
                .iter()
                .any(|op| matches!(op, Shape::Text(_, t, ..) if t == "Tint lights"))
        );
        c.ops
            .iter()
            .find_map(|op| match op {
                Shape::Text(pos, t, ..) if t == "Blue wash" => Some(*pos),
                _ => None,
            })
            .unwrap()
    };
    let start = message(&s);
    s.reduced = true;
    let settled = message(&s);
    assert!(settled.x > start.x);
    s.reduced = false;
    s.time += 0.3;
    assert_eq!(message(&s), settled);
}

#[test]
fn short_draft_controls_stay_inside_the_pane_and_clear_of_the_composer() {
    let mut s = Studio::new();
    s.stagehand_submit("Wash the lights in blue").unwrap();
    s.stagehand.set_prompt("slower".into());
    for (width, height) in [
        (220., 100.),
        (240., 130.),
        (300., 179.),
        (300., 180.),
        (335., 270.),
        (400., 600.),
    ] {
        let mut c = Canvas::default();
        let pane = rect(30., 40., width, height);
        c.clip(pane);
        s.stagehand_panel(&mut c, pane, 100.);
        c.pop();
        let hit = |key: &str| c.hits.iter().find(|h| h.key == key).unwrap().r;
        let prompt = hit("stagehand:prompt");
        for key in [
            "stagehand:original",
            "stagehand:cancel",
            "stagehand:apply",
            "stagehand:prompt",
            "stagehand:send",
        ] {
            let r = hit(key);
            assert!(
                r.h >= 28. && r.w >= 48. && pane.has(r.center()),
                "{key} at {width} x {height}"
            );
            assert_eq!(c.find(r.center()).unwrap().key, key);
            if !matches!(key, "stagehand:prompt" | "stagehand:send") {
                assert!(r.end().y + 5. <= prompt.y);
            }
        }
    }
}

#[test]
fn chat_scroll_keeps_the_latest_turn_and_separates_the_fixed_actions() {
    let mut s = Studio::new();
    s.build_layout();
    s.reduced = true;
    s.stagehand_submit("Blue wash").unwrap();
    s.stagehand_action("apply").unwrap();
    s.stagehand_submit("Make all lights pulse amber").unwrap();
    let id = s.layout.phone_id("Stagehand");
    let paint = |s: &mut Studio, h: f32| {
        let mut c = Canvas::default();
        c.pane = id;
        let area = rect(5., 10., 370., h);
        c.clip(area);
        s.panel(&mut c, id, area, "Stagehand");
        c.pop();
        c
    };
    let c = paint(&mut s, 900.);
    let y = |label: &str| {
        c.ops
            .iter()
            .find_map(|op| match op {
                Shape::Text(at, t, ..) if t == label => Some(at.y),
                _ => None,
            })
            .unwrap()
    };
    assert!(y("Blue wash") < y("Make all lights pulse amber"));
    let at = |key: &str| c.hits.iter().find(|h| h.key == key).unwrap().r;
    let apply = at("stagehand:apply");
    assert!(
        apply.end().y < at("stagehand:prompt").y - 40.,
        "Short proposals own their controls"
    );
    assert!(at("stagehand:local").y > at("stagehand:prompt").end().y);
    // A paired view or a virtual keyboard can shrink the viewport while reading.
    s.canvas = c;
    let latest = paint(&mut s, 260.);
    assert!(latest.hits.iter().any(|h| h.key == "stagehand:controls"));
    let at = |key: &str| latest.hits.iter().find(|h| h.key == key).unwrap().r;
    assert!(at("stagehand:apply").end().y < at("stagehand:prompt").y);
    assert!(at("stagehand:controls").y > at("stagehand:prompt").end().y);
    assert_eq!(at("stagehand:local").y, at("stagehand:prompt").end().y + 5.);
    assert_eq!(at("stagehand:local").y, at("stagehand:ai").y);
    assert!(latest.scroll_limits[&id] > 0.);
    assert_eq!(s.scroll[&id], latest.scroll_limits[&id]);
    s.canvas = latest;
    s.scroll.insert(id, 0.);
    let top = paint(&mut s, 260.);
    let latest = &s.canvas;
    assert!(top.hits.iter().any(|h| h.key == "stagehand:latest"));
    for key in [
        "stagehand:apply",
        "stagehand:original",
        "stagehand:cancel",
        "stagehand:prompt",
    ] {
        let pos = |c: &Canvas| c.hits.iter().find(|h| h.key == key).unwrap().r.center();
        assert_eq!(pos(&top), pos(latest));
        assert_eq!(latest.find(pos(latest)).unwrap().key, key);
    }
}

#[test]
fn four_lights_aim_at_the_raised_cube_on_an_offset_grid() {
    let mut s = Studio::new();
    s.builder_write("level", json!(1.5)).unwrap();
    let grid = s.builder_grid_context();
    assert_eq!(grid["offsetY"], 1.5);
    let y = grid["planeY"].as_f64().unwrap();
    let floor = grid["floorY"].as_f64().unwrap();
    assert!((y - floor - 1.5).abs() < 1e-5);
    let target = [2., y + 1.2, -3.];
    let mut actions = vec![
        json!({"op":"place","kind":"box","name":"Raised cube","position":[2.,y,-3.],"scale":[2.,2.,2.]}),
    ];
    for (x, z) in [(4., 0.), (-4., 0.), (0., 4.), (0., -4.)] {
        actions
            .push(json!({"op":"addLight","position":[2.+x,floor,-3.+z],"aimAt":target,"angle":34}));
    }
    let scope = Scope {
        lights: true,
        scene: true,
        ..permissions()
    };
    let (next, _) = edits::candidate(&s.doc, &actions, &scope).unwrap();
    let data = provider::context(&next, "check", &scope, &[], true);
    let context = &data["context"];
    let cube = context["objects"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["name"] == "Raised cube")
        .unwrap();
    let center: [f64; 3] =
        serde_json::from_value(cube["placementBounds"]["center"].clone()).unwrap();
    for i in 0..3 {
        assert!((center[i] - target[i]).abs() < 1e-5);
    }
    assert_eq!(
        next.project.fixtures.len(),
        s.doc.project.fixtures.len() + 4
    );
    for light in context["fixtures"].as_array().unwrap().iter().rev().take(4) {
        let vec3 = |key: &str| V::from_array(serde_json::from_value(light[key].clone()).unwrap());
        let dir = vec3("beamDirection");
        assert!(dir.y > 0.);
        assert!(
            dir.distance((V::from_array(target.map(|n| n as f32)) - vec3("position")).normalize())
                < 1e-5
        );
    }
    assert!(edits::candidate(&s.doc, &actions, &permissions()).is_err());
    for invalid in [
        json!({"op":"addLight","position":target,"aimAt":target}),
        json!({"op":"addLight","rotation":[0,0,0],"aimAt":target}),
    ] {
        assert!(edits::candidate(&s.doc, &[invalid], &scope).is_err());
    }
}

#[test]
fn world_aim_uses_the_final_axis_even_when_angle_links_a_legacy_fixture() {
    let d = Doc::new(seed());
    let f = d
        .project
        .fixtures
        .iter()
        .find(|f| !f.pixel_positions.is_empty() && d.project.scene.fixture_node(&f.id).is_none())
        .unwrap();
    let scope = Scope {
        lights: true,
        ..permissions()
    };
    for linked in [false, true] {
        for target in [[2., 3., -4.], [0., 3., 0.], [0., -3., 0.]] {
            let mut action = json!({"op":"light","id":f.id,"position":[0,0,0],"aimAt":target});
            if linked {
                action["angle"] = json!(40);
            }
            let (result, _) = edits::candidate(&d, &[action], &scope).unwrap();
            assert_eq!(result.project.scene.fixture_node(&f.id).is_some(), linked);
            let fixture = result
                .project
                .fixtures
                .iter()
                .find(|l| l.id == f.id)
                .unwrap();
            let q = crate::capture::rotation(V::from_array(fixture.rotation.map(|x| x as f32)));
            let (dir, _) = crate::gpu::beam_axis(q, linked.then_some(40.));
            assert!(dir.distance(V::from_array(target).normalize()) < 1e-5);
        }
    }
}

fn permissions() -> Scope {
    Scope {
        lighting: true,
        emitters: true,
        lights: false,
        builder: true,
        scene: false,
        selected_only: false,
        fixtures: Default::default(),
        object: None,
        review: None,
    }
}
#[test]
fn color_keeps_drivers_and_secondary_layers() {
    let doc = Doc::new(seed());
    let (next, changes) = edits::candidate(
        &doc,
        &[json!({"op":"color","ids":"all","color":"#fe0077"})],
        &permissions(),
    )
    .unwrap();
    assert_eq!(changes.len(), doc.project.fixtures.len());
    for (key, layers) in &doc.project.content {
        let mut expected = layers.clone();
        expected[0]
            .as_mut()
            .unwrap()
            .root
            .find_mut(7)
            .unwrap()
            .properties
            .insert("Color".into(), json!("#fe0077"));
        assert_eq!(&next.project.content[key], &expected);
    }
}
#[test]
fn clear_temple_to_empty_is_one_undoable_approved_edit() {
    let mut s = Studio::new();
    s.load_temple(true).unwrap();
    let original = s.doc.project.clone();
    let mut actions = original
        .scene
        .nodes
        .iter()
        .filter(|(_, n)| n.fixture.is_none())
        .map(|(id, _)| json!({"op":"removeObject","id":id}))
        .collect::<Vec<_>>();
    let mut helpers = vec![];
    for f in &original.fixtures {
        if f.pixel_positions.is_empty() {
            helpers.push(&f.id)
        } else {
            actions.push(json!({"op":"removeLight","id":f.id}));
        }
    }
    assert_eq!(helpers.len(), 6);
    actions.push(json!({"op":"removeSources","sources":helpers}));
    s.stagehand_finish(
        "Clear scene completely".into(),
        Scope::from_studio(&s),
        Plan {
            actions,
            reply: "Clear scene".into(),
        },
    )
    .unwrap();
    assert_eq!(s.doc.project, original);
    s.stagehand_action("once").unwrap();
    let preview = s.stagehand_preview_doc().unwrap();
    assert!(preview.project.fixtures.is_empty());
    assert!(preview.project.scene.nodes.is_empty());
    assert_eq!(preview.fixture, DIR);
    s.stagehand_action("apply").unwrap();
    assert!(s.doc.project.fixtures.is_empty());
    let (new, _) = edits::candidate(
        &s.doc,
        &[json!({"op":"addLight"})],
        &Scope {
            lights: true,
            ..permissions()
        },
    )
    .unwrap();
    assert_eq!(new.project.fixtures.len(), 1);
    s.action("undo");
    assert_eq!(s.doc.project, original);
}

#[test]
fn unused_virtual_deletion_requires_scope_and_preserves_dependencies() {
    let mut d = Doc::new(seed());
    let id = d.project.fixtures[0].id.clone();
    let other = d.project.fixtures[1].id.clone();
    d.project.fixtures[0].pixel_positions.clear();
    let remove = [json!({"op":"removeSources","sources":[id]})];
    let mut scope = permissions();
    assert!(edits::candidate(&d, &remove, &scope).is_ok());
    scope.emitters = false;
    assert!(edits::candidate(&d, &remove, &scope).is_err());
    scope.emitters = true;
    scope.selected_only = true;
    assert!(edits::candidate(&d, &remove, &scope).is_err());
    scope.fixtures.insert(id.clone());
    assert!(edits::candidate(&d, &remove, &scope).is_ok());
    assert!(
        edits::candidate(
            &d,
            &[json!({"op":"removeSources","sources":[other]})],
            &permissions()
        )
        .is_err()
    );
    let mut reference = scenic::new_node("Create.Reference.Fixture", 1).unwrap();
    reference.properties.insert("Fixture".into(), json!(id));
    d.project.content.get_mut(&other).unwrap()[0] = Some(Stack {
        enabled: true,
        name: "Dependency".into(),
        root: reference,
    });
    assert!(
        edits::candidate(&d, &remove, &scope)
            .err()
            .unwrap()
            .contains("still uses")
    );
}

#[test]
fn virtual_removal_checks_implicit_receivers_and_switches() {
    let mut d = Doc::new(seed());
    let id = d.project.fixtures[0].id.clone();
    let other = d.project.fixtures[1].id.clone();
    d.project.fixtures[0].pixel_positions.clear();
    let remove = [json!({"op":"removeSources","sources":[id]})];
    let fixture_stack = |behavior: &str| Stack {
        enabled: true,
        name: behavior.into(),
        root: scenic::new_node(behavior, 1).unwrap(),
    };
    d.project.content.get_mut(&id).unwrap()[0] = Some(fixture_stack("Light.Emitter"));
    d.project.content.get_mut(&other).unwrap()[0] = Some(fixture_stack("Light.Receiver"));
    assert!(
        edits::candidate(&d, &remove, &permissions())
            .err()
            .unwrap()
            .contains("still uses")
    );
    let mut switch = fixture_stack(select_block::SWITCH);
    switch.root.properties.insert("Mode".into(), json!(2));
    switch
        .root
        .properties
        .insert("Cases".into(), json!([id, null]));
    d.project.content.get_mut(&other).unwrap()[0] = Some(switch);
    assert!(
        edits::candidate(&d, &remove, &permissions())
            .err()
            .unwrap()
            .contains("still uses")
    );
}

#[test]
fn protect_selected_and_disallow_implicit_receiver_cleanup() {
    let doc = Doc::new(seed());
    let mut perm = permissions();
    let lamp = doc.fixture.clone();
    let spatial = json!({"op":"spatial","ids":"all","name":"Glow","color":"#00ff80","points":[[0,0,0],[0,0,0],[0,0,0],[0,0,0]],"radius":15,"radiusFrom":0,"duration":6,"intensity":0.8,"ping":false});
    let (next, _) = edits::candidate(&doc, &[spatial], &perm).unwrap();
    let source = next.project.fixtures.last().unwrap();
    assert_eq!(next.project.fixtures.len(), doc.project.fixtures.len() + 1);
    let node = &next.project.content[&source.id][0].as_ref().unwrap().root;
    assert!(node.drivers.contains_key("Range"));
    let remove = json!({"op":"removeSources","sources":[source.id]});
    perm.lighting = false;
    assert!(edits::candidate(&next, std::slice::from_ref(&remove), &perm).is_err());
    perm.lighting = true;
    let (clean, _) = edits::candidate(&next, &[remove], &perm).unwrap();
    assert_eq!(doc.project.content, clean.project.content);
    perm.selected_only = true;
    perm.fixtures.insert(lamp);
    let other = &doc.project.fixtures[1].id;
    assert!(
        edits::candidate(
            &doc,
            &[json!({"op":"color","ids":[other],"color":"#ff0000"})],
            &perm
        )
        .is_err()
    );
}
#[test]
fn draft_group_selection_keeps_world_pose_without_builder() {
    let mut s = Studio::new();
    s.set_extension_enabled("schema.builder", false).unwrap();
    s.group = s
        .doc
        .project
        .fixtures
        .iter()
        .take(2)
        .map(|f| f.id.clone())
        .collect();
    let before = s.doc.project.clone();
    let history = s.undo.len();
    s.stagehand_submit("Group selection").unwrap();
    assert!(s.stagehand_preview_doc().is_none());
    assert_eq!(
        s.stagehand.draft.as_ref().unwrap().once,
        BTreeSet::from(["Lights", "Scene"])
    );
    s.stagehand_action("once").unwrap();
    let p = &s.stagehand_preview_doc().unwrap().project;
    assert_eq!(before.fixtures, p.fixtures);
    assert_eq!(s.group.len(), 2);
    for id in &s.group {
        let child = p.scene.fixture_node(id).unwrap();
        let parent = p.scene.nodes[child].parent.as_ref().unwrap();
        assert_eq!(p.scene.nodes[parent].name, "Group 01");
    }
    s.stagehand_action("apply").unwrap();
    assert_eq!(s.undo.len(), history + 1);
    s.stagehand_action("undo").unwrap();
    assert_eq!(s.doc.project, before);
}

#[test]
fn pair_on_a_rotated_door_matches_builder_and_undoes_once() {
    let mut s = Studio::new();
    s.action("builder:add:door");
    let id = s.hierarchy.selected.clone().unwrap();
    s.edit("Turn door", |d| {
        let pose = &mut d.project.scene.nodes.get_mut(&id).unwrap().local;
        pose.rotation = [0., 0.25, 0.];
        pose.scale = [2., 1.5, 2.];
        Ok(())
    })
    .unwrap();
    let before = s.doc.project.clone();
    let depth = s.undo.len();
    s.action("builder:toplight:pair");
    let placed = s.doc.project.clone();
    let lamps = &placed.fixtures[before.fixtures.len()..];
    assert_eq!(lamps.len(), 2);
    assert_ne!(lamps[0].position, lamps[1].position);
    assert_eq!(lamps[0].position[1], lamps[1].position[1]);
    for lamp in lamps {
        assert_eq!(lamp.output, crate::map_add::NO_OUTPUT);
        let node = &placed.scene.nodes[placed.scene.fixture_node(&lamp.id).unwrap()];
        assert_eq!(node.parent.as_ref(), Some(&id));
    }
    assert_eq!(s.undo.len(), depth + 1);
    s.action("undo");
    assert_eq!(s.doc.project, before);
    s.hierarchy.selected = Some(id.clone());
    s.stagehand_submit("Put two lights over this door").unwrap();
    s.stagehand_action("once").unwrap();
    let preview = &s.stagehand_preview_doc().unwrap().project;
    assert_eq!(preview.fixtures, placed.fixtures);
    assert_eq!(preview.scene.nodes, placed.scene.nodes);
    s.stagehand_action("apply").unwrap();
    assert_eq!(s.undo.len(), depth + 1);
    s.stagehand_action("undo").unwrap();
    assert_eq!(s.doc.project, before);
    let mut scope = permissions();
    scope.lights = true;
    scope.scene = true;
    for bad in [
        json!({"op":"addLight","topSide":"left"}),
        json!({"op":"addLight","topOf":id,"topSide":"outside"}),
        json!({"op":"object","id":id,"topSide":"right"}),
    ] {
        assert!(edits::candidate(&s.doc, &[bad], &scope).is_err());
    }
}

#[test]
fn pair_with_color_targets_only_the_two_new_lights() {
    let mut s = Studio::new();
    let before = s.doc.project.clone();
    s.stagehand_submit("Add a door with two blue lights")
        .unwrap();
    s.stagehand_action("once").unwrap();
    let p = &s.stagehand_preview_doc().unwrap().project;
    assert_eq!(p.fixtures.len(), before.fixtures.len() + 2);
    for lamp in &p.fixtures[before.fixtures.len()..] {
        assert!(
            serde_json::to_string(&p.content[&lamp.id])
                .unwrap()
                .contains("#366cff")
        );
    }
    for (id, layers) in &before.content {
        assert_eq!(&p.content[id], layers);
    }
}

#[test]
fn draft_lit_door_is_one_edit_with_an_independent_address_and_stack() {
    let mut s = Studio::new();
    let before = s.doc.project.clone();
    let depth = s.undo.len();
    s.stagehand_submit("Add a door with a blue light").unwrap();
    assert!(s.stagehand_preview_doc().is_none());
    assert_eq!(
        s.stagehand.draft.as_ref().unwrap().once,
        BTreeSet::from(["Lights", "Scene"])
    );
    s.stagehand_action("once").unwrap();
    let p = &s.stagehand_preview_doc().unwrap().project;
    assert_eq!(p.fixtures.len(), before.fixtures.len() + 1);
    let light = p.fixtures.last().unwrap();
    assert_eq!(light.output, crate::map_add::NO_OUTPUT);
    let child = &p.scene.nodes[p.scene.fixture_node(&light.id).unwrap()];
    assert_eq!(p.scene.nodes[child.parent.as_ref().unwrap()].kind, "door");
    assert!(
        serde_json::to_string(&p.content[&light.id])
            .unwrap()
            .contains("#366cff")
    );
    for (id, layers) in &before.content {
        assert_eq!(&p.content[id], layers);
    }
    s.stagehand_action("apply").unwrap();
    assert_eq!(s.undo.len(), depth + 1);
    s.stagehand_action("undo").unwrap();
    assert_eq!(s.doc.project, before);
}

#[test]
fn draft_references_are_typed_ordered_and_do_not_escape_the_proposal() {
    let d = Doc::new(seed());
    let mut scope = permissions();
    scope.lights = true;
    scope.scene = true;
    let group = json!({"op":"place","kind":"group","as":"rig"});
    let spot = json!({"op":"addLight","as":"spot"});
    let parent = json!({"op":"parent","id":{"ref":"spot"},"parent":{"ref":"rig"}});
    let original = d.project.clone();
    let actions = [
        group.clone(),
        spot.clone(),
        parent.clone(),
        json!({"op":"object","id":{"ref":"rig"},"position":[3,0,0]}),
    ];
    let (next, _) = edits::candidate(&d, &actions, &scope).unwrap();
    assert_eq!(next.project.fixtures.last().unwrap().position, [3., 3., 0.]);
    assert!(edits::candidate(&next, std::slice::from_ref(&parent), &scope).is_err());
    for invalid in [
        vec![spot.clone(), parent.clone(), group.clone()],
        vec![group.clone(), group.clone()],
        vec![
            group.clone(),
            json!({"op":"light","id":{"ref":"rig"},"angle":30}),
        ],
        vec![
            spot.clone(),
            json!({"op":"tint","ids":[{"ref":"spot","other":1}],"color":"#123456"}),
        ],
        vec![
            group.clone(),
            json!({"op":"removeObject","id":{"ref":"rig"}}),
            spot.clone(),
            parent.clone(),
        ],
        vec![
            group.clone(),
            spot.clone(),
            parent,
            json!({"op":"parent","id":{"ref":"rig"},"parent":{"ref":"spot"}}),
        ],
    ] {
        assert!(
            edits::candidate(&d, &invalid, &scope).is_err(),
            "{invalid:?}"
        );
    }
    scope.selected_only = true;
    assert!(edits::candidate(&d, &actions, &scope).is_err());
    assert_eq!(original, d.project);
}

#[test]
fn core_group_refinement_is_one_world_preserving_edit() {
    let mut s = Studio::new();
    s.set_extension_enabled("schema.builder", false).unwrap();
    let before = s.doc.project.clone();
    let history = s.undo.len();
    s.stagehand_submit("Add a group").unwrap();
    assert_eq!(
        s.stagehand.draft.as_ref().unwrap().once,
        BTreeSet::from(["Scene"])
    );
    assert!(s.stagehand_preview_doc().is_none());
    assert!(s.stagehand_action("apply").is_err());
    s.stagehand_action("scene").unwrap();
    assert!(!s.stagehand_busy());
    s.stagehand_action("example:5").unwrap();
    s.stagehand_submit("Parent to Group 01").unwrap();
    assert_eq!(
        s.stagehand.draft.as_ref().unwrap().once,
        BTreeSet::from(["Lights"])
    );
    assert!(s.stagehand_preview_doc().is_none());
    assert!(s.stagehand_action("apply").is_err());
    s.stagehand_action("lights").unwrap();
    assert!(!s.stagehand_busy());
    s.stagehand_submit("Add a group").unwrap();
    s.stagehand_submit("Parent to Group 01").unwrap();
    let draft = s.stagehand_preview_doc().unwrap().project.clone();
    let tree = &draft.scene;
    let child = tree.fixture_node(&s.doc.fixture).unwrap();
    let parent = tree.nodes[child].parent.as_ref().unwrap();
    assert_eq!(tree.nodes[parent].name, "Group 01");
    assert_eq!(before.fixtures, draft.fixtures);
    assert_eq!(before, s.doc.project);
    s.stagehand_action("original").unwrap();
    assert!(s.stagehand_preview_doc().is_none());
    s.stagehand_action("preview").unwrap();
    assert_eq!(s.stagehand_preview_doc().unwrap().project, draft);
    s.stagehand_action("apply").unwrap();
    assert_eq!(s.undo.len(), history + 1);
    let applied = s.doc.project.clone();
    assert_eq!(applied.scene.nodes, tree.nodes);
    s.stagehand_action("undo").unwrap();
    assert_eq!(before, s.doc.project);
    s.stagehand_action("redo").unwrap();
    assert_eq!(applied, s.doc.project);
    s.stagehand_action("selected").unwrap();
    assert!(s.stagehand_submit("Add group").is_err());
    s.stagehand_submit("Clear parent").unwrap();
    assert!(
        s.stagehand_preview_doc().unwrap().project.scene.nodes[child]
            .parent
            .is_none()
    );
    s.set_extension_enabled("schema.builder", true).unwrap();
    assert!(!s.stagehand.scene);
    assert!(s.stagehand_preview_doc().is_none());
}

#[test]
fn core_group_cannot_change_hidden_geometry() {
    let mut s = Studio::new();
    s.set_extension_enabled("schema.builder", false).unwrap();
    s.stagehand.scene = true;
    s.stagehand.lights = true;
    let tree = &mut s.doc.project.scene;
    let group = tree.insert(schema_rs::scene::Node::new(
        "Root",
        "group",
        Default::default(),
    ));
    let door = tree.insert(schema_rs::scene::Node::new(
        "Hidden",
        "door",
        Default::default(),
    ));
    tree.reparent(&door, Some(&group), true).unwrap();
    let scope = Scope::from_studio(&s);
    let data = provider::context(&s.doc, "inspect", &scope, &[], false);
    assert_eq!(data["context"]["hierarchy"], true);
    assert_eq!(data["context"]["objects"][0]["id"], group);
    assert!(!data.to_string().contains("Hidden"));
    for action in [
        json!({"op":"object","id":group,"position":[1,0,0]}),
        json!({"op":"duplicateObject","id":group}),
        json!({"op":"removeBranch","id":group}),
        json!({"op":"addLight","topOf":door}),
        json!({"op":"parent","id":s.doc.fixture,"parent":door}),
        json!({"op":"object","id":door,"finish":"chalk"}),
    ] {
        assert_eq!(
            edits::candidate(&s.doc, std::slice::from_ref(&action), &scope)
                .err()
                .as_deref(),
            Some(BUILDER_REQUIRED),
            "{action}"
        );
    }
}

#[test]
fn protected_parent_cannot_move_child_lamp() {
    let mut doc = Doc::new(seed());
    let parent = doc.project.scene.insert(schema_rs::scene::Node::new(
        "Test",
        "box",
        Default::default(),
    ));
    let child = doc.project.ensure_fixture_node(&doc.fixture).unwrap();
    doc.project
        .scene
        .reparent(&child, Some(&parent), true)
        .unwrap();
    let mut perm = permissions();
    perm.scene = true;
    let change = json!({"op":"object","id":parent,"position":[5,0,0]});
    assert!(edits::candidate(&doc, std::slice::from_ref(&change), &perm).is_err());
    perm.lights = true;
    let (next, _) = edits::candidate(&doc, &[change], &perm).unwrap();
    assert_eq!(
        next.project.fixtures[0].position[0],
        doc.project.fixtures[0].position[0] + 5.
    );
}
#[test]
fn preview_then_refine_then_apply_is_one_history_edit() {
    let mut s = Studio::new();
    let original = s.doc.project.clone();
    let depth = s.undo.len();
    s.stagehand_submit("Make all lights pulse blue").unwrap();
    s.stagehand_submit("slower").unwrap();
    assert_eq!(s.undo.len(), depth);
    assert_eq!(s.doc.project, original);
    assert!(s.stagehand_preview_doc().is_some());
    s.stagehand_action("apply").unwrap();
    assert_eq!(s.undo.len(), depth + 1);
    assert_ne!(s.doc.project, original);
    s.history_step(false);
    assert_eq!(s.doc.project, original);
    assert!(s.stagehand.transcript.is_empty());
    s.history_step(true);
    assert_eq!(s.stagehand.transcript.len(), 2);
}
#[test]
fn action_escaping_grants_is_all_or_nothing() {
    let doc = Doc::new(seed());
    let before = doc.project.clone();
    let result = edits::candidate(
        &doc,
        &[
            json!({"op":"color","color":"#ffee00","ids":"all"}),
            json!({"op":"place","kind":"box"}),
        ],
        &permissions(),
    );
    assert!(result.is_err());
    assert_eq!(doc.project, before);
}

#[test]
fn top_spot_needs_both_scene_and_lights_and_a_real_module() {
    let mut d = Doc::new(seed());
    let id = d.project.scene.insert(schema_rs::scene::Node::new(
        "Riser",
        "box",
        Default::default(),
    ));
    let mut scope = permissions();
    let a = [json!({"op":"addLight","topOf":id,"follow":true})];
    for (scene, lights) in [(false, true), (true, false), (true, true)] {
        scope.scene = scene;
        scope.lights = lights;
        let result = edits::candidate(&d, &a, &scope);
        if !scene || !lights {
            assert!(result.is_err());
            continue;
        }
        let (candidate, _) = result.unwrap();
        let lamp = candidate.project.fixtures.last().unwrap();
        let tree = &candidate.project.scene;
        assert_eq!(
            tree.nodes[tree.fixture_node(&lamp.id).unwrap()]
                .parent
                .as_ref(),
            Some(&id)
        );
        assert_eq!(lamp.position, [0., 1.2, 0.]);
        assert!(
            (crate::capture::rotation(V::from_array(lamp.rotation.map(|x| x as f32))) * V::Z
                - V::Y)
                .length()
                < 1e-5
        );
    }
    assert!(edits::candidate(&d, &[json!({"op":"addLight","topOf":"missing"})], &scope).is_err());
}

#[test]
fn local_finish_previews_only_the_selected_module_and_undoes_once() {
    let mut s = Studio::new();
    s.build_layout();
    s.action("builder:add:door");
    let id = s.hierarchy.selected.clone().unwrap();
    let before = s.doc.project.clone();
    let history = s.undo.len();
    s.stagehand_action("scene").unwrap();
    s.stagehand_submit("Selected finish slate").unwrap();
    assert_eq!(s.doc.project, before);
    assert_eq!(
        s.stagehand_preview_doc().unwrap().project.scene.nodes[&id].data["builderFinish"],
        "slate"
    );
    s.stagehand_action("apply").unwrap();
    assert_eq!(s.undo.len(), history + 1);
    s.action("undo");
    assert_eq!(s.doc.project, before);
}

#[test]
fn finishes_use_scene_permissions_and_leave_child_lamps_alone() {
    let mut d = Doc::new(seed());
    let mut scope = permissions();
    let id = d.project.scene.insert(schema_rs::scene::Node::new(
        "Entry",
        "door",
        Default::default(),
    ));
    let lamp = d.project.fixtures[0].id.clone();
    let child = d.project.ensure_fixture_node(&lamp).unwrap();
    d.project.scene.reparent(&child, Some(&id), true).unwrap();
    let a = json!({"op":"object","id":id,"finish":"brass"});
    scope.scene = false;
    assert!(edits::candidate(&d, std::slice::from_ref(&a), &scope).is_err());
    scope.scene = true;
    scope.lights = false;
    let (edited, impact) = edits::candidate(&d, &[a], &scope).unwrap();
    assert_eq!(impact.len(), 1);
    assert_eq!(edited.project.fixtures, d.project.fixtures);
    assert_eq!(
        edited.project.scene.nodes[&id].data["builderFinish"],
        "brass"
    );
    assert!(
        edits::candidate(
            &d,
            &[json!({"op":"object","id":id,"finish":"unknown"})],
            &scope
        )
        .is_err()
    );
}

#[test]
fn builder_pose_parent_and_copy_respect_permissions() {
    let mut doc = Doc::new(seed());
    let mut scope = permissions();
    scope.scene = true;
    scope.lights = true;
    let root = doc.project.scene.insert(schema_rs::scene::Node::new(
        "Arch",
        "door",
        Default::default(),
    ));
    let (doc, _) = edits::candidate(
        &doc,
        &[json!({"op":"addLight","name":"Focus","rotation":[0.1,0.2,0.3],"angle":71})],
        &scope,
    )
    .unwrap();
    let spot = doc.project.fixtures.last().unwrap();
    assert_eq!(spot.name, "Focus");
    assert_eq!(spot.rotation, [0.1, 0.2, 0.3]);
    assert_eq!(crate::builder::angle(&doc.project, &spot.id), 71.);
    let (grouped, _) = edits::candidate(
        &doc,
        &[json!({"op":"parent","id":spot.id,"parent":root})],
        &scope,
    )
    .unwrap();
    let copy = json!({"op":"duplicateObject","id":root});
    let (copied, _) = edits::candidate(&grouped, std::slice::from_ref(&copy), &scope).unwrap();
    assert_eq!(
        copied.project.fixtures.len(),
        grouped.project.fixtures.len() + 1
    );
    let mirror = json!({"op":"mirrorObject","id":root});
    let remove = json!({"op":"removeBranch","id":root});
    let (reflected, _) = edits::candidate(&grouped, std::slice::from_ref(&mirror), &scope).unwrap();
    assert_eq!(
        reflected.project.fixtures.last().unwrap().output,
        crate::map_add::NO_OUTPUT
    );
    let (trimmed, _) = edits::candidate(&grouped, std::slice::from_ref(&remove), &scope).unwrap();
    assert!(!trimmed.project.scene.nodes.contains_key(&root));
    assert!(!trimmed.project.fixtures.iter().any(|f| f.id == spot.id));
    scope.lighting = false;
    assert!(edits::candidate(&grouped, std::slice::from_ref(&remove), &scope).is_err());
    scope.lighting = true;
    scope.lights = false;
    assert!(edits::candidate(&grouped, &[mirror], &scope).is_err());
    assert!(edits::candidate(&grouped, &[remove], &scope).is_err());
    assert!(edits::candidate(&grouped, &[copy], &scope).is_err());
    assert!(edits::candidate(&grouped, &[json!({"op":"removeObject","id":root})], &scope).is_err());
}

#[test]
fn temple_blue_wash_changes_all_nine_evaluated_lamps_and_keeps_dimming() {
    let mut s = Studio::new();
    s.load_temple(true).unwrap();
    let original = s.doc.project.clone();
    s.stagehand_action("example:1").unwrap();
    s.stagehand_action("apply").unwrap();
    // Run the same session as Studio, including the clock and routed capture.
    let load = |project: &Project| {
        let mut mix = Mixer::new(seed());
        mix.frame(
            Some(Job {
                project: Some(project.clone()),
                extras: s.doc.extras.clone(),
                serial: 1,
                ..Default::default()
            }),
            0.,
        );
        mix
    };
    let mut warm = load(&original);
    let mut blue = load(&s.doc.project);
    let mut seen = BTreeSet::new();
    for _ in 0..480 {
        let before = warm.frame(None, 0.);
        let after = blue.frame(None, 0.);
        for (a, b) in before.lights.iter().zip(&after.lights) {
            if a.rgb.is_empty() {
                continue;
            }
            assert_eq!(a.id, b.id);
            let id = &a.id;
            let layers = &s.doc.project.content[id];
            assert_eq!(
                layers[0].as_ref().unwrap().root.children[0].children[0],
                original.content[id][0].as_ref().unwrap().root
            );
            assert_eq!(layers[1..], original.content[id][1..]);
            let peak = *a.rgb[0].iter().max().unwrap();
            let [r, g, bl] = b.rgb[0];
            assert!(bl.abs_diff(peak) <= 1, "{id} {:?} -> {:?}", a.rgb, b.rgb);
            if bl > g && bl > r {
                seen.insert(id.clone());
            }
        }
        if seen.len() == 9 {
            break;
        }
    }
    assert_eq!(seen.len(), 9, "visible blue lamps: {seen:?}");
}

#[test]
fn temple_recipes_use_existing_physical_lamps() {
    let mut s = Studio::new();
    s.load_temple(true).unwrap();
    let before = s.doc.project.clone();
    for key in ["example:1", "example:0", "example:2"] {
        s.stagehand_action(key).unwrap();
        let preview = s.stagehand_preview_doc().unwrap();
        assert_eq!(
            preview
                .project
                .fixtures
                .iter()
                .filter(|f| !f.pixel_positions.is_empty())
                .count(),
            9
        );
        assert_eq!(
            preview.project.fixtures.len(),
            before.fixtures.len() + usize::from(key == "example:2")
        );
        assert_eq!(s.doc.project, before);
        s.stagehand_action("cancel").unwrap();
    }
}
#[test]
fn review_only_exports_visible_finished_text() {
    let mut s = Studio::new();
    let turn = |status: &str, prompt: &str| Turn {
        status: status.into(),
        prompt: prompt.into(),
        reply: "Done".into(),
        applied: None,
    };
    s.stagehand.transcript = vec![
        turn("Discarded", "omit"),
        turn("Answer", "What changed?"),
        turn("Draft", "omit"),
        turn("Draft answer", "omit"),
        turn("Applied", "Blue"),
    ];
    s.stagehand.set_prompt("unsent".into());
    assert_eq!(
        s.review_turns(),
        vec![
            ["What changed?", "Done", "Answer"],
            ["Blue", "Done", "Applied"],
        ]
    );
}

#[test]
fn phone_composer_grows_inside_each_sheet_and_leaves_tappable_review() {
    let mut s = Studio::new();
    s.size = p(360., 740.);
    let paint = |s: &Studio, h: f32| {
        let mut c = Canvas::default();
        let pane = rect(0., 0., 335., h);
        c.clip(pane);
        s.stagehand_panel(&mut c, pane, 0.);
        c.pop();
        c
    };
    let hit = |c: &Canvas, key: &str| {
        c.hits
            .iter()
            .find(|x| x.key == format!("stagehand:{key}"))
            .unwrap()
            .r
    };
    for height in [110., 325., 560.] {
        let c = paint(&s, height);
        let input = hit(&c, "prompt");
        assert!(input.h >= 44.);
        for key in ["local", "ai", "selected", "all"] {
            let b = hit(&c, key);
            assert!(b.y >= input.end().y && b.h >= 44. && b.w >= 44. && b.end().y <= height);
        }
        assert!(
            !c.hits
                .iter()
                .any(|h| h.key == "stagehand:lighting" || h.key == "cloud:invite")
        );
    }
    s.stagehand.ai = true;
    let c = paint(&s, 560.);
    assert!(
        !c.ops
            .iter()
            .any(|op| matches!(op,Shape::Text(_,t,..) if t.contains("Invite")))
    );
    s.stagehand.ai = false;
    s.stagehand
        .set_prompt("First line\nSecond line\nThird line\n".repeat(8));
    for height in [110., 192., 325., 560.] {
        let c = paint(&s, height);
        let input = hit(&c, "prompt");
        let send = hit(&c, "send");
        assert!(input.h >= 44. && send.h >= 44. && send.w >= 44. && send.x >= input.end().x);
        if height >= 325. {
            assert!(input.h >= 90. && s.stagehand_feed(rect(0., 0., 335., height)).h >= 90.);
        }
    }
    s.stagehand_submit("Wash the lights in blue").unwrap();
    for height in [110., 190., 325., 560.] {
        let c = paint(&s, height);
        for key in ["apply", "original", "cancel"] {
            let b = hit(&c, key);
            assert!(b.h >= 44. && b.y >= 0. && b.end().y <= hit(&c, "prompt").y);
        }
    }
}
