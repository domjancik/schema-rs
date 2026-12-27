use schema_rs::{
    engine::Command,
    instrument_package::{firefly_demo, Instrument, BREATHING},
    parameters::{catalogue, ParameterEdit},
    runtime::EngineSession,
    surface,
};
use serde_json::{json, Value};

#[test]
fn export_native_edits_from_second_copy_after_transfer() {
    use schema_rs::{bindings, model::Project, performance::banks::Plans};
    let mut demo = firefly_demo().unwrap();
    let mut session = EngineSession::new(demo.project.clone()).unwrap();
    let c = catalogue(&demo.project);
    let density = c[3].reference.clone();
    let mut bindings = bindings::assignments(&demo.project).unwrap();
    let mut plans = Plans::read(&demo.project).unwrap().unwrap();
    let bank = &mut plans.devices.get_mut("mpd218").unwrap().banks[1];
    let assignment = bank.controls.remove("K1").unwrap();
    bank.controls.insert("K4".into(), assignment);
    let control = bindings
        .iter_mut()
        .find(|b| b.target == bindings::Target::Public(density.clone()))
        .unwrap();
    control.source.control = "K4".into();
    let rev = session
        .command(
            bindings::store(&demo.project, bindings.clone()).unwrap(),
            Some(0),
        )
        .unwrap();
    let mut rev = plans.save(&mut session, rev).unwrap();
    for edit in [
        ParameterEdit::Set {
            reference: density.clone(),
            value: 0.49,
        },
        ParameterEdit::Rename {
            reference: density.clone(),
            label: "Fireflies".into(),
        },
        ParameterEdit::Reorder {
            reference: density,
            order: 1,
        },
    ] {
        rev = session.edit_parameter(edit, rev).unwrap();
    }
    session
        .command(
            Command::SetProperty {
                fixture: c[3].fixture.clone(),
                layer: c[3].layer,
                node: c[3].owner,
                key: "Attack".into(),
                value: json!(0.14),
            },
            Some(rev),
        )
        .unwrap();
    demo = session.bundle();
    let mut panel = surface::load(demo.project.authoring.as_ref())
        .unwrap()
        .unwrap();
    panel.root.children[0].children[1].children.swap(1, 2);
    demo.project.authoring = Some(surface::store(demo.project.authoring.as_ref(), panel).unwrap());
    let saved = serde_json::to_string(&demo).unwrap();
    let mut second_machine = EngineSession::new(Project::demo()).unwrap();
    second_machine
        .import_bundle(serde_json::from_str(&saved).unwrap(), Some(0))
        .unwrap();
    let reopened = second_machine.publication();
    assert_eq!(bindings::assignments(&reopened.project).unwrap(), bindings);
    assert_eq!(Plans::read(&reopened.project).unwrap(), Some(plans));
    assert!(!reopened.project.output.enabled);
    let exported = Instrument::from_editable(&reopened.project, "wash-b")
        .unwrap()
        .encode()
        .unwrap();
    for text in [
        "mpd218",
        "wash-a",
        "wash-b",
        "instrument_banks",
        "fixture-2",
        "output",
    ] {
        assert!(!exported.contains(text), "{text}");
    }
    let package = Instrument::decode(&exported).unwrap();
    let pair = package.editable_pair().unwrap();
    let items = catalogue(&pair);
    assert_eq!(items.len(), 6);
    assert_eq!(items[0].reference.parameter, "scatter");
    for n in [1, 4] {
        assert_eq!(items[n].label, "Fireflies");
        assert_eq!(items[n].default, 0.49);
        assert_eq!(items[n].value, Some(0.49));
        assert_eq!(
            pair.content[&items[n].fixture][0]
                .as_ref()
                .unwrap()
                .root
                .properties["Attack"],
            0.14
        );
    }
    let surface = package.panel("performance", "new").unwrap();
    let widgets = surface::layout(&surface, [400., 350.], |_| Some(0.5)).unwrap();
    assert_eq!(widgets.len(), 3);
    assert_eq!(widgets[1].node.behavior, "Button");
    assert_eq!(widgets[1].node.properties["Target"]["instance"], "new");
    assert!(package.panel("compact", "new").is_ok());
    let second = Instrument::from_editable(&pair, "wash-a")
        .unwrap()
        .encode()
        .unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&second).unwrap(),
        serde_json::from_str::<Value>(&exported).unwrap()
    );
}

