use crate::{
    engine::{Command, Engine},
    model::{ContentEntry, Node, Project, Result, Stack},
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
struct Cue {
    name: String,
    items: BTreeMap<String, Item>,
    #[serde(default)]
    fade: f64,
    #[serde(default)]
    follow: f64,
    #[serde(default = "full_mask")]
    mask: u8,
}

fn full_mask() -> u8 {
    15
}

#[derive(Deserialize)]
#[serde(untagged)]
pub(crate) enum Item {
    Layers { layers: Vec<Option<Stack>> },
    Legacy(Box<Stack>),
}

fn cues(project: &Project) -> Result<&[Value]> {
    project
        .authoring
        .as_ref()
        .and_then(|a| a.show.as_ref())
        .and_then(|show| show.get("cues"))
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .ok_or_else(|| "Project has no cue list".into())
}

fn cue(project: &Project, index: usize) -> Result<Cue> {
    let value = cues(project)?.get(index).ok_or("Unknown cue index")?;
    let cue: Cue = serde_json::from_value(value.clone()).map_err(|error| error.to_string())?;
    if !(0. ..=600.).contains(&cue.fade)
        || !(0. ..=86400.).contains(&cue.follow)
        || !(1..=15).contains(&cue.mask)
        || cue.items.is_empty()
    {
        return Err("Invalid cue timing, mask or targets".into());
    }
    Ok(cue)
}

fn destination(mut node: &Node) -> &Node {
    while let Some(child) = node
        .children
        .get(1)
        .filter(|_| node.behavior == "Transition.Fade")
    {
        node = child;
    }
    node
}

fn unique(root: &Node, behavior: &str) -> Result<u64> {
    fn visit(node: &Node, behavior: &str, matches: &mut Vec<u64>) {
        if node.behavior == behavior {
            matches.push(node.id);
        }
        for child in &node.children {
            visit(child, behavior, matches);
        }
    }
    let mut matches = Vec::new();
    visit(root, behavior, &mut matches);
    if let [node] = matches.as_slice() {
        Ok(*node)
    } else {
        Err(format!(
            "Partial recall requires exactly one {behavior} block"
        ))
    }
}

fn property(source: &Node, key: &str) -> Result<Value> {
    source
        .properties
        .get(key)
        .cloned()
        .or_else(|| crate::scenic::node_defaults(source).ok()?.remove(key))
        .ok_or_else(|| format!("Missing {key} on {}", source.behavior))
}

fn partial(current: &Stack, incoming: &Stack, mask: u8) -> Result<Stack> {
    let mut stack = current.clone();
    stack.root = destination(&stack.root).clone();
    let mut next_id = stack.root.max_id() + 1;
    let incoming = destination(&incoming.root);
    for (bits, behavior, key) in [
        (9, "Modify.Color.Dim", "Value"),
        (2, "Create.Color", "Color"),
        (4, "Create.Position", "Position"),
    ] {
        if mask & bits == 0 {
            continue;
        }
        let target_id = unique(&stack.root, behavior)?;
        let target = stack.root.find_mut(target_id).expect("located target");
        let source = incoming
            .find(unique(incoming, behavior)?)
            .expect("located source");
        if behavior == "Modify.Color.Dim" {
            if mask & 8 != 0 {
                if let Some(driver) = source.drivers.get(key) {
                    let mut driver = driver.clone();
                    driver.reidentify(&mut next_id);
                    target.drivers.insert(key.into(), driver);
                } else {
                    target.drivers.remove(key);
                }
                if let Some(range) = source.driver_ranges.get(key) {
                    target.driver_ranges.insert(key.into(), *range);
                } else {
                    target.driver_ranges.remove(key);
                }
            }
            if mask & 1 != 0 {
                let amount = property(source, key)?;
                if mask & 8 == 0 && target.drivers.contains_key(key) {
                    target.driver_ranges.insert(
                        key.into(),
                        [
                            0.,
                            crate::scenic::number(&amount).ok_or("Invalid cue Value")?,
                        ],
                    );
                }
                target.properties.insert(key.into(), amount);
            }
        } else {
            let driven = |n: &Node| {
                if key == "Position" && n.properties.get("Mode").and_then(Value::as_f64) == Some(1.)
                {
                    ["X", "Y", "Z"]
                        .iter()
                        .any(|axis| n.drivers.contains_key(*axis))
                } else {
                    n.drivers.keys().any(|k| {
                        k == key
                            || k.strip_prefix(key)
                                .is_some_and(|suffix| suffix.starts_with('.'))
                    })
                }
            };
            if driven(target) || driven(source) {
                return Err(format!("Partial recall cannot replace driven {key}"));
            }
            if key == "Position" {
                let xyz = |n: &Node| n.properties.get("Mode").and_then(Value::as_f64) == Some(1.);
                let value = if xyz(source) {
                    json!([
                        property(source, "X")?,
                        property(source, "Y")?,
                        property(source, "Z")?
                    ])
                } else {
                    property(source, key)?
                };
                if xyz(target) {
                    for (i, axis) in ["X", "Y", "Z"].iter().enumerate() {
                        target.properties.insert(
                            (*axis).into(),
                            value.get(i).ok_or("Invalid cue position")?.clone(),
                        );
                    }
                } else {
                    target.properties.insert(key.into(), value);
                }
            } else {
                target.properties.insert(key.into(), property(source, key)?);
            }
        }
    }
    Ok(stack)
}

/// Produce explicit layer edits without changing the input project.
pub fn project_cue(project: &Project, index: usize) -> Result<Vec<ContentEntry>> {
    project_entries(project, cue(project, index)?)
}

fn project_entries(project: &Project, cue: Cue) -> Result<Vec<ContentEntry>> {
    let mut entries = Vec::new();
    for (fixture, item) in cue.items {
        if !project.fixtures.iter().any(|f| f.id == fixture) {
            return Err(format!("Unknown cue fixture {fixture}"));
        }
        let layers = match item {
            Item::Layers { layers } => layers,
            Item::Legacy(stack) => vec![Some(*stack)],
        };
        if layers.is_empty() || layers.len() > crate::model::MAX_LAYERS {
            return Err("Invalid cue layer list".into());
        }
        let layer_count = if cue.mask == 15 { layers.len() } else { 1 };
        for (layer, incoming) in layers.into_iter().take(layer_count).enumerate() {
            let stack = if cue.mask == 15 {
                incoming
            } else {
                let current = project
                    .content
                    .get(&fixture)
                    .and_then(|layers| layers.get(layer))
                    .and_then(Option::as_ref)
                    .ok_or("Partial recall requires a current layer")?;
                let incoming = incoming
                    .as_ref()
                    .ok_or("Partial recall requires incoming content")?;
                Some(partial(current, incoming, cue.mask)?)
            };
            if let Some(stack) = &stack {
                crate::scenic::validate(stack)?;
            }
            entries.push(ContentEntry {
                fixture: fixture.clone(),
                layer,
                stack,
            });
        }
    }
    Ok(entries)
}

#[derive(Default)]
pub(crate) struct Playback {
    pub(crate) stage: Option<Box<Engine>>,
    pub(crate) targets: BTreeSet<String>,
    current: Option<usize>,
    name: Option<String>,
    revision: u64,
    generation: u64,
    start: f64,
    fade: f64,
    follow_at: Option<f64>,
    held_at: Option<f64>,
    release: Option<(f64, f64)>,
    error: Option<String>,
}

impl Playback {
    pub(crate) fn rebase_checkpoint_revision(&mut self, before: u64, next: u64) {
        if self.revision == before {
            self.revision = next;
        }
    }
    pub(crate) fn is_active(&self) -> bool {
        self.stage.is_some()
    }
    fn next(&self, project: &Project) -> Option<usize> {
        let index = self.current.map_or(0, |index| index + 1);
        cues(project).ok()?.get(index).map(|_| index)
    }

    pub(crate) fn status(&self, project: &Project, time: f64) -> Value {
        let progress = if self.fade <= 0. {
            1.
        } else {
            ((time - self.start) / self.fade).clamp(0., 1.)
        };
        json!({"active":self.stage.is_some(),"current":self.current,"name":self.name,"next":self.next(project),
            "held":self.held_at.is_some(),"progress":progress,"follow_in":self.follow_at.map(|at| (at-self.held_at.unwrap_or(time)).max(0.)),
            "releasing":self.release.is_some(),"error":self.error})
    }

    pub(crate) fn reconcile(&mut self, live: &Engine) {
        if self.stage.is_some()
            && (self.revision != live.revision()
                || self.generation != live.plugins().state.generation)
        {
            *self = Self::default();
        }
    }

    pub(crate) fn go(&mut self, live: &Engine, index: Option<usize>, back: bool) -> Result<()> {
        self.reconcile(live);
        let index = if back {
            self.current
                .and_then(|i| i.checked_sub(1))
                .ok_or("No previous cue")?
        } else {
            index
                .or_else(|| self.next(live.project()))
                .ok_or("No next cue")?
        };
        let cue = cue(live.project(), index)?;
        let (fade, follow, name) = (cue.fade, cue.follow, cue.name.clone());
        let base = self
            .stage
            .as_ref()
            .map_or(live.project(), |engine| engine.project());
        let entries = crate::scenic::with_plugins(live.plugins(), || project_entries(base, cue))?;
        let targets = entries
            .iter()
            .map(|entry| entry.fixture.clone())
            .collect::<Vec<_>>();
        let command = Command::FadeContent {
            entries,
            duration: fade,
        };
        if let Some(engine) = &mut self.stage {
            engine.update_installation_preview(command)?;
            engine.clear_color_preview();
        } else {
            let mut stage = live.fork_installation_preview();
            stage.update_installation_preview(command)?;
            self.stage = Some(Box::new(stage));
        }
        self.targets.extend(targets);
        self.revision = live.revision();
        self.generation = live.plugins().state.generation;
        self.current = Some(index);
        self.name = Some(name);
        self.start = live.show_time();
        self.fade = fade;
        self.follow_at = (follow > 0. && self.next(live.project()).is_some())
            .then_some(self.start + fade + follow);
        if self.held_at.is_some() {
            self.held_at = Some(self.start);
        }
        self.release = None;
        self.error = None;
        if let Some(stage) = self.stage.as_mut() {
            stage.tick_installation_preview(live, 0.);
        }
        Ok(())
    }

    pub(crate) fn hold(&mut self, held: bool, time: f64) {
        if held {
            self.held_at.get_or_insert(time);
        } else if let Some(start) = self.held_at.take() {
            if let Some(at) = self.follow_at.as_mut() {
                *at += time - start;
            }
        }
    }

    pub(crate) fn release(&mut self, duration: f64, time: f64) -> Result<()> {
        if !(0. ..=600.).contains(&duration) {
            return Err("Invalid show release duration".into());
        }
        if duration == 0. {
            *self = Self::default();
        } else if self.stage.is_some() {
            self.release.get_or_insert((time, duration));
            self.follow_at = None;
        }
        Ok(())
    }

    pub(crate) fn advance(
        &mut self,
        live: &Engine,
        dt: f64,
    ) -> Option<(&Engine, &BTreeSet<String>, f64)> {
        self.reconcile(live);
        let time = live.show_time();
        let release = self.release.map_or(0., |(start, duration)| {
            ((time - start) / duration).clamp(0., 1.)
        });
        if release >= 1. {
            *self = Self::default();
            return None;
        }
        let stage = self.stage.as_mut()?;
        stage.tick_installation_preview(live, dt);
        stage.adopt_playback_transitions();
        if self.held_at.is_none() && self.follow_at.is_some_and(|at| time >= at) {
            self.follow_at = None;
            if let Err(error) = self.go(live, None, false) {
                self.error = Some(error);
            }
        }
        Some((self.stage.as_deref()?, &self.targets, release))
    }
}

#[derive(Deserialize)]
struct Macro {
    id: u64,
    links: Vec<Link>,
}

#[derive(Deserialize)]
struct Link {
    fixture: String,
    layer: usize,
    node: u64,
    behavior: String,
    field: String,
    bounds: [f64; 2],
}

/// Project a macro's normalized input into one atomic edit against the supplied graph.
pub fn project_macro(project: &Project, id: u64, value: f64) -> Result<Command> {
    if !(0. ..=1.).contains(&value) {
        return Err("Macro input must be between 0 and 1".into());
    }
    let controls = project
        .authoring
        .as_ref()
        .and_then(|a| a.show.as_ref())
        .and_then(|show| show.get("controls"))
        .and_then(Value::as_array)
        .ok_or("Project has no macros")?;
    let mut found = controls
        .iter()
        .filter(|control| control["id"].as_u64() == Some(id));
    let selected: Macro = serde_json::from_value(found.next().ok_or("Unknown macro")?.clone())
        .map_err(|error| error.to_string())?;
    if found.next().is_some() || selected.id != id || !(1..=512).contains(&selected.links.len()) {
        return Err("Invalid or duplicate macro".into());
    }
    let mut commands = Vec::new();
    let mut ranges = BTreeMap::new();
    let mut vectors = BTreeMap::new();
    for link in selected.links {
        let node = project
            .content
            .get(&link.fixture)
            .and_then(|layers| layers.get(link.layer))
            .and_then(Option::as_ref)
            .and_then(|stack| stack.root.find(link.node))
            .filter(|node| node.behavior == link.behavior)
            .ok_or("Macro target changed")?;
        let [lo, hi] = link.bounds;
        if ![lo, hi].iter().all(|v| v.is_finite() && v.abs() <= 1e9) {
            return Err("Invalid macro bounds".into());
        }
        let value = lo + (hi - lo) * value;
        let (kind, field) = link.field.split_once(':').ok_or("Invalid macro field")?;
        let set = |key: String, value: Value| Command::SetProperty {
            fixture: link.fixture.clone(),
            layer: link.layer,
            node: link.node,
            key,
            value,
        };
        match kind {
            "prop" => {
                if !property(node, field)?.is_number() {
                    return Err("Macro property must be numeric".into());
                }
                commands.push(set(field.into(), json!(value)));
            }
            "min" | "max" => {
                if !node.drivers.contains_key(field) {
                    return Err("Macro endpoint requires a driver".into());
                }
                let address = (
                    link.fixture.clone(),
                    link.layer,
                    link.node,
                    field.to_owned(),
                );
                let range = ranges
                    .entry(address)
                    .or_insert_with(|| node.driver_ranges.get(field).copied().unwrap_or([0., 1.]));
                range[usize::from(kind == "max")] = value;
                commands.push(Command::SetDriverRange {
                    fixture: link.fixture.clone(),
                    layer: link.layer,
                    node: link.node,
                    key: field.into(),
                    range: *range,
                });
            }
            "component" => {
                let (index, key) = field
                    .split_once(":prop:")
                    .ok_or("Invalid macro component")?;
                let index = index
                    .parse::<usize>()
                    .ok()
                    .filter(|i| *i < 3)
                    .ok_or("Invalid XYZ component")?;
                let address = (link.fixture.clone(), link.layer, link.node, key.to_owned());
                let parsed = crate::scenic::vector(&property(node, key)?)?;
                let vector = vectors.entry(address).or_insert(parsed);
                vector[index] = value;
                commands.push(set(key.into(), json!(vector)));
            }
            _ => return Err("Unsupported macro field".into()),
        }
    }
    Ok(Command::Batch { commands })
}

#[cfg(test)]
mod position_recall {
    use super::*;
    #[test]
    fn partial_preserves_destination_form_and_rejects_driven_components() {
        let stack = |body: &str| {
            crate::scenic::parse(&format!("name: Cue\nstack:\n  Create.Position: {body}")).unwrap()
        };
        let xyz = stack("{Mode: 1, X: 2, Y: 3, Z: 4}");
        let vector = stack("{Position: [5,6,7]}");
        let a = partial(&xyz, &vector, 4).unwrap();
        assert_eq!(a.root.properties["Mode"].as_f64(), Some(1.));
        assert_eq!(a.root.properties["Y"].as_f64(), Some(6.));
        let b = partial(&vector, &xyz, 4).unwrap();
        assert_eq!(b.root.properties["Position"][2].as_f64(), Some(4.));
        let driven = stack("{Position.Y: {Create.Value: {Value: 0.3}}}");
        assert!(partial(&driven, &xyz, 4).is_err());
    }
}
