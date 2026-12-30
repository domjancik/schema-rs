//! Names exist for one candidate only. Real IDs still come from the engine.
use super::*;

struct Binding {
    node: String,
    fixture: Option<String>,
    live: bool,
}

#[derive(Default)]
pub(super) struct DraftRefs(BTreeMap<String, Binding>);

impl DraftRefs {
    pub(super) fn declare(
        &mut self,
        action: &Value,
        node: String,
        fixture: Option<String>,
    ) -> Result<(), String> {
        if action.get("as").is_none() {
            return Ok(());
        }
        let key = req(action, "as")?;
        if key.len() > 48
            || !key
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
        {
            return Err("Use a short draft name with letters, numbers, _ or -.".into());
        }
        if self.0.contains_key(key) {
            return Err(format!("Duplicate draft name {key}."));
        }
        self.0.insert(
            key.to_owned(),
            Binding {
                node,
                fixture,
                live: true,
            },
        );
        Ok(())
    }

    pub(super) fn retire_removed(&mut self, doc: &Doc) {
        for binding in self.0.values_mut() {
            binding.live &= doc
                .project
                .scene
                .nodes
                .get(&binding.node)
                .is_some_and(|n| n.fixture == binding.fixture);
        }
    }

    fn lookup(&self, value: &Value) -> Result<&Binding, String> {
        if value.as_object().is_none_or(|o| o.len() != 1) {
            return Err("Expected a single draft reference.".into());
        }
        let name = req(value, "ref")?;
        self.0.get(name).filter(|b| b.live).ok_or_else(|| {
            format!("Draft target {name} is missing. Create it first in this proposal.")
        })
    }

    fn light(&self, v: &mut Value) -> Result<(), String> {
        if v.is_object() {
            *v = json!(
                self.lookup(v)?
                    .fixture
                    .as_ref()
                    .ok_or("Expected a new light, not a scene object.")?
            );
        }
        Ok(())
    }

    pub(super) fn resolve<'a>(
        &self,
        action: &'a Value,
    ) -> Result<std::borrow::Cow<'a, Value>, String> {
        let op = req(action, "op")?;
        if action.get("as").is_some() && !matches!(op, "place" | "addLight") {
            return Err("Only a new module, group or light can have a draft name.".into());
        }
        if matches!(op, "addLight" | "light") && action.get("parent").is_some() {
            return Err("Use a parent action for the light, or follow with topOf.".into());
        }
        let fields = ["id", "parent", "topOf", "copyOf"];
        if !fields.iter().any(|k| action[*k].is_object())
            && !action["ids"]
                .as_array()
                .is_some_and(|a| a.iter().any(Value::is_object))
        {
            return Ok(std::borrow::Cow::Borrowed(action));
        }
        let mut a = action.clone();
        for key in fields {
            if !a[key].is_object() {
                continue;
            }
            match (key, op) {
                ("id", "light" | "removeLight") | ("copyOf", "addLight") => {
                    self.light(&mut a[key])?
                }
                (
                    "id",
                    "parent" | "object" | "removeObject" | "removeBranch" | "duplicateObject"
                    | "mirrorObject",
                )
                | ("parent", "parent" | "place" | "object" | "duplicateObject" | "mirrorObject")
                | ("topOf", "addLight") => {
                    let binding = self.lookup(&a[key])?;
                    if binding.fixture.is_some()
                        && (key == "topOf" || (key == "id" && op != "parent"))
                    {
                        return Err("Choose a scene object for this action.".into());
                    }
                    a[key] = json!(binding.node);
                }
                _ => return Err(format!("Unsupported draft reference in {key} for {op}.")),
            }
        }
        if let Some(ids) = a.get_mut("ids").and_then(Value::as_array_mut) {
            for id in ids {
                self.light(id)?;
            }
        }
        Ok(std::borrow::Cow::Owned(a))
    }
}
