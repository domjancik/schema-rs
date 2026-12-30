//! Resolve one ordinary undriven constant per fixture, independently of local block IDs.
//! Inspector preview and Stagehand use exactly the same bindings.
use crate::*;

pub(crate) struct Batch {
    pub pins: Vec<Pin>,
    revision: u64,
    group: BTreeSet<String>,
}
pub(crate) fn constant(n: &Node) -> bool {
    matches!(n.behavior.as_str(), "Create.Color" | "Create.Color.Color")
}
fn visit<'a>(n: &'a Node, out: &mut Vec<&'a Node>) {
    if constant(n) {
        out.push(n)
    }
    for child in &n.children {
        visit(child, out)
    }
}
pub(crate) fn colors(n: &Node) -> Vec<&Node> {
    let mut list = Vec::new();
    visit(n, &mut list);
    list
}
pub(crate) fn rgb(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].bytes().all(|b| b.is_ascii_hexdigit())
}
pub(crate) fn resolve(
    doc: &Doc,
    ids: &[String],
    layer: usize,
    from: Option<&str>,
) -> Result<Vec<Pin>, String> {
    if ids.is_empty() {
        return Err("Choose lights with a base color".into());
    }
    if from.is_some_and(|s| !rgb(s)) {
        return Err("Expected an existing #RRGGBB color".into());
    }
    ids.iter()
        .map(|fixture| {
            let stack = doc
                .project
                .content
                .get(fixture)
                .and_then(|v| v.get(layer))
                .and_then(Option::as_ref)
                .ok_or_else(|| format!("{fixture} has no stack on layer {}", layer + 1))?;
            let mut choices = colors(&stack.root).into_iter().filter(|n| {
                from.is_none_or(|hex| {
                    n.properties
                        .get("Color")
                        .and_then(Value::as_str)
                        .is_some_and(|s| s.eq_ignore_ascii_case(hex))
                })
            });
            let node = choices.next().ok_or_else(|| {
                format!(
                    "{fixture} has no matching base color on layer {}",
                    layer + 1
                )
            })?;
            if choices.next().is_some() {
                return Err(format!(
                    "{fixture} has multiple matching colors on layer {}. Choose a specific block.",
                    layer + 1
                ));
            }
            if node.drivers.contains_key("Color")
                || !node
                    .properties
                    .get("Color")
                    .and_then(Value::as_str)
                    .is_some_and(rgb)
            {
                return Err(format!(
                    "{fixture} needs an undriven RGB color. Inspect block {}.",
                    node.id
                ));
            }
            Ok(Pin {
                fixture: fixture.clone(),
                layer,
                id: node.id,
                key: "Color".into(),
                behavior: node.behavior.clone(),
            })
        })
        .collect()
}
pub(crate) fn write(doc: &mut Doc, pins: &[Pin], color: &str) -> Result<(), String> {
    if !rgb(color) {
        return Err("Expected a six-digit hex color".into());
    }
    for pin in pins {
        pin.write(doc, json!(color))?;
    }
    Ok(())
}
impl Batch {
    pub fn check(&self, s: &Studio) -> Result<(), String> {
        if self.revision != s.serial || self.group != s.group {
            return Err("Project or selection changed. Reopen the group color picker.".into());
        }
        s.check_batch_color()
    }
}
impl Studio {
    fn check_batch_color(&self) -> Result<(), String> {
        if self.output_state().busy()
            || self.doc.project.output.enabled
            || self.live_armed()
            || self.node.connected_or_connecting()
            || self.rig.remote_preview
            || (self.desk.open && self.desk.locked)
            || self.stagehand_busy()
            || self.active != 0
            || self.preview
        {
            return Err(
                "Finish other edits and return to local capture to edit base colors.".into(),
            );
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self.sharing.busy() {
            return Err("Stop hosting before previewing group colors.".into());
        }
        Ok(())
    }
    pub(crate) fn batch_lamps(&self) -> Vec<String> {
        self.doc
            .project
            .fixtures
            .iter()
            .filter(|f| {
                !f.pixel_positions.is_empty()
                    && (self.group.is_empty() || self.group.contains(&f.id))
            })
            .map(|f| f.id.clone())
            .collect()
    }
    pub(crate) fn open_base_colors(&mut self) -> Result<(), String> {
        self.check_batch_color()?;
        let ids = self.batch_lamps();
        let pins = resolve(&self.doc, &ids, self.doc.layer, None)?;
        let anchor = pins
            .iter()
            .find(|p| p.fixture == self.doc.fixture)
            .unwrap_or(&pins[0]);
        let current = anchor
            .target(&self.doc)
            .and_then(|n| n.properties["Color"].as_str())
            .ok_or("Select a color source")?
            .to_owned();
        let scope = if self.group.is_empty() {
            "all"
        } else {
            "selected"
        };
        self.begin(
            "basecolors",
            &format!(
                "Base color · {scope} {} lights · L{}",
                pins.len(),
                self.doc.layer + 1
            ),
            current,
        );
        self.field.as_mut().unwrap().base = Some(Batch {
            pins,
            revision: self.serial,
            group: self.group.clone(),
        });
        Ok(())
    }
    pub(crate) fn apply_base_colors(&mut self, batch: &Batch, color: &str) -> Result<(), String> {
        batch.check(self)?;
        self.edit(
            &format!("Base color · {} lights", batch.pins.len()),
            |doc| write(doc, &batch.pins, color),
        )
    }
}
