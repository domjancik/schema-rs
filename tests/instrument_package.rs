use schema_rs::{
    engine::Command, instrument_package::Instrument, model::Project, runtime::EngineSession,
};
use serde_json::{json, Value};

const SOURCE: &str = schema_rs::instrument_package::BREATHING;

#[test]
fn synthetic_bank_transfer_remap_and_offline_panel() {
    use schema_rs::{
        bindings::{self, Gesture, Runtime},
        parameters::catalogue,
        performance::banks::{Plans, Router},
        surface,
    };
    let bundle = schema_rs::instrument_package::breathing_demo().unwrap();
    let wire = serde_json::to_string(&bundle).unwrap();
    let mut host = EngineSession::new(Project::demo()).unwrap();
    let rev = host
        .import_bundle(serde_json::from_str(&wire).unwrap(), Some(0))
        .unwrap();
    let p = host.publication().project;
    let mut plans = Plans::read(&p).unwrap().unwrap();
    let mut router = Router::new(plans.devices["mpd218"].clone(), "local", 1).unwrap();
    let mut runtime = Runtime::default();
    for id in router.switch("local", "wash-b").unwrap() {
        runtime.invalidate(&mut host, &id).unwrap();
    }
    let id = router.binding("K1").unwrap().to_owned();
    for g in [
        Gesture::Start { value: 0. },
        Gesture::Update { value: 1. },
        Gesture::Update { value: 0.5 },
        Gesture::End,
    ] {
        runtime.gesture(&mut host, &id, g, rev).unwrap();
    }
    runtime.disconnect(&mut host, "mpd218").unwrap();
    let state = host.publication();
    let items = catalogue(&state.project);
    assert_eq!(items[0].value, Some(0.25));
    assert!((items[2].value.unwrap() - 0.08_f64.sqrt()).abs() < 1e-12);
    let panel = surface::load(state.project.authoring.as_ref())
        .unwrap()
        .unwrap();
    let widgets = surface::layout(&panel, [320., 480.], |_| None).unwrap();
    let reset = surface::edit(widgets[5].node, [0., 0.], &items).unwrap();
    let rev = host.command(reset, Some(state.snapshot.revision)).unwrap();
    assert_eq!(catalogue(&host.publication().project)[2].value, Some(0.25));
    let mut list = bindings::assignments(&p).unwrap();
    for b in &mut list {
        if b.id == id {
            b.source.control = "K3".into();
        }
    }
    let bank = &mut plans.devices.get_mut("mpd218").unwrap().banks[1];
    let assignment = bank.controls.remove("K1").unwrap();
    bank.controls.insert("K3".into(), assignment);
    let rev = host
        .command(
            bindings::store(&host.publication().project, list).unwrap(),
            Some(rev),
        )
        .unwrap();
    plans.save(&mut host, rev).unwrap();
    let result = host.bundle();
    assert_eq!(result.project.content, p.content);
    assert_eq!(
        surface::load(result.project.authoring.as_ref())
            .unwrap()
            .unwrap(),
        panel
    );
    assert_eq!(Plans::read(&result.project).unwrap(), Some(plans));
    assert!(!result.project.output.enabled);
}

#[test]
fn remap_both_panels_and_reject_external_targets() {
    use schema_rs::surface;
    let i = Instrument::decode(SOURCE).unwrap();
    for (name, count) in [("compact", 2), ("performance", 3)] {
        let stack = i.panel(name, "second").unwrap();
        let widgets = surface::layout(&stack, [320., 640.], |target| {
            assert_eq!(target["instance"], "second");
            Some(0.4)
        })
        .unwrap();
        assert_eq!(widgets.len(), count);
        for widget in widgets {
            assert_eq!(widget.node.properties["Target"]["instance"], "second");
        }
    }
    let p = i.editable_pair().unwrap();
    let stack = surface::load(p.authoring.as_ref()).unwrap().unwrap();
    let widgets = surface::layout(&stack, [800., 400.], |_| None).unwrap();
    assert_eq!(widgets.len(), 6);
    assert_eq!(widgets[0].node.properties["Target"]["instance"], "wash-a");
    assert_eq!(widgets[3].node.properties["Target"]["instance"], "wash-b");
    assert!(Instrument::decode(&SOURCE.replace("\"self\"", "\"other\"")).is_err());
    assert!(Instrument::decode(
        &SOURCE.replace("\"parameter\":\"speed\"", "\"parameter\":\"missing\"")
    )
    .is_err());
    let p = Instrument::decode(&changed(|v| v["interface"]["panels"] = json!({})))
        .unwrap()
        .editable_pair()
        .unwrap();
    assert!(surface::load(p.authoring.as_ref()).unwrap().is_none());
}

fn changed(edit: impl FnOnce(&mut Value)) -> String {
    let mut v: Value = serde_json::from_str(SOURCE).unwrap();
    edit(&mut v);
    v.to_string()
}

