//! User-initiated parameter and surface previews share the Stagehand transaction.
use super::*;
use schema_rs::surface_tabs;

pub(super) fn count(n: usize) -> String {
    if n == 1 {
        "1 control".into()
    } else {
        format!("{n} controls")
    }
}
pub(super) fn impact(
    original: &Doc,
    next: &Doc,
    scope: &Scope,
) -> Result<Vec<history::Change>, String> {
    let mut changes = edits::audit(&original.project, &next.project, scope)?;
    studio_commands::audit(original, next, scope, &mut changes)?;
    if original.source != next.source {
        let old = surface_tabs::load(original.source.as_deref())?;
        let tabs = surface_tabs::load(next.source.as_deref())?;
        if tabs != old {
            scope.stack_access(next, &next.fixture)?;
            if tabs.len() != old.len() + 1 || !tabs.starts_with(&old) {
                return Err("The generated tab would replace existing controls.".into());
            }
            let tab = &tabs[old.len()];
            let active = schema_rs::parameters::catalogue(&next.project);
            for widget in &tab.root.children {
                let reference = schema_rs::surface::target(
                    widget
                        .properties
                        .get("Target")
                        .ok_or("Missing control target")?,
                )?;
                if !active.iter().any(|d| {
                    d.reference == reference
                        && d.fixture == next.fixture
                        && d.layer == next.layer
                        && d.writable
                }) {
                    return Err("The control target changed. Regenerate the surface.".into());
                }
            }
            changes.push(history::Change {
                kind: history::Kind::Object,
                id: format!("surface:{}", tab.root.id),
                label: format!(
                    "Add surface · {} · {}",
                    tab.name,
                    count(tab.root.children.len())
                ),
            });
        }
    }
    Ok(changes)
}

pub(super) fn new_surface(studio: &Studio, doc: &Doc) -> Option<Stack> {
    if studio.doc.source == doc.source {
        return None;
    }
    let before = surface_tabs::load(studio.doc.source.as_deref()).ok()?;
    let mut after = surface_tabs::load(doc.source.as_deref()).ok()?;
    if after.len() != before.len() + 1 {
        return None;
    }
    after.pop()
}

impl Studio {
    pub(super) fn control_request(&mut self, key: Option<&str>) -> Result<(), String> {
        self.stagehand_check()?;
        self.stagehand_validate_context()?;
        if self.stagehand.pending.is_some()
            || self.stagehand.draft.as_ref().is_some_and(|d| d.awaiting)
        {
            return Err("Finish the active request before adjusting controls.".into());
        }
        let scope = Scope::from_studio(self);
        let doc = self.stagehand.draft.as_ref().map_or(&self.doc, |d| &d.doc);
        scope.stack_access(doc, &doc.fixture)?;
        if let Some(encoded) = key {
            self.adjust(encoded)
        } else {
            if new_surface(self, doc).is_some() {
                return Err("Review this surface before adding another.".into());
            }
            self.generate_controls()
        }
    }

    pub(super) fn stagehand_control_draft(
        &mut self,
        doc: Doc,
        title: String,
    ) -> Result<(), String> {
        Scope::from_studio(self).stack_access(&doc, &doc.fixture)?;
        self.stagehand_control_update(doc, title)
    }

