use super::*;
use schema_rs::parameters::{Definition, ParameterEdit, ParameterRef};

#[test]
fn transitions_are_local_undoable_and_match_the_worker() {
    let mut s = studio();
    let key = s.sequence.selected.clone();
    s.sequence_action("add:0").unwrap();
    s.rig.timeline.selected = Some(key.clone());
    for (at, v) in [(0., 0.25), (4., 1.25), (8., 0.25)] {
        s.rig.timeline.audio.seconds = at;
        s.sequence_write("value", json!(v)).unwrap();
    }
    assert!(s.sequence_action("transition:1").is_err());
    s.rig.timeline.audio.seconds = 1.;
    for (i, expected) in [0.25, 0.5, 0.3125, 0.6875, 0.40625].into_iter().enumerate() {
        s.sequence_action(&format!("transition:{i}")).unwrap();
        let p = s.doc.engine_bundle().unwrap().project;
        let lib = tl::load(p.authoring.as_ref()).unwrap();
        let l = &lib.timelines[&key].lanes[0];
        assert_eq!(l.sample(1.), Some(json!(expected)));
        assert_eq!(l.sample(4.), Some(json!(1.25)));
        assert_eq!(l.sample(5.), Some(json!(1.)));
        let mut worker = Mixer::new(p);
        let result = worker.frame(
            Some(Job {
                performance: [Control::Select(key.clone()), Control::Seek(1.)]
                    .into_iter()
                    .map(|control| json!({"action":"timeline","control":control}))
                    .collect(),
                ..Default::default()
            }),
            0.,
        );
        assert_eq!(
            result.timeline.values,
            vec![(l.target.clone(), json!(expected))],
            "{:?}",
            result.timeline.diagnostics
        );
        let playing = worker.frame(
            Some(Job {
                performance: vec![json!({"action":"timeline","control":Control::Play})],
                ..Default::default()
            }),
            0.,
        );
        let time = playing.timeline.audio.seconds;
        assert!(time > 1. && time < 4.);
        assert_eq!(
            playing.timeline.values,
            vec![(l.target.clone(), l.sample(time).unwrap())]
        );
    }
    s.rig.timeline.audio.seconds = 0.;
    s.sequence_write("value", json!(0.75)).unwrap();
    let read = |s: &Studio| s.library_data().unwrap().timelines[&key].lanes[0].keys[0].ease;
    assert_eq!(read(&s), Some(Ease::Smooth));
    s.history_step(false);
    s.history_step(false);
    assert_eq!(read(&s), Some(Ease::Out));
    s.history_step(true);
    assert_eq!(read(&s), Some(Ease::Smooth));
    let old: Key = serde_json::from_value(json!({"at":1.0,"linear":true,"value":0.2})).unwrap();
    assert_eq!(old.ease, None);
}

#[cfg(debug_assertions)]
#[test]
fn curve_fixture_is_playable() {
    let mut s = Studio::new();
    s.curve_trial().unwrap();
    let mut m = Mixer::new(s.doc.playback_project());
    let result = m.frame(
        Some(Job {
            performance: [
                Control::Select("dusk".into()),
                Control::Seek(10.),
                Control::Play,
            ]
            .into_iter()
            .map(|control| json!({"action":"timeline","control":control}))
            .collect(),
            ..Default::default()
        }),
        0.,
    );
    assert_eq!(
        result.timeline.values.len(),
        3,
        "{:?}",
        result.timeline.diagnostics
    );
}

fn studio() -> Studio {
    let mut s = Studio::new();
    s.doc = Doc::new(Project::demo());
    let root = &s.doc.project.content["fixture-1"][0].as_ref().unwrap().root;
    let edit = ParameterEdit::Expose {
        reference: ParameterRef {
            instance: "wash-a".into(),
            parameter: "speed".into(),
        },
        fixture: "fixture-1".into(),
        layer: 0,
        owner: root.id,
        node: root.drivers["Value"].children[0].children[0].id,
        definition: Definition::breathing_speed(),
    };
    s.command_edit(s.doc.clone(), "Expose", Command::Parameter { edit })
        .unwrap();
    s.sequence_action("new").unwrap();
    s
}

