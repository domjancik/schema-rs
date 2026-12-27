#![cfg(feature = "native")]
use schema_rs::{
    engine::Command, instrument_package::breathing_demo, parameters::ParameterRef, remote::Server,
    runtime::EngineSession,
};
use serde_json::{json, Value};
use std::time::{Duration, Instant};

async fn request(
    server: &mut Server,
    session: &mut EngineSession,
    token: &str,
    body: Option<Value>,
    accept: bool,
) -> Value {
    let url = format!("http://{}/api/remote/instruments", server.addr());
    let client = reqwest::Client::builder().no_proxy().build().unwrap();
    let req = match body {
        Some(body) => client.post(url).json(&body),
        None => client.get(url),
    }
    .header("X-Schema-Token", token);
    let task = tokio::spawn(async move { req.send().await.unwrap() });
    let start = Instant::now();
    while !task.is_finished() {
        assert!(start.elapsed() < Duration::from_secs(5));
        server.pump(session, json!({"active":false}));
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
    let r = task.await.unwrap();
    if !accept {
        assert!(r.status().is_client_error());
        return Value::Null;
    }
    assert!(r.status().is_success(), "{}", r.status());
    r.json().await.unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "explicit capture-only loopback"]
async fn two_controllers_see_live_frames_and_one_edit() {
    let project = breathing_demo().unwrap().project;
    assert!(!project.output.enabled);
    let mut s = EngineSession::new(project.clone()).unwrap();
    let mut baseline = EngineSession::new(project.clone()).unwrap();
    let history = s.history();
    let rev = s.publication().snapshot.revision;
    let mut server = Server::start("127.0.0.1:0".parse().unwrap(), "8371".into(), vec![]).unwrap();
    let target = ParameterRef {
        instance: "wash-a".into(),
        parameter: "speed".into(),
    };
    let a = server
        .issue_instrument_token("controller", None, vec![target.clone()])
        .unwrap();
    let b = server
        .issue_instrument_token("observer", None, vec![target.clone()])
        .unwrap();
    for t in [&a.token, &b.token] {
        let data = request(&mut server, &mut s, t, None, true).await;
        assert_eq!(data["next_sequence"], 1);
        assert_eq!(data["parameters"][0]["value"], 0.25);
    }
    let event = |action: &str, sequence: u64, value: f64| {
        Some(
            json!({"action":action,"target":target,"expected_revision":rev,"sequence":sequence,"value":value}),
        )
    };
    request(&mut server, &mut s, &a.token, event("begin", 1, 0.5), true).await;
    request(&mut server, &mut s, &b.token, event("begin", 1, 0.9), false).await;
    request(&mut server, &mut s, &a.token, event("update", 2, 1.2), true).await;
    request(&mut server, &mut s, &a.token, event("end", 2, 0.4), false).await;
    let data = request(&mut server, &mut s, &b.token, None, true).await;
    let p = &data["parameters"][0];
    assert_eq!(p["value"], 1.2);
    assert_eq!(p["authored"], 0.25);
    assert_eq!(p["active"], true);
    let mut changed = false;
    for _ in 0..12 {
        let frame = s.advance(1. / 60.).unwrap();
        let control = baseline.advance(1. / 60.).unwrap();
        assert_eq!(frame.project, project);
        assert_eq!(frame.snapshot.revision, rev);
        let f = &frame.snapshot.fixtures;
        let c = &control.snapshot.fixtures;
        changed |= f[0].result.value != c[0].result.value;
        assert_eq!(f[1].result.value, c[1].result.value);
    }
    assert!(changed);
    assert_eq!(s.history(), history);
    let end = request(&mut server, &mut s, &a.token, event("end", 3, 1.2), true).await;
    assert_eq!(end["revision"], rev + 1);
    assert_eq!(end["parameters"][0]["active"], false);
    assert_eq!(end["parameters"][0]["authored"], 1.2);
    s.command(Command::Undo, Some(rev + 1)).unwrap();
    assert_eq!(s.publication().project, project);
    let mut revision = s.publication().snapshot.revision;
    for (seq, hz) in [(4, 0.9), (6, 0.3), (8, 0.9)] {
        let down = json!({"action":"press","button":{"action":{"toggle":{"a":0.9,"b":0.3}}},"target":target,"sequence":seq,"expected_revision":revision});
        let changed = request(&mut server, &mut s, &a.token, Some(down), true).await;
        revision += 1;
        assert_eq!(changed["revision"], revision);
        assert!((changed["parameters"][0]["typed_value"].as_f64().unwrap() - hz).abs() < 1e-15);
        let up = json!({"action":"release","press_sequence":seq,"sequence":seq+1,"target":target,"expected_revision":revision});
        request(&mut server, &mut s, &a.token, Some(up), true).await;
    }
    server.stop();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "explicit capture-only loopback"]
async fn scoped_typed_buttons_and_leases() {
    use schema_rs::{
        parameters::{suggest_definition, ParameterEdit},
        scenic,
    };
    let mut project = schema_rs::model::Project::demo();
    project.output.enabled = false;
    let root = &mut project.content.get_mut("fixture-1").unwrap()[0]
        .as_mut()
        .unwrap()
        .root;
    *root = scenic::new_node("Create.Color", root.id).unwrap();
    let node = root.id;
    let color = ParameterRef {
        instance: "lamp".into(),
        parameter: "color".into(),
    };
    let flag = ParameterRef {
        instance: "lamp".into(),
        parameter: "flag".into(),
    };
    let mut s = EngineSession::new(project).unwrap();
    for (rev, key, r) in [(0, "Color", &color), (1, "Dim by incoming value", &flag)] {
        let definition = suggest_definition(
            &s.publication().project.content["fixture-1"][0]
                .as_ref()
                .unwrap()
                .root,
            key,
        )
        .unwrap();
        s.edit_parameter(
            ParameterEdit::Expose {
                reference: r.clone(),
                fixture: "fixture-1".into(),
                layer: 0,
                owner: node,
                node,
                definition,
            },
            rev,
        )
        .unwrap();
    }
    let mut server = Server::start("127.0.0.1:0".parse().unwrap(), "8371".into(), vec![]).unwrap();
    let a = server
        .issue_instrument_token("phone", None, vec![color.clone()])
        .unwrap();
    let b = server
        .issue_instrument_token("other", None, vec![color.clone(), flag.clone()])
        .unwrap();
    let snapshot = request(&mut server, &mut s, &a.token, None, true).await;
    assert_eq!(snapshot["parameters"].as_array().unwrap().len(), 1);
    assert_eq!(snapshot["parameters"][0]["kind"], "color");
    assert_eq!(
        snapshot["parameters"][0]["component_actions"],
        json!(["hold", "toggle", "step", "set", "reset"])
    );
    request(&mut server, &mut s, &b.token, None, true).await;
    let write = |target: &ParameterRef, v: Value, seq| {
        Some(
            json!({"action":"set_typed","target":target,"value":v,"sequence":seq,"expected_revision":2}),
        )
    };
    request(
        &mut server,
        &mut s,
        &a.token,
        write(&flag, json!(true), 1),
        false,
    )
    .await;
    request(
        &mut server,
        &mut s,
        &a.token,
        write(&color, json!("bad"), 1),
        false,
    )
    .await;
    let accepted = request(
        &mut server,
        &mut s,
        &a.token,
        write(&color, json!("#112233"), 2),
        true,
    )
    .await;
    assert_eq!(accepted["revision"], 3);
    let hold = |seq| {
        Some(
            json!({"action":"press","target":color,"button":{"action":{"hold":{"value":"#ff0000"}}},"expected_revision":3,"sequence":seq}),
        )
    };
    let edge = |action: &str, seq, press| {
        Some(
            json!({"action":action,"target":color,"press_sequence":press,"expected_revision":3,"sequence":seq}),
        )
    };
    let history = s.history();
    let base = s.advance(0.01).unwrap().snapshot.fixtures[0]
        .result
        .colors
        .clone();
    request(&mut server, &mut s, &a.token, hold(3), true).await;
    request(&mut server, &mut s, &a.token, hold(4), false).await;
    request(&mut server, &mut s, &b.token, edge("release", 1, 3), false).await;
    let observed = request(&mut server, &mut s, &b.token, None, true).await;
    let row = &observed["parameters"][0];
    assert_eq!(row["typed_value"], "#ff0000");
    assert_eq!(row["typed_authored"], "#112233");
    assert_eq!(row["active"], true);
    assert_ne!(
        s.advance(0.01).unwrap().snapshot.fixtures[0].result.colors,
        base
    );
    request(&mut server, &mut s, &a.token, edge("release", 5, 3), true).await;
    assert_eq!(
        s.advance(0.01).unwrap().snapshot.fixtures[0].result.colors,
        base
    );
    request(&mut server, &mut s, &a.token, hold(6), true).await;
    request(&mut server, &mut s, &a.token, edge("release", 7, 3), false).await;
    request(
        &mut server,
        &mut s,
        &a.token,
        edge("heartbeat", 7, 6),
        false,
    )
    .await;
    s.command(Command::Pause { paused: true }, Some(3)).unwrap();
    tokio::time::sleep(Duration::from_millis(1120)).await;
    request(&mut server, &mut s, &a.token, edge("heartbeat", 8, 6), true).await;
    tokio::time::sleep(Duration::from_millis(1100)).await;
    assert_eq!(
        s.parameter_catalogue()[0].typed_value,
        Some(json!("#ff0000"))
    );
    tokio::time::sleep(Duration::from_millis(1000)).await;
    assert_eq!(
        s.parameter_catalogue()[0].typed_value,
        Some(json!("#112233"))
    );
    request(
        &mut server,
        &mut s,
        &a.token,
        edge("heartbeat", 9, 6),
        false,
    )
    .await;
    request(&mut server, &mut s, &a.token, hold(10), true).await;
    let replacement = server
        .issue_instrument_token("phone", None, vec![color.clone()])
        .unwrap();
    assert!(!a.valid());
    assert_eq!(
        s.parameter_catalogue()[0].typed_value,
        Some(json!("#112233"))
    );
    assert_eq!(s.history(), history);
    request(&mut server, &mut s, &replacement.token, None, true).await;
    request(&mut server, &mut s, &replacement.token, hold(1), true).await;
    server.revoke();
    assert_eq!(
        s.parameter_catalogue()[0].typed_value,
        Some(json!("#112233"))
    );
    let toggle = server
        .issue_instrument_token("toggle", None, vec![flag.clone()])
        .unwrap();
    request(&mut server, &mut s, &toggle.token, None, true).await;
    let click = |seq, rev| {
        Some(
            json!({"action":"press","button":{"action":"cycle"},"target":flag,"expected_revision":rev,"sequence":seq}),
        )
    };
    let independent = server
        .issue_instrument_token("independent", None, vec![color.clone()])
        .unwrap();
    request(&mut server, &mut s, &independent.token, None, true).await;
    request(&mut server, &mut s, &independent.token, hold(1), true).await;
    let change = request(&mut server, &mut s, &toggle.token, click(1, 3), true).await;
    assert_eq!(change["parameters"][0]["typed_authored"], true);
    assert_eq!(change["revision"], 4);
    let kept = request(
        &mut server,
        &mut s,
        &independent.token,
        edge("heartbeat", 2, 1),
        true,
    )
    .await;
    assert_eq!(kept["parameters"][0]["typed_value"], "#ff0000");
    request(
        &mut server,
        &mut s,
        &independent.token,
        edge("release", 3, 2),
        false,
    )
    .await;
    let up = request(
        &mut server,
        &mut s,
        &independent.token,
        edge("release", 4, 1),
        true,
    )
    .await;
    assert_eq!(up["parameters"][0]["typed_value"], "#112233");
    assert_eq!(up["revision"], 4);
    request(&mut server, &mut s, &toggle.token, click(2, 4), false).await;
    request(&mut server,&mut s,&toggle.token,Some(json!({"action":"release","target":flag,"press_sequence":1,"expected_revision":4,"sequence":3})),true).await;
    s.command(Command::Undo, Some(4)).unwrap();
    assert_eq!(s.parameter_catalogue()[1].typed_value, Some(json!(false)));
    server.stop();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "explicit capture-only loopback"]
async fn widget_grants_bind_layout_and_commit_xy_atomically() {
    use schema_rs::{
        remote::{scope_targets, InstrumentScope::*},
        surface,
    };
    let mut p = breathing_demo().unwrap().project;
    let r = |id: &str, k: &str| ParameterRef {
        instance: id.into(),
        parameter: k.into(),
    };
    let x = r("wash-a", "speed");
    let y = r("wash-a", "level");
    let other = r("wash-b", "speed");
    let mut stack = surface::parse(
        &json!({"name":"Desk","stack":{"Surface":{"in":[
        {"XY Pad":{"X":x,"Y":y}},
        {"Button":{"Target":other,"Action":{"action":{"hold":{"value":1.3}}}}},
        {"Slider":{"Target":other}}
        ]}}})
        .to_string(),
    )
    .unwrap();
    p.authoring = Some(surface::store(p.authoring.as_ref(), stack.clone()).unwrap());
    assert_eq!(scope_targets(&p, &Surface).unwrap().len(), 3);
    let mut s = EngineSession::new(p.clone()).unwrap();
    let mut server = Server::start("127.0.0.1:0".parse().unwrap(), "8371".into(), vec![]).unwrap();
    let issue = |name, scope| server.issue_scoped_token(name, None, &p, scope).unwrap();
    let a = issue("surface", Surface);
    let b = issue("second", Surface);
    let c = issue("instrument", Instrument("wash-a".into()));
    let d = issue("parameter", Parameter(y.clone()));
    let base = request(&mut server, &mut s, &a.token, None, true).await;
    assert_eq!(base["scope"], "surface");
    assert_eq!(base["surface"], json!(stack));
    assert_eq!(base["actions"], json!([]));
    let descriptors = surface::snapshot_descriptors(&base).unwrap();
    assert_eq!(descriptors.len(), 3);
    assert!(descriptors
        .iter()
        .all(|v| v.fixture.is_empty() && v.node.is_none()));
    request(&mut server, &mut s, &b.token, None, true).await;
    let instance = request(&mut server, &mut s, &c.token, None, true).await;
    assert_eq!(instance["scope"], "instrument");
    assert_eq!(instance["parameters"].as_array().unwrap().len(), 2);
    assert!(instance.get("surface").is_none());
    let single = request(&mut server, &mut s, &d.token, None, true).await;
    assert_eq!(single["parameters"].as_array().unwrap().len(), 1);
    let raw = |target: &ParameterRef| {
        Some(json!({"action":"set","value":0.6,"target":target,"expected_revision":0}))
    };
    request(&mut server, &mut s, &a.token, raw(&x), false).await;
    request(&mut server, &mut s, &c.token, raw(&other), false).await;
    request(&mut server, &mut s, &d.token, raw(&x), false).await;
    let widget = |id, event: &str, seq, start: Option<u64>, pos: Option<[f64; 2]>| {
        Some(
            json!({"action":"widget","widget":id,"sequence":seq,"event":event,"expected_revision":0,"start_sequence":start,"position":pos}),
        )
    };
    let down = widget(3, "press", 1, None, None);
    let mut forged = down.clone().unwrap();
    forged["button"] = json!({"action":"reset"});
    request(&mut server, &mut s, &a.token, Some(forged), false).await;
    let held = request(&mut server, &mut s, &a.token, down, true).await;
    assert!(held["parameters"]
        .as_array()
        .unwrap()
        .iter()
        .any(|v| v["typed_value"] == 1.3));
    request(
        &mut server,
        &mut s,
        &a.token,
        widget(3, "release", 2, Some(1), None),
        true,
    )
    .await;
    let begin = |seq| widget(2, "begin", seq, None, Some([0.1, 0.2]));
    request(
        &mut server,
        &mut s,
        &d.token,
        Some(json!({"action":"begin","sequence":1,"expected_revision":0,"target":y,"value":0.2})),
        true,
    )
    .await;
    request(&mut server, &mut s, &a.token, begin(3), false).await;
    assert_eq!(
        s.parameter_catalogue()
            .iter()
            .find(|v| v.reference == x)
            .unwrap()
            .value,
        Some(0.25)
    );
    request(
        &mut server,
        &mut s,
        &d.token,
        Some(json!({"action":"cancel","sequence":2,"expected_revision":0,"target":y})),
        true,
    )
    .await;
    request(&mut server, &mut s, &a.token, begin(4), true).await;
    request(
        &mut server,
        &mut s,
        &b.token,
        widget(4, "begin", 1, None, Some([0.9, 0.])),
        true,
    )
    .await;
    request(
        &mut server,
        &mut s,
        &b.token,
        widget(4, "cancel", 2, Some(1), None),
        true,
    )
    .await;
    request(
        &mut server,
        &mut s,
        &a.token,
        widget(2, "end", 5, Some(3), Some([1., 1.])),
        false,
    )
    .await;
    request(
        &mut server,
        &mut s,
        &b.token,
        widget(3, "press", 3, None, None),
        true,
    )
    .await;
    let done = request(
        &mut server,
        &mut s,
        &a.token,
        widget(2, "end", 6, Some(4), Some([1., 1.])),
        true,
    )
    .await;
    assert_eq!(done["revision"], 1);
    assert!(done["parameters"]
        .as_array()
        .unwrap()
        .iter()
        .any(|v| v["typed_value"] == 1.3));
    request(
        &mut server,
        &mut s,
        &b.token,
        widget(3, "release", 4, Some(3), None),
        true,
    )
    .await;
    for v in surface::snapshot_descriptors(&done)
        .unwrap()
        .iter()
        .filter(|d| d.reference.instance == "wash-a")
    {
        assert_eq!(v.value, Some(v.max))
    }
    s.command(Command::Undo, Some(1)).unwrap();
    assert_eq!(s.publication().project, p);
    stack.root.children[1]
        .properties
        .insert("Action".into(), json!("reset"));
    let authoring = surface::store(p.authoring.as_ref(), stack).unwrap();
    s.command(
        Command::SetAuthoring {
            authoring: Some(authoring),
        },
        Some(2),
    )
    .unwrap();
    server.pump(&mut s, json!({"active":false}));
    assert!(!a.valid() && !b.valid() && c.valid() && d.valid());
    request(&mut server, &mut s, &a.token, None, false).await;
    server.stop();
}
