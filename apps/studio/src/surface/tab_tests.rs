use super::*;
use schema_rs::{
    remote::{InstrumentScope, Server},
    surface_tabs,
};

#[test]
fn brightness_tab_keeps_other_tabs_and_commits_a_single_master_change() {
    let mut s = setup();
    let before = surface_tabs::load(s.doc.source.as_deref()).unwrap();
    s.surface_action("tab:brightness").unwrap();
    let pages = surface_tabs::load(s.doc.source.as_deref()).unwrap();
    assert_eq!(&pages[..before.len()], before.as_slice());
    let tab = s.surface_stack().unwrap().unwrap();
    let reference = surface::gains::master();
    let prior = s.doc.project.dimming.master;
    let count = s.undo.len();
    let master = tab
        .root
        .children
        .iter()
        .find(|n| n.properties.get("Target") == Some(&json!(reference)))
        .unwrap();
    let r = rect(0., 0., 200., 40.);
    s.start_instrument(&format!("instrument:widget:{}", master.id), r, r.center())
        .unwrap();
    let projected = s.gain_sample_doc(0.35).unwrap();
    assert_eq!(projected.project.dimming.master, 0.35);
    assert_eq!(s.doc.project.dimming.master, prior);
    assert_eq!(s.undo.len(), count);
    s.cancel_instrument();
    assert!(s.gain_sample_doc(0.4).is_err());
    s.commit_gain(&reference, 0.235).unwrap();
    assert_eq!(s.doc.project.dimming.master, 0.235);
    assert_eq!(s.undo.len(), count + 1);
    s.history_step(false);
    assert_eq!(s.doc.project.dimming.master, prior);
    s.preview = true;
    assert!(s.commit_gain(&reference, 0.4).is_err());
}

fn setup() -> Studio {
    let mut s = Studio::new();
    s.write(
        "bundle",
        json!(schema_rs::instrument_package::breathing_demo().unwrap()),
    )
    .unwrap();
    s.tools.surface.open = true;
    let p = json!({"instance":"wash-a","parameter":"level"});
    let stack=surface::parse(&json!({"name":"Wash","stack":{"Surface":{"in":[{"Slider":{"Target":p}},{"Button":{"Target":p,"Action":{"action":{"hold":{"value":0.4}}}}}]}}}).to_string()).unwrap();
    s.store_tabs(vec![stack]).unwrap();
    s.surface_action("tab:start:{\"instance\":\"wash-b\",\"parameter\":\"speed\"}")
        .unwrap();
    let tab = s.surface_stack().unwrap().unwrap();
    s.rename_surface(&tab.root.id.to_string(), "Motion")
        .unwrap();
    s
}

#[test]
fn parameter_navigation_resolves_the_live_source_and_surface_without_editing() {
    use crate::instruments::ParameterDestination as Dest;
    let mut s = setup();
    s.frame(p(1550., 960.));
    let d = catalogue(&s.doc.project)
        .into_iter()
        .find(|d| d.reference.instance == "wash-a" && d.reference.parameter == "level")
        .unwrap();
    let pages = surface_tabs::load(s.doc.source.as_deref()).unwrap();
    let widget = pages[0].root.children[0].id;
    let tab = pages[0].root.id;
    let start = (s.serial, s.undo.len(), s.doc.project.clone());
    let other = catalogue(&s.doc.project)
        .into_iter()
        .find(|x| x.fixture != d.fixture || x.layer != d.layer)
        .unwrap();
    s.doc.switch(other.fixture.clone(), other.layer);
    s.instrument_action(&format!(
        "source:{}",
        crate::instruments::token(&d.reference)
    ))
    .unwrap();
    assert_eq!(
        (&s.doc.fixture, s.doc.layer, Some(s.doc.selection)),
        (&d.fixture, d.layer, d.node)
    );
    s.doc.switch(other.fixture.clone(), other.layer);
    s.reveal_parameter(&d.reference, Dest::Stack).unwrap();
    assert_eq!(
        (&s.doc.fixture, s.doc.layer, Some(s.doc.selection)),
        (&d.fixture, d.layer, d.node)
    );
    s.reveal_parameter(&d.reference, Dest::Inspector).unwrap();
    assert_eq!(s.doc.selection, d.owner);
    let dest = Dest::Surface {
        tab,
        widget,
        axis: "Target".into(),
    };
    let key = format!("reveal:{}", json!((&d.reference, &dest)));
    s.instrument_action(&key).unwrap();
    assert_eq!(s.tools.surface.tab, Some(tab));
    assert_eq!(s.tools.surface.selected, Some(widget));
    assert_eq!(s.tools.surface.page, 2);
    assert_eq!((s.serial, s.undo.len(), s.doc.project.clone()), start);
    s.surface_action(&format!("tab:pick:{}", pages[1].root.id))
        .unwrap();
    let prior = s.tools.surface.tab;
    assert!(s.reveal_parameter(&other.reference, dest).is_err());
    let mut missing = d.reference.clone();
    missing.parameter = "deleted".into();
    assert!(s.reveal_parameter(&missing, Dest::Stack).is_err());
    assert_eq!(s.tools.surface.tab, prior);
    assert_eq!(s.tools.surface.selected, None);
    assert_eq!((s.serial, s.undo.len(), s.doc.project.clone()), start);
}

