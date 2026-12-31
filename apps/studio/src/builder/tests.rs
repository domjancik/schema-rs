use super::*;

#[test]
fn repeated_doors_share_frames_and_keep_independent_transforms() {
    let mut s = Studio::new();
    let mut ids = vec![];
    for i in 0..32 {
        let Target::Object(id) = add_object(&mut s.doc, "door", [i as f64 * 3., 0., 0.]).unwrap()
        else {
            panic!()
        };
        ids.push(id);
    }
    s.refresh_geometry().unwrap();
    let model = s.scenery.model.as_ref().unwrap();
    let token = model.motion.geometry.clone();
    assert_eq!(model.triangles(), 38 * 32);
    assert_eq!(model.indices.len(), 38 * 3);
    assert_eq!(model.parts.len(), 2);
    assert!(model.parts.iter().all(|p| p.instances.len() == 32));
    let mut poses = model.instances.clone();
    s.doc
        .project
        .scene
        .nodes
        .get_mut(&ids[7])
        .unwrap()
        .local
        .position = [-30., 1., 0.];
    s.refresh_geometry().unwrap();
    let m = s.scenery.model.as_ref().unwrap();
    assert!(Arc::ptr_eq(&token, &m.motion.geometry));
    assert!(m.min.x < -29.);
    let i = m.motion.items[&ids[7]].slot;
    assert_eq!(m.instances[i][3], [-30., 1., 0., 1.]);
    poses[i] = m.instances[i];
    assert_eq!(poses, m.instances);
    s.doc.project.scene.nodes.get_mut(&ids[7]).unwrap().data["builderFinish"] = json!("slate");
    s.refresh_geometry().unwrap();
    let m = s.scenery.model.as_ref().unwrap();
    assert!(!Arc::ptr_eq(&token, &m.motion.geometry));
    assert_eq!(m.triangles(), 38 * 32);
    assert_eq!(m.indices.len(), 2 * 38 * 3);
}

#[test]
fn top_light_follows_nested_column_only_when_parented() {
    for follow in [false, true] {
        let mut s = Studio::new();
        s.build_layout();
        s.action("builder:add:group");
        let group = s.hierarchy.selected.clone().unwrap();
        s.action("builder:add:column");
        let id = s.hierarchy.selected.clone().unwrap();
        let nodes = &mut s.doc.project.scene.nodes;
        nodes.get_mut(&group).unwrap().local = Transform {
            position: [3., 1., -2.],
            rotation: [0., 0., 0.25],
            scale: [2.; 3],
        };
        let n = nodes.get_mut(&id).unwrap();
        n.parent = Some(group.clone());
        n.local = Transform {
            position: [1., 0., 0.],
            scale: [1., 1.5, 1.],
            ..Default::default()
        };
        s.refresh_geometry().unwrap();
        let top = s.scenery.model.as_ref().unwrap().min.x as f64;
        let before = s.doc.project.clone();
        let count = s.undo.len();
        s.do_builder(if follow {
            "toplight:parent"
        } else {
            "toplight:place"
        })
        .unwrap();
        assert_eq!(s.undo.len(), count + 1);
        let lamp = s.doc.project.fixtures.last().unwrap();
        let key = lamp.id.clone();
        assert_eq!(lamp.output, crate::map_add::NO_OUTPUT);
        let scene = &s.doc.project.scene;
        let light = scene.fixture_node(&key).unwrap().to_string();
        assert_eq!(scene.nodes[&light].parent.as_ref(), follow.then_some(&id));
        let position = scene.world(&light).unwrap().position;
        for (actual, expected) in position.into_iter().zip([top, 3., -2.]) {
            assert!((actual - expected).abs() < 1e-5, "{position:?} vs {top}");
        }
        let saved = s.portable_copy(false).unwrap();
        s.action("undo");
        assert_eq!(s.doc.project, before);
        let mut t = Studio::new();
        t.open_portable(&saved).unwrap();
        t.edit("Move", |d| {
            d.project
                .scene
                .nodes
                .get_mut(&group)
                .unwrap()
                .local
                .position[0] += 4.;
            Ok(())
        })
        .unwrap();
        let lamp = t.doc.project.fixtures.iter().find(|f| f.id == key).unwrap();
        assert!((lamp.position[0] - top - if follow { 4. } else { 0. }).abs() < 1e-5);
    }
}

