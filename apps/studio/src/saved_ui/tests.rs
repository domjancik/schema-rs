use super::*;

#[test]
fn editing_a_driver_inside_a_reference_updates_five_instances_in_one_step() {
    let mut s = start();
    s.group = (1..=5).map(|i| format!("fixture-{i}")).collect();
    s.action("reuse");
    pick(&mut s, "consolidate");
    name_field(&mut s, "Five spots");
    s.group.clear();
    let root = &s.doc.stack().unwrap().root;
    let dest = root.drivers["Value"].children[0].children[0].id;
    s.doc.navigate(dest);
    assert!(!s.doc.route.is_empty());
    s.action(&s.stack_reference_key("definition"));
    let before = s.doc.project.content.clone();
    let undo = s.undo.len();
    s.edit("Change period", |d| {
        d.selected()
            .unwrap()
            .properties
            .insert("Period".into(), json!(7.0));
        Ok(())
    })
    .unwrap();
    assert_eq!(s.undo.len(), undo + 1);
    for i in 1..=5 {
        assert_eq!(period(&s, i), json!(7.0));
    }
    assert_eq!(s.doc.project.content["fixture-6"], before["fixture-6"]);
    s.action("undo");
    assert_eq!(s.doc.project.content, before);
}

#[test]
fn reference_mode_works_from_a_driver_and_rechecks_the_selected_owner() {
    let mut s = start();
    s.group = (1..=5).map(|i| format!("fixture-{i}")).collect();
    s.action("reuse");
    pick(&mut s, "consolidate");
    name_field(&mut s, "Five spots");
    let root = &s.doc.stack().unwrap().root;
    let dest = root.drivers["Value"].children[0].children[0].id;
    let reference = s.doc.stack_reference(dest).unwrap();
    assert_eq!(reference.root, root.id);
    assert_eq!(reference.count, 5);
    assert_eq!(reference.name, "Five spots");
    let id = reference.id.to_owned();
    s.doc.navigate(dest);
    let mut c = Canvas::default();
    s.inspector_panel(&mut c, 0, rect(0., 0., 250., 600.), "Inspector", 0.);
    let key = |k: &str| {
        c.hits
            .iter()
            .find(|h| h.key.starts_with(k))
            .unwrap()
            .key
            .clone()
    };
    let toggle = key("reuse:definition:");
    let open = key("reuse:reference:");
    let undo = s.undo.len();
    s.action(&toggle);
    assert_eq!(
        s.definition_edit.as_deref(),
        Some(id.as_str()),
        "{}",
        s.info
    );
    s.action(&toggle);
    assert_eq!(s.definition_edit, None);
    assert_eq!(s.undo.len(), undo);
    s.action(&open);
    pick(&mut s, "unique");
    pick(&mut s, "confirm");
    assert!(s.doc.stack_reference(dest).is_none());
    s.doc.switch("fixture-2".into(), 0);
    s.action(&toggle);
    assert_eq!(s.definition_edit, None);
    assert_eq!(
        s.doc
            .stack_reference(s.doc.stack().unwrap().root.id)
            .unwrap()
            .count,
        4
    );
}

fn choose(s: &mut Studio, prefix: &str, label: &str) {
    for _ in 0..64 {
        let m = s
            .popup
            .as_ref()
            .unwrap_or_else(|| panic!("Missing {prefix} · {}", s.info));
        if let Some((key, _)) = m
            .rows
            .iter()
            .find(|(k, t)| k.starts_with(&format!("reuse:{prefix}:")) && t.contains(label))
        {
            let key = key.clone();
            s.popup = None;
            s.action(&key);
            return;
        }
        pick(s, "next");
    }
    panic!("Missing {prefix} {label}");
}

fn period(s: &Studio, i: usize) -> Value {
    let root = &s.doc.project.content[&format!("fixture-{i}")][0]
        .as_ref()
        .unwrap()
        .root;
    root.drivers["Value"].children[0].children[0].properties["Period"].clone()
}

fn name_field(s: &mut Studio, name: &str) {
    assert!(s.field.is_some(), "{}", s.info);
    s.commit_text(name);
    s.key("enter", false);
    assert!(s.field.is_none(), "{}", s.info);
}