#[test]
fn breathing_export_converts_hz_once_and_fails_closed_on_lossy_graphs() {
    let source = Instrument::decode(BREATHING).unwrap();
    let mut p = source.editable_pair_with_panel("compact").unwrap();
    let root = &mut p.content.get_mut("fixture-1").unwrap()[0]
        .as_mut()
        .unwrap()
        .root;
    root.children[0]
        .properties
        .insert("Period".into(), json!(1. / 1.2));
    root.children[0].properties.insert("Type".into(), json!(1));
    root.properties.insert("Minimum".into(), json!(0.17));
    let exported = Instrument::from_editable(&p, "wash-a").unwrap();
    let pair = exported.editable_pair().unwrap();
    assert_eq!(catalogue(&pair)[0].value, Some(1.2));
    let n = &pair.content["fixture-1"][0].as_ref().unwrap().root;
    assert_eq!(n.properties["Minimum"], 0.17);
    assert_eq!(n.children[0].properties["Type"], 1);
    assert!(exported.panel("compact", "new").is_ok());
    assert!(exported.panel("performance", "new").is_ok());
    assert!(Instrument::from_editable(&p, "missing").is_err());
    let mut broken = p.clone();
    broken.content.get_mut("fixture-1").unwrap()[0]
        .as_mut()
        .unwrap()
        .root
        .children
        .clear();
    assert!(Instrument::from_editable(&broken, "wash-a").is_err());
    let mut driven = p.clone();
    driven.content.get_mut("fixture-1").unwrap()[0]
        .as_mut()
        .unwrap()
        .root
        .drivers
        .insert(
            "Minimum".into(),
            schema_rs::scenic::new_node("Create.Value", 50).unwrap(),
        );
    assert!(Instrument::from_editable(&driven, "wash-a").is_err());
    let mut panel = surface::load(p.authoring.as_ref()).unwrap().unwrap();
    let target = &mut panel.root.children[0].children[0].children[0];
    target.drivers.insert(
        "Level".into(),
        surface::parse(schema_rs::surface::EXAMPLE)
            .unwrap()
            .root
            .children[0]
            .children[0]
            .children[0]
            .drivers["Level"]
            .clone(),
    );
    panel.root.reidentify(&mut 1);
    panel.root.children[0].children[0].children[0]
        .drivers
        .get_mut("Level")
        .unwrap()
        .properties
        .get_mut("Target")
        .unwrap()["instance"] = json!("wash-b");
    p.authoring = Some(surface::store(p.authoring.as_ref(), panel).unwrap());
    assert!(Instrument::from_editable(&p, "wash-a").is_err());
}

#[test]
fn no_panel_preserves_component_identity_and_opaque_public_id() {
    let mut data: Value = serde_json::from_str(BREATHING).unwrap();
    let i = &mut data["interface"];
    i.as_object_mut().unwrap().remove("panels");
    for name in ["properties", "definitions"] {
        let item = i[name].as_object_mut().unwrap().remove("speed").unwrap();
        i[name]["breathing.speed"] = item;
    }
    i["preferred_order"][0] = json!("breathing.speed");
    let project = Instrument::decode(&data.to_string())
        .unwrap()
        .editable_pair()
        .unwrap();
    let exported: Value = serde_json::from_str(
        &Instrument::from_editable(&project, "wash-a")
            .unwrap()
            .encode()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(exported["manifest"]["id"], "breathing");
    assert_eq!(
        exported["interface"]["properties"]["breathing.speed"],
        "Period"
    );
    assert!(exported["interface"].get("panels").is_none());
}

#[test]
fn scatter_changes_flash_timing_and_decay_changes_the_tail() {
    fn trace(scatter: f64, decay: f64) -> Vec<f64> {
        let mut host = EngineSession::new(firefly_demo().unwrap().project).unwrap();
        let items = catalogue(&host.publication().project);
        let mut rev = 0;
        for (d, value) in items.iter().zip([1., scatter, decay]) {
            rev = host
                .edit_parameter(
                    ParameterEdit::Set {
                        reference: d.reference.clone(),
                        value,
                    },
                    rev,
                )
                .unwrap();
        }
        (0..140)
            .map(|_| {
                host.advance(0.02).unwrap().snapshot.fixtures[0]
                    .result
                    .value
                    .unwrap()
            })
            .collect()
    }
    let regular = trace(0., 0.06);
    let scattered = trace(0.8, 0.06);
    let long = trace(0., 1.);
    assert!(long[10] > regular[10] + 0.3);
    let flashes = |v: &[f64]| {
        v.windows(2)
            .enumerate()
            .filter_map(|(i, w)| (w[0] < 0.4 && w[1] >= 0.4).then_some(i))
            .collect::<Vec<_>>()
    };
    assert!(flashes(&regular).len() >= 4);
    assert_ne!(flashes(&regular), flashes(&scattered));
}
