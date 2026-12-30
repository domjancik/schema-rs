//! Session recipes contain typed control values, never executable actions.
use super::*;
use crate::instruments::typed;
use schema_rs::{
    parameters::{self, Descriptor, ParameterEdit},
    runtime::EngineSession,
};
pub(super) struct Recipe(Vec<Descriptor>);
impl Studio {
    pub(super) fn control_recipe(&mut self, name: &str, save: bool) -> Result<(), String> {
        if name.is_empty() || name.chars().count() > 48 || name.chars().any(char::is_control) {
            return Err("Name a recipe, for example /remember Sunrise or /recall Sunrise.".into());
        }
        self.stagehand_check()?;
        self.stagehand_validate_context()?;
        let st = &self.stagehand;
        let base = self.stagehand_preview_doc().unwrap_or(&self.doc);
        let scope = Scope::from_studio(self);
        if !scope.lighting
            || (scope.selected_only && !scope.fixtures.contains(&base.fixture))
            || st.pending.is_some()
            || (st.draft.is_some() && self.stagehand_preview_doc().is_none())
        {
            return Err("Select an authorized stack and show the active preview.".into());
        }
        let descriptors = parameters::stack_catalogue(
            &base.fixture,
            base.layer,
            base.stack().ok_or("Select a stack.")?,
        );
        if save {
            let items: Vec<_> = descriptors
                .into_iter()
                .filter(|d| inline::editable(d) && st.pins.contains(&d.reference))
                .collect();
            if !(1..=32).contains(&items.len()) {
                return Err("Pin 1–32 writable controls on this stack first.".into());
            }
            self.stagehand
                .recipes
                .insert(name.to_owned(), Recipe(items));
            self.say(format!("Remembered {name} for this session"));
            return Ok(());
        }
        let recipe = st
            .recipes
            .get(name)
            .ok_or("No session recipe with that name.")?;
        let mut edits = vec![];
        for saved in &recipe.0 {
            let d = descriptors
                .iter()
                .find(|d| {
                    d.reference == saved.reference
                        && d.fixture == saved.fixture
                        && d.layer == saved.layer
                        && d.owner == saved.owner
                        && d.node == saved.node
                        && d.key == saved.key
                        && d.kind == saved.kind
                        && d.options == saved.options
                        && inline::editable(d)
                })
                .ok_or("A recipe target changed. Review the pins and remember it again.")?;
            let value = typed::current(saved);
            if typed::current(d) == value {
                continue;
            }
            let reference = d.reference.clone();
            edits.push(if typed::numeric(d) {
                let n = value
                    .as_f64()
                    .filter(|v| (d.min..=d.max).contains(v))
                    .ok_or("Recipe value is outside the current range.")?;
                ParameterEdit::Set {
                    reference,
                    value: n,
                }
            } else {
                ParameterEdit::SetTyped { reference, value }
            });
        }
        if !(1..=32).contains(&edits.len()) {
            return Err("No changed recipe values.".into());
        }
        let count = edits.len();
        let mut doc = base.clone();
        let mut engine = EngineSession::new(doc.project)?;
        let mut revision = 0;
        for edit in edits {
            revision = engine.edit_parameter(edit, revision)?;
        }
        doc.project = engine.publication().project;
        self.stagehand_control_draft(
            doc,
            format!("Recall {name} · {}", control_preview::count(count)),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recall_checks_scope_and_restores_the_pinned_value_as_a_draft() {
        let mut s = Studio::new();
        s.write(
            "bundle",
            json!(schema_rs::instrument_package::breathing_demo().unwrap()),
        )
        .unwrap();
        let d = parameters::catalogue(&s.doc.project)
            .into_iter()
            .find(|v| v.writable && typed::numeric(v))
            .unwrap();
        s.doc.switch(d.fixture.clone(), d.layer);
        s.doc.selection = d.owner;
        s.stagehand.pins.push(d.reference.clone());
        s.stagehand_submit("/remember Dawn").unwrap();
        s.stagehand_submit(&format!("/set {} = 0.5", d.label))
            .unwrap();
        s.stagehand_action("apply").unwrap();
        let base = s.doc.project.clone();
        s.stagehand_action("lighting").unwrap();
        assert!(s.stagehand_submit("/recall Dawn").is_err());
        s.stagehand_action("lighting").unwrap();
        s.stagehand_submit("/recall Dawn").unwrap();
        assert_eq!(s.doc.project, base);
        assert_eq!(
            parameters::catalogue(&s.stagehand_preview_doc().unwrap().project)
                .into_iter()
                .find(|v| v.reference == d.reference)
                .unwrap()
                .value,
            d.value
        );
        s.stagehand_action("cancel").unwrap();
        assert_eq!(s.doc.project, base);
    }
}
