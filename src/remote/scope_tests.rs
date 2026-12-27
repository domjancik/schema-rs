use super::*;
use crate::parameters::ParameterRef;

#[tokio::test]
async fn restricted_grants_are_origin_bound_and_cannot_reach_editor_routes() {
    let (tx, rx) = mpsc::sync_channel(4);
    let gateway = Gateway::new(
        Queue::Local(tx),
        "1234".into(),
        vec![HOSTS[0].into()],
        Default::default(),
    )
    .unwrap();
    let target = ParameterRef {
        instance: "a".into(),
        parameter: "speed".into(),
    };
    assert!(gateway
        .issue_instrument_token("panel", Some(HOSTS[1].into()), vec![target.clone()])
        .is_err());
    let token = gateway
        .issue_instrument_token("panel", Some(HOSTS[0].into()), vec![target])
        .unwrap()
        .token;
    let request = |method, path: &str, origin: &str, body: Value| {
        Request::builder()
            .method(method)
            .uri(path)
            .header(TOKEN, &token)
            .header("origin", origin)
            .header("content-type", "application/json")
            .body(axum::body::Body::from(body.to_string()))
            .unwrap()
    };
    for (method, path) in [
        (Method::GET, "/api/state"),
        (Method::GET, "/api/state/compact"),
        (Method::POST, "/api/command"),
        (Method::POST, "/api/history"),
        (Method::GET, "/api/preview"),
        (Method::POST, "/api/performance"),
        (Method::POST, "/api/preview"),
        (Method::GET, "/api/remote/output"),
    ] {
        assert_eq!(
            gateway
                .handle(request(method, path, HOSTS[0], json!({})))
                .await
                .status(),
            403
        );
    }
    let other = json!({"expected_revision":0,"target":{"instance":"b","parameter":"speed"},
        "action":"reset"});
    assert_eq!(
        gateway
            .handle(request(Method::POST, INSTRUMENTS, HOSTS[0], other))
            .await
            .status(),
        403
    );
    assert_eq!(
        gateway
            .handle(request(
                Method::POST,
                INSTRUMENTS,
                HOSTS[0],
                json!({"command":{"type":"set_stack"}})
            ))
            .await
            .status(),
        400
    );
    assert_eq!(
        gateway
            .handle(request(Method::GET, INSTRUMENTS, HOSTS[1], json!({})))
            .await
            .status(),
        403
    );
    assert!(rx.try_recv().is_err());
    gateway.revoke();
    assert_eq!(
        gateway
            .handle(request(Method::GET, INSTRUMENTS, HOSTS[0], json!({})))
            .await
            .status(),
        401
    );
}

