//! Preserve use identity when unrelated Studio commands remove owners or slots.
//! Ordinary in-place edits must remain publishable, even while they diverge.
use super::*;

const KEY: &str = "saved_stacks";
const INVALID: &str = "Cannot safely update these saved stack links";

fn library(d: &Doc) -> Option<&Value> {
    d.source.as_ref()?.extra.get(KEY)
}

fn put(d: &mut Doc, data: Value) -> Result<(), String> {
    let a = d.source.as_mut().ok_or(INVALID)?;
    Arc::make_mut(a).extra.insert(KEY.into(), data);
    Ok(())
}

fn address(link: &Value) -> Result<(&str, usize, Option<u64>), String> {
    let t = &link["target"];
    let fixture = t["fixture"].as_str().ok_or(INVALID)?;
    let layer = usize::try_from(t["layer"].as_u64().ok_or(INVALID)?).map_err(|_| INVALID)?;
    let node = if t["node"].is_null() {
        None
    } else {
        Some(t["node"].as_u64().ok_or(INVALID)?)
    };
    Ok((fixture, layer, node))
}

/// Called by LayerChange before removing the slot. Two identical layers
/// can have different links, so a graph diff cannot identify the removed one.
pub(crate) fn remove_slot(
    d: &mut Doc,
    fixture: &str,
    index: usize,
    compact: bool,
) -> Result<(), String> {
    let Some(mut data) = library(d).cloned() else {
        return Ok(());
    };
    if data["version"] != 1 {
        return Err(INVALID.into());
    }
    for item in data["items"].as_object_mut().ok_or(INVALID)?.values_mut() {
        let uses = item["uses"].as_array_mut().ok_or(INVALID)?;
        for i in (0..uses.len()).rev() {
            let (owner, layer, _) = address(&uses[i])?;
            if owner != fixture {
                continue;
            }
            if layer == index {
                uses.remove(i);
            } else if compact && layer > index {
                uses[i]["target"]["layer"] = json!(layer - 1);
            }
        }
    }
    put(d, data)
}

fn exists(p: &Project, fixture: &str, layer: usize, node: Option<u64>) -> bool {
    p.content
        .get(fixture)
        .and_then(|layers| layers.get(layer))
        .and_then(Option::as_ref)
        .is_some_and(|s| node.is_none_or(|id| s.root.find(id).is_some()))
}

