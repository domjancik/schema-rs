use schema_rs::{
    engine::{Command, Engine},
    model::Project,
};
use serde_json::{json, Value};

fn project(capacity: usize) -> Value {
    let mut p = serde_json::to_value(Project::demo()).unwrap();
    p["fixtures"].as_array_mut().unwrap().truncate(1);
    p["content"]
        .as_object_mut()
        .unwrap()
        .retain(|id, _| id == "fixture-1");
    p["output"]["channels_per_universe"] = json!(capacity);
    p["fixtures"][0]["pixel_positions"] = json!(vec![[0.; 3]; 360]);
    p["content"]["fixture-1"][0] = serde_json::to_value(
        schema_rs::scenic::parse("name: Red\nstack:\n  Create.Color.Color: {Color: '#ff0000'}\n")
            .unwrap(),
    )
    .unwrap();
    p
}

#[test]
fn wled_rgb_spills_at_510_and_leaves_padding_zero() {
    let p: Project = serde_json::from_value(project(510)).unwrap();
    let mut e = Engine::new(p).unwrap();
    e.tick(0.);
    let s = e.snapshot();
    assert!(s.diagnostics.is_empty(), "{:?}", s.diagnostics);
    assert_eq!(s.universes.len(), 3);
    for u in 0..2 {
        assert_eq!(&s.universes[&u][507..], &[255, 0, 0, 0, 0]);
    }
    assert_eq!(&s.universes[&2][..6], &[255, 0, 0, 255, 0, 0]);
    assert!(s.universes[&2][60..].iter().all(|v| *v == 0));
}

#[test]
fn raw_512_can_split_rgb_at_boundary_and_respects_start_channel() {
    let mut p = project(512);
    p["fixtures"][0]["address"] = json!(512);
    let mut e = Engine::new(serde_json::from_value(p).unwrap()).unwrap();
    e.tick(0.);
    let s = e.snapshot();
    assert_eq!(s.universes[&0][511], 255);
    assert_eq!(&s.universes[&1][..5], &[0, 0, 255, 0, 0]);
}

#[test]
fn whole_spill_footprint_collisions_and_universe_overflow_are_rejected() {
    let mut p = project(510);
    let mut other = p["fixtures"][0].clone();
    other["id"] = json!("other");
    other["pixel_positions"] = json!([[0., 0., 0.]]);
    other["universe"] = json!(2);
    other["address"] = json!(58);
    p["fixtures"].as_array_mut().unwrap().push(other);
    p["content"]["other"] = json!([null]);
    assert!(serde_json::from_value::<Project>(p.clone())
        .unwrap()
        .validate()
        .unwrap_err()
        .contains("collision"));
    p["fixtures"][1]["address"] = json!(61);
    serde_json::from_value::<Project>(p.clone())
        .unwrap()
        .validate()
        .unwrap();
    p["fixtures"][0]["universe"] = json!(32767);
    assert!(serde_json::from_value::<Project>(p)
        .unwrap()
        .validate()
        .is_err());
}

#[test]
fn independent_destinations_reuse_universes_and_keep_default_capture_separate() {
    let mut p = project(510);
    p["output"]["destinations"] = json!({"left":{"target":"127.0.0.1:16001","channels_per_universe":510},"right":{"target":"127.0.0.1:16002","channels_per_universe":510}});
    p["fixtures"][0]["output"] = json!("left");
    let mut other = p["fixtures"][0].clone();
    other["id"] = json!("other");
    other["output"] = json!("right");
    p["fixtures"].as_array_mut().unwrap().push(other);
    p["content"]["other"] = p["content"]["fixture-1"].clone();
    let mut e = Engine::new(serde_json::from_value(p.clone()).unwrap()).unwrap();
    e.tick(0.);
    let s = serde_json::to_value(e.snapshot()).unwrap();
    assert_eq!(s["destination_universes"]["left"]["2"][0], json!(255));
    assert_eq!(s["destination_universes"]["right"]["2"][0], json!(255));
    assert!(s["universes"].as_object().unwrap().is_empty());
    let before = e.project().clone();
    let mut cfg = before.output.clone();
    cfg = serde_json::from_value({
        let mut v = serde_json::to_value(cfg).unwrap();
        v["destinations"]["left"]["channels_per_universe"] = json!(2);
        v
    })
    .unwrap();
    assert!(e.apply(Command::SetOutput { config: cfg }).is_err());
    assert_eq!(e.project(), &before);
    p["fixtures"][1]["output"] = json!("left");
    assert!(serde_json::from_value::<Project>(p)
        .unwrap()
        .validate()
        .is_err());
}

