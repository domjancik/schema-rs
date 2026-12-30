use super::*;

fn propose(s: &mut Studio, mut action: Value) -> Result<(), String> {
    let f = s.doc.fixture.clone();
    let n = &s.doc.project.content[&f][0].as_ref().unwrap().root;
    action["op"] = json!("block");
    action["layer"] = json!(1);
    action["node"] = json!(n.id);
    action["behavior"] = json!(n.behavior);
    action["ids"] = json!([f]);
    if action["action"] != "insertColor" {
        action["property"] = json!("Value");
    }
    s.stagehand_finish(
        "Adjust the dimmer".into(),
        Scope::from_studio(s),
        Plan {
            actions: vec![action],
            reply: "Edit the driver".into(),
        },
    )
}

#[test]
fn replacing_a_driver_preserves_its_mapping_in_preview_apply_and_undo() {
    let mut s = Studio::new();
    let before = s.doc.project.clone();
    let original = &before.content[&s.doc.fixture][0].as_ref().unwrap().root;
    let old = &original.drivers["Value"];
    let mut expected = original.clone();
    let mut edit = json!({"action":"connect","driver":old.id,"driverBehavior":old.behavior,
        "tree":{"behavior":"Create.Value.Trigger"}});
    propose(&mut s, edit.clone()).unwrap();
    let draft = s.stagehand_preview_doc().unwrap();
    let root = &draft.stack().unwrap().root;
    assert_eq!(expected.driver_ranges["Value"], [0.04, 0.91]);
    assert_eq!(root.drivers["Value"].behavior, "Create.Value.Trigger");
    assert_ne!(root.drivers["Value"].id, old.id);
    expected
        .drivers
        .insert("Value".into(), root.drivers["Value"].clone());
    assert_eq!(root, &expected);
    assert_eq!(s.doc.project, before);
    s.stagehand_action("apply").unwrap();
    assert_eq!(s.doc.stack().unwrap().root, expected);
    edit["tree"]["behavior"] = json!("Create.Value");
    assert!(propose(&mut s, edit).is_err());
    assert_eq!(s.doc.stack().unwrap().root, expected);
    s.action("undo");
    assert_eq!(s.doc.project, before);
}

#[test]
fn inspect_and_insert_color_with_one_undo() {
    let mut s = Studio::new();
    let id = s.doc.fixture.clone();
    s.doc.switch(id.clone(), 0);
    let stack=scenic::parse("name: Mix\nstack:\n  Combine.Add:\n    in:\n      - Create.Color: {Color: '#aa3300'}\n      - Create.Color: {Color: '#dd2200'}").unwrap();
    s.doc.selection = stack.root.id;
    s.doc.project.content.get_mut(&id).unwrap()[0] = Some(stack);
    let before = s.doc.project.clone();
    let mut scope = Scope::from_studio(&s);
    let data = provider::context(&s.doc, "inspect", &scope, &[], false);
    assert_eq!(
        data["editorCommands"]["keyinsert"],
        "Add input to selected Block"
    );
    let nodes = &data["trees"][0]["nodes"];
    assert_eq!(nodes[0]["edits"]["insertColor"]["maxIndex"], 2);
    assert!(nodes[0]["edits"]["remove"].is_null());
    assert!(nodes[1]["edits"]["insertColor"].is_null());
    scope.lighting = false;
    let locked = provider::context(&s.doc, "inspect", &scope, &[], false);
    assert_eq!(locked["editorCommands"], json!({}));
    assert!(locked["trees"][0]["nodes"][0]["edits"].is_null());
    for (index, value) in [(3, "#001122"), (1, "invalid"), (1, "#001122")] {
        let result = propose(
            &mut s,
            json!({"action":"insertColor","value":value,"index":index}),
        );
        if index == 1 && value == "#001122" {
            result.unwrap()
        } else {
            assert!(result.is_err())
        }
        assert_eq!(s.doc.project, before);
    }
    s.stagehand_action("apply").unwrap();
    let children = &s.doc.root().unwrap().children;
    assert_eq!(children.len(), 3);
    assert_eq!(children[1].properties["Color"], "#001122");
    assert_eq!(children[2].id, nodes[2]["id"].as_u64().unwrap());
    s.action("undo");
    assert_eq!(s.doc.project, before);
}