#[test]
fn twenty_lights_overrides_publish_reset_and_one_undo() {
    let mut s = start();
    for i in 9..=21 {
        let mut f = s.doc.project.fixtures[0].clone();
        f.id = format!("fixture-{i}");
        f.address = (i * 3) as _;
        s.doc
            .project
            .content
            .insert(f.id.clone(), s.doc.project.content["fixture-1"].clone());
        s.doc.project.fixtures.push(f);
    }
    s.action("reuse");
    pick(&mut s, "save-layer");
    name_field(&mut s, "Wash pulse");
    s.group = (2..=21).map(|i| format!("fixture-{i}")).collect();
    s.action("reuse");
    pick(&mut s, "item");
    pick(&mut s, "link");
    choose(&mut s, "target", "20 selected");
    let before = s.undo.len();
    pick(&mut s, "confirm");
    assert_eq!(s.undo.len(), before + 1, "{}", s.info);
    assert_eq!(items(&s.doc.saved_catalog()["items"][0], "uses").len(), 20);
    s.group.clear();
    s.doc.switch("fixture-2".into(), 0);
    s.action("reuse");
    pick(&mut s, "local");
    choose(&mut s, "field", "Period");
    pick(&mut s, "override");
    name_field(&mut s, "3.0");
    assert_eq!(period(&s, 2), json!(3.0));
    s.doc.switch("fixture-1".into(), 0);
    s.edit("Change source", |d| {
        d.root_mut()
            .unwrap()
            .drivers
            .get_mut("Value")
            .unwrap()
            .children[0]
            .children[0]
            .properties
            .insert("Period".into(), json!(7.0));
        Ok(())
    })
    .unwrap();
    let before = s.doc.project.content.clone();
    s.action("reuse");
    pick(&mut s, "item");
    pick(&mut s, "update");
    choose(&mut s, "target", "Layer");
    pick(&mut s, "impact");
    assert_eq!(
        s.reuse
            .entries
            .iter()
            .filter(|e| e.op == "review-owner")
            .count(),
        20
    );
    assert_eq!(s.doc.project.content, before);
    pick(&mut s, "review");
    pick(&mut s, "confirm");
    assert_eq!(period(&s, 2), json!(3.0));
    for i in 3..=21 {
        assert_eq!(period(&s, i), json!(7.0), "{}", s.info);
    }
    s.action("undo");
    assert_eq!(s.doc.project.content, before);
    s.action("redo");
    s.doc.switch("fixture-2".into(), 0);
    s.action("reuse");
    pick(&mut s, "local");
    choose(&mut s, "field", "Period");
    pick(&mut s, "reset");
    assert_eq!(period(&s, 2), json!(7.0), "{}", s.info);
    s.action("reuse");
    pick(&mut s, "local");
    pick(&mut s, "unique");
    pick(&mut s, "confirm");
    assert_eq!(items(&s.doc.saved_catalog()["items"][0], "uses").len(), 19);
    s.doc.switch("fixture-1".into(), 0);
    s.edit("Change source again", |d| {
        d.root_mut()
            .unwrap()
            .drivers
            .get_mut("Value")
            .unwrap()
            .children[0]
            .children[0]
            .properties
            .insert("Period".into(), json!(11.0));
        Ok(())
    })
    .unwrap();
    s.action("reuse");
    pick(&mut s, "item");
    pick(&mut s, "update");
    choose(&mut s, "target", "Layer");
    pick(&mut s, "confirm");
    assert_eq!(period(&s, 2), json!(7.0));
    assert_eq!(period(&s, 3), json!(11.0));
}

#[test]
fn capture_driver_branch_copy_and_undo_without_changing_source() {
    let mut s = start();
    let n = s.doc.stack().unwrap().root.drivers["Value"].children[0].children[0].id;
    s.doc.navigate(n);
    assert!(!s.doc.route.is_empty());
    let original = period(&s, 1);
    s.action("reuse");
    pick(&mut s, "save-branch");
    name_field(&mut s, "Pulse driver");
    s.doc.switch("fixture-2".into(), 0);
    let dest = s.doc.stack().unwrap().root.drivers["Value"].children[0].children[0].id;
    s.doc.navigate(dest);
    s.edit("Set separate period", |d| {
        d.selected()
            .unwrap()
            .properties
            .insert("Period".into(), json!(24.0));
        Ok(())
    })
    .unwrap();
    s.action("reuse");
    pick(&mut s, "item");
    pick(&mut s, "copy");
    choose(&mut s, "target", "Branch");
    pick(&mut s, "confirm");
    assert_eq!(period(&s, 2), original, "{}", s.info);
    assert!(items(&s.doc.saved_catalog()["items"][0], "uses").is_empty());
    s.action("undo");
    assert_eq!(period(&s, 2), json!(24.0));
    assert_eq!(period(&s, 1), original);
}