#[test]
fn door_finishes_keep_alpha_and_newer_metadata() {
    let mut s = Studio::new();
    s.build_layout();
    s.action("builder:add:door");
    let id = s.hierarchy.selected.clone().unwrap();
    s.refresh_geometry().unwrap();
    let before = s.scenery.model.as_ref().unwrap().parts[0].clone();
    s.action("builder:finish:brass");
    s.refresh_geometry().unwrap();
    let after = &s.scenery.model.as_ref().unwrap().parts[0];
    assert!(before.textures[0].is_some());
    assert_eq!(after.textures[0], before.textures[0]);
    assert_eq!(after.factors[2][2], before.factors[2][2]);
    assert_eq!(after.factors[2][0], 0.82);
    let node = s.doc.project.scene.nodes.get_mut(&id).unwrap();
    node.data = json!({"builderFinish":{"new":"future"}});
    assert!(finish::set(node, "original").is_err());
    assert_eq!(node.data["builderFinish"]["new"], "future");
}

#[test]
fn finish_is_undoable_and_survives_copy_and_portable_save() {
    let mut s = Studio::new();
    s.build_layout();
    s.action("builder:add:box");
    let id = s.hierarchy.selected.clone().unwrap();
    let before = s.doc.project.clone();
    s.action("builder:finish:clay");
    assert_eq!(s.doc.project.scene.nodes[&id].data["builderFinish"], "clay");
    s.action("undo");
    assert_eq!(s.doc.project, before);
    s.action("redo");
    s.action("builder:copy");
    let second = s.hierarchy.selected.clone().unwrap();
    assert_ne!(second, id);
    assert_eq!(
        s.doc.project.scene.nodes[&second].data["builderFinish"],
        "clay"
    );
    s.action("builder:finish:original");
    assert_eq!(s.doc.project.scene.nodes[&second].data, Value::Null);
    let saved = s.portable_copy(false).unwrap();
    let mut t = Studio::new();
    t.open_portable(&saved).unwrap();
    t.refresh_geometry().unwrap();
    let model = t.scenery.model.as_ref().unwrap();
    assert_eq!(model.parts.len(), 2);
    assert_eq!(model.parts[1].textures, [None; 5]);
    assert_eq!(model.parts[1].factors[2][2], -1.);
    assert_eq!(t.doc.project.scene.nodes[&id].data["builderFinish"], "clay");
}

#[test]
fn glb_import_is_portable_shared_and_undoable() {
    let mut s = Studio::new();
    s.load_temple(true).unwrap();
    let before = s.doc.bundle().unwrap();
    let data = include_bytes!("../../Examples/Steps.glb");
    let single = crate::scenery::Model::read(data).unwrap();
    assert!(
        s.import_module("bad.glb", data[..30].to_vec(), s.serial)
            .is_err()
    );
    assert!(
        s.import_module("Steps.glb", data.to_vec(), s.serial + 1)
            .is_err()
    );
    assert_eq!(s.doc.bundle().unwrap(), before);
    s.refresh_geometry().unwrap();
    let base = s.scenery.model.as_ref().unwrap();
    let (vertices, indices, triangles, poses) = (
        base.vertices.len(),
        base.indices.len(),
        base.triangles(),
        base.instances.len(),
    );
    s.import_module("Steps.glb", data.to_vec(), s.serial)
        .unwrap();
    let root = s.hierarchy.selected.clone().unwrap();
    s.refresh_geometry().unwrap();
    let first = s.scenery.model.as_ref().unwrap();
    assert_eq!(first.indices.len(), indices + single.indices.len());
    assert_eq!(first.triangles(), triangles + single.triangles());
    assert_eq!(first.instances.len(), poses + 1);
    s.action("undo");
    assert_eq!(s.doc.bundle().unwrap(), before);
    s.action("redo");
    s.insert_at(&format!("reuse:{root}"), [3., 0., 0.]).unwrap();
    let saved = s.portable_copy(false).unwrap();
    let mut t = Studio::new();
    t.open_portable(&saved).unwrap();
    t.refresh_geometry().unwrap();
    let repeated = t.scenery.model.as_ref().unwrap();
    assert_eq!(repeated.vertices.len(), vertices + single.vertices.len());
    assert_eq!(repeated.indices.len(), indices + single.indices.len());
    assert_eq!(repeated.instances.len(), poses + 2);
    assert_eq!(repeated.triangles(), triangles + 2 * single.triangles());
    let draws = repeated
        .parts
        .iter()
        .filter(|part| part.range.start as usize >= indices);
    assert_eq!(draws.clone().count(), single.parts.len());
    assert!(
        draws
            .into_iter()
            .all(|p| p.instances == (poses as u32..poses as u32 + 2))
    );
    assert_eq!(t.construction.imports.len(), 1);
    assert_eq!(
        t.doc
            .engine_bundle()
            .unwrap()
            .resources
            .values()
            .filter(|v| v.as_slice() == data)
            .count(),
        1
    );
    assert!(!t.doc.project.output.enabled);
}

