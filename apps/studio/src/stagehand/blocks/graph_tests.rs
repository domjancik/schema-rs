use super::*;

#[test]
fn temple_trigger_recipe_uses_one_real_envelope_per_target() {
    let mut s = Studio::new();
    s.load_temple(true).unwrap();
    let before = s.doc.project.clone();
    let prompt = "add animation from black using trigger with hold and attack decay";
    let data = provider::context(&s.doc, prompt, &Scope::from_studio(&s), &[], false);
    assert!(data.to_string().len() + 64 < 1_800_000);
    let context = &data["context"];
    assert!(context.to_string().len() + data["blockCatalog"].to_string().len() + 8192 < 155_000);
    for f in context["fixtures"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["virtual"] == false)
    {
        let id = f["id"].as_str().unwrap();
        let layer = &f["layers"][0];
        assert_eq!(
            layer["rootId"],
            before.content[id][0].as_ref().unwrap().root.id
        );
        assert_eq!(layer["graph"], true);
    }
    for count in [9, 1] {
        if count == 1 {
            s.stagehand_action("selected").unwrap();
        }
        s.stagehand_submit(prompt).unwrap();
        assert_eq!(s.doc.project, before);
        s.stagehand_action("apply").unwrap();
        let mut changed = 0;
        for (id, layers) in &s.doc.project.content {
            if layers == &before.content[id] {
                continue;
            }
            changed += 1;
            if count == 1 {
                assert_eq!(id, &s.doc.fixture);
            }
            let root = &layers[0].as_ref().unwrap().root;
            assert_eq!(
                root.children[0],
                before.content[id][0].as_ref().unwrap().root
            );
            assert_eq!(layers[1..], before.content[id][1..]);
            let env = &root.drivers["Value"];
            assert_eq!(env.behavior, "Modify.Value.AttackDecay");
            assert_eq!(env.children[0].behavior, "Modify.Value.Hold");
            assert_eq!(env.children[0].children[0].behavior, "Create.Value.Trigger");
        }
        assert_eq!(changed, count);
        s.action("undo");
        assert_eq!(s.doc.project, before);
    }
}

fn envelope() -> Value {
    json!({"behavior":"Modify.Color.Dim","drivers":{"Value":{
        "behavior":"Modify.Value.AttackDecay","inputs":[{
        "behavior":"Modify.Value.Hold","inputs":[{"behavior":"Create.Value.Trigger","properties":{"Interval":2.0}}]}]}}})
}

#[test]
fn trigger_wrap_preserves_original_and_is_one_undo() {
    let mut s = Studio::new();
    let before = s.doc.project.clone();
    let id = s.doc.fixture.clone();
    s.doc.switch(id.clone(), 0);
    let n = s.doc.root().unwrap().clone();
    let action = json!({"op":"block","ids":[id],"layer":1,"node":n.id,"behavior":n.behavior,"action":"wrapTree","tree":envelope()});
    let cat = catalog();
    assert!(cat.get("Create.Value.Trigger").is_some());
    assert!(cat.get("Script.Value").is_none());
    s.stagehand_finish(
        "Trigger".into(),
        Scope::from_studio(&s),
        Plan {
            actions: vec![action],
            reply: "Envelope".into(),
        },
    )
    .unwrap();
    assert_eq!(s.doc.project, before);
    s.stagehand_action("apply").unwrap();
    let root = s.doc.root().unwrap();
    assert_eq!(root.children[0], n);
    assert_eq!(
        root.drivers["Value"].children[0].children[0].behavior,
        "Create.Value.Trigger"
    );
    s.action("undo");
    assert_eq!(s.doc.project, before);
}

#[test]
fn edit_subtree_and_transfer_across_layers() {
    let mut d = Studio::new().doc;
    let f = d.fixture.clone();
    let target = std::slice::from_ref(&f);
    d.switch(f.clone(), 1);
    d.set_root(None).unwrap();
    let create = json!({"layer":2,"action":"createTree","tree":{"behavior":"Combine.Add","inputs":[{"behavior":"Create.Color"},{"behavior":"Create.Color"}]}});
    apply(&mut d, &create, target).unwrap();
    assert!(apply(&mut d, &create, target).is_err());
    let n = d.layers()[1].as_ref().unwrap().root.clone();
    apply(&mut d,&json!({"layer":2,"node":n.id,"behavior":"Combine.Add","action":"replaceBehavior","tree":{"behavior":"Combine.Multiply"}}),target).unwrap();
    assert_eq!(d.layers()[1].as_ref().unwrap().root.children, n.children);
    d.switch(f.clone(), 2);
    d.set_root(None).unwrap();
    let mut a = json!({"layer":2,"node":n.children[0].id,"behavior":"Create.Color","action":"copyTo","toLayer":3});
    apply(&mut d, &a, target).unwrap();
    assert_eq!(d.layers()[1].as_ref().unwrap().root.children.len(), 2);
    d.set_root(None).unwrap();
    a["action"] = json!("moveTo");
    apply(&mut d, &a, target).unwrap();
    assert_eq!(d.layers()[1].as_ref().unwrap().root.children.len(), 1);
    assert_eq!(d.root().unwrap().behavior, "Create.Color");
}

#[test]
fn driver_replacement_requires_exact_pin_and_restores_constant() {
    let mut d = Studio::new().doc;
    let f = d.fixture.clone();
    d.switch(f.clone(), 0);
    let target = std::slice::from_ref(&f);
    let n = d.root().unwrap().clone();
    let mut a = json!({"layer":1,"node":n.id,"behavior":n.behavior,"action":"connect","property":"Value","tree":{"behavior":"Create.Value.Trigger"}});
    assert!(apply(&mut d.clone(), &a, target).is_err());
    a["driver"] = json!(n.drivers["Value"].id);
    a["driverBehavior"] = json!(n.drivers["Value"].behavior);
    apply(&mut d, &a, target).unwrap();
    let root = d.root().unwrap();
    assert_eq!(root.drivers["Value"].behavior, "Create.Value.Trigger");
    a["driver"] = json!(root.drivers["Value"].id);
    a["driverBehavior"] = json!("Create.Value.Trigger");
    a["action"] = json!("disconnect");
    a["value"] = json!(0.2);
    a.as_object_mut().unwrap().remove("tree");
    apply(&mut d, &a, target).unwrap();
    assert!(!d.root().unwrap().drivers.contains_key("Value"));
    assert_eq!(d.root().unwrap().properties["Value"], 0.2);
}
