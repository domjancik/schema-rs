use schema_rs::{
    engine::Command,
    model::{Authoring, Palette, Project},
    performance::Control,
    runtime::EngineSession,
    scenic,
};
use serde_json::{json, Value};
fn palette() -> Palette {
    serde_json::from_value(json!({"version":1,"groups":[
        {"name":"Color","blocks":["Create.Color.Color","Plugin.missing.Ripple"]},
        {"name":"Basics","blocks":["Create.Color","Create.Value.Constant"]}
    ]}))
    .unwrap()
}
fn project() -> Project {
    let mut p = Project::demo();
    p.output.enabled = false;
    let blue = scenic::parse("name: Blue\nstack:\n  Create.Color: {Color: '#0000ff'}").unwrap();
    p.authoring=Some(serde_json::from_value(json!({"version":1,"extraData":{"preserve":true},"led":{"custom":1},"show":{"cues":[{"name":"Blue","items":{"fixture-1":blue},"fade":2.0}]}})).unwrap());
    p
}
#[test]
fn palette_is_ordered_portable_and_does_not_stop_the_show() {
    let p = project();
    let mut host = EngineSession::new(p.clone()).unwrap();
    host.performance(Some(Control::Go {
        expected_revision: 0,
    }))
    .unwrap();
    host.advance(0.1).unwrap();
    let mut authoring = p.authoring.clone().unwrap();
    authoring.palette = Some(palette());
    let edit = Command::SetAuthoring {
        authoring: Some(authoring.clone()),
    };
    assert_eq!(host.command(edit.clone(), Some(0)).unwrap(), 1);
    assert_eq!(host.command(edit.clone(), Some(1)).unwrap(), 1);
    assert!(host.command(edit, Some(0)).is_err());
    let bundle = host.bundle();
    let mut restored = EngineSession::new(Project::demo()).unwrap();
    restored
        .import_bundle(
            serde_json::from_value(serde_json::to_value(bundle).unwrap()).unwrap(),
            Some(0),
        )
        .unwrap();
    assert_eq!(
        restored.publication().project.authoring,
        Some(authoring.clone())
    );
    let mut progress = 0.;
    for (i, cmd) in [None, Some(Command::Undo), Some(Command::Redo)]
        .into_iter()
        .enumerate()
    {
        if let Some(cmd) = cmd {
            host.command(cmd, Some(i as u64)).unwrap();
        }
        let frame = host.advance(0.1).unwrap();
        assert_eq!(
            frame.project.authoring,
            if i == 1 {
                p.authoring.clone()
            } else {
                Some(authoring.clone())
            }
        );
        let status = host.performance(None).unwrap();
        assert_eq!(status["show"]["current"], 0);
        let now = status["show"]["progress"].as_f64().unwrap();
        assert!(now > progress);
        progress = now;
    }
    let saved = EngineSession::decode_session(&host.encode_session().unwrap()).unwrap();
    let loaded = saved.publication().project.authoring.unwrap();
    assert_eq!(loaded, authoring);
    let groups = loaded.palette.unwrap().groups;
    assert_eq!(groups[0].blocks, ["Create.Color", "Plugin.missing.Ripple"]);
    assert_eq!(groups[1].blocks, ["Create.Color", "Create.Value"]);
}
#[test]
fn invalid_palettes_are_atomic() {
    let p = project();
    let mut host = EngineSession::new(p.clone()).unwrap();
    for value in [
        json!({"version":2,"groups":[]}),
        json!({"version":1,"groups":[{"name":" ","blocks":[]}]}),
        json!({"version":1,"groups":[{"name":"A","blocks":[]},{"name":"a","blocks":[]}]}),
        json!({"version":1,"groups":[{"name":"A","blocks":["Create.Color.Color","Create.Color"]}]}),
        json!({"version":1,"groups":[{"name":"A","blocks":["bad key"]}]}),
    ] {
        let a: Authoring = serde_json::from_value(json!({"version":1,"palette":value})).unwrap();
        assert!(host
            .command(Command::SetAuthoring { authoring: Some(a) }, Some(0))
            .is_err());
        assert_eq!(host.publication().project, p);
    }
    assert!(host.command(Command::Undo, Some(0)).is_err());
}
#[test]
fn inventory_is_scoped_and_read_only() {
    let mut p = project();
    p.content.clear();
    let mut stack=scenic::parse("name: Mix\nstack:\n  Modify.Color.Dim:\n    Value:\n      Modify.Value.Clamp:\n        in:\n          - Create.Value: {Value: 0.2}\n    in:\n      - Create.Color: {Color: '#ff0000'}").unwrap();
    stack.root.bypassed = true;
    let mut off = stack.clone();
    off.enabled = false;
    p.director[0] = Some(stack.clone());
    for fixture in &p.fixtures {
        p.content.insert(fixture.id.clone(), vec![None; 3]);
    }
    p.content.get_mut("fixture-1").unwrap()[0] = Some(stack.clone());
    p.content.get_mut("fixture-1").unwrap()[1] = Some(off.clone());
    let a = p.authoring.as_mut().unwrap();
    a.palette = Some(palette());
    a.show.as_mut().unwrap()["cues"][0]["items"]["fixture-2"] = json!({"layers":[null,stack]});
    let mut host = EngineSession::new(p.clone()).unwrap();
    let mut bundle = host.bundle();
    bundle.assets.stacks.insert("Mix".into(), stack);
    bundle.assets.content.insert(
        "Saved".into(),
        vec![schema_rs::model::ContentEntry {
            fixture: "fixture-1".into(),
            layer: 0,
            stack: Some(off),
        }],
    );
    host.import_bundle(bundle, None).unwrap();
    let before = host.encode_session().unwrap();
    let report = host.usage();
    assert_eq!(host.publication().usage(), report);
    assert_eq!(before, host.encode_session().unwrap());
    let dim = &report.blocks["Modify.Color.Dim"];
    assert_eq!(dim.fixtures, 1);
    assert_eq!(dim.installed.instances, 2);
    assert_eq!(dim.installed.bypassed, 2);
    assert_eq!(dim.installed.disabled_stack, 1);
    assert_eq!(dim.installed.driven, 2);
    assert_eq!(dim.director.instances, 1);
    assert_eq!(dim.cues.instances, 1);
    assert_eq!(dim.templates.instances, 1);
    assert_eq!(dim.stored_content.instances, 1);
    assert_eq!(report.blocks["Create.Value"].installed.in_driver, 2);
    assert_eq!(report.blocks["Create.Color"].cues.instances, 2);
    assert!(!report.blocks.contains_key("Plugin.missing.Ripple"));
    assert_eq!(report.skipped_cue_items, 0);
    p.authoring.as_mut().unwrap().show.as_mut().unwrap()["cues"][0]["items"]["fixture-1"] =
        Value::Null;
    assert_eq!(p.usage().skipped_cue_items, 1);
}