#[test]
fn exact_glb_repairs_missing_or_damaged_placements_without_replacing_the_scene() {
    let mesh = include_bytes!("../../Examples/Steps.glb");
    let mut source = Studio::new();
    source.action("builder:add:box");
    source.refresh_geometry().unwrap();
    let base = source.scenery.model.as_ref().unwrap().triangles();
    source
        .import_module("Steps.glb", mesh.to_vec(), source.serial)
        .unwrap();
    let root = source.hierarchy.selected.clone().unwrap();
    source
        .insert_at(&format!("reuse:{root}"), [3., 0., 0.])
        .unwrap();
    source.refresh_geometry().unwrap();
    let full = source.scenery.model.as_ref().unwrap().triangles();
    assert!(full > base);
    let key = source.doc.modules.keys().next().unwrap().clone();
    let good = source.doc.engine_bundle().unwrap();
    for damaged in [false, true] {
        let mut broken = good.clone();
        if damaged {
            broken.resources.insert(key.clone(), vec![1, 2, 3]);
        } else {
            broken.resources.remove(&key);
        }
        let mut s = Studio::new();
        s.open_engine_bundle(broken.clone(), Default::default(), false, false)
            .unwrap();
        let issue = s.refresh_geometry().unwrap_err();
        assert!(issue.contains("Steps") && issue.contains("GLB"), "{issue}");
        assert_eq!(s.scenery.model.as_ref().unwrap().triangles(), base);
        let before = s.doc.project.clone();
        let history = s.undo.len();
        s.import_module("renamed.glb", mesh.to_vec(), s.serial)
            .unwrap();
        assert_eq!(s.undo.len(), history + 1);
        assert_eq!(s.doc.project, before);
        s.refresh_geometry().unwrap();
        assert_eq!(s.scenery.model.as_ref().unwrap().triangles(), full);
        assert_eq!(s.doc.engine_bundle().unwrap().resources, good.resources);
        s.action("undo");
        assert_eq!(s.doc.engine_bundle().unwrap().resources, broken.resources);
        assert!(s.refresh_geometry().is_err());
        assert_eq!(s.scenery.model.as_ref().unwrap().triangles(), base);
        s.action("redo");
        s.refresh_geometry().unwrap();
        assert_eq!(s.scenery.model.as_ref().unwrap().triangles(), full);
        let mut reopened = Studio::new();
        reopened
            .open_portable(&s.portable_copy(false).unwrap())
            .unwrap();
        reopened.refresh_geometry().unwrap();
        assert_eq!(reopened.scenery.model.as_ref().unwrap().triangles(), full);
    }
}

#[test]
fn library_reuses_a_parented_door_with_independent_children() {
    let mut s = Studio::new();
    s.load_temple(true).unwrap();
    s.action("builder:add:group");
    let group = s.hierarchy.selected.clone().unwrap();
    s.action("builder:add:door");
    let door = s.hierarchy.selected.clone().unwrap();
    s.action("builder:parent");
    s.action(&format!("builder:pick:object:{group}"));
    s.action("builder:pick:light:l");
    s.action("builder:parent");
    s.action(&format!("builder:pick:object:{door}"));
    s.action(&format!("builder:pick:object:{group}"));
    s.builder_write("r:1", json!(90.)).unwrap();
    let before = s.doc.project.clone();
    let n = s.undo.len();
    s.write("builder:search", json!("ENTRANCE")).unwrap();
    assert!(s.builder.library.matches("door", "Main"));
    assert!(!s.builder.library.matches("column", "Short"));
    let key = format!("reuse:{door}");
    let expected = s.library_pose(&key, [3., 0., 2.]).unwrap().1;
    s.insert_at(&key, [3., 0., 2.]).unwrap();
    assert_eq!(s.undo.len(), n + 1);
    let p = &s.doc.project;
    let root = s.hierarchy.selected.as_ref().unwrap();
    assert_ne!(root, &door);
    assert!(p.scene.nodes[root].parent.is_none());
    assert_eq!(p.scene.world(root).unwrap(), expected);
    assert_eq!(p.scene.nodes[&door].parent.as_deref(), Some(group.as_str()));
    let f = p.fixtures.last().unwrap();
    assert_eq!(f.output, crate::map_add::NO_OUTPUT);
    assert_eq!(
        p.scene.nodes[p.scene.fixture_node(&f.id).unwrap()]
            .parent
            .as_ref(),
        Some(root)
    );
    s.action("undo");
    assert_eq!(s.doc.project, before);
}

