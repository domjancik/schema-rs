#![cfg(feature = "native")]
use schema_rs::{model::Project, scenic};
use serde_json::{json, Value};
use std::{
    io::Write,
    path::Path,
    process::{Command, Output, Stdio},
};

fn invoke(args: &[&str], input: Option<&str>) -> Output {
    invoke_with_token(args, input, None)
}

fn invoke_with_token(args: &[&str], input: Option<&str>, token: Option<&str>) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_schema-rs"));
    command
        .args(args)
        .env_remove("SCHEMA_TOKEN")
        .env_remove("SCHEMA_PORTAL_SESSION")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if input.is_some() {
        command.stdin(Stdio::piped());
    }
    if let Some(token) = token {
        command.env("SCHEMA_TOKEN", token);
    }
    let mut child = command.spawn().unwrap();
    if let Some(input) = input {
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
    }
    child.wait_with_output().unwrap()
}

fn success(output: Output) -> Value {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

fn look() -> Project {
    let mut p = Project::demo();
    p.name = "Real project capture".into();
    p.content.get_mut("fixture-1").unwrap()[0] = Some(
        scenic::parse("name: Fixture level\nstack:\n  Create.Color.Grayscale: {Value: 0.75}")
            .unwrap(),
    );
    p.output.enabled = true;
    p
}

fn write(path: &Path, value: &impl serde::Serialize) {
    std::fs::write(path, serde_json::to_vec(value).unwrap()).unwrap();
}

#[test]
fn capture_uses_supplied_project_directory_file_and_bundle() {
    let root = std::env::temp_dir().join(format!("schema-agent-interface-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let project_path = root.join("project.json");
    let bundle_path = root.join("bundle.json");
    let p = look();
    write(&project_path, &p);
    let mut directory_project = p.clone();
    directory_project.director[0] = Some(scenic::parse(
        "name: Recall\nstack:\n  Assign.Fixture: {Enabled: true, Fixture: fixture-1, Stack: Stored, Duration: 0}"
    ).unwrap());
    schema_rs::project::save(&root, &directory_project, "custom").unwrap();
    std::fs::create_dir_all(root.join("registry/stacks")).unwrap();
    std::fs::write(
        root.join("registry/stacks/stored.scnq.yaml"),
        "name: Stored\nstack:\n  Create.Color.Grayscale: {Value: 0.5}",
    )
    .unwrap();
    let capture = |args: &[&str]| success(invoke(args, None));
    let path = project_path.to_str().unwrap();
    let usage = capture(&["offline", "--project", path, "usage"]);
    assert_eq!(
        usage["blocks"]["Create.Color.Grayscale"]["installed"]["instances"],
        1
    );
    let dir_usage = capture(&[
        "offline",
        "--project",
        root.to_str().unwrap(),
        "--name",
        "custom",
        "usage",
    ]);
    assert_eq!(
        dir_usage["blocks"]["Create.Color.Grayscale"]["templates"]["instances"],
        2 // The saved fixture stack plus the separately authored Stored template.
    );
    assert_eq!(
        dir_usage["blocks"]["Create.Color.Grayscale"]["installed"]["instances"],
        1
    );
    let file = capture(&[
        "offline",
        "--project",
        path,
        "capture",
        "--frames",
        "2",
        "--dt",
        "0.1",
    ]);
    assert_eq!(file["project"]["name"], p.name);
    assert_eq!(file["project"]["output"]["enabled"], false);
    assert_eq!(file["snapshot"]["time"], 0.2);
    assert_eq!(file["snapshot"]["universes"]["0"][0], 191);
    let dir = capture(&[
        "offline",
        "--project",
        root.to_str().unwrap(),
        "--name",
        "custom",
        "capture",
        "--frames",
        "2",
        "--dt",
        "0.1",
    ]);
    assert_eq!(dir["snapshot"]["universes"]["0"][0], 128);
    let bundle = capture(&["offline", "--project", path, "bundle"]);
    write(&bundle_path, &bundle);
    assert_eq!(
        capture(&[
            "offline",
            "--bundle",
            bundle_path.to_str().unwrap(),
            "usage"
        ]),
        usage
    );
    let bundle_capture = capture(&[
        "capture",
        "--bundle",
        bundle_path.to_str().unwrap(),
        "--frames",
        "2",
        "--dt",
        "0.1",
    ]);
    assert_eq!(bundle_capture["universes"], file["snapshot"]["universes"]);
    let output = invoke(
        &["offline", "--project", path, "command", "--input", "-"],
        Some(
            r#"{"expected_revision":9,"command":{"type":"set_dimmer","fixture":"fixture-1","value":0.5}}"#,
        ),
    );
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("Revision conflict"));
}

#[test]
fn stdio_mcp_shares_capture_command_and_import_validation() {
    let messages = [
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25"}}),
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}),
        json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"schema_import","arguments":{
            "fixture":"fixture-1","layer":0,"expected_revision":0,"yaml":"name: Imported\nstack:\n  Create.Color.Grayscale: {Value: 0.75}"}}}),
        json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"schema_capture","arguments":{"frames":1}}}),
        json!({"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"schema_command","arguments":{"expected_revision":1,"command":{"type":"unknown"}}}}),
    ];
    let input = messages
        .iter()
        .map(Value::to_string)
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    let output = invoke(&["mcp", "offline"], Some(&input));
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let replies = String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(replies.len(), 5);
    assert_eq!(replies[0]["result"]["protocolVersion"], "2025-11-25");
    assert!(replies[1]["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .any(|tool| tool["name"] == "schema_command"));
    assert_eq!(replies[2]["result"]["structuredContent"]["revision"], 1);
    assert_eq!(
        replies[3]["result"]["structuredContent"]["snapshot"]["universes"]["0"][0],
        191
    );
    assert_eq!(replies[4]["result"]["isError"], true);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn connected_cli_and_mcp_call_the_native_routes() {
    use schema_rs::server::{router, AppState, Runtime};
    let mut p = look();
    p.output.enabled = false;
    let runtime = Runtime::start(p).unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let token = "disposable-agent-test-token";
    let app = router(AppState::new(
        runtime.controller.clone(),
        std::env::temp_dir(),
        Some(token.into()),
    ));
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    tokio::task::spawn_blocking(move || {
        let unauthorized = invoke(&["connected", "--server", &origin, "capture"], None);
        assert!(!unauthorized.status.success());
        assert!(String::from_utf8_lossy(&unauthorized.stderr).contains("401"));
        let invoke = |args: &[&str], input| invoke_with_token(args, input, Some(token));
        let usage=success(invoke(&["connected","--server",&origin,"usage"],None));
        let mcp=success(invoke(&["mcp","connected","--server",&origin],Some(r#"{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"schema_usage"}}"#)));
        assert_eq!(mcp["result"]["structuredContent"],usage);
        assert_eq!(usage["blocks"]["Create.Color.Grayscale"]["fixtures"],1);
        let capture=success(invoke(&["connected","--server",&origin,"capture"],None));
        assert_eq!(capture["project"]["name"],"Real project capture");
        assert_eq!(capture["snapshot"]["universes"]["0"][0],191);
        let validation=success(invoke(&["connected","--server",&origin,"validate","--input","-"],Some(r#"{"yaml":"name: Valid\nstack:\n  Create.Value: {Value: 1}"}"#)));
        assert_eq!(validation["root"]["behavior"],"Create.Value");
        let write=success(invoke(&["connected","--server",&origin,"command","--input","-"],Some(r#"{"expected_revision":0,"command":{"type":"set_dimmer","fixture":"fixture-1","value":0.5}}"#)));
        assert_eq!(write["revision"],1);
        let list=success(invoke(&["mcp","connected","--server",&origin],Some(r#"{"jsonrpc":"2.0","id":8,"method":"tools/list"}"#)));
        let tools=list["result"]["tools"].as_array().unwrap();
        assert!(!tools.iter().any(|tool|tool["name"]=="schema_command"));
        let capture=success(invoke(&["mcp","connected","--server",&origin],Some(r#"{"jsonrpc":"2.0","id":9,"method":"tools/call","params":{"name":"schema_capture"}}"#)));
        assert_eq!(capture["result"]["structuredContent"]["project"]["fixtures"][0]["dimmer"],0.5);
    }).await.unwrap();
    server.abort();
}
