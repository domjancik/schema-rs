#![cfg(feature = "native")]
use axum::{
    body::{to_bytes, Body},
    http::{Request, StatusCode},
    Router,
};
use schema_rs::{
    model::Project,
    scenic,
    server::{router, AppState, Runtime},
};
use serde_json::{json, Value};
use std::{net::UdpSocket, time::Duration};
use tower::ServiceExt;

const TOKEN: &str = "test-only-preview-token";

async fn request(
    app: &Router,
    path: &str,
    body: Option<Value>,
    authenticated: bool,
) -> (StatusCode, Value) {
    let mut req = Request::builder()
        .uri(path)
        .header("host", "localhost:8000");
    if authenticated {
        req = req.header("x-schema-token", TOKEN);
    }
    let req = if let Some(body) = body {
        req.method("POST")
            .header("content-type", "application/json")
            .header("origin", "http://localhost:8000")
            .body(Body::from(body.to_string()))
    } else {
        req.body(Body::empty())
    }
    .unwrap();
    let response = app.clone().oneshot(req).await.unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 8 * 1024 * 1024)
        .await
        .unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

fn wait_for_red(receiver: &UdpSocket, level: u8) {
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    let mut packet = [0; 530];
    while std::time::Instant::now() < deadline {
        if receiver.recv(&mut packet).is_ok_and(|length| length >= 19) && packet[18] == level {
            return;
        }
    }
    panic!("Did not capture level {level}");
}