#[test]
fn mobile_kit_drag_uses_the_visible_stage_and_one_undo() {
    use winit::event::TouchPhase::*;
    for size in [p(360., 640.), p(844., 390.), p(320., 568.)] {
        let mut s = Studio::new();
        s.build_layout();
        s.frame(size);
        let before = s.doc.project.clone();
        let tile = s
            .canvas
            .hits
            .iter()
            .find(|h| h.key == "builder:add:column")
            .unwrap()
            .r;
        let stage = s.canvas.hits.iter().find(|h| h.key == "orbit").unwrap().r;
        assert!(!stage.intersects(tile));
        let mut t = crate::touch::Contacts::default();
        t.contact(&mut s, 1, Started, tile.center(), 0.);
        t.contact(&mut s, 1, Moved, stage.center(), 0.15);
        assert!(
            s.drag
                .as_ref()
                .is_some_and(|d| d.moved && d.key == "builder:add:column")
        );
        assert_eq!(s.doc.project, before);
        t.contact(&mut s, 1, Ended, stage.center(), 0.22);
        assert_eq!(
            s.doc.project.scene.nodes.len(),
            before.scene.nodes.len() + 1
        );
        s.frame(size);
        assert!(
            s.canvas
                .hits
                .iter()
                .any(|h| h.key.starts_with("builder:axis:"))
        );
        s.action("undo");
        assert_eq!(s.doc.project, before);
    }
}

#[test]
fn mobile_kit_switches_between_inline_and_paired_without_changing_the_dock() {
    let mut s = Studio::new();
    s.frame(p(390., 760.));
    let dock = json!(s.layout);
    s.action("open:Builder");
    for size in [p(390., 760.), p(844., 390.), p(320., 568.)] {
        s.frame(size);
        let tiles = s.layout.phone_tiles(size);
        assert_eq!(tiles.panes.len(), 2);
        let (_, _, _, bar) = tiles.bars[0];
        assert!(s.canvas.find(bar.center()).unwrap().key.starts_with("bar:"));
        for key in ["orbit", "builder:add:column", "stagekit:Builder"] {
            assert!(s.canvas.hits.iter().any(|h| h.key == key), "{size:?} {key}");
        }
    }
    s.action("stagekit:Builder");
    s.frame(s.size);
    assert_eq!(s.layout.phone_tiles(s.size).panes.len(), 1);
    assert!(s.builder_object_selected());
    let mut seen = BTreeSet::new();
    for _ in 0..KIT.len() {
        seen.extend(
            s.canvas
                .hits
                .iter()
                .filter_map(|h| h.key.strip_prefix("builder:add:").map(str::to_owned)),
        );
        let Some(next) = s
            .canvas
            .hits
            .iter()
            .find(|h| h.key.starts_with("stagekitpage:") && h.label.contains("next"))
            .cloned()
        else {
            break;
        };
        s.down(next.r.center(), false);
        s.up(next.r.center());
        s.frame(s.size);
    }
    assert_eq!(seen.len(), KIT.len());
    s.action("stagekit:Builder");
    s.frame(s.size);
    assert!(!s.builder_object_selected());
    assert!(
        !s.canvas
            .hits
            .iter()
            .any(|h| h.key.starts_with("builder:add:"))
    );
    assert_eq!(json!(s.layout), dock);
    assert!(s.undo.is_empty());
}

