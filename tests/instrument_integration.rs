use schema_rs::{
    engine::Command,
    model::{ContentEntry, Project},
    parameters::*,
    runtime::EngineSession,
};

#[test]
fn edit_during_fade_targets_incoming_only() {
    let mut project = Project::demo();
    project.output.enabled = false;
    let stack = project.content["fixture-1"][0].as_ref().unwrap();
    let reference = ParameterRef {
        instance: "test".into(),
        parameter: "speed".into(),
    };
    let expose = ParameterEdit::Expose {
        reference: reference.clone(),
        fixture: "fixture-1".into(),
        layer: 0,
        owner: stack.root.id,
        node: stack.root.drivers["Value"].children[0].children[0].id,
        definition: Definition::breathing_speed(),
    };
    let mut host = EngineSession::new(project).unwrap();
    let rev = host.edit_parameter(expose, 0).unwrap();
    let entry = ContentEntry {
        fixture: "fixture-1".into(),
        layer: 0,
        stack: host.publication().project.content["fixture-1"][0].clone(),
    };
    let rev = host
        .command(
            Command::FadeContent {
                entries: vec![entry],
                duration: 1.0,
            },
            Some(rev),
        )
        .unwrap();
    host.advance(0.1).unwrap();
    host.edit_parameter(
        ParameterEdit::Set {
            reference,
            value: 0.5,
        },
        rev,
    )
    .unwrap();
    let frame = host.advance(0.1).unwrap();
    let fade = &frame.project.content["fixture-1"][0].as_ref().unwrap().root;
    assert_eq!(fade.behavior, "Transition.Fade");
    for (branch, seconds) in fade.children.iter().zip([4.0, 2.0]) {
        assert_eq!(
            branch.drivers["Value"].children[0].children[0].properties["Period"].as_f64(),
            Some(seconds)
        );
    }
    assert_eq!(fade.children.len(), 2);
    assert_eq!(catalogue(&frame.project).len(), 1);
}