#[test]
fn six_controllers_eighteen_logical_strips_use_seven_universes_each() {
    let mut p = project(512);
    p["fixtures"] = json!([]);
    p["content"] = json!({});
    let template = project(510)["fixtures"][0].clone();
    let stack = project(510)["content"]["fixture-1"].clone();
    for controller in 0..6 {
        let route = format!("wled-{controller}");
        p["output"]["destinations"][&route] =
            json!({"target":format!("127.0.0.1:{}",16100+controller),"channels_per_universe":510});
        for strip in 0..3 {
            let mut f = template.clone();
            let id = format!("{route}-{strip}");
            let offset = strip * 360 * 3;
            f["id"] = json!(id);
            f["output"] = json!(route);
            f["universe"] = json!(1 + offset / 510);
            f["address"] = json!(1 + offset % 510);
            p["fixtures"].as_array_mut().unwrap().push(f);
            p["content"][&id] = stack.clone();
        }
    }
    let mut e = Engine::new(serde_json::from_value(p).unwrap()).unwrap();
    e.tick(0.);
    let s = serde_json::to_value(e.snapshot()).unwrap();
    assert!(e.snapshot().diagnostics.is_empty());
    for c in 0..6 {
        let u = &s["destination_universes"][format!("wled-{c}")];
        assert_eq!(u.as_object().unwrap().len(), 7);
        assert_eq!(u["7"][179], json!(0));
        assert_eq!(u["7"][177], json!(255));
        assert_eq!(u["7"][180], json!(0));
    }
}

#[test]
fn routed_sender_delivers_distinct_frames_to_two_loopback_receivers() {
    use std::{net::UdpSocket, time::Duration};
    let a = UdpSocket::bind("127.0.0.1:0").unwrap();
    let b = UdpSocket::bind("127.0.0.1:0").unwrap();
    for socket in [&a, &b] {
        socket
            .set_read_timeout(Some(Duration::from_secs(1)))
            .unwrap();
    }
    let mut p = project(510);
    p["output"]["target"] = json!(a.local_addr().unwrap().to_string());
    p["output"]["destinations"] = json!({"second":{"target":b.local_addr().unwrap().to_string(),"channels_per_universe":510}});
    let mut other = p["fixtures"][0].clone();
    other["id"] = json!("other");
    other["output"] = json!("second");
    p["fixtures"].as_array_mut().unwrap().push(other);
    p["content"]["other"] = serde_json::to_value(vec![Some(
        schema_rs::scenic::parse("name: Blue\nstack:\n  Create.Color.Color: {Color: '#0000ff'}\n")
            .unwrap(),
    )])
    .unwrap();
    let mut e = Engine::new(serde_json::from_value(p).unwrap()).unwrap();
    e.tick(0.);
    let mut sender = schema_rs::artnet::Sender::new().unwrap();
    sender
        .send_frame(&e.project().output, &e.snapshot())
        .unwrap();
    for (socket, color) in [(&a, [255, 0, 0]), (&b, [0, 0, 255])] {
        for universe in 0..3 {
            let mut bytes = [0; 530];
            let n = socket.recv(&mut bytes).unwrap();
            assert_eq!(n, 530);
            assert_eq!(&bytes[..8], b"Art-Net\0");
            assert_eq!(&bytes[14..16], &(universe as u16).to_le_bytes());
            assert_eq!(&bytes[18..21], &color);
            assert_eq!(&bytes[528..530], &[0, 0]);
        }
    }
}