#[test]
fn mobile_temple_resizes_rotates_and_replaces_the_companion() {
    use winit::event::TouchPhase::*;
    let mut s = Studio::new();
    s.load_temple(true).unwrap();
    let before = s.doc.project.clone();
    let dock = json!(s.layout);
    let portrait = p(360., 680.);
    s.frame(portrait);
    let press = |s: &mut Studio, key: &str| {
        let q = s
            .canvas
            .hits
            .iter()
            .find(|h| h.key == key)
            .unwrap_or_else(|| panic!("missing {key}"))
            .r
            .center();
        assert_eq!(s.canvas.find(q).unwrap().key, key);
        s.down(q, false);
        s.up(q);
        s.frame(s.size);
    };
    press(&mut s, "open:Builder");
    let q = s
        .canvas
        .hits
        .iter()
        .find(|h| h.key == "bar:0")
        .unwrap()
        .r
        .center();
    let old = s.stage.h;
    let mut t = crate::touch::Contacts::default();
    t.contact(&mut s, 1, Started, q, 0.);
    t.contact(&mut s, 1, Moved, q + p(0., 40.), 0.1);
    t.contact(&mut s, 1, Ended, q + p(0., 40.), 0.2);
    s.frame(portrait);
    assert!(s.stage.h > old + 25.);
    s.frame(p(760., 360.));
    let tiles = s.layout.phone_tiles(s.size);
    assert!(tiles.bars[0].1);
    assert!(!s.stage.intersects(tiles.panes[1].1));
    let panel = tiles.panes[1].0;
    s.action(&format!("placewidget:{panel}:4:Hierarchy"));
    s.frame(portrait);
    assert!(
        s.layout
            .phone_tiles(s.size)
            .panes
            .iter()
            .any(|&(id, _)| s.layout.kind(id) == Some("Hierarchy"))
    );
    assert!(!s.builder_object_selected());
    s.action("open:Stage");
    s.frame(portrait);
    let stage = s.layout.phone_id("Stage");
    press(&mut s, &format!("phonesplit:{stage}"));
    press(&mut s, &format!("menu:placewidget:{stage}:3:Builder"));
    assert_eq!(s.layout.phone_tiles(s.size).panes.len(), 2);
    assert!(s.builder_object_selected());
    assert_eq!(s.doc.project, before);
    assert_eq!(json!(s.layout), dock);
}

#[test]
fn two_stage_cameras_move_the_same_selected_spotlight() {
    let mut s = Studio::new();
    s.build_layout();
    s.layout.items.insert(5, "Stage".into());
    let size = p(1750., 980.);
    s.frame(size);
    s.action("builder:add:fixture");
    let id = s.doc.fixture.clone();
    let key = format!("builder:axis:0:light:{id}");
    let position = |s: &Studio| {
        s.doc
            .project
            .fixtures
            .iter()
            .find(|f| f.id == id)
            .unwrap()
            .position
    };
    let start = position(&s);
    s.camera_for(2);
    let original = s.camera;
    s.camera_for(5);
    s.camera.yaw += 0.4;
    let other = s.camera;
    for (pane, camera) in [(2, original), (5, other)] {
        s.frame(size);
        let before = position(&s);
        let tip = s
            .canvas
            .hits
            .iter()
            .find(|h| h.pane == pane && h.key == key)
            .unwrap_or_else(|| panic!("Missing {key} in pane {pane}"))
            .r
            .center();
        assert_eq!(s.canvas.find(tip).unwrap().key, key);
        s.down(tip, false);
        assert_eq!(s.selection_ui.camera, pane);
        assert!(s.camera == camera);
        let end = tip + p(85., 0.);
        s.motion(end);
        s.up(end);
        s.frame(size);
        assert_eq!(s.doc.fixture, id);
        let after = position(&s);
        assert_ne!(before[0], after[0]);
        assert_eq!(before[1..], after[1..]);
        assert!(!s.doc.project.output.enabled);
    }
    s.history_step(false);
    s.history_step(false);
    assert_eq!(position(&s), start);
}

#[test]
fn gizmo_stems_apply_the_active_axis_tool() {
    let mut s = Studio::new();
    s.build_layout();
    s.action("builder:add:box");
    let id = s.hierarchy.selected.clone().unwrap();
    let r = rect(0., 0., 900., 700.);
    for tool in ["m", "r", "s"] {
        s.action(&format!("builder:tool:{tool}"));
        let mut c = Canvas::default();
        c.hit(r, "orbit", "Stage");
        s.builder_overlay(&mut c, r);
        let key = format!("builder:axis:0:object:{id}");
        let tip = c.hits.iter().find(|h| h.key == key).unwrap().r.center();
        let start = s.doc.project.scene.world(&id).unwrap();
        let origin = project(s.camera.frame(r.size()).1, f3(start.position), r.size()).unwrap();
        let stem = origin.lerp(tip, 0.55);
        assert_eq!(c.find(stem).unwrap().key, key);
        let axis = (tip - origin).normalize();
        let end = stem
            + if tool == "r" {
                p(-axis.y, axis.x)
            } else {
                axis
            } * 70.;
        s.canvas = c;
        s.down(stem, false);
        s.motion(end);
        s.up(end);
        let result = s.doc.project.scene.world(&id).unwrap();
        assert_eq!(result.position != start.position, tool == "m");
        assert_eq!(result.rotation != start.rotation, tool == "r");
        assert_eq!(result.scale != start.scale, tool == "s");
    }
}