#[test]
fn two_instances_travel_and_reexport_independently() {
    let instrument = Instrument::decode(SOURCE).unwrap();
    let bundle = instrument.example_pair().unwrap();
    let mut session = EngineSession::new(Project::demo()).unwrap();
    let revision = session.import_bundle(bundle, Some(0)).unwrap();
    let first = session.publication().project.content["fixture-1"][0]
        .as_ref()
        .unwrap()
        .root
        .id;
    session
        .command(
            Command::SetProperty {
                fixture: "fixture-1".into(),
                layer: 0,
                node: first,
                key: "Period".into(),
                value: json!(1.25),
            },
            Some(revision),
        )
        .unwrap();
    let wire = serde_json::to_string(&session.bundle()).unwrap();
    let mut target = EngineSession::new(Project::demo()).unwrap();
    target
        .import_bundle(serde_json::from_str(&wire).unwrap(), Some(0))
        .unwrap();
    let mut bundle = target.bundle();
    assert!(!bundle.project.output.enabled);
    assert_eq!(
        Instrument::extract(&bundle, "breathing")
            .unwrap()
            .encode()
            .unwrap(),
        instrument.encode().unwrap()
    );
    let next = Instrument::decode(&changed(|v| {
        v["manifest"]["version"] = json!("1.1.0");
        v["manifest"]["components"][0]["graph"]["Modify.Value.MapTo"]["Minimum"] = json!(0.2);
    }))
    .unwrap();
    next.replace_in(&mut bundle).unwrap();
    let mut reopened = EngineSession::new(Project::demo()).unwrap();
    reopened.import_bundle(bundle, Some(0)).unwrap();
    let saved = reopened.bundle();
    for (fixture, expected) in [("fixture-1", 1.25), ("fixture-2", 4.)] {
        assert_eq!(
            saved.project.content[fixture][0]
                .as_ref()
                .unwrap()
                .root
                .properties["Period"],
            expected
        );
    }
    assert_eq!(
        Instrument::extract(&saved, "breathing")
            .unwrap()
            .encode()
            .unwrap(),
        next.encode().unwrap()
    );
}

#[test]
fn failed_upgrade_and_missing_package_leave_recoverable_data() {
    let mut b = Instrument::decode(SOURCE).unwrap().example_pair().unwrap();
    let before = serde_json::to_value(&b).unwrap();
    let incompatible = Instrument::decode(&changed(|v| {
        v["interface"]["preferred_order"] = json!(["level", "speed"]);
    }))
    .unwrap();
    assert!(incompatible.replace_in(&mut b).is_err());
    assert_eq!(serde_json::to_value(&b).unwrap(), before);
    b.plugins.packages.clear();
    assert!(Instrument::extract(&b, "breathing").is_err());
    assert!(b.project.content["fixture-1"][0].is_some());
}

#[test]
fn reject_untrusted_payloads_before_install() {
    for field in [
        "port",
        "output",
        "host",
        "web",
        "permissions",
        "session",
        "executable",
    ] {
        assert!(Instrument::decode(&changed(|v| v[field] = json!(true))).is_err());
    }
    for graph in [
        json!({"Plugin.Pixel":null}),
        json!({"Script.Value":{"Code":"1"}}),
        json!({"Modify.Value.MapTo":{"Maximum":"$Level","in":[{"Script.Value":{"Code":"1"}}]}}),
        json!({"Create.Value.LFO":{"Period":"$Period"}}),
    ] {
        assert!(
            Instrument::decode(&changed(|v| v["manifest"]["components"][0]["graph"] = graph))
                .is_err()
        );
    }
    for order in [
        json!(["speed", "speed"]),
        json!(["level"]),
        json!(["level", "unknown"]),
    ] {
        assert!(
            Instrument::decode(&changed(|v| v["interface"]["preferred_order"] = order)).is_err()
        );
    }
    assert!(Instrument::decode(&changed(|v| v["interface"]["version"] = json!(2))).is_err());
    assert!(Instrument::decode(&" ".repeat(1_048_577)).is_err());
}