#[test]
fn missing_routes_duplicate_endpoints_and_invalid_packing_are_errors() {
    let mut p = project(510);
    p["fixtures"][0]["output"] = json!("missing");
    assert!(serde_json::from_value::<Project>(p.clone())
        .unwrap()
        .validate()
        .unwrap_err()
        .contains("Unknown output"));
    p["fixtures"][0]["output"] = json!("");
    p["output"]["destinations"] =
        json!({"same":{"target":p["output"]["target"],"channels_per_universe":510}});
    assert!(serde_json::from_value::<Project>(p.clone())
        .unwrap()
        .validate()
        .is_err());
    p["output"]["destinations"] = json!({});
    p["fixtures"][0]["address"] = json!(511);
    assert!(serde_json::from_value::<Project>(p.clone())
        .unwrap()
        .validate()
        .is_err());
    p["fixtures"][0]["address"] = json!(1);
    p["output"]["channels_per_universe"] = json!(511);
    assert!(serde_json::from_value::<Project>(p)
        .unwrap()
        .validate()
        .is_err());
}

#[test]
fn route_edits_roundtrip_session_history_and_old_files_keep_default_output() {
    // The repository's historical fixture is exercised by storage_migrations; build a fresh legacy-shaped project here.
    let mut legacy = serde_json::to_value(Project::demo()).unwrap();
    legacy["output"]
        .as_object_mut()
        .unwrap()
        .remove("destinations");
    legacy["output"]
        .as_object_mut()
        .unwrap()
        .remove("channels_per_universe");
    for f in legacy["fixtures"].as_array_mut().unwrap() {
        f.as_object_mut().unwrap().remove("output");
    }
    let legacy: Project = serde_json::from_value(legacy).unwrap();
    legacy.validate().unwrap();
    assert!(legacy.output.destinations.is_empty());
    assert_eq!(legacy.output.channels_per_universe, 512);
    let mut e = Engine::new(legacy.clone()).unwrap();
    let mut config = serde_json::to_value(&legacy.output).unwrap();
    config["destinations"] =
        json!({"wled":{"target":"127.0.0.1:16001","channels_per_universe":510}});
    e.apply(Command::SetOutput {
        config: serde_json::from_value(config).unwrap(),
    })
    .unwrap();
    let mut f = e.project().fixtures[0].clone();
    f.output = "wled".into();
    e.apply(Command::SetFixture { fixture: f }).unwrap();
    let desired = e.project().clone();
    let bytes = serde_json::to_vec(&e.checkpoint()).unwrap();
    let mut restored = Engine::from_session(schema_rs::session::decode(&bytes).unwrap()).unwrap();
    assert_eq!(restored.project(), &desired);
    restored.apply(Command::Undo).unwrap();
    assert!(restored.project().fixtures[0].output.is_empty());
    restored.apply(Command::Undo).unwrap();
    assert_eq!(restored.project(), &legacy);
    restored.apply(Command::Redo).unwrap();
    restored.apply(Command::Redo).unwrap();
    assert_eq!(restored.project(), &desired);
}

#[test]
fn reversed_pixel_order_and_custom_model_slots_survive_spillover() {
    let mut p: Project = serde_json::from_value(project(510)).unwrap();
    p.content.get_mut("fixture-1").unwrap()[0] = Some(
        schema_rs::scenic::parse("name: Spectrum\nstack:\n  Create.Color.Pixel.Rainbow: {}\n")
            .unwrap(),
    );
    p.fixtures[0].pixel_reverse = true;
    let mut e = Engine::new(p).unwrap();
    e.tick(0.);
    let s = e.snapshot();
    let f = &s.fixtures[0];
    let expected = schema_rs::output_design::encode(e.project(), &f.fixture, &f.result, false, 1.);
    assert_ne!(&expected[..3], &expected[507..510]);
    let captured: Vec<_> = (0..3)
        .flat_map(|u| s.universes[&u][..510].iter().copied())
        .take(1080)
        .collect();
    assert_eq!(captured, expected);
    let mut p: Project = serde_json::from_value(project(512)).unwrap();
    p.fixtures[0].dmx_model = Some("uv-cob".into());
    p.fixtures[0].address = 512;
    let mut e = Engine::new(p).unwrap();
    e.tick(0.);
    let s = e.snapshot();
    assert_eq!(s.universes[&0][511], 85); // red fallback Value is mean RGB = 1/3
    assert_eq!(&s.universes[&1][..4], &[0, 85, 0, 85]);
}