#[tokio::test]
async fn lease_changes_routed_capture_without_mutating_state_and_commits_once() {
    let receiver = UdpSocket::bind("127.0.0.1:0").unwrap();
    receiver
        .set_read_timeout(Some(Duration::from_millis(100)))
        .unwrap();
    let mut project = Project::demo();
    project.fixtures.truncate(1);
    project.content.retain(|id, _| id == "fixture-1");
    project.content.get_mut("fixture-1").unwrap()[0] = Some(
        scenic::parse("name: Capture\nstack:\n  Create.Color.Grayscale: {Value: 0.25}").unwrap(),
    );
    project.output.target = receiver.local_addr().unwrap().to_string();
    project.output.enabled = true;
    let runtime = Runtime::start(project.clone()).unwrap();
    let app = router(AppState::new(
        runtime.controller.clone(),
        std::env::temp_dir(),
        Some(TOKEN.into()),
    ));
    let preview = "/api/preview";
    wait_for_red(&receiver, 64);
    assert_eq!(
        request(&app, preview, None, false).await.0,
        StatusCode::UNAUTHORIZED
    );
    let start = json!({"action":"start","expected_revision":0});
    let (status, response) = request(&app, preview, Some(start.clone()), true).await;
    assert_eq!(status, StatusCode::OK);
    let lease = response["lease"].as_str().unwrap();
    assert_eq!(response["seq"], 0);
    assert_eq!(
        request(&app, preview, Some(start.clone()), true).await.0,
        StatusCode::CONFLICT
    );
    assert!(request(&app, preview, None, true)
        .await
        .1
        .get("lease")
        .is_none());
    let update = |lease: &str, seq: u64, command: Value| json!({"action":"update","lease":lease,"expected_revision":0,"seq":seq,"command":command});
    let edit = json!({"type":"set_property","fixture":"fixture-1","layer":0,"node":1,"key":"Value","value":0.75});
    assert_eq!(
        request(&app, preview, Some(update("wrong", 1, edit.clone())), true)
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        request(&app, preview, Some(update(lease, 2, edit.clone())), true)
            .await
            .0,
        StatusCode::CONFLICT
    );
    assert_eq!(
        request(
            &app,
            preview,
            Some(update(lease, 1, json!({"type":"blackout","enabled":false}))),
            true
        )
        .await
        .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        request(&app, preview, Some(update(lease, 1, edit.clone())), true)
            .await
            .0,
        StatusCode::OK
    );
    wait_for_red(&receiver, 191);
    let checkpoint = runtime.controller.checkpoint().await.unwrap();
    assert_eq!(*checkpoint.project, project);
    assert_eq!(checkpoint.snapshot.universes[&0][0], 64);
    assert!(checkpoint.undo.is_empty());
    let command = "/api/command";
    assert_eq!(
        request(
            &app,
            command,
            Some(json!({"command":{"type":"blackout","enabled":true}})),
            true
        )
        .await
        .0,
        StatusCode::OK
    );
    wait_for_red(&receiver, 0);
    assert_eq!(
        request(
            &app,
            command,
            Some(json!({"command":{"type":"blackout","enabled":false}})),
            true
        )
        .await
        .0,
        StatusCode::OK
    );
    wait_for_red(&receiver, 191);
    assert_eq!(
        request(
            &app,
            preview,
            Some(json!({"action":"cancel","lease":lease})),
            true
        )
        .await
        .0,
        StatusCode::OK
    );
    wait_for_red(&receiver, 64);
    let (_, response) = request(&app, preview, Some(start), true).await;
    let lease = response["lease"].as_str().unwrap();
    assert_eq!(
        request(&app, preview, Some(update(lease, 1, edit)), true)
            .await
            .0,
        StatusCode::OK
    );
    let (status, result) = request(
        &app,
        preview,
        Some(json!({"action":"commit","lease":lease,"seq":1,"expected_revision":0})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(result["revision"], 1);
    assert_eq!(runtime.controller.checkpoint().await.unwrap().undo.len(), 1);
    assert_eq!(
        request(
            &app,
            command,
            Some(json!({"expected_revision":1,"command":{"type":"undo"}})),
            true
        )
        .await
        .0,
        StatusCode::OK
    );
    wait_for_red(&receiver, 64);
    assert_eq!(
        *runtime.controller.checkpoint().await.unwrap().project,
        project
    );
}

#[tokio::test]
async fn preview_snapshots_and_startup_selection_are_independent_of_authored_edits() {
    let root = std::env::temp_dir().join(format!("schema-startup-{}", std::process::id()));
    let runtime = Runtime::start(Project::demo()).unwrap();
    let app = router(AppState::new(
        runtime.controller.clone(),
        root.clone(),
        Some(TOKEN.into()),
    ));
    let preview = "/api/preview";
    let history = "/api/history";
    let startup = "/api/startup";
    let command = "/api/command";
    let dimmer = |value| json!({"type":"set_dimmer","fixture":"fixture-1","value":value});
    let (_, initial) = request(&app, startup, None, true).await;
    assert_eq!(
        initial,
        json!({"version":1,"generation":0,"current":null,"previous":null})
    );
    let (_, start) = request(
        &app,
        preview,
        Some(json!({"action":"start","expected_revision":0})),
        true,
    )
    .await;
    let lease = start["lease"].as_str().unwrap();
    assert_eq!(request(&app, preview, Some(json!({"action":"update","lease":lease,"expected_revision":0,"seq":1,"command":dimmer(0.25)})), true).await.0, StatusCode::OK);
    assert_eq!(
        request(
            &app,
            history,
            Some(json!({"action":"undo","expected_revision":0})),
            true
        )
        .await
        .0,
        StatusCode::CONFLICT
    );
    let (status, captured) = request(
        &app,
        preview,
        Some(
            json!({"action":"capture","lease":lease,"expected_revision":0,"seq":1,"name":"draft"}),
        ),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(captured["revision"], 1);
    assert_eq!(captured["seq"], 1);
    assert_eq!(captured["active"], true);
    let checkpoint = runtime.controller.checkpoint().await.unwrap();
    assert_eq!(checkpoint.project.fixtures[0].dimmer, 1.);
    assert_eq!(checkpoint.checkpoints["draft"].fixtures[0].dimmer, 0.25);
    assert!(checkpoint.undo.is_empty());
    assert_eq!(
        request(
            &app,
            preview,
            Some(json!({"action":"cancel","lease":lease})),
            true
        )
        .await
        .0,
        StatusCode::OK
    );
    let publish = |name, revision, generation| json!({"action":"publish","name":name,"expected_revision":revision,"expected_generation":generation});
    let (status, selected) = request(&app, startup, Some(publish("draft", 1, 0)), true).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(selected["current"]["name"], "draft");
    assert_eq!(selected["generation"], 1);
    assert_eq!(
        request(
            &app,
            command,
            Some(json!({"command":dimmer(0.75),"expected_revision":1})),
            true
        )
        .await
        .0,
        StatusCode::OK
    );
    assert_eq!(
        request(
            &app,
            history,
            Some(json!({"action":"create","name":"second","expected_revision":2})),
            true
        )
        .await
        .0,
        StatusCode::OK
    );
    assert_eq!(
        request(&app, startup, Some(publish("second", 3, 0)), true)
            .await
            .0,
        StatusCode::CONFLICT
    );
    assert_eq!(
        schema_rs::startup::load(&root)
            .unwrap()
            .unwrap()
            .project
            .fixtures[0]
            .dimmer,
        0.25
    );
    assert_eq!(
        request(&app, startup, Some(publish("second", 3, 1)), true)
            .await
            .0,
        StatusCode::OK
    );
    assert_eq!(
        request(
            &app,
            history,
            Some(json!({"action":"remove","name":"draft","expected_revision":3})),
            true
        )
        .await
        .0,
        StatusCode::OK
    );
    let (status, selected) = request(
        &app,
        startup,
        Some(json!({"action":"rollback","expected_generation":2})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(selected["current"]["name"], "draft");
    let restored = schema_rs::startup::load(&root).unwrap().unwrap();
    assert_eq!(restored.project.fixtures[0].dimmer, 0.25);
    assert!(!restored.project.output.enabled);
    assert_eq!(
        runtime
            .controller
            .checkpoint()
            .await
            .unwrap()
            .project
            .fixtures[0]
            .dimmer,
        0.75
    );
    std::fs::remove_file(root.join(".session/startup.json")).unwrap();
    std::fs::remove_dir(root.join(".session")).unwrap();
    std::fs::remove_dir(root).unwrap();
}