#[tokio::test]
async fn rotation_invalidates_queued_writes_and_requires_a_new_snapshot() {
    use crate::parameters::{Definition, ParameterEdit};
    let (tx, rx) = mpsc::sync_channel(4);
    let gateway =
        Gateway::new(Queue::Local(tx), "1234".into(), vec![], Default::default()).unwrap();
    let project = crate::model::Project::demo();
    assert!(!project.output.enabled);
    let root = &project.content["fixture-1"][0].as_ref().unwrap().root;
    let target = ParameterRef {
        instance: "wash-a".into(),
        parameter: "speed".into(),
    };
    let expose = ParameterEdit::Expose {
        reference: target.clone(),
        fixture: "fixture-1".into(),
        layer: 0,
        owner: root.id,
        node: root.drivers["Value"].children[0].children[0].id,
        definition: Definition::breathing_speed(),
    };
    let mut session = EngineSession::new(project).unwrap();
    let rev = session
        .edit_parameter(expose, session.engine.revision())
        .unwrap();
    let issue = || {
        gateway
            .issue_instrument_token("panel", None, vec![target.clone()])
            .unwrap()
    };
    let old = issue();
    let request = |grant: &InstrumentGrant, body: Option<Value>| {
        Request::builder()
            .method(if body.is_some() {
                Method::POST
            } else {
                Method::GET
            })
            .uri(INSTRUMENTS)
            .header(TOKEN, &grant.token)
            .header("content-type", "application/json")
            .body(axum::body::Body::from(
                body.unwrap_or(Value::Null).to_string(),
            ))
            .unwrap()
    };
    let submit = |req| {
        let g = gateway.clone();
        tokio::spawn(async move { g.handle(req).await })
    };
    let mut preview = Preview::default();
    let read = submit(request(&old, None));
    tokio::task::yield_now().await;
    rx.try_recv()
        .unwrap()
        .execute(&mut session.engine, &mut preview, None, false);
    assert_eq!(read.await.unwrap().status(), 200);
    let begin = submit(request(
        &old,
        Some(
            json!({"action":"begin","sequence":1,"target":target,"expected_revision":rev,"value":0.6}),
        ),
    ));
    tokio::task::yield_now().await;
    rx.try_recv()
        .unwrap()
        .execute(&mut session.engine, &mut preview, None, false);
    assert_eq!(begin.await.unwrap().status(), 200);
    assert_eq!(session.parameter_catalogue()[0].value, Some(0.6));
    let body = json!({"action":"set","target":target,"expected_revision":rev,"value":1.2});
    let stale = submit(request(
        &old,
        Some(
            json!({"action":"end","sequence":2,"target":target,"expected_revision":rev,"value":1.2}),
        ),
    ));
    tokio::task::yield_now().await;
    let pending = rx.try_recv().unwrap();
    let new = issue();
    assert_ne!(new.epoch, old.epoch);
    assert_eq!(session.parameter_catalogue()[0].value, Some(0.25));
    pending.execute(&mut session.engine, &mut preview, None, false);
    assert_eq!(stale.await.unwrap().status(), 401);
    assert_eq!(session.engine.revision(), rev);
    assert_eq!(
        gateway
            .handle(request(&new, Some(body.clone())))
            .await
            .status(),
        409
    );
    for (input, status) in [(None, 200), (Some(body.clone()), 200), (Some(body), 409)] {
        let response = submit(request(&new, input));
        tokio::task::yield_now().await;
        rx.try_recv()
            .unwrap()
            .execute(&mut session.engine, &mut preview, None, false);
        let response = response.await.unwrap();
        assert_eq!(response.status(), status);
        if status == 200 {
            let data: Value = serde_json::from_slice(
                &axum::body::to_bytes(response.into_body(), 65536)
                    .await
                    .unwrap(),
            )
            .unwrap();
            assert_eq!(
                data["actions"][0],
                json!({"action":"reset","target":target})
            );
            assert!(data["parameters"][0].get("node").is_none());
            if data["revision"] != rev {
                assert_eq!(data["parameters"][0]["value"], 1.2)
            }
        }
    }
    assert_eq!(session.engine.revision(), rev + 1);
    gateway.revoke_instrument_token(&new.token);
    assert_eq!(gateway.handle(request(&new, None)).await.status(), 401);
}

#[test]
fn scoped_lease_releases_held_pad_on_revoke() {
    use crate::{
        bindings::{assign, Binding, Gesture, Live, Origin, Source, Target},
        performance::banks::{Input, Owner, Plans},
    };
    let mut s = EngineSession::new(crate::model::Project::demo()).unwrap();
    let b = Binding {
        id: "flash".into(),
        source: Source {
            device: "mpd218".into(),
            control: "P1".into(),
        },
        target: Target::Live(Live::Pad { index: 5 }),
        range: None,
        log: None,
    };
    let rev = s
        .command(assign(s.engine.project(), b).unwrap(), Some(0))
        .unwrap();
    let plans:Plans=serde_json::from_value(json!({"version":1,"devices":{"mpd218":{"pins":{},"banks":[{"id":"play","controls":{"P1":{"fixed":"flash"}}}]}}})).unwrap();
    plans.save(&mut s, rev).unwrap();
    let (tx, _rx) = mpsc::sync_channel(1);
    let gateway =
        Gateway::new(Queue::Local(tx), "1234".into(), vec![], Default::default()).unwrap();
    let grant = gateway
        .issue_instrument_token(
            "desk",
            None,
            vec![ParameterRef {
                instance: "a".into(),
                parameter: "speed".into(),
            }],
        )
        .unwrap();
    let owner = Owner {
        name: "desk",
        grant_epoch: grant.epoch,
    };
    s.open_bank_device("mpd218", owner, Some(grant.bank_lease()))
        .unwrap();
    s.refresh_bank("mpd218", owner).unwrap();
    s.bank_input(
        "mpd218",
        Input {
            control: "P1",
            origin: Origin::Input,
            grant_epoch: grant.epoch,
            epoch: s.bank_router("mpd218").unwrap().epoch(),
            sequence: 1,
            gesture: Gesture::Start { value: 1. },
            expected: s.engine.revision(),
        },
    )
    .unwrap();
    assert!(s.engine.host().pads[&5]);
    gateway.revoke_instrument_token(&grant.token);
    s.advance(0.).unwrap();
    assert!(!grant.valid());
    assert!(!s.engine.host().pads[&5]);
}