#[test]
fn editable_pair_matches_component_and_keeps_public_ids() {
    use schema_rs::parameters::{catalogue, ParameterEdit};
    let instrument = Instrument::decode(SOURCE).unwrap();
    let mut linked = EngineSession::new(Project::demo()).unwrap();
    linked
        .import_bundle(instrument.example_pair().unwrap(), Some(0))
        .unwrap();
    let mut native = EngineSession::new(instrument.editable_pair().unwrap()).unwrap();
    for dt in [0.0, 0.03, 0.12, 0.2] {
        let a = linked.advance(dt).unwrap();
        let b = native.advance(dt).unwrap();
        for idx in [0, 1] {
            assert!(a.snapshot.fixtures[idx].result.value.is_some());
            assert_eq!(
                a.snapshot.fixtures[idx].result,
                b.snapshot.fixtures[idx].result
            );
        }
    }
    let frame = native.publication();
    let controls = catalogue(&frame.project);
    assert_eq!(controls.len(), 4);
    assert_eq!(controls[0].reference.parameter, "speed");
    assert_ne!(
        controls[0].reference.instance,
        controls[2].reference.instance
    );
    assert_eq!(controls[0].unit, "Hz");
    let reference = controls[0].reference.clone();
    native
        .edit_parameter(
            ParameterEdit::Set {
                reference: reference.clone(),
                value: 1.2,
            },
            frame.snapshot.revision,
        )
        .unwrap();
    let saved = serde_json::to_string(&native.bundle()).unwrap();
    let mut target = EngineSession::new(Project::demo()).unwrap();
    target
        .import_bundle(serde_json::from_str(&saved).unwrap(), Some(0))
        .unwrap();
    let frame = target.publication();
    let restored = catalogue(&frame.project);
    assert_eq!(restored[0].reference, reference);
    assert_eq!(restored[0].value, Some(1.2));
    assert_eq!(restored[2].value, Some(0.25));
    assert!(target.bundle().plugins.packages.is_empty());
}

#[test]
fn replacement_is_revision_checked_preserves_panel_and_undo() {
    use schema_rs::parameters::{catalogue, ParameterEdit};
    let original = Instrument::decode(SOURCE).unwrap();
    let mut host = EngineSession::new(original.editable_pair().unwrap()).unwrap();
    let first = catalogue(&host.publication().project)[0].reference.clone();
    let rev = host
        .edit_parameter(
            ParameterEdit::Set {
                reference: first,
                value: 1.2,
            },
            0,
        )
        .unwrap();
    let next = Instrument::decode(&changed(|v| {
        v["manifest"]["components"][0]["graph"]["Modify.Value.MapTo"]["Minimum"] = json!(0.15);
    }))
    .unwrap();
    let before = host.publication().project;
    assert!(next.replace_editable(&mut host, "wash-a", 0).is_err());
    assert!(next.replace_editable(&mut host, "missing", rev).is_err());
    let rev = next.replace_editable(&mut host, "wash-a", rev).unwrap();
    let after = host.publication().project;
    assert_eq!(catalogue(&before), catalogue(&after));
    assert_eq!(before.authoring, after.authoring);
    assert_eq!(before.content["fixture-2"], after.content["fixture-2"]);
    assert_eq!(
        after.content["fixture-1"][0]
            .as_ref()
            .unwrap()
            .root
            .properties["Minimum"],
        0.15
    );
    host.command(Command::Undo, Some(rev)).unwrap();
    assert_eq!(before, host.publication().project);
}

#[test]
fn firefly_colony_controls_drive_real_flashes_and_surfaces() {
    use schema_rs::{
        instrument_package::{firefly_demo, FIREFLY},
        parameters::{catalogue, ParameterEdit},
        surface,
    };
    let package = Instrument::decode(FIREFLY).unwrap();
    for (name, count) in [("compact", 6), ("performance", 6)] {
        let p = package.editable_pair_with_panel(name).unwrap();
        let stack = surface::load(p.authoring.as_ref()).unwrap().unwrap();
        let views = surface::layout(&stack, [350., 600.], |_| Some(0.4)).unwrap();
        assert_eq!(views.len(), count);
        assert_eq!(
            views[0].node.behavior,
            if name == "compact" {
                "Slider"
            } else {
                "XY Pad"
            }
        );
        let items = catalogue(&p);
        let cmd = surface::edit(views[3].node, [0.2, 0.9], &items).unwrap();
        let mut host = EngineSession::new(p).unwrap();
        host.command(cmd, Some(0)).unwrap();
        let edited = catalogue(&host.publication().project);
        assert_eq!(items[..3], edited[..3]);
        assert_eq!(edited[3].value, Some(0.2));
        if name == "performance" {
            assert_eq!(edited[4].value, Some(0.9));
        }
    }
    assert!(package.editable_pair_with_panel("unknown").is_err());
    let bundle = firefly_demo().unwrap();
    let mut host = EngineSession::new(Project::demo()).unwrap();
    let mut rev = host.import_bundle(bundle, Some(0)).unwrap();
    let items = catalogue(&host.publication().project);
    assert_eq!(items.len(), 6);
    for (idx, value) in [(0, 1.), (1, 0.), (2, 0.75), (3, 0.)] {
        rev = host
            .edit_parameter(
                ParameterEdit::Set {
                    reference: items[idx].reference.clone(),
                    value,
                },
                rev,
            )
            .unwrap();
    }
    let mut values = Vec::new();
    for _ in 0..100 {
        let f = host.advance(0.02).unwrap();
        values.push(f.snapshot.fixtures[0].result.value.unwrap());
        assert_eq!(f.snapshot.fixtures[1].result.value, Some(0.));
    }
    assert!(values.iter().any(|v| *v > 0.5));
    assert!(values.windows(2).any(|w| w[1] < w[0] && w[1] > 0.));
    assert!(values.windows(2).filter(|w| w[1] > w[0]).count() > 2);
}
