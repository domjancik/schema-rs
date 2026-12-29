use super::*;

fn propose(s: &mut Studio, mut action: Value) -> Result<(), String> {
    let f = s.doc.fixture.clone();
    let n = &s.doc.project.content[&f][0].as_ref().unwrap().root;
    action["op"] = json!("block");
    action["layer"] = json!(1);
    action["node"] = json!(n.id);
    action["behavior"] = json!(n.behavior);
    action["ids"] = json!([f]);
    action["property"] = json!("Value");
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