#[test]
fn timeline_refines_a_single_stagehand_draft_without_transport_or_live_writes() {
    let mut s = studio();
    s.sequence_action("add:0").unwrap();
    s.sequence_write("value", json!(0.5)).unwrap();
    let id = s.sequence.selected.clone();
    s.rig.timeline.selected = Some(id.clone());
    s.rig.timeline.audio.seconds = 4.;
    s.sequence_write("value", json!(1.5)).unwrap();
    let original = s.library_data().unwrap();
    let depth = s.undo.len();
    s.stagehand_action("scene").unwrap();
    s.stagehand_submit("Place a column").unwrap();
    let addr = |s: &Studio, i: usize, op: &str| {
        format!(
            "review:{}:0:0:{i}:{op}",
            s.stagehand_draft_version().unwrap()
        )
    };
    let mut canvas = Canvas::default();
    s.sequence_panel(&mut canvas, rect(0., 0., 390., 860.), 0.);
    let curve = addr(&s, 0, "curve4");
    assert!(canvas.hits.iter().any(|h| h.key == format!("seq:{curve}")));
    assert!(!canvas.hits.iter().any(|h| h.key == "slider:seq:seek"));
    assert!(s.sequence_write("value", json!(2.)).is_err());
    assert!(s.sequence_write(&addr(&s, 0, "time"), json!(5.)).is_err());
    assert_eq!(s.sequence_read(&addr(&s, 0, "value")), json!(0.5));
    s.sequence_action(&curve).unwrap();
    s.sequence_write(&addr(&s, 0, "value"), json!(0.75))
        .unwrap();
    s.sequence_action(&addr(&s, 0, "insert")).unwrap();
    assert_eq!(s.sequence_read(&addr(&s, 1, "time")), json!(2.));
    s.sequence_write(&addr(&s, 1, "time"), json!(1.)).unwrap();
    assert_eq!(s.sequence_read(&addr(&s, 1, "time")), json!(1.));
    s.sequence_action(&addr(&s, 1, "remove")).unwrap();
    assert_eq!(s.library_data().unwrap(), original);
    assert_eq!(s.undo.len(), depth);
    let stale = addr(&s, 0, "value");
    s.stagehand_action("original").unwrap();
    assert!(s.sequence_write(&stale, json!(0.3)).is_err());
    s.stagehand_action("preview").unwrap();
    s.stagehand_action("apply").unwrap();
    assert_eq!(s.undo.len(), depth + 1);
    let lib = s.library_data().unwrap();
    let keys = &lib.timelines[&id].lanes[0].keys;
    assert_eq!(keys.len(), 2);
    assert_eq!(keys[0].value, json!(0.75));
    assert_eq!(keys[0].ease, Some(Ease::Smooth));
    assert!(s.sequence_write(&stale, json!(0.3)).is_err());
    s.stagehand_action("undo").unwrap();
    assert_eq!(s.library_data().unwrap(), original);
}
#[test]
fn nested_history_and_tempo() {
    let mut s = studio();
    let first = s.sequence.selected.clone();
    s.sequence_action("add:0").unwrap();
    s.sequence_write("value", json!(0.5)).unwrap();
    s.rig.timeline.selected = Some(first.clone());
    s.rig.timeline.audio.seconds = 4.;
    s.sequence_write("bpm", json!(60.)).unwrap();
    s.sequence_write("value", json!(1.5)).unwrap();
    let lib = s.library_data().unwrap();
    let t = &lib.timelines[&first];
    assert_eq!(t.beat_at(6.), 10.);
    assert_eq!(t.seconds_at(10.), 6.);
    assert_eq!(t.lanes[0].sample(2.), Some(json!(1.)));
    s.sequence_action("new").unwrap();
    let parent = s.sequence.selected.clone();
    s.sequence_action(&format!("link:{first}")).unwrap();
    s.sequence_action(&format!("link:{first}")).unwrap();
    let saved = s.library_data().unwrap();
    let linked = &saved.timelines[&parent].clips;
    assert_ne!(linked[0].id, linked[1].id);
    assert_eq!(linked[0].source, linked[1].source);
    s.sequence_action(&format!("fork:{}", linked[0].id))
        .unwrap();
    let fork = s.library_data().unwrap();
    assert_ne!(fork.timelines[&parent].clips[0].source, linked[0].source);
    s.history_step(false);
    assert_eq!(saved, s.library_data().unwrap());
    s.sequence_action(&format!("pick:{first}")).unwrap();
    assert!(s.sequence_action(&format!("link:{parent}")).is_err());
    assert_eq!(saved, s.library_data().unwrap());
    let doc = Doc::new(s.doc.engine_bundle().unwrap().project);
    assert_eq!(tl::load(doc.source.as_deref()).unwrap(), saved);
}
#[test]
fn worker_modulation_release_and_panel() {
    let mut s = studio();
    let key = s.sequence.selected.clone();
    s.sequence_action("add:0").unwrap();
    s.sequence_action("recipe:value.oscillate").unwrap();
    s.sequence_write("period", json!(1.25)).unwrap();
    assert_eq!(s.sequence_read("period"), json!(1.25));
    for w in [240., 360., 720.] {
        let mut c = Canvas::default();
        s.sequence_panel(&mut c, rect(0., 0., w, 860.), 0.);
        for hit in &c.hits {
            assert!(
                hit.r.x >= 0. && hit.r.end().x <= w + 0.1,
                "{} at {}",
                hit.key,
                w
            )
        }
        for name in [
            "seq:play",
            "seq:audio",
            "slider:seq:seek",
            "seq:stack",
            "seq:release",
        ] {
            assert!(c.hits.iter().any(|h| h.key == name), "{name}");
        }
    }
    let p = s.doc.playback_project();
    let mut m = Mixer::new(p);
    let job = |commands: Vec<Control>| {
        Some(Job {
            performance: commands
                .into_iter()
                .map(|control| json!({"action":"timeline","control":control}))
                .collect(),
            ..Default::default()
        })
    };
    let r = m.frame(job(vec![Control::Select(key), Control::Play]), 0.);
    assert!(r.message.is_empty(), "{}", r.message);
    assert!(r.timeline.audio.playing);
    assert_eq!(r.timeline.values.len(), 1, "{:?}", r.timeline.diagnostics);
    let target = r.timeline.values[0].0.clone();
    let held = m.frame(job(vec![Control::Override(target.clone(), json!(1.7))]), 0.);
    assert_eq!(held.timeline.values[0].1, json!(1.7));
    let release = m.frame(job(vec![Control::Seek(1.), Control::Release(target)]), 0.);
    assert_ne!(release.timeline.values[0].1, json!(1.7));
    let stop = m.frame(job(vec![Control::Stop]), 0.);
    assert!(!stop.timeline.audio.playing);
    assert!(stop.timeline.values.is_empty());
    s.sequence_action("direct").unwrap();
    let direct = s.library_data().unwrap();
    let l = &direct.timelines[&s.sequence.selected].lanes[0];
    assert!(l.keys.is_empty() && l.stack.is_some());
    s.history_step(false);
    assert_eq!(
        s.library_data().unwrap().timelines[&s.sequence.selected].lanes[0]
            .keys
            .len(),
        1
    );
}
