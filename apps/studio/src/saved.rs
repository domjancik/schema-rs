//! Project definitions belong to the engine. Recent results and personal
//! snapshots are deliberately outside the serializable project and chat.
use crate::*;
use schema_rs::saved;
use std::cell::OnceCell;
mod definition;
mod maintenance;
mod matches;
pub(crate) use maintenance::{maintain, remove_slot};

#[cfg(test)]
mod tests;

const STORE: &str = "saved-stacks-v1";
const MAX_PACKAGE: usize = 2 * 1024 * 1024;

impl Doc {
    pub(crate) fn saved_catalog(&self) -> Value {
        if !self
            .source
            .as_ref()
            .is_some_and(|a| a.extra.contains_key("saved_stacks"))
        {
            return saved::catalog(&self.project);
        }
        let mut p = self.project.clone();
        p.authoring = self.source.as_deref().cloned();
        saved::catalog(&p)
    }

    pub(crate) fn saved_edit(&mut self, request: &Value) -> Result<(), String> {
        let mut p = self.authored()?;
        saved::edit(&mut p, request)?;
        self.install_saved(p)
    }

    fn install_saved(&mut self, project: Project) -> Result<(), String> {
        let mut next = self.clone();
        next.project = project;
        next.read_authoring()?;
        next.repair();
        *self = next;
        Ok(())
    }

    fn saved_package(&self, id: &str) -> Result<Value, String> {
        saved::export(&self.authored()?, id)
    }
}

#[derive(Clone, Serialize, Deserialize)]
struct Snapshot {
    id: String,
    name: String,
    package: Value,
}

#[derive(Default)]
pub(crate) struct Shelf {
    recent: Vec<Snapshot>,
    personal: OnceCell<Vec<Snapshot>>,
}

fn read_personal() -> Result<Vec<Snapshot>, String> {
    let Some(raw) = storage::store(STORE, None) else {
        return Ok(vec![]);
    };
    serde_json::from_str(&raw).map_err(|_| "Personal library could not be read".into())
}

fn summaries(items: &[Snapshot]) -> Vec<Value> {
    items
        .iter()
        .map(|s| json!({"id":s.id,"name":s.name}))
        .collect()
}

impl Shelf {
    pub(crate) fn clear_recent(&mut self) {
        self.recent.clear()
    }

    pub(crate) fn remember(&mut self, before: &Doc, after: &Doc) {
        // Only applied layers. No conversations, rejected drafts or full docs.
        let mut roots = vec![];
        for (fixture, layers) in &after.project.content {
            for (layer, slot) in layers.iter().enumerate() {
                let Some(stack) = slot else { continue };
                if before
                    .project
                    .content
                    .get(fixture)
                    .and_then(|l| l.get(layer))
                    == Some(slot)
                    || roots.contains(&&stack.root)
                {
                    continue;
                }
                roots.push(&stack.root);
                if let Ok(item) = Self::snapshot(after, fixture, layer, stack) {
                    self.recent
                        .retain(|v| v.name != item.name || v.package != item.package);
                    self.recent.insert(0, item);
                    self.recent.truncate(16);
                }
                if roots.len() >= 16 {
                    return;
                }
            }
        }
    }

    fn snapshot(d: &Doc, fixture: &str, layer: usize, stack: &Stack) -> Result<Snapshot, String> {
        let mut p = d.project.clone();
        p.authoring = None;
        let name = if stack.name.trim().is_empty() {
            &stack.root.behavior
        } else {
            &stack.name
        };
        saved::edit(
            &mut p,
            &json!({"action":"save","name":name,"targets":[{"fixture":fixture,"layer":layer}]}),
        )?;
        let catalog = saved::catalog(&p);
        let id = catalog["items"][0]["id"].as_str().ok_or("No saved stack")?;
        Ok(Snapshot {
            id: storage::new_id()?,
            name: name.clone(),
            package: saved::export(&p, id)?,
        })
    }

