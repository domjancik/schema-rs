use super::*;
use crate::scenic;

#[test]
fn independent_views_and_script() {
    let stack = parse(EXAMPLE).unwrap();
    let script = scenic::encode(&stack).unwrap();
    assert_eq!(stack, parse(&script).unwrap());
    assert!(scenic::parse(&script).is_err());
    let before = serde_json::to_value(&stack).unwrap();
    let wide = layout(&stack, [800., 400.], |t| {
        (t["parameter"] == "speed").then_some(0.7)
    })
    .unwrap();
    let small = layout(&stack, [200., 300.], |_| None).unwrap();
    assert_eq!(wide.len(), 3);
    assert_eq!(wide[0].bounds, [0., 0., 400., 200.]);
    assert_eq!(wide[0].level, Some(0.7));
    assert_eq!(small[0].level, None);
    assert_eq!(small[1].bounds, [0., 150., 100., 150.]);
    assert_eq!(wide[2].bounds, [400., 0., 400., 400.]);
    assert_eq!(wide[2].position([900., 300.]), [1., 0.25]);
    assert_eq!(before, serde_json::to_value(stack).unwrap());
}
#[test]
fn reject_ambiguous_or_unsupported_blocks() {
    for bad in [
        EXAMPLE.replace("Slider", "Script.Value"),
        EXAMPLE.replace("Action: reset", "Action: send"),
        EXAMPLE.replace("parameter: y", "parameter: x"),
        EXAMPLE.replace("Read:", "Row:"),
        EXAMPLE.replace("Row:", "Button:"),
        EXAMPLE.replace("instance: wash-a", "label: speed"),
    ] {
        assert!(parse(&bad).is_err(), "{bad}");
    }
    let mut s = parse(EXAMPLE).unwrap();
    s.root.children[0].id = s.root.id;
    assert!(layout(&s, [200., 100.], |_| None).is_err());
}

#[test]
fn revision_history_and_headless_parity() {
    use crate::{engine::Command, model::Project, runtime::EngineSession};
    let project = Project::demo();
    let mut baseline = EngineSession::new(project.clone()).unwrap();
    let mut session = EngineSession::new(project).unwrap();
    let rev = session.engine.revision();
    let mut a = store(None, parse(EXAMPLE).unwrap()).unwrap();
    a.extra.insert("unrelated".into(), json!({"data":42}));
    let a = store(Some(&a), parse(EXAMPLE).unwrap()).unwrap();
    assert_eq!(a.extra["unrelated"]["data"], 42);
    let next = session
        .command(Command::SetAuthoring { authoring: Some(a) }, Some(rev))
        .unwrap();
    assert!(session.command(Command::Undo, Some(rev)).is_err());
    let raw = serde_json::to_string(session.engine.project()).unwrap();
    let restored: Project = serde_json::from_str(&raw).unwrap();
    let stack = load(restored.authoring.as_ref()).unwrap().unwrap();
    for size in [[1280., 720.], [320., 480.]] {
        layout(&stack, size, |_| None).unwrap();
    }
    let expected = baseline.advance(0.02).unwrap().snapshot;
    let actual = session.advance(0.02).unwrap().snapshot;
    assert_eq!(expected.frame, actual.frame);
    assert_eq!(expected.time, actual.time);
    assert_eq!(expected.universes, actual.universes);
    assert_eq!(json!(expected.fixtures), json!(actual.fixtures));
    session.command(Command::Undo, Some(next)).unwrap();
    assert!(load(session.engine.project().authoring.as_ref())
        .unwrap()
        .is_none());
}

#[test]
fn remap_only_owned_references() {
    let mut s = parse(EXAMPLE).unwrap();
    s.root.find_mut(7).unwrap().properties.get_mut("X").unwrap()["instance"] = json!("external");
    remap_instance(&mut s, "wash-a", "wash-b").unwrap();
    assert_eq!(
        s.root.find(4).unwrap().properties["Target"]["instance"],
        "wash-b"
    );
    assert_eq!(
        s.root.find(5).unwrap().properties["Target"]["instance"],
        "wash-b"
    );
    assert_eq!(
        s.root.find(7).unwrap().properties["X"]["instance"],
        "external"
    );
}