#[test]
fn surface_tabs_are_independent_and_use_project_history() {
    let mut s = setup();
    let pages = surface_tabs::load(s.doc.source.as_deref()).unwrap();
    assert_eq!(pages.len(), 2);
    let (a, b) = (&pages[0], &pages[1]);
    assert_eq!(b.name, "Motion");
    let serial = s.serial;
    let count = s.undo.len();
    s.surface_action(&format!("tab:pick:{}", a.root.id))
        .unwrap();
    assert_eq!(s.serial, serial);
    assert_eq!(s.undo.len(), count);
    assert_eq!(s.surface_stack().unwrap().as_ref(), Some(a));
    let mut canvas = Canvas::default();
    s.event_panel(&mut canvas, rect(0., 0., 320., 540.), 0.);
    let tab = canvas.hits.iter().find(|h| h.label == "Motion").unwrap();
    let at = tab.r.center();
    s.canvas = canvas;
    s.down(at, false);
    s.up(at);
    assert_eq!(s.surface_stack().unwrap().as_ref(), Some(b));
    assert_eq!(s.serial, serial);
    assert!(s.rename_surface(&b.root.id.to_string(), "wash").is_err());
    s.surface_action("tab:left").unwrap();
    let doc = Doc::new(serde_json::from_value(json!(s.doc.authored().unwrap())).unwrap());
    assert_eq!(
        surface_tabs::load(doc.source.as_deref()).unwrap(),
        vec![b.clone(), a.clone()]
    );
    s.surface_action("tab:duplicate").unwrap();
    let copy = s.surface_stack().unwrap().unwrap();
    assert_ne!(copy.root.id, b.root.id);
    s.surface_action("add:slider").unwrap();
    let updated = surface_tabs::load(s.doc.source.as_deref()).unwrap();
    assert_eq!(&updated[0], b);
    assert_eq!(&updated[2], a);
    assert_eq!(updated[1].root.children.len(), 2);
    s.surface_action(&format!("tab:remove:{}", copy.root.id))
        .unwrap();
    s.history_step(false);
    assert_eq!(
        surface_tabs::load(s.doc.source.as_deref()).unwrap(),
        updated
    );
    s.history_step(true);
    s.surface_action(&format!("tab:pick:{}", b.root.id))
        .unwrap();
    s.surface_action(&format!("tab:remove:{}", b.root.id))
        .unwrap();
    assert_eq!(&surface::load(s.doc.source.as_deref()).unwrap().unwrap(), a);
    assert!(
        !s.doc
            .source
            .as_ref()
            .unwrap()
            .extra
            .contains_key("instrument_surface_tabs")
    );
}

