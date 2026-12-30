use super::*;
use schema_rs::{parameters, surface, surface_tabs};
#[test]
fn portable_surface_survives_manual_and_planner_refinement_without_session_state() {
    let mut s = Studio::new();
    s.write(
        "bundle",
        json!(schema_rs::instrument_package::breathing_demo().unwrap()),
    )
    .unwrap();
    let d = parameters::catalogue(&s.doc.project)
        .into_iter()
        .find(|v| v.writable && crate::instruments::typed::numeric(v))
        .unwrap();
    s.doc.switch(d.fixture.clone(), d.layer);
    s.doc.selection = d.owner;
    let before = s.doc.project.clone();
    let history = s.undo.len();
    s.stagehand_action(&format!("pin:{}", json!([d.reference, s.serial])))
        .unwrap();
    s.stagehand_submit("/remember OnlyThisSession").unwrap();
    s.stagehand_submit(&format!("/set {} = 0.5", d.label))
        .unwrap();
    s.stagehand_submit("/generate").unwrap();
    let draft = s.stagehand_preview_doc().unwrap();
    let pages = surface_tabs::load(draft.source.as_deref()).unwrap();
    let tab = pages.last().unwrap();
    let widget = tab
        .root
        .children
        .iter()
        .find(|w| w.properties["Target"] == json!(d.reference))
        .unwrap();
    let widget_id = widget.id;
    let destination = crate::instruments::ParameterDestination::Surface {
        tab: tab.root.id,
        widget: widget.id,
        axis: "Target".into(),
    };
    let plan = Plan {
        actions: vec![json!({"op":"tint","ids":[d.fixture],"color":"#00eeaa"})],
        reply: "Refine the color.".into(),
    };
    s.stagehand_finish("Tint this fixture".into(), Scope::from_studio(&s), plan)
        .unwrap();
    assert_eq!(s.doc.project, before);
    s.stagehand_action("apply").unwrap();
    assert_eq!(s.undo.len(), history + 1);
    let raw = s.portable_copy(false).unwrap();
    assert!(!raw.contains("OnlyThisSession"));
    let mut loaded = Studio::new();
    loaded.open_portable(&raw).unwrap();
    assert!(loaded.stagehand.pins.is_empty() && loaded.stagehand.recipes.is_empty());
    let now = parameters::catalogue(&loaded.doc.project)
        .into_iter()
        .find(|v| v.reference == d.reference)
        .unwrap();
    assert_eq!(now.value, Some(0.5));
    let saved = surface_tabs::load(loaded.doc.source.as_deref()).unwrap();
    let last = saved.last().unwrap();
    let target = &last.root.find(widget_id).unwrap().properties["Target"];
    assert_eq!(surface::target(target).unwrap(), d.reference);
    loaded.reveal_parameter(&d.reference, destination).unwrap();
    assert!(loaded.tools.surface.open);
    s.stagehand_action("undo").unwrap();
    assert_eq!(s.doc.project.content, before.content);
}

#[test]
fn narrow_copy_control_stays_visible_after_scrolling() {
    let mut s = Studio::new();
    let r = rect(0., 0., 242., 480.);
    for i in 0..15 {
        s.stagehand_finish(
            format!("Prompt {i}"),
            Scope::from_studio(&s),
            Plan {
                actions: vec![],
                reply: "A message".repeat(10),
            },
        )
        .unwrap();
    }
    let mut first = Canvas::default();
    s.stagehand_panel(&mut first, r, 0.);
    let mut last = Canvas::default();
    s.stagehand_panel(&mut last, r, 500.);
    let copy = |c: &Canvas| {
        c.hits
            .iter()
            .find(|h| h.key == "stagehand:copy-transcript")
            .unwrap()
            .r
            .y
    };
    assert_eq!(copy(&first), copy(&last));
}