    pub(super) fn stagehand_control_update(
        &mut self,
        mut doc: Doc,
        title: String,
    ) -> Result<(), String> {
        self.stagehand_check()?;
        self.stagehand_validate_context()?;
        let scope = Scope::from_studio(self);
        if self.stagehand.pending.is_some()
            || self.stagehand.draft.as_ref().is_some_and(|d| d.awaiting)
        {
            return Err("Review access before editing controls.".into());
        }
        doc.validate()?;
        self.guard_extension_links(&mut doc)?;
        let prior = self.stagehand.draft.as_ref();
        let once = prior.map(|d| d.once.clone()).unwrap_or_default();
        let changes = impact(&self.doc, &doc, &scope.approved(&once))?;
        if changes.is_empty() {
            self.stagehand_cancel();
            self.say("Original values restored");
            return Ok(());
        }
        let generated = new_surface(self, &doc).is_some();
        let label = if generated {
            "Create control surface"
        } else {
            "Adjust parameters"
        };
        let mut tools = prior.map(|d| d.tools.clone()).unwrap_or_default();
        if !tools.iter().any(|(_, name)| *name == label) {
            tools.push(("sliders-horizontal", label));
        }
        let coalesce = prior.is_some_and(|d| d.tools.iter().any(|(_, name)| *name == label))
            && self
                .stagehand
                .transcript
                .last()
                .is_some_and(|t| t.status == "Draft" && t.prompt == label);
        let effect = prior.and_then(|d| d.effect.clone());
        self.stagehand.draft = Some(Draft {
            doc,
            scope,
            once,
            awaiting: false,
            revision: self.serial,
            impact: changes,
            tools,
            effect,
            title: short(&title, 70),
            visible: false,
            expanded: false,
        });
        if coalesce {
            self.stagehand.transcript.pop();
        }
        self.stagehand.transcript.push(Turn {
            prompt: label.into(),
            reply: title,
            status: "Draft".into(),
            applied: None,
        });
        if self.stagehand.transcript.len() > 100 {
            self.stagehand.truncated = true;
            self.stagehand.transcript.remove(0);
        }
        self.stagehand.comparison = None;
        self.stagehand.capture = None;
        self.stagehand.parameters_open = true;
        self.stagehand.expanded_edit = None;
        self.stagehand_render(true);
        self.stagehand_reveal();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inline_master_is_bound_to_a_single_preview_and_rechecks_scope() {
        let mut s = Studio::new();
        let before = s.doc.project.clone();
        let history = s.undo.len();
        s.stagehand_finish(
            "Way darker, expose a global parameter for me to tweak the brightness".into(),
            Scope::from_studio(&s),
            Plan {
                actions: vec![json!({"op":"studio", "command":"dimming.master", "value":0.12})],
                reply: "Adjust the master here.".into(),
            },
        )
        .unwrap();
        let key = "stagehand:master";
        assert_eq!(s.read(key), json!(0.12));
        let mut canvas = Canvas::default();
        s.stagehand_panel(&mut canvas, rect(0., 0., 360., 1040.), 0.);
        assert!(
            canvas
                .hits
                .iter()
                .any(|h| h.key == "slider:stagehand:master")
        );
        assert!(s.write("stagehand:group", json!(0.9)).is_err());
        assert!(s.write(key, json!(1.01)).is_err());
        for level in [0.25, 0.42] {
            s.write(key, json!(level)).unwrap();
            assert_eq!(s.read(key), json!(level));
            assert_eq!(s.doc.project, before);
            assert_eq!(
                s.stagehand_preview_doc().unwrap().project.content,
                before.content
            );
        }
        s.stagehand_action("apply").unwrap();
        assert_eq!(s.doc.project.dimming.master, 0.42);
        assert_eq!(s.undo.len(), history + 1);
        s.stagehand_action("selected").unwrap();
        assert!(s.write(key, json!(0.3)).is_err());
        s.stagehand_action("undo").unwrap();
        assert_eq!(s.doc.project.dimming, before.dimming);
    }

    #[test]
    fn surface_only_cancel_and_history_are_atomic() {
        let mut s = Studio::new();
        s.write(
            "bundle",
            json!(schema_rs::instrument_package::breathing_demo().unwrap()),
        )
        .unwrap();
        let first = schema_rs::parameters::catalogue(&s.doc.project)
            .into_iter()
            .find(|d| d.writable && crate::instruments::typed::numeric(d))
            .unwrap();
        s.doc.switch(first.fixture.clone(), first.layer);
        let before = s.doc.source.clone();
        let stale = format!("adjust:{}", json!([first.reference, 1, s.serial]));
        s.stagehand_submit("/generate").unwrap();
        assert_eq!(before, s.doc.source);
        assert!(s.stagehand_action(&stale).is_err());
        assert!(s.stagehand_action("generate-controls").is_err());
        s.stagehand_action("cancel").unwrap();
        assert_eq!(before, s.doc.source);
        s.stagehand_submit("Create a control surface").unwrap();
        let proposed = s.stagehand.draft.as_ref().unwrap().doc.source.clone();
        assert_ne!(proposed, before);
        s.stagehand_action("apply").unwrap();
        assert_eq!(proposed, s.doc.source);
        s.stagehand_action("undo").unwrap();
        assert_eq!(before, s.doc.source);
        s.stagehand_action("lighting").unwrap();
        assert!(s.stagehand_submit("/generate").is_err());
        assert_eq!(before, s.doc.source);
    }
}