#[test]
fn profile_geometry_and_public_gestures() {
    use crate::{
        bindings::Profile,
        engine::Command,
        model::Project,
        parameters::{catalogue, Definition, ParameterEdit},
        runtime::EngineSession,
    };
    let profile = Profile::mpd218();
    let grid = replica(&profile, [600., 400.]).unwrap();
    assert_eq!(grid.len(), 22);
    assert_eq!(grid[0].bounds, [0., 0., 100., 100.]);
    assert_eq!(grid[6].bounds, [200., 300., 100., 100.]);
    assert_eq!(grid[6].control.id, "P1");
    assert_eq!(replica(&Profile::lpd8(), [800., 200.]).unwrap().len(), 16);
    let p = Project::demo();
    let root = &p.content["fixture-1"][0].as_ref().unwrap().root;
    let stack = parse(EXAMPLE).unwrap();
    let slider = stack.root.find(4).unwrap();
    let expose = ParameterEdit::Expose {
        reference: target(&slider.properties["Target"]).unwrap(),
        fixture: "fixture-1".into(),
        layer: 0,
        owner: root.id,
        node: root.drivers["Value"].children[0].children[0].id,
        definition: Definition::breathing_speed(),
    };
    let mut session = EngineSession::new(p).unwrap();
    let mut rev = session.edit_parameter(expose, 0).unwrap();
    let read = |s: &EngineSession| catalogue(s.engine.project());
    let slider_command = edit(slider, [0.5, 0.], &read(&session)).unwrap();
    rev = session.command(slider_command, Some(rev)).unwrap();
    let d = read(&session).remove(0);
    assert!((d.value.unwrap() - 0.02_f64.sqrt()).abs() < 1e-10);
    assert!((level(&d).unwrap() - 0.5).abs() < 1e-10);
    assert!(edit(stack.root.find(7).unwrap(), [0., 1.], &read(&session)).is_err());
    let button = edit(stack.root.find(6).unwrap(), [0., 1.], &read(&session)).unwrap();
    rev = session.command(button, Some(rev)).unwrap();
    assert_eq!(read(&session)[0].value, Some(0.25));
    session.command(Command::Undo, Some(rev)).unwrap();
    assert_eq!(read(&session)[0].value, d.value);
}

#[test]
fn xy_is_one_atomic_edit() {
    use crate::{
        engine::Command,
        model::Project,
        parameters::{catalogue, Curve, Definition, ParameterEdit, Target},
        runtime::EngineSession,
    };
    let p = Project::demo();
    let root = &p.content["fixture-1"][0].as_ref().unwrap().root;
    let owner = root.id;
    let node = root.drivers["Value"].children[0].id;
    let stack = parse(EXAMPLE).unwrap();
    let pad = stack.root.find(7).unwrap();
    let mut session = EngineSession::new(p).unwrap();
    let mut revision = session.engine.revision();
    for (key, prop) in [("X", "Minimum"), ("Y", "Maximum")] {
        let definition = Definition {
            label: key.into(),
            min: 0.,
            max: 1.,
            default: 0.5,
            curve: Curve::Linear,
            target: Target::Scalar {
                behavior: "Modify.Value.Map".into(),
                key: prop.into(),
                unit: String::new(),
            },
        };
        revision = session
            .edit_parameter(
                ParameterEdit::Expose {
                    reference: target(&pad.properties[key]).unwrap(),
                    fixture: "fixture-1".into(),
                    layer: 0,
                    owner,
                    node,
                    definition,
                },
                revision,
            )
            .unwrap();
    }
    let before = catalogue(session.engine.project());
    let command = edit(pad, [0.4, 0.8], &before).unwrap();
    let next = session.command(command, Some(revision)).unwrap();
    let values = catalogue(session.engine.project());
    assert_eq!(
        values.iter().map(|d| d.value.unwrap()).collect::<Vec<_>>(),
        [0.4, 0.8]
    );
    session.command(Command::Undo, Some(next)).unwrap();
    assert_eq!(before, catalogue(session.engine.project()));
}
