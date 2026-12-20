//! On-demand authored graph inventory. No frame sampling, personal history or I/O.
use crate::{
    inputs::Inputs,
    model::{Project, Stack},
    show::Item,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

#[derive(Default, Debug, PartialEq, Eq, Serialize)]
pub struct Counts {
    pub instances: usize,
    pub driven: usize,
    pub in_driver: usize,
    pub bypassed: usize,
    pub disabled_stack: usize,
}
#[derive(Default, Debug, PartialEq, Eq, Serialize)]
pub struct BlockUsage {
    pub fixtures: usize,
    pub installed: Counts,
    pub director: Counts,
    pub cues: Counts,
    pub templates: Counts,
    pub stored_content: Counts,
}
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Report {
    pub version: u32,
    pub blocks: BTreeMap<String, BlockUsage>,
    pub skipped_cue_items: usize,
}
#[derive(Clone, Copy)]
enum Scope {
    Installed,
    Director,
    Cue,
    Template,
    Content,
}

impl Report {
    fn stack(&mut self, stack: &Stack, scope: Scope, seen: &mut HashSet<String>) {
        let mut pending = vec![(&stack.root, false)];
        while let Some((node, driver)) = pending.pop() {
            let row = self.blocks.entry(node.behavior.clone()).or_default();
            let count = match scope {
                Scope::Installed => {
                    if seen.insert(node.behavior.clone()) {
                        row.fixtures += 1;
                    }
                    &mut row.installed
                }
                Scope::Director => &mut row.director,
                Scope::Cue => &mut row.cues,
                Scope::Template => &mut row.templates,
                Scope::Content => &mut row.stored_content,
            };
            count.instances += 1;
            count.driven += usize::from(!node.drivers.is_empty());
            count.in_driver += usize::from(driver);
            count.bypassed += usize::from(node.bypassed);
            count.disabled_stack += usize::from(!stack.enabled);
            pending.extend(node.children.iter().map(|child| (child, driver)));
            pending.extend(node.drivers.values().map(|child| (child, true)));
        }
    }
    pub(crate) fn with_inputs(mut self, inputs: &Inputs) -> Self {
        let mut seen = HashSet::new();
        for stack in inputs.stacks.values() {
            self.stack(stack, Scope::Template, &mut seen);
        }
        for stack in inputs
            .content
            .values()
            .flatten()
            .filter_map(|entry| entry.stack.as_ref())
        {
            self.stack(stack, Scope::Content, &mut seen);
        }
        self
    }
}

impl Project {
    /// Counts authored occurrences, including disabled stacks. No template expansion.
    pub fn usage(&self) -> Report {
        let mut report = Report {
            version: 1,
            blocks: BTreeMap::new(),
            skipped_cue_items: 0,
        };
        let mut seen = HashSet::new();
        for layers in self.content.values() {
            seen.clear();
            for stack in layers.iter().flatten() {
                report.stack(stack, Scope::Installed, &mut seen);
            }
        }
        for stack in self.director.iter().flatten() {
            report.stack(stack, Scope::Director, &mut seen);
        }
        let cues = self
            .authoring
            .as_ref()
            .and_then(|a| a.show.as_ref())
            .and_then(|show| show.get("cues"))
            .and_then(|c| c.as_array());
        for cue in cues.into_iter().flatten() {
            let Some(items) = cue.get("items").and_then(|items| items.as_object()) else {
                report.skipped_cue_items += 1;
                continue;
            };
            for item in items.values() {
                match Item::deserialize(item) {
                    Ok(Item::Layers { layers }) => {
                        for stack in layers.iter().flatten() {
                            report.stack(stack, Scope::Cue, &mut seen);
                        }
                    }
                    Ok(Item::Legacy(stack)) => report.stack(&stack, Scope::Cue, &mut seen),
                    Err(_) => report.skipped_cue_items += 1,
                }
            }
        }
        report
    }
}