    fn keep(&mut self, item: Snapshot) -> Result<(), String> {
        let mut items = read_personal()?;
        items.retain(|v| v.package != item.package);
        items.insert(0, item);
        let raw = serde_json::to_string(&items).map_err(|e| e.to_string())?;
        storage::store(STORE, Some(&raw));
        if storage::store(STORE, None).as_deref() != Some(raw.as_str()) {
            return Err(
                "Could not write the personal library. Export the stack as a file instead.".into(),
            );
        }
        self.personal = OnceCell::from(items);
        Ok(())
    }
}

impl Studio {
    pub(crate) fn saved_storage_catalog(&self) -> Value {
        let personal = self
            .saved_shelf
            .personal
            .get_or_init(|| read_personal().unwrap_or_default());
        json!({"personal":summaries(personal),"recent":summaries(&self.saved_shelf.recent)})
    }

    pub(crate) fn import_saved_stack(&mut self, raw: &str) -> Result<(), String> {
        if raw.len() > MAX_PACKAGE {
            return Err("Saved stack exceeds 2 MiB".into());
        }
        let mut package: Value = serde_json::from_str(raw).map_err(|e| e.to_string())?;
        let mut next = self.doc.clone();
        let mut p = next.authored()?;
        // Definition IDs are project-local. Independent projects commonly
        // both start at stack-1. Never replace an existing definition.
        if let Some(id) = package["id"].as_str()
            && saved::catalog(&p)["items"]
                .as_array()
                .is_some_and(|items| items.iter().any(|v| v["id"] == id))
        {
            if saved::export(&p, id)? == package {
                return Err("Already in Saved Stacks".into());
            }
            package["id"] = json!(storage::new_id()?);
        }
        saved::import(&mut p, &package)?;
        next.install_saved(p)?;
        self.commit(next, "Imported saved stack")
    }

    pub(crate) fn saved_storage_action(&mut self, arg: &str) -> Result<(), String> {
        let (op, id) = arg.split_once(':').unwrap_or((arg, ""));
        match op {
            "import" => {
                #[cfg(target_arch = "wasm32")]
                bridge::chooseProject(&format!("saved:{}", self.serial));
                #[cfg(not(target_arch = "wasm32"))]
                self.begin("saved_path", "Import saved stack · path", String::new());
            }
            "export" => {
                let text = self.doc.saved_package(id)?.to_string();
                if text.len() > MAX_PACKAGE {
                    return Err("Saved stack exceeds 2 MiB".into());
                }
                let name = format!("stack-{}.schema.json", storage::new_id()?);
                #[cfg(target_arch = "wasm32")]
                bridge::downloadText(&name, &text);
                #[cfg(not(target_arch = "wasm32"))]
                {
                    std::fs::create_dir_all("saves").map_err(|e| e.to_string())?;
                    std::fs::write(format!("saves/{name}"), text).map_err(|e| e.to_string())?;
                }
                self.say(format!("Exported {name}"));
            }
            "keep" => {
                let package = self.doc.saved_package(id)?;
                let catalog = self.doc.saved_catalog();
                let name = catalog["items"]
                    .as_array()
                    .and_then(|items| items.iter().find(|i| i["id"] == id))
                    .and_then(|i| i["name"].as_str())
                    .ok_or("Saved stack unavailable")?
                    .to_owned();
                self.saved_shelf.keep(Snapshot {
                    id: storage::new_id()?,
                    name,
                    package,
                })?;
                self.say("Kept in your personal library on this device");
            }
            "personal" | "recent" => {
                let items = if op == "personal" {
                    self.saved_shelf
                        .personal
                        .get_or_init(|| read_personal().unwrap_or_default())
                } else {
                    &self.saved_shelf.recent
                };
                let item = items
                    .iter()
                    .find(|s| s.id == id)
                    .ok_or("Snapshot unavailable")?;
                self.import_saved_stack(&item.package.to_string())?;
            }
            _ => return Err("Unknown saved stack action".into()),
        }
        Ok(())
    }
}