/// Drop bindings when their fixture, layer or branch genuinely disappears.
/// Never reattach a stale address to a newly created block with the same ID.
pub(crate) fn maintain(before: &Doc, next: &mut Doc) -> Result<(), String> {
    let old = library(before);
    let Some(data) = library(next) else {
        if old.is_some() {
            return Err("This edit would remove the project’s saved stacks".into());
        }
        return Ok(());
    };
    if before.project.content == next.project.content {
        return Ok(());
    }
    if data["version"] != 1 {
        return Err(INVALID.into());
    }
    let mut cleaned = None;
    for (id, item) in data["items"].as_object().ok_or(INVALID)? {
        let uses = item["uses"].as_array().ok_or(INVALID)?;
        for (i, link) in uses.iter().enumerate().rev() {
            let (owner, layer, node) = address(link)?;
            let prior = before.project.content.get(owner);
            let slots = next.project.content.get(owner);
            // A normal slot removal goes through remove_slot, which moves the
            // addresses. Never guess where to publish after an unrelated resize.
            if let (Some(a), Some(b)) = (prior, slots)
                && b.len() < a.len()
                && a.get(layer) != b.get(layer)
                && old.is_some_and(|lib| lib["items"][id]["uses"] == item["uses"])
            {
                return Err("Remove the linked layer using the layer menu first".into());
            }
            let live = exists(&next.project, owner, layer, node);
            let was_live = exists(&before.project, owner, layer, node);
            if live && was_live {
                continue;
            }
            let previous = old
                .and_then(|lib| lib["items"][id]["uses"].as_array())
                .is_some_and(|links| links.contains(link));
            if live && !previous {
                continue;
            }
            if !live && !was_live && previous && (prior.is_none() || slots.is_some()) {
                continue;
            }
            if live || !previous {
                return Err(INVALID.into());
            }
            if slots.is_some_and(|slots| slots.len() <= layer) {
                return Err("Remove the linked layer using the layer menu first".into());
            }
            let changed = cleaned.get_or_insert_with(|| data.clone());
            changed["items"][id]["uses"]
                .as_array_mut()
                .ok_or(INVALID)?
                .remove(i);
        }
    }
    if let Some(changed) = cleaned {
        put(next, changed)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> Studio {
        let mut s = Studio::new();
        s.doc.switch("fixture-1".into(), 0);
        let stack = Some(Stack {
            enabled: true,
            name: "Pulse".into(),
            root: scenic::new_node("Create.Value", 1).unwrap(),
        });
        *s.doc.layers_mut() = vec![stack.clone(), stack];
        for (layer, id) in [(0, "a"), (1, "b")] {
            s.doc
                .saved_edit(&json!({"action":"consolidate","name":id,"id":id,
                    "targets":[{"fixture":"fixture-1","layer":layer}]}))
                .unwrap();
        }
        s
    }

    #[test]
    fn identical_adjacent_layers_keep_the_correct_definition_after_compact_and_undo() {
        let mut s = setup();
        let before = s.doc.saved_catalog();
        s.remove_layer(&format!("{}:0:fixture-1", s.serial), true)
            .unwrap();
        let catalog = s.doc.saved_catalog();
        assert_eq!(catalog["items"][0]["uses"], json!([]));
        assert_eq!(catalog["items"][1]["uses"][0]["layer"], 0);
        assert_eq!(catalog["items"][1]["uses"][0]["diverged"], false);
        s.history_step(false);
        assert_eq!(s.doc.saved_catalog(), before);
        s.history_step(true);
        assert_eq!(s.doc.saved_catalog(), catalog);
    }

    #[test]
    fn clearing_a_slot_does_not_shift_another_use() {
        let mut s = setup();
        s.remove_layer(&format!("{}:0:fixture-1", s.serial), false)
            .unwrap();
        let catalog = s.doc.saved_catalog();
        assert_eq!(catalog["items"][0]["uses"], json!([]));
        assert_eq!(catalog["items"][1]["uses"][0]["layer"], 1);
    }

    #[test]
    fn owner_deletion_releases_uses_but_keeps_definitions() {
        let s = setup();
        let mut d = s.doc.clone();
        d.project.content.remove("fixture-1");
        d.project.fixtures.retain(|f| f.id != "fixture-1");
        maintain(&s.doc, &mut d).unwrap();
        let catalog = d.saved_catalog();
        assert_eq!(catalog["items"].as_array().unwrap().len(), 2);
        for item in catalog["items"].as_array().unwrap() {
            assert_eq!(item["uses"], json!([]));
        }
    }

    #[test]
    fn unexpected_shrink_and_metadata_loss_are_rejected() {
        let s = setup();
        let mut d = s.doc.clone();
        d.layers_mut().remove(0);
        assert!(maintain(&s.doc, &mut d).is_err());
        let mut d = s.doc.clone();
        d.source = None;
        assert!(maintain(&s.doc, &mut d).is_err());
    }

    #[test]
    fn locally_edited_source_can_publish_or_detach() {
        let s = setup();
        let mut d = s.doc.clone();
        d.layers_mut()[0]
            .as_mut()
            .unwrap()
            .root
            .properties
            .insert("Value".into(), json!(0.25));
        maintain(&s.doc, &mut d).unwrap();
        assert_eq!(d.saved_catalog()["items"][0]["uses"][0]["diverged"], true);
        for action in ["update", "unique"] {
            let mut next = d.clone();
            next.saved_edit(&json!({"action":action,"id":"a",
                "targets":[{"fixture":"fixture-1","layer":0}]}))
                .unwrap();
            maintain(&d, &mut next).unwrap();
            let uses = &next.saved_catalog()["items"][0]["uses"];
            if action == "update" {
                assert_eq!(uses[0]["diverged"], false);
            } else {
                assert_eq!(*uses, json!([]));
            }
        }
    }
}