#[test]
fn overlapping_tap_selects_front_but_drag_moves_selected_piece() {
    let mut s = Studio::new();
    s.build_layout();
    s.action("builder:add:door");
    let front = s.hierarchy.selected.clone().unwrap();
    s.action("builder:add:box");
    let selected = s.hierarchy.selected.clone().unwrap();
    let r = rect(0., 0., 800., 500.);
    let q = r.center();
    s.canvas.hit(r, "orbit", "Stage");
    s.canvas
        .hit(r, format!("builder:drag:object:{selected}"), "Box");
    s.canvas
        .hit(r, format!("builder:drag:object:{front}"), "Door");
    let old = s.doc.project.scene.clone();
    s.down(q, false);
    let end = q + p(80., -20.);
    s.motion(end);
    s.up(end);
    assert_eq!(s.doc.project.scene.nodes[&front], old.nodes[&front]);
    assert_ne!(s.doc.project.scene.nodes[&selected], old.nodes[&selected]);
    s.down(q, false);
    s.up(q);
    assert_eq!(s.hierarchy.selected, Some(front));
}

#[test]
fn direct_drag_previews_then_commits_one_selected_transform() {
    let mut s = Studio::new();
    s.build_layout();
    s.action("builder:add:open-box");
    assert!(s.builder_is_box());
    let id = s.hierarchy.selected.clone().unwrap();
    let r = rect(0., 0., 800., 500.);
    let q = r.center();
    let end = q + p(90., -40.);
    s.canvas.hit(r, "orbit", "Stage");
    s.canvas.hit(r, format!("builder:drag:object:{id}"), "Box");
    let before = s.doc.project.clone();
    for tool in ["m", "r", "s"] {
        assert_eq!(s.builder_transform_tool(), tool);
        s.down(q, false);
        s.motion(end);
        let (_, pose) = s.dragged_mesh().unwrap();
        let old = before.scene.world(&id).unwrap();
        assert_ne!(pose.position, old.position);
        assert_eq!(pose.rotation, old.rotation);
        assert_eq!(pose.scale, old.scale);
        assert_eq!(s.doc.project, before);
        s.up(end);
        assert_eq!(s.doc.project.scene.world(&id).unwrap(), pose);
        s.action("undo");
        assert_eq!(s.doc.project, before);
        s.action(&format!("builder:pick:object:{id}"));
        s.action(&format!("builder:tool:{tool}"));
        s.builder_cycle(-38.);
    }
    assert_eq!(s.builder_transform_tool(), "m");
    s.action("builder:direct");
    s.down(q, false);
    s.motion(end);
    assert!(s.dragged_mesh().is_none());
    s.up(end);
    assert_eq!(s.doc.project, before);
}

#[test]
fn transform_buttons_share_tool_state_and_shortcut_hints_with_stage() {
    let mut s = Studio::new();
    s.build_layout();
    s.builder_action("add:box");
    assert!(s.builder_can_scale());
    for width in [225., 386.] {
        let mut canvas = Canvas::default();
        s.builder_panel(&mut canvas, rect(0., 0., width, 1200.), 0.);
        for (tool, key) in [("m", "W"), ("r", "E"), ("s", "R")] {
            let action = format!("builder:tool:{tool}");
            let button = canvas.hits.iter().find(|h| h.key == action).unwrap();
            assert!(button.label.ends_with(key));
            s.action(&action);
            assert_eq!(s.builder_transform_tool(), tool);
        }
    }
    s.builder_action("add:fixture");
    assert!(!s.builder_can_scale());
    assert_eq!(s.builder_transform_tool(), "m");
    s.builder_set_grid_visible(false);
    assert!(!s.builder_grid_visible());
    s.builder_action("grid");
    assert!(s.builder_grid_visible());
}

#[test]
fn object_delete_never_removes_a_fixture_or_stack() {
    let mut s = Studio::new();
    s.load_temple(true).unwrap();
    let mut before = s.doc.project.clone();
    s.action("builder:add:door");
    let key = s.hierarchy.selected.clone().unwrap();
    let placed = s.doc.project.clone();
    before.scene.next_id = placed.scene.next_id;
    s.key("delete", false);
    assert_eq!(s.doc.project, before);
    s.key("delete", false);
    assert_eq!(s.doc.project, before);
    s.action("undo");
    assert_eq!(s.doc.project, placed);
    s.key("backspace", false);
    assert_eq!(s.doc.project, before);
    s.action("fixturepick:l");
    s.action(&format!("builder:delete:object:{key}"));
    assert_eq!(s.doc.project, before);
}

