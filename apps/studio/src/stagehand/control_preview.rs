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
    saved_stacks::audit(original, next, scope, &mut changes)?;
    if original.source != next.source {
        proposal::audit_lanes(original, next, scope, &mut changes)?;
        let old = surface_tabs::load(original.source.as_deref())?;
        let tabs = surface_tabs::load(next.source.as_deref())?;
        if tabs != old {
            if !tabs.starts_with(&old) {
                return Err("The generated tab would replace existing controls.".into());
            }
            let active = schema_rs::parameters::catalogue(&next.project);
            for tab in &tabs[old.len()..] {
                if let [widget] = tab.root.children.as_slice()
                    && let Some(target) = widget.properties.get("Target")
                {
                    let reference = schema_rs::surface::target(target)?;
                    if widget.properties.contains_key("Shared") {
                        let spec = schema_rs::surface::Shared::from_node(widget)?;
                        for owner in next.definition_owners(&spec)? {
                            scope.stack_access(next, &owner)?;
                        }
                        for d in spec.resolve(&active)? {
                            scope.stack_access(next, &d.fixture)?;
                        }
                        changes.push(history::Change {
                            kind: history::Kind::Object,
                            id: format!("surface:{}", tab.root.id),
                            label: format!("Add {} · {} parameters", spec.name, spec.targets.len()),
                        });
                        continue;
                    }
                    if schema_rs::surface::gains::is_gain(&reference) {
                        use schema_rs::surface::gains;
                        if widget
                            .drivers
                            .get("Level")
                            .and_then(|r| r.properties.get("Target"))
                            != Some(target)
                            || !gains::catalogue(&next.authored()?)
                                .iter()
                                .any(|d| d.reference == reference)
                        {
                            return Err("Invalid brightness binding.".into());
                        }
                        scope.allow("Lighting")?;
                        if reference == gains::master() {
                            if scope.selected_only {
                                return Err("Master requires Entire scene.".into());
                            }
                        } else {
                            let group = next
                                .show
                                .controls
                                .iter()
                                .find(|g| gains::group(g.id) == reference)
                                .ok_or("Missing group")?;
                            for link in &group.links {
                                scope.stack_access(next, &link.fixture)?;
                            }
                        }
                        changes.push(history::Change {
                            kind: history::Kind::Object,
                            id: format!("surface:{}", tab.root.id),
                            label: format!("Add brightness surface · {}", tab.name),
                        });
                        continue;
                    }
                }
                let mut owner = None;
                for widget in &tab.root.children {
                    let target = widget
                        .properties
                        .get("Target")
                        .ok_or("Missing control target")?;
                    let reference = schema_rs::surface::target(target)?;
                    if widget
                        .drivers
                        .get("Level")
                        .and_then(|read| read.properties.get("Target"))
                        != Some(target)
                    {
                        return Err("Slider read and write targets differ.".into());
                    }
                    let d = if widget.properties.contains_key("Shared") {
                        let spec = schema_rs::surface::Shared::from_node(widget)?;
                        if spec.targets.len() != 1 {
                            return Err("Use a separate tab for a multi-target control.".into());
                        }
                        for linked in next.definition_owners(&spec)? {
                            scope.stack_access(next, &linked)?
                        }
                        spec.resolve(&active)?[0]
                    } else {
                        active
                            .iter()
                            .find(|d| {
                                d.reference == reference
                                    && d.writable
                                    && crate::instruments::typed::numeric(d)
                            })
                            .ok_or("The control target changed. Regenerate the surface.")?
                    };
                    let stack = (d.fixture.as_str(), d.layer);
                    if owner.is_some_and(|first| first != stack) {
                        return Err("A generated tab must belong to a single stack.".into());
                    }
                    owner = Some(stack);
                }
                let (fixture, layer) = owner.ok_or("Empty generated surface.")?;
                scope.stack_access(next, fixture)?;
                changes.push(history::Change {
                    kind: history::Kind::Object,
                    id: format!("surface:{}", tab.root.id),
                    label: format!(
                        "Add surface · {} · {} · Layer {} · {}",
                        tab.name,
                        fixture,
                        layer + 1,
                        count(tab.root.children.len())
                    ),
                });
            }
        }
    }
    Ok(changes)
}

