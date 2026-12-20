use schema_rs::{
    model::{Authoring, Node, Project},
    runtime::EngineSession,
    scenic,
};
use serde_json::{json, Value};

#[test]
fn dim_has_one_control_and_preserves_legacy_precedence() {
    let defaults = scenic::defaults("Modify.Color.Dim").unwrap();
    assert_eq!(defaults.len(), 1);
    assert_eq!(defaults["Value"], 1.);
    for (value, expected) in [(1., 0.3), (0.7, 0.7), (0., 0.)] {
        let s = scenic::parse(&format!(
            "name: Mixed\nstack:\n  Modify.Color.Dim: {{Value: {value}, Amount: 0.3}}"
        ))
        .unwrap();
        assert_eq!(s.root.properties["Value"], expected);
        assert!(!scenic::encode(&s).unwrap().contains("Amount"));
    }
    let n:Node=serde_json::from_value(json!({"behavior":"Modify.Color.Dim","id":1,
        "properties":{"Amount":0.2,"Value":1.0},
        "drivers":{"Amount":{"id":2,"behavior":"Create.Value"},"Value":{"id":3,"behavior":"Create.Value"}},
        "driver_ranges":{"Amount":[0,0.5],"Value":[1,0]}})).unwrap();
    assert_eq!(n.drivers["Value"].id, 3);
    assert_eq!(n.driver_ranges["Value"], [1., 0.]);
    assert!(!serde_json::to_string(&n).unwrap().contains("Amount"));
}

#[test]
fn legacy_show_migrates_only_known_dim_fields() {
    let stack = json!({"name":"Amount","root":{"id":1,"behavior":"Modify.Color.Dim","properties":{"Amount":0.6,"Value":1.0}}});
    let controls = json!([{"links":[{"behavior":"Modify.Color.Dim","field":"prop:Amount"},{"behavior":"Modify.Color.Dim","field":"min:Amount"},{"behavior":"Modify.Color.Dim","field":"max:Amount"},{"behavior":"Custom","field":"prop:Amount"}]}]);
    let a:Authoring=serde_json::from_value(json!({"version":1,"show":{"original":{"a":stack},"manual":{"b":stack},"cues":[{"items":{"a":stack,"b":{"layers":[stack,null]}},"controls":controls}],"controls":controls,"extra":stack}})).unwrap();
    let mut show = a.show.unwrap();
    for s in [
        &show["manual"]["b"],
        &show["original"]["a"],
        &show["cues"][0]["items"]["a"],
        &show["cues"][0]["items"]["b"]["layers"][0],
    ] {
        assert_eq!(s["root"]["properties"], json!({"Value":0.6}));
        assert_eq!(s["name"], "Amount");
    }
    for c in [&show["controls"], &show["cues"][0]["controls"]] {
        for (i, k) in ["prop:Value", "min:Value", "max:Value", "prop:Amount"]
            .iter()
            .enumerate()
        {
            assert_eq!(c[0]["links"][i]["field"], *k);
        }
    }
    assert_eq!(show["extra"], stack);
    let copy = show.clone();
    schema_rs::model::normalize_show(&mut show);
    assert_eq!(show, copy);
}

#[test]
fn session_preserves_latches_history_and_first_frame() {
    let mut p = Project::demo();
    p.output.enabled = false;
    let mut host = EngineSession::new(p).unwrap();
    host.advance(0.23).unwrap();
    let mut raw: Value = serde_json::from_slice(&host.encode_session().unwrap()).unwrap();
    let expected = host.advance(0.).unwrap().snapshot.universes.clone();
    let mut count = 0;
    for (id, layers) in raw["project"]["content"].as_object_mut().unwrap() {
        let root = &mut layers[0]["root"];
        if root["behavior"] != "Modify.Color.Dim" {
            continue;
        }
        let driver = root["drivers"]
            .as_object_mut()
            .unwrap()
            .remove("Value")
            .unwrap();
        root["drivers"]["Amount"] = driver;
        root["properties"]["Amount"] = json!(1.);
        root["driver_ranges"] = json!({"Amount":[0.,1.]});
        count += 1;
        assert!(!id.is_empty());
    }
    assert!(count > 0);
    let mut latches = 0;
    for state in raw["states"].as_object_mut().unwrap().values_mut() {
        if let Some(v) = state["driven"].as_object_mut().unwrap().remove("Value") {
            state["driven"]["Amount"] = v;
            latches += 1;
        }
    }
    assert_eq!(latches, count);
    raw["undo"] = json!([raw["project"]]);
    raw["redo"] = raw["undo"].clone();
    raw["checkpoints"] = json!({"old":raw["project"]});
    let mut restored = EngineSession::decode_session(&serde_json::to_vec(&raw).unwrap()).unwrap();
    assert_eq!(restored.advance(0.).unwrap().snapshot.universes, expected);
    let saved = String::from_utf8(restored.encode_session().unwrap()).unwrap();
    assert!(!saved.contains("Amount"));
    let saved: Value = serde_json::from_str(&saved).unwrap();
    assert_eq!(saved["checkpoints"]["old"], saved["undo"][0]);
    assert_eq!(saved["redo"][0], saved["project"]);
    assert_eq!(
        saved["project"]["content"]["fixture-1"][0]["root"]["driver_ranges"]["Value"],
        json!([0., 1.])
    );
}