#[test]
fn draft_module_can_be_repositioned_and_stale_hits_cannot_write_after_apply() {
    let mut s = Studio::new();
    s.build_layout();
    s.stagehand_action("scene").unwrap();
    let before = s.doc.project.clone();
    let count = s.undo.len();
    s.stagehand_submit("Place a column").unwrap();
    let draft = &s.stagehand_preview_doc().unwrap().project;
    let id = draft
        .scene
        .nodes
        .keys()
        .find(|id| !before.scene.nodes.contains_key(*id))
        .unwrap()
        .clone();
    let initial = draft.scene.nodes[&id].local;
    let r = rect(0., 0., 800., 500.);
    let mut c = Canvas::default();
    c.hit(r, "orbit", "Stage");
    s.builder_overlay(&mut c, r);
    let key = c
        .hits
        .iter()
        .find(|h| h.key.starts_with("builder:drag:draft:"))
        .unwrap()
        .key
        .clone();
    let start = r.center();
    let end = start + p(85., 30.);
    c.hit(r, key, "Column");
    s.canvas = c;
    s.down(start, false);
    s.motion(end);
    let (_, pose) = s.dragged_mesh().unwrap();
    assert_ne!(pose.position, initial.position);
    s.up(end);
    assert_eq!(s.doc.project, before);
    assert_eq!(
        s.stagehand_preview_doc().unwrap().project.scene.nodes[&id].local,
        pose
    );
    s.stagehand_action("apply").unwrap();
    assert_eq!(s.doc.project.scene.nodes[&id].local, pose);
    s.down(start, false);
    s.up(end);
    assert_eq!(s.doc.project.scene.nodes[&id].local, pose);
    assert_eq!(s.undo.len(), count + 1);
    s.stagehand_action("undo").unwrap();
    assert_eq!(s.doc.project.content, before.content);
    assert_eq!(s.doc.project.fixtures, before.fixtures);
    assert_eq!(s.doc.project.scene.nodes, before.scene.nodes);
}

#[test]
fn dropping_tiles_on_stage_uses_the_real_pointer_and_history_flow() {
    let mut s = Studio::new();
    s.build_layout();
    let stage = rect(320., 0., 860., 600.);
    let count = s.doc.project.fixtures.len();
    let before = s.doc.project.scene.nodes.len();
    for (index, kind) in ["door", "column", "fixture"].iter().enumerate() {
        let mut c = Canvas {
            pane: 1,
            ..Default::default()
        };
        s.builder_panel(&mut c, rect(0., 0., 300., 1200.), 0.);
        c.pane = 2;
        c.hit(stage, "orbit", "Stage");
        s.builder_overlay(&mut c, stage);
        let key = format!("builder:add:{kind}");
        let from = c.hits.iter().find(|h| h.key == key).unwrap().r.center();
        let to = stage.center() + p((index as f32 - 1.) * 90., 0.);
        s.canvas = c;
        s.down(from, false);
        s.motion(to);
        let mut preview = Canvas {
            pane: 2,
            ..Default::default()
        };
        s.builder_overlay(&mut preview, stage);
        assert!(
            preview.ops.iter().any(|o| matches!(o, Shape::Fade(..))),
            "missing {kind} ghost"
        );
        assert_eq!(s.doc.project.scene.nodes.len(), before + index);
        s.up(to);
        let target = s.scene_target().unwrap();
        let pos = target.pose(&s.doc.project, false).unwrap().position;
        for axis in [0, 2] {
            let cell = pos[axis] / 0.60;
            assert!((cell - cell.round()).abs() < 1e-5);
        }
        assert_eq!(
            s.doc.project.scene.nodes.len(),
            before + index + 1,
            "{kind}"
        );
    }
    assert_eq!(s.doc.project.fixtures.len(), count + 1);
    assert_eq!(s.doc.fixture, s.doc.project.fixtures[count].id);
    s.history_step(false);
    assert_eq!(s.doc.project.fixtures.len(), count);
    assert_eq!(s.doc.project.scene.nodes.len(), before + 2);
}

#[test]
fn build_grid_subdivides_and_stacks_without_altering_object_history() {
    let mut s = Studio::new();
    s.build_layout();
    let (step, _, visible) = s.builder_grid().unwrap();
    assert_eq!((step, visible), (0.60, true));
    s.builder_action("add:column");
    let bottom = s
        .scene_target()
        .unwrap()
        .pose(&s.doc.project, false)
        .unwrap()
        .position[1];
    let count = s.undo.len();
    s.builder_action("plane:top");
    s.builder_action("snap:15");
    s.builder_action("grid");
    let (step, y, visible) = s.builder_grid().unwrap();
    assert!((f64::from(y) - bottom - 2.4).abs() < 1e-5);
    assert_eq!((step, visible), (0.15, false));
    s.builder_action("plane:up");
    assert_eq!(s.undo.len(), count);
    s.builder_action("add:canopy");
    let top = s
        .scene_target()
        .unwrap()
        .pose(&s.doc.project, false)
        .unwrap()
        .position[1];
    assert!((top - bottom - 2.55).abs() < 1e-5);
    s.builder_action("plane:floor");
    assert_eq!(s.builder_read("level"), json!(0.));
}