#[test]
fn selected_inspection_and_driver_refinement_follow_studio_history() {
    let mut s = Studio::new();
    s.set_extension_enabled("schema.builder", false).unwrap();
    s.stagehand_action("selected").unwrap();
    let original = s.doc.project.clone();
    let id = s.doc.fixture.clone();
    let root = &original.content[&id][0].as_ref().unwrap().root;
    let driver = &root.drivers["Value"];
    let data = provider::context(&s.doc, "inspect", &Scope::from_studio(&s), &[], false);
    let trees = data["trees"].as_array().unwrap();
    assert!(trees.iter().all(|t| t["id"] == id));
    assert!(
        data["context"]["fixtures"]
            .as_array()
            .unwrap()
            .iter()
            .all(|f| f["id"] == id || f["layers"] == json!([]))
    );
    let owner = &trees[0]["nodes"][0];
    assert_eq!(
        owner["edits"]["rangeOrDetach"]["Value"]["driver"],
        driver.id
    );
    assert!(owner["edits"]["animate"]["Value"].is_null());
    assert!(
        trees[0]["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|n| n["id"] == driver.id)
            .unwrap()["edits"]["wrap"]
            .is_null()
    );
    assert_eq!(owner["ranges"]["Value"], json!([0.04, 0.91]));
    assert!(
        owner["numericTargets"]
            .as_array()
            .unwrap()
            .contains(&json!("Value"))
    );
    let animate = json!({"action":"animate","period":4,"wave":"sine","range":[0.25,0.85]});
    assert!(propose(&mut s, animate.clone()).is_err());
    let mut edit = json!({"action":"range","range":[0.2,0.7],"driver":driver.id,"driverBehavior":driver.behavior});
    propose(&mut s, edit.clone()).unwrap();
    let draft = s.stagehand_preview_doc().unwrap();
    // Afterglow starts inside the dimmer driver. A range edit must leave
    // that navigation intact. Inspect the full layer for the owner.
    assert_eq!(draft.route, s.doc.route);
    let parent = &draft.stack().unwrap().root;
    assert_eq!(parent.drivers["Value"], *driver);
    assert_eq!(parent.driver_ranges["Value"], [0.2, 0.7]);
    edit["action"] = json!("detach");
    edit["driver"] = json!(9999);
    assert!(propose(&mut s, edit.clone()).is_err());
    edit["driver"] = json!(driver.id);
    propose(&mut s, edit).unwrap();
    let detached = s.stagehand_preview_doc().unwrap().root().unwrap();
    assert!(!detached.drivers.contains_key("Value"));
    assert!(!detached.driver_ranges.contains_key("Value"));
    assert_eq!(detached.properties, root.properties);
    propose(&mut s, animate).unwrap();
    assert_eq!(s.doc.project, original);
    s.stagehand_action("apply").unwrap();
    let changed = s.doc.root().unwrap();
    assert_eq!(changed.driver_ranges["Value"], [0.25, 0.85]);
    assert_eq!(changed.drivers["Value"].behavior, "Create.Value.LFO");
    assert_eq!(changed.drivers["Value"].properties["Period"], json!(4.0));
    assert_eq!(changed.children, root.children);
    s.action("undo");
    assert_eq!(s.doc.project, original);
    s.doc.switch(id, 0);
    s.doc.selection = root.id;
    s.stagehand_submit("Selected block detach Value driver")
        .unwrap();
    s.stagehand_submit("Selected block animate Value 20% to 80% over 4s")
        .unwrap();
    s.stagehand_submit("Selected block range Value 25% to 75%")
        .unwrap();
    assert_eq!(
        s.stagehand_preview_doc()
            .unwrap()
            .root()
            .unwrap()
            .driver_ranges["Value"],
        [0.25, 0.75]
    );
    assert!(
        s.stagehand_submit("Selected block range Value 25% to blue")
            .is_err()
    );
    s.stagehand_action("cancel").unwrap();
    assert_eq!(s.doc.project, original);
}
