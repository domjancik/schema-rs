//! Navigation is resolved against the open document on each click. No parameter
//! values or command strings are accepted from an external planner.
use super::*;
use schema_rs::{surface, surface_tabs};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum ParameterDestination {
    Stack,
    Inspector,
    Surface { tab: u64, widget: u64, axis: String },
}

impl Studio {
    fn surface_destinations(
        &self,
        reference: &ParameterRef,
    ) -> Result<Vec<(ParameterDestination, String)>, String> {
        let mut choices = Vec::new();
        for page in surface_tabs::load(self.doc.source.as_deref())? {
            for (index, w) in surface::layout(&page, [1., 1.], |_| None)?
                .iter()
                .enumerate()
            {
                let node = w.node;
                for axis in ["Target", "X", "Y"] {
                    let Some(value) = node.properties.get(axis) else {
                        continue;
                    };
                    if surface::target(value).as_ref() != Ok(reference) {
                        continue;
                    }
                    let suffix = if axis == "Target" { "" } else { axis };
                    choices.push((
                        ParameterDestination::Surface {
                            tab: page.root.id,
                            widget: node.id,
                            axis: axis.into(),
                        },
                        format!(
                            "Open on Surface · {} · {} {} {suffix}",
                            page.name,
                            node.behavior,
                            index + 1
                        )
                        .trim_end()
                        .to_owned(),
                    ));
                }
            }
        }
        Ok(choices)
    }
    pub(super) fn parameter_destinations(&self, d: &Descriptor, rows: &mut Vec<(String, String)>) {
        let mut add = |target: ParameterDestination, label: String| {
            rows.push((
                format!("instrument:reveal:{}", json!((&d.reference, target))),
                label,
            ))
        };
        if d.node.is_some() {
            add(ParameterDestination::Stack, "Show in Stack".into());
        }
        add(ParameterDestination::Inspector, "Show in Inspector".into());
        for (dest, label) in self.surface_destinations(&d.reference).unwrap_or_default() {
            add(dest, label);
        }
    }
    pub(super) fn focus_parameter_node(
        &mut self,
        d: &Descriptor,
        owner: bool,
    ) -> Result<(), String> {
        let id = if owner {
            d.owner
        } else {
            d.node.ok_or("Parameter source missing")?
        };
        self.doc
            .project
            .content
            .get(&d.fixture)
            .and_then(|layers| layers.get(d.layer))
            .and_then(Option::as_ref)
            .and_then(|s| s.root.find(id))
            .ok_or("Parameter block missing")?;
        if self.doc.fixture != d.fixture || self.doc.layer != d.layer {
            self.activate_view(0);
            self.clear_scene_selection();
            self.group.clear();
            self.doc.fixture.clone_from(&d.fixture);
            self.focus_stack_layer(d.layer);
        }
        self.doc.navigate(id);
        self.sync_view();
        self.publish(false);
        Ok(())
    }
    pub(crate) fn reveal_parameter(
        &mut self,
        reference: &ParameterRef,
        destination: ParameterDestination,
    ) -> Result<(), String> {
        if self.desk.open && self.desk.locked {
            return Err("Unlock Perform to inspect a parameter".into());
        }
        if self.stagehand_busy() {
            return Err("Finish the Stagehand request before navigating".into());
        }
        let d = parameters::catalogue(&self.doc.project)
            .into_iter()
            .find(|d| &d.reference == reference)
            .ok_or("Parameter removed")?;
        let panel = match destination {
            ParameterDestination::Stack => {
                d.node.ok_or("Parameter source missing")?;
                self.activate_view(0);
                self.focus_parameter_node(&d, false)?;
                "Stack"
            }
            ParameterDestination::Inspector => {
                self.activate_view(0);
                self.focus_parameter_node(&d, true)?;
                "Inspector"
            }
            ParameterDestination::Surface { tab, widget, .. } => {
                if !self
                    .surface_destinations(reference)?
                    .iter()
                    .any(|(dest, _)| dest == &destination)
                {
                    return Err("This Surface control was removed or reassigned".into());
                }
                self.surface_action(&format!("tab:pick:{tab}"))?;
                self.surface_action("page:2")?;
                self.surface_action(&format!("select:{widget}"))?;
                self.tools.surface.open = true;
                "Event input"
            }
        };
        self.desk.open = false;
        if phone::compact(self.size) || !self.reuse_widget(panel, 0) {
            self.show(panel);
        }
        Ok(())
    }
}