#[test]
fn copying_a_door_also_copies_and_reparents_its_spotlight() {
    let mut doc = Doc::new(seed());
    let door = doc
        .project
        .scene
        .insert(SceneNode::new("Door", "door", Transform::default()));
    let light = add_spot(&mut doc, [2., 3., 4.]).unwrap();
    let node = doc.project.ensure_fixture_node(&light).unwrap();
    doc.project
        .scene
        .reparent(&node, Some(&door), true)
        .unwrap();
    set_angle(&mut doc, &Target::Light(light.clone()), 62.).unwrap();
    let copy =
        crate::hierarchy::branches::duplicate(&mut doc, &door, false, &Default::default()).unwrap();
    doc.validate().unwrap();
    let scene = &doc.project.scene;
    assert_eq!(scene.nodes[&node].parent.as_deref(), Some(door.as_str()));
    let spot = doc.project.fixtures.last().unwrap();
    assert_ne!(spot.id, light);
    assert_eq!(spot.output, crate::map_add::NO_OUTPUT);
    assert_eq!(spot.position, [3.2, 3., 4.]);
    assert_eq!(angle(&doc.project, &spot.id), 62.);
    assert!(doc.project.content[&spot.id][0].is_some());
    let child = scene.fixture_node(&spot.id).unwrap();
    assert_eq!(scene.nodes[child].parent.as_deref(), Some(copy.as_str()));
}

#[test]
fn fixtures_created_in_builder_use_live_stacks_without_claiming_addresses() {
    let mut doc = Doc::new(seed());
    let before = doc.project.fixtures.len();
    let id = add_spot(&mut doc, [1., 2.5, -3.]).unwrap();
    doc.validate().unwrap();
    assert_eq!(doc.project.fixtures.len(), before + 1);
    let light = &doc.project.fixtures[before];
    assert_eq!(light.output, crate::map_add::NO_OUTPUT);
    assert_eq!(light.position, [1., 2.5, -3.]);
    assert_eq!(light.id, id);
    assert!(doc.project.content[&id][0].is_some());
    assert!(!doc.project.output.enabled);
    assert_eq!(angle(&doc.project, &id), 35.);
    let target = Target::Light(id.clone());
    set_angle(&mut doc, &target, 47.).unwrap();
    assert_eq!(angle(&doc.project, &id), 47.);
    assert!(set_angle(&mut doc, &target, 180.).is_err());
}

#[test]
fn placing_and_editing_a_module_keeps_one_undo_boundary() {
    let mut studio = Studio::new();
    let before = studio.doc.project.scene.nodes.len();
    studio.builder_action("add:door");
    let id = studio.hierarchy.selected.clone().unwrap();
    assert_eq!(studio.doc.project.scene.nodes.len(), before + 1);
    let start = studio.doc.project.scene.world(&id).unwrap();
    studio.builder_write("r:1", json!(90.)).unwrap();
    studio.builder_write("s:0", json!(2.)).unwrap();
    let changed = studio.doc.project.scene.world(&id).unwrap();
    assert!((changed.rotation[1] - 0.25).abs() < 1e-6);
    assert_eq!(changed.scale[0], 2.);
    studio.history_step(false);
    assert_eq!(
        studio.doc.project.scene.world(&id).unwrap().scale,
        start.scale
    );
    studio.history_step(false);
    studio.history_step(false);
    assert_eq!(studio.doc.project.scene.nodes.len(), before);
    studio.history_step(true);
    assert!(studio.doc.project.scene.nodes.contains_key(&id));
}

#[test]
fn placement_uses_the_displayed_stage_not_the_panel_origin() {
    let r = rect(150., 70., 730., 380.);
    for ortho in [true, false] {
        let cam = Camera {
            ortho,
            pan: p(0.6, 0.25),
            ..Default::default()
        };
        let point = v(-0.8, 0.3, 0.6);
        let screen = project(cam.frame(r.size()).1, point, r.size()).unwrap() + r.at();
        assert!(
            stage::ground(cam, r, screen, point.y)
                .unwrap()
                .distance(point)
                < 0.001
        );
    }
}