#[test]
fn surface_tabs_keep_local_remote_ids_and_cancel_holds() {
    let mut s = setup();
    let project = s.doc.authored().unwrap();
    let pages = surface_tabs::load(project.authoring.as_ref()).unwrap();
    let stack = surface::load(project.authoring.as_ref()).unwrap().unwrap();
    let labels = surface_tabs::labels(project.authoring.as_ref(), &stack).unwrap();
    let mut snapshot =
        json!({"surface":stack,"surface_tabs":labels,"parameters":catalogue(&project)});
    for page in &pages {
        snapshot["active_tab"] = json!(page.root.id);
        let frame = portable::frame(&snapshot, 320., None, Some(400.)).unwrap();
        let ids: Vec<_> = frame["hits"]
            .as_array()
            .unwrap()
            .iter()
            .map(|h| h["id"].as_u64().unwrap())
            .collect();
        assert_eq!(
            ids,
            page.root.children.iter().map(|c| c.id).collect::<Vec<_>>()
        );
    }
    s.surface_action(&format!("tab:pick:{}", pages[0].root.id))
        .unwrap();
    let button = pages[0].root.children[1].id;
    s.start_instrument(
        &format!("instrument:widget:{button}"),
        rect(0., 0., 40., 40.),
        p(10., 10.),
    )
    .unwrap();
    assert_eq!(s.tools.surface.pointer.widget_button, Some(button));
    s.surface_action(&format!("tab:pick:{}", pages[1].root.id))
        .unwrap();
    assert!(s.tools.surface.pointer.widget_button.is_none());
    s.desk.open = true;
    s.desk.locked = true;
    assert!(s.surface_action("tab:duplicate").is_err());
    s.surface_action(&format!("tab:pick:{}", pages[0].root.id))
        .unwrap();
}

#[test]
#[ignore = "requires local Chrome, staged WASM and SDK"]
fn surface_tabs_touch_loopback() {
    use std::{
        io::Write,
        time::{Duration, Instant},
    };
    let mut studio = setup();
    let project = studio.doc.authored().unwrap();
    let mut engine = EngineSession::new(project.clone()).unwrap();
    let origin = "https://schema-preview.domj.net";
    let mut server = Server::start(
        "127.0.0.1:0".parse().unwrap(),
        "8241".into(),
        vec![origin.into()],
    )
    .unwrap();
    let grant = server
        .issue_scoped_token(
            "touch",
            Some(origin.into()),
            &project,
            InstrumentScope::Surface,
        )
        .unwrap();
    let mut child = std::process::Command::new("node")
        .arg("release/surface-tabs.mjs")
        .stdin(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(json!({"url":format!("http://{}",server.addr()),"origin":origin,"tokens":[grant.token]}).to_string().as_bytes()).unwrap();
    let start = Instant::now();
    loop {
        server.pump(&mut engine, json!({"active":false}));
        engine.advance(0.016).unwrap();
        if let Some(code) = child.try_wait().unwrap() {
            assert!(code.success());
            break;
        }
        if start.elapsed() > Duration::from_secs(50) {
            let _ = child.kill();
            panic!("Mobile timed out")
        }
        std::thread::sleep(Duration::from_millis(16));
    }
    assert_eq!(engine.publication().project, project);
    let id = studio.surface_stack().unwrap().unwrap().root.id;
    studio
        .rename_surface(&id.to_string(), "New tab name")
        .unwrap();
    engine
        .command(
            Command::SetAuthoring {
                authoring: studio.doc.authored().unwrap().authoring,
            },
            None,
        )
        .unwrap();
    server.pump(&mut engine, json!({"active":false}));
    assert!(!grant.valid());
    server.stop();
}

#[test]
fn chat_links_open_the_bound_surface_control_without_an_edit() {
    let mut s = setup();
    s.frame(p(1550., 960.));
    let d = catalogue(&s.doc.project)
        .into_iter()
        .find(|d| d.reference.instance == "wash-a" && d.reference.parameter == "level")
        .unwrap();
    s.doc.switch(d.fixture.clone(), d.layer);
    s.doc.navigate(d.owner);
    let original = s.doc.project.clone();
    s.stagehand_submit("/parameters").unwrap();
    let mut c = Canvas::default();
    s.stagehand_panel(&mut c, rect(0., 0., 420., 2400.), 0.);
    let links: Vec<_> = c
        .hits
        .iter()
        .filter(|h| {
            h.key.starts_with("instrument:reveal:")
                && h.key.contains("wash-a")
                && h.key.contains("level")
        })
        .map(|h| h.key.clone())
        .collect();
    for kind in ["stack", "inspector", "surface"] {
        let key = links
            .iter()
            .find(|key| key.contains(kind))
            .unwrap_or_else(|| panic!("missing {kind}: {links:?}"));
        s.action(key);
    }
    assert!(s.tools.surface.open);
    assert_eq!(s.doc.project, original);
}