#[test]
fn consolidate_and_undo_preserve_the_original_layers() {
    let mut s = start();
    s.group
        .extend(["fixture-1".to_owned(), "fixture-2".to_owned()]);
    let before = s.doc.project.content.clone();
    s.action("reuse");
    pick(&mut s, "consolidate");
    name_field(&mut s, "Both sides");
    assert_eq!(s.doc.project.content, before);
    assert_eq!(items(&s.doc.saved_catalog()["items"][0], "uses").len(), 2);
    s.action("undo");
    assert!(items(&s.doc.saved_catalog(), "items").is_empty());
    assert_eq!(s.doc.project.content, before);
}

fn pick(s: &mut Studio, prefix: &str) {
    let m = s.popup.take().expect("open saved stack browser");
    let key = m
        .rows
        .iter()
        .find(|(k, _)| k.starts_with(&format!("reuse:{prefix}:")))
        .unwrap_or_else(|| panic!("No {prefix} in {:?}", m.rows))
        .0
        .clone();
    s.action(&key);
}

fn start() -> Studio {
    let mut s = Studio::new();
    s.size = p(390., 844.);
    s.doc = Doc::new(Project::demo());
    s.doc.switch("fixture-1".into(), 0);
    assert!(s.doc.stack().is_some());
    s
}

#[test]
fn named_save_is_reversible_and_does_not_change_the_layer() {
    let mut s = start();
    let original = s.doc.stack().unwrap().clone();
    s.action("reuse");
    pick(&mut s, "save-layer");
    s.commit_text("Soft pulse");
    s.key("enter", false);
    assert_eq!(
        s.doc.saved_catalog()["items"][0]["name"],
        "Soft pulse",
        "{}",
        s.info
    );
    assert_eq!(*s.doc.stack().unwrap(), original);
    s.action("undo");
    assert!(items(&s.doc.saved_catalog(), "items").is_empty());
    s.action("redo");
    assert_eq!(s.doc.saved_catalog()["items"][0]["name"], "Soft pulse");
}

#[test]
fn saving_never_retargets_the_open_text_editor() {
    let mut s = start();
    s.action("reuse");
    pick(&mut s, "save-layer");
    s.doc.switch("fixture-2".into(), 0);
    s.commit_text("Wrong fixture");
    s.key("enter", false);
    assert!(items(&s.doc.saved_catalog(), "items").is_empty());
    assert!(s.undo.is_empty());
}

#[test]
fn twenty_selected_targets_are_unique_in_project_order() {
    let mut s = start();
    let mut f = s.doc.project.fixtures[0].clone();
    s.doc.project.fixtures.clear();
    for i in 1..=20 {
        f.id = format!("fixture-{i}");
        s.group.insert(f.id.clone());
        s.doc.project.fixtures.push(f.clone());
    }
    let targets = s.reuse_targets("selection").unwrap();
    assert_eq!(targets.len(), 20);
    assert_eq!(targets[1], json!({"fixture":"fixture-2","layer":0}));
    assert_eq!(targets[19]["fixture"], "fixture-20");
    assert!(targets.iter().all(|v| v.get("node").is_none()));
    assert_eq!(
        s.reuse_targets("branch").unwrap()[0]["node"],
        s.doc.selection
    );
}

#[test]
fn compact_saved_menu_has_full_hit_targets_and_keyboard_access() {
    let mut s = start();
    for size in [p(360., 640.), p(740., 360.), p(1280., 720.)] {
        s.size = size;
        s.action("reuse");
        let mut c = Canvas::default();
        let m = s.popup.as_ref().unwrap();
        s.paint_reuse(&mut c, m);
        let hits = c
            .hits
            .iter()
            .filter(|h| h.key.starts_with("menu:reuse:"))
            .collect::<Vec<_>>();
        assert_eq!(hits.len(), m.rows.len());
        assert!(hits.iter().all(|h| h.r.y >= 0.
            && h.r.end().y <= size.y
            && h.r.end().x <= size.x
            && (!phone::compact(size) || h.r.h >= 44.)));
        s.key("tab", false);
        assert!(s.focus.starts_with("menu:reuse:"));
        s.key("escape", false);
        assert!(s.popup.is_none());
        assert!(s.undo.is_empty());
    }
}
