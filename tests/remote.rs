#![cfg(feature = "native")]
use reqwest::{Client, StatusCode};
use schema_rs::{model::Project, remote::Server, runtime::EngineSession};
use serde_json::{json, Value};
use std::time::Duration;
const ORIGIN: &str = "https://schema-studio.domj.net";
async fn pair(c: &Client, url: &str) -> String {
    let r = c
        .post(format!("{url}/api/remote/login"))
        .header("Origin", ORIGIN)
        .json(&json!({"pin":"1234"}))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    r.json::<Value>().await.unwrap()["token"]
        .as_str()
        .unwrap()
        .into()
}
#[tokio::test]
async fn one_session_two_clients() {
    let mut server = Server::start(
        "127.0.0.1:0".parse().unwrap(),
        "1234".into(),
        vec![ORIGIN.into()],
    )
    .unwrap();
    let addr = server.addr();
    let url = format!("http://{addr}");
    let c = Client::builder().no_proxy().build().unwrap();
    let mut engine = EngineSession::new(Project::demo()).unwrap();
    engine.advance(0.).unwrap();
    let edit = json!({"type":"set_dimmer","fixture":"fixture-1","value":0.3});
    let a = pair(&c, &url).await;
    let b = pair(&c, &url).await;
    assert_ne!(a, b);
    macro_rules! call{($id:expr,$path:literal,$body:expr)=>{{
 let body:Value=$body;
 let req=if body.is_null(){c.get(format!("{url}/api/{}",$path))}else{c.post(format!("{url}/api/{}",$path)).json(&body)};
 let future=req.header("Origin",ORIGIN).header("X-Schema-Token",$id).send();tokio::pin!(future);
 let response=loop{tokio::select!{r=&mut future=>break r.unwrap(),_=tokio::time::sleep(Duration::from_millis(2))=>{server.pump(&mut engine,json!({"active":true,"stopping":false}));engine.advance(0.01).unwrap();}}};
 (response.status(),response.json::<Value>().await.unwrap_or_default())
 }}}
    let (code, actual) = call!(&a, "remote/output", Value::Null);
    assert_eq!(code, 200);
    assert_eq!(actual["active"], true);
    let (_, state) = call!(&a, "state/compact", Value::Null);
    assert_eq!(state["project"]["output"]["enabled"], false);
    let rev = state["snapshot"]["revision"].as_u64().unwrap();
    let (code, p) = call!(
        &a,
        "preview",
        json!({"action":"start","expected_revision":rev})
    );
    assert_eq!(code, 200);
    let lease = &p["lease"];
    let update =
        json!({"action":"update","expected_revision":rev,"seq":1,"lease":lease,"command":edit});
    assert_eq!(call!(&b, "preview", update.clone()).0, 403);
    assert_eq!(call!(&a, "preview", update).0, 200);
    assert!(server.preview_snapshot(&engine, 0.01).is_some());
    assert_ne!(engine.publication().project.fixtures[0].dimmer, 0.3);
    assert_eq!(
        call!(
            &b,
            "history",
            json!({"action":"undo","expected_revision":rev})
        )
        .0,
        409
    );
    assert_eq!(
        call!(
            &a,
            "preview",
            json!({"action":"commit","lease":lease,"seq":1,"expected_revision":rev})
        )
        .0,
        200
    );
    assert_eq!(engine.publication().project.fixtures[0].dimmer, 0.3);
    assert_eq!(
        call!(
            &b,
            "command",
            json!({"expected_revision":rev,"command":edit})
        )
        .0,
        409
    );
    assert_eq!(call!(&b,"command",json!({"expected_revision":rev+1,"command":{"type":"set_output","config":engine.publication().project.output}})).0,403);
    assert_eq!(
        call!(
            &b,
            "history",
            json!({"action":"undo","expected_revision":rev+1})
        )
        .0,
        200
    );
    assert_ne!(engine.publication().project.fixtures[0].dimmer, 0.3);
    assert_eq!(call!(&a, "remote/logout", json!({})).0, 204);
    assert_eq!(call!(&a, "state", Value::Null).0, 401);
    assert_eq!(call!(&b, "state", Value::Null).0, 200);
    let rev = engine.publication().snapshot.revision;
    let setup = json!({"type":"replace_layer","fixture":"fixture-1","layer":0,"stack":{"name":"change footprint","enabled":true,"root":{"id":1,"behavior":"Setup.Pixels.Circle","properties":{"Count":32}}}});
    let (code, msg) = call!(
        &b,
        "command",
        json!({"command":setup,"expected_revision":rev})
    );
    assert_eq!(code, 400);
    assert!(
        msg["error"].as_str().unwrap().contains("Setup stacks"),
        "{msg}"
    );
    let (_, p) = call!(
        &b,
        "preview",
        json!({"action":"start","expected_revision":rev})
    );
    let draft = json!({"action":"update","lease":p["lease"],"seq":1,"expected_revision":rev,"command":setup});
    assert_eq!(call!(&b, "preview", draft).0, 422);
    assert_eq!(call!(&b,"preview",json!({"action":"update","lease":p["lease"],"seq":1,"expected_revision":rev,"command":edit})).0,200);
    assert!(server.preview_snapshot(&engine, 0.01).is_some());
    server.revoke();
    assert!(server.preview_snapshot(&engine, 0.01).is_none());
    assert_eq!(engine.publication().snapshot.revision, rev);
    assert_eq!(call!(&b, "state", Value::Null).0, 401);
    server.stop();
    assert!(std::net::TcpListener::bind(addr).is_ok());
}
#[tokio::test]
async fn existing_node_is_opt_in() {
    use axum::{body::Body, http::Request};
    use schema_rs::server::{router, AppState, Runtime};
    use tower::ServiceExt;
    let runtime = Runtime::start(Project::demo()).unwrap();
    let state = AppState::new(
        runtime.controller.clone(),
        std::env::temp_dir(),
        Some("1234".into()),
    );
    let preflight = |origin: &str| {
        Request::builder()
            .method("OPTIONS")
            .uri("/api/command")
            .header("Origin", origin)
            .header("access-control-request-method", "POST")
            .header(
                "access-control-request-headers",
                "x-schema-token, content-type",
            )
            .header("access-control-request-private-network", "true")
            .body(Body::empty())
            .unwrap()
    };
    let old = router(state.clone())
        .oneshot(preflight(ORIGIN))
        .await
        .unwrap();
    assert!(!old.headers().contains_key("access-control-allow-origin"));
    assert!(state.clone().with_studio_origins(vec!["*".into()]).is_err());
    let app = router(state.with_studio_origins(vec![ORIGIN.into()]).unwrap());
    let denied = app
        .clone()
        .oneshot(preflight("https://schema-studio.domj.net.invalid"))
        .await
        .unwrap();
    assert!(!denied.headers().contains_key("access-control-allow-origin"));
    let ok = app.clone().oneshot(preflight(ORIGIN)).await.unwrap();
    assert_eq!(ok.status(), StatusCode::NO_CONTENT);
    assert_eq!(ok.headers()["access-control-allow-origin"], ORIGIN);
    assert_eq!(ok.headers()["access-control-allow-private-network"], "true");
    let r = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/remote/login")
                .header("origin", ORIGIN)
                .header("content-type", "application/json")
                .body(Body::from(r#"{"pin":"1234"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    let data: Value =
        serde_json::from_slice(&axum::body::to_bytes(r.into_body(), 4096).await.unwrap()).unwrap();
    for (path, status) in [
        ("/api/state", 200),
        ("/api/state?token=abc", 400),
        ("/api/projects", 403),
    ] {
        let r = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(path)
                    .header("origin", ORIGIN)
                    .header("X-Schema-Token", data["token"].as_str().unwrap())
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r.status().as_u16(), status, "{path}");
    }
}