pub(super) fn new_surface(studio: &Studio, doc: &Doc) -> Option<Stack> {
    if studio.doc.source == doc.source {
        return None;
    }
    let before = surface_tabs::load(studio.doc.source.as_deref()).ok()?;
    let after = surface_tabs::load(doc.source.as_deref()).ok()?;
    let added = after.strip_prefix(before.as_slice())?;
    let controls = schema_rs::parameters::stack_catalogue(&doc.fixture, doc.layer, doc.stack()?);
    added
        .iter()
        .rev()
        .find(|page| {
            page.root.children.iter().any(|w| {
                let Some(target) = w
                    .properties
                    .get("Target")
                    .and_then(|v| schema_rs::surface::target(v).ok())
                else {
                    return false;
                };
                controls.iter().any(|d| {
                    d.reference == target
                        && (d.node == Some(doc.selection) || d.owner == doc.selection)
                })
            })
        })
        .cloned()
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
        let generated = doc.source != self.doc.source
            && surface_tabs::load(doc.source.as_deref())?.len()
                > surface_tabs::load(self.doc.source.as_deref())?.len();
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
        let slider = canvas
            .hits
            .iter()
            .find(|h| h.key == "slider:stagehand:master")
            .unwrap()
            .r;
        s.canvas = canvas;
        s.down(slider.center(), false);
        s.motion(slider.end());
        s.preview_control_drag();
        assert_eq!(s.control_sample, Some((s.serial, 1.)));
        assert_eq!(s.read(key), json!(0.12));
        assert_eq!(s.undo.len(), history);
        s.abort_drag();
        assert!(s.control_sample.is_none());
        assert_eq!(s.read(key), json!(0.12));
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
    fn multiple_tabs_validate_each_owner_independently_of_last_selection() {
        let mut s = Studio::new();
        s.write(
            "bundle",
            json!(schema_rs::instrument_package::breathing_demo().unwrap()),
        )
        .unwrap();
        let original = s.doc.clone();
        let scope = Scope::from_studio(&s);
        let owners: BTreeSet<_> = schema_rs::parameters::catalogue(&original.project)
            .into_iter()
            .filter(|d| d.writable && crate::instruments::typed::numeric(d))
            .map(|d| (d.fixture, d.layer))
            .collect();
        let mut actions:Vec<_>=owners.iter().take(2).map(|(id,layer)|json!({"op":"studio","command":"surface.generate","id":id,"layer":layer+1})).collect();
        assert_eq!(actions.len(), 2);
        let a = actions[0]["id"].as_str().unwrap().to_owned();
        let b = actions[1]["id"].as_str().unwrap().to_owned();
        assert_ne!(a, b);
        let layer = actions[0]["layer"].as_u64().unwrap() as usize - 1;
        actions.push(json!({"op":"studio","command":"parameter.show","id":a,"layer":layer+1,"node":original.project.content[&a][layer].as_ref().unwrap().root.id}));
        s.stagehand_finish(
            "Two tabs".into(),
            scope.clone(),
            Plan {
                actions,
                reply: "Two tabs".into(),
            },
        )
        .unwrap();
        let draft = s.stagehand_preview_doc().unwrap();
        assert_eq!(draft.fixture, a);
        let tabs = surface_tabs::load(draft.source.as_deref()).unwrap();
        let start = surface_tabs::load(original.source.as_deref())
            .unwrap()
            .len();
        assert_eq!(tabs.len(), start + 2);
        assert_eq!(new_surface(&s, draft).unwrap(), tabs[start]);
        let changes = impact(&original, draft, &scope).unwrap();
        assert_eq!(
            changes
                .iter()
                .filter(|v| v.id.starts_with("surface:"))
                .count(),
            2
        );
        for id in [a, b] {
            let mut limited = scope.clone();
            limited.selected_only = true;
            limited.fixtures = BTreeSet::from([id]);
            assert!(impact(&original, draft, &limited).is_err());
        }
        let mut broken = draft.clone();
        let mut invalid = tabs.clone();
        invalid[start].root.children[0]
            .drivers
            .get_mut("Level")
            .unwrap()
            .properties
            .insert(
                "Target".into(),
                tabs[start + 1].root.children[0].properties["Target"].clone(),
            );
        broken.source = Some(
            surface_tabs::store(original.source.as_deref(), invalid)
                .unwrap()
                .into(),
        );
        assert!(impact(&original, &broken, &scope).is_err());
        s.stagehand_action("apply").unwrap();
        assert_eq!(surface_tabs::load(s.doc.source.as_deref()).unwrap(), tabs);
        s.stagehand_action("undo").unwrap();
        assert_eq!(s.doc.source, original.source);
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
        let original = s.stagehand.transcript.len();
        s.stagehand_action("generate-controls").unwrap();
        assert_eq!(s.stagehand.transcript.len(), original);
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
