//! Saved definitions live in the project. No path here denotes a host file.
use super::*;
use history::{Change, Kind};
const MAX_TARGETS: usize = 512;

fn items(catalog: &Value) -> Result<&[Value], String> {
    if catalog.get("error").is_some() {
        return Err("Saved stack catalogue unavailable.".into());
    }
    catalog["items"]
        .as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| "Saved stack catalogue unavailable.".into())
}
fn uses(item: &Value) -> Result<&[Value], String> {
    item["uses"]
        .as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| "Missing linked stack owners.".into())
}
fn owner(doc: &Doc, scope: &Scope, target: &Value) -> Result<(), String> {
    let id = target["fixture"].as_str().ok_or("Missing stack owner.")?;
    scope.stack_access(doc, id)
}

// Keep inspector detail out of the model's initial prompt. Never include a
// serialized graph, private storage locator or an out-of-selection use.
pub(super) fn context(doc: &Doc, scope: &Scope) -> Value {
    let catalog = doc.saved_catalog();
    let mut rows = Vec::new();
    let mut bytes = 0;
    let mut truncated = catalog.get("error").is_some();
    let mut review = scope.clone();
    review.review = Some(Default::default());
    for item in items(&catalog).unwrap_or_default() {
        let Ok(links) = uses(item) else { continue };
        let mut visible = Vec::new();
        for link in links {
            if owner(doc, &review, link).is_err() {
                continue;
            }
            let Some(layer) = link["layer"].as_u64().filter(|l| *l < 3) else {
                continue;
            };
            visible.push(json!({"fixture":link["fixture"],"layer":layer+1,"node":link["node"],"diverged":link["diverged"],"overrides":link["overrides"]}));
        }
        let fields: Vec<_> = item["fields"]
            .as_array()
            .into_iter()
            .flatten()
            .take(128)
            .map(|f| json!({"path":f["path"],"property":f["property"],"value":f["value"]}))
            .collect();
        let row = json!({"id":item["id"],"name":item["name"],"behavior":item["behavior"],"restricted":visible.len()!=links.len(),"uses":visible,"fields":fields,"truncated":item["fields"].as_array().is_some_and(|f|f.len()>128)});
        bytes += row.to_string().len();
        if bytes > 128_000 {
            truncated = true;
            break;
        }
        rows.push(row);
    }
    json!({"items":rows,"truncated":truncated})
}

fn text<'a>(v: &'a Value, key: &str) -> Result<&'a str, String> {
    v[key]
        .as_str()
        .filter(|s| !s.trim().is_empty() && !s.chars().any(char::is_control))
        .ok_or_else(|| format!("Invalid saved stack {key}."))
}

fn request(doc: &Doc, scope: &Scope, a: &Value, catalog: &Value) -> Result<Value, String> {
    let op = text(a, "command")?
        .strip_prefix("saved.")
        .ok_or("Missing saved stack command.")?;
    let fields: &[&str] = match op {
        "save" | "share" | "consolidate" => &["name", "targets"],
        "set" => &["id", "path", "property", "value"],
        "copy" | "link" | "update" => &["id", "targets"],
        "unique" => &["id", "targets"],
        "override" => &["id", "targets", "path", "property", "value"],
        "reset" => &["id", "targets", "path", "property"],
        "delete" => &["id"],
        _ => return Err("Unsupported saved stack action.".into()),
    };
    if a["op"] != "studio"
        || a.as_object().is_none_or(|m| m.len() != fields.len() + 2)
        || fields.iter().any(|k| a.get(*k).is_none())
    {
        return Err("Use only the listed saved stack fields.".into());
    }
    let mut out = json!({"action":op,"targets":[]});
    if fields.contains(&"name") {
        let name = text(a, "name")?;
        if name.chars().count() > 60 {
            return Err("Use at most 60 characters.".into());
        }
        out["name"] = json!(name.trim());
    }
    if fields.contains(&"targets") {
        let ts = a["targets"].as_array().ok_or("Choose stack targets.")?;
        if !(1..=MAX_TARGETS).contains(&ts.len())
            || matches!(op, "save" | "update") && ts.len() != 1
            || matches!(op, "consolidate" | "share") && ts.len() < 2
        {
            return Err("Invalid saved stack target count.".into());
        }
        let mut seen = BTreeSet::new();
        for t in ts {
            owner(doc, scope, t)?;
            let id = text(t, "fixture")?;
            let layer = t["layer"]
                .as_u64()
                .filter(|n| (1..=3).contains(n))
                .ok_or("Choose layer 1–3.")?
                - 1;
            let node = t
                .get("node")
                .map(|n| n.as_u64().ok_or("Invalid node."))
                .transpose()?;
            if t.as_object()
                .is_none_or(|m| m.len() != 2 + usize::from(node.is_some()))
                || !seen.insert((id, layer, node))
            {
                return Err("Duplicate or malformed stack target.".into());
            }
            let mut target = json!({"fixture":id,"layer":layer});
            if let Some(n) = node {
                target["node"] = json!(n)
            }
            out["targets"].as_array_mut().unwrap().push(target);
        }
    }
    if fields.contains(&"id") {
        let id = text(a, "id")?;
        let item = items(catalog)?
            .iter()
            .find(|i| i["id"] == id)
            .ok_or("Saved definition changed. Inspect again.")?;
        out["id"] = json!(id);
        if matches!(op, "update" | "delete" | "set") {
            if op == "set" && uses(item)?.is_empty() {
                return Err("Link a fixture before editing this definition.".into());
            }
            if op == "delete" {
                if scope.selected_only {
                    return Err("Choose Entire scene before deleting a definition.".into());
                }
                if uses(item)?.is_empty() {
                    scope.allow("Lighting")?;
                }
            }
            for link in uses(item)? {
                owner(doc, scope, link)?;
            }
        }
        if matches!(op, "override" | "reset" | "set") {
            let prop = text(a, "property")?;
            let path = a["path"]
                .as_str()
                .ok_or("Expected a relative definition path.")?;
            if !item["fields"].as_array().is_some_and(|fs| {
                fs.iter()
                    .any(|f| f["path"] == path && f["property"] == prop)
            }) {
                return Err("Inspect the saved field first.".into());
            }
            out["path"] = json!(path);
            out["property"] = json!(prop);
            if matches!(op, "override" | "set") {
                let v = &a["value"];
                if !(v.is_boolean()
                    || v.is_number()
                    || v.is_string()
                    || v.as_array()
                        .is_some_and(|a| a.len() <= 4 && a.iter().all(Value::is_number)))
                {
                    return Err("Unsupported saved field value.".into());
                }
                out["value"] = v.clone();
            }
        }
    }
    Ok(out)
}

pub(super) fn execute(doc: &mut Doc, a: &Value, scope: &Scope) -> Result<(), String> {
    let req = request(doc, scope, a, &doc.saved_catalog())?;
    doc.saved_edit(&req)
}

pub(super) fn audit(
    before: &Doc,
    after: &Doc,
    scope: &Scope,
    changes: &mut Vec<Change>,
) -> Result<(), String> {
    // Compare stored definitions, not only the projected field list. Structural
    // changes can preserve every exposed value. Divergence alone is a normal
    // local layer edit and does not publish a definition.
    fn library(doc: &Doc) -> Option<&Value> {
        doc.source.as_ref()?.extra.get("saved_stacks")
    }
    if library(before) == library(after) {
        return Ok(());
    }
    let old = before.saved_catalog();
    let new = after.saved_catalog();
    let a = items(&old)?;
    let b = items(&new)?;
    let ids = a
        .iter()
        .chain(b)
        .map(|i| text(i, "id"))
        .collect::<Result<BTreeSet<_>, _>>()?;
    for id in ids {
        let prev = a.iter().find(|v| v["id"] == id);
        let next = b.iter().find(|v| v["id"] == id);
        let old_item = library(before).and_then(|l| l["items"].get(id));
        let new_item = library(after).and_then(|l| l["items"].get(id));
        if old_item == new_item {
            continue;
        }
        let shared = old_item
            .zip(new_item)
            .is_some_and(|(p, n)| p["stack"] != n["stack"]);
        if next.is_none() {
            if scope.selected_only {
                return Err("Choose Entire scene before deleting a definition.".into());
            }
            if prev.map(uses).transpose()?.unwrap_or_default().is_empty() {
                scope.allow("Lighting")?;
            }
        }
        // Link metadata includes anchors and namespace IDs not in the summary.
        // Check both lost and added references, even for visually identical graphs.
        for (doc, from, to) in [(before, old_item, new_item), (after, new_item, old_item)] {
            let other = to.and_then(|v| v["uses"].as_array());
            for link in from
                .and_then(|v| v["uses"].as_array())
                .into_iter()
                .flatten()
            {
                if !other.is_some_and(|links| links.contains(link)) {
                    owner(doc, scope, &link["target"])?;
                }
            }
        }
        let prior = prev.map(uses).transpose()?.unwrap_or_default();
        let current = next.map(uses).transpose()?.unwrap_or_default();
        for (doc, links, other) in [(before, prior, current), (after, current, prior)] {
            for link in links {
                if shared || !other.contains(link) {
                    owner(doc, scope, link)?;
                }
            }
        }
        let verb = match (prev, next) {
            (None, _) => "Save",
            (_, None) => "Delete",
            _ if shared => "Update",
            _ => "Change links for",
        };
        let name = text(next.or(prev).unwrap(), "name")?;
        changes.push(Change {
            kind: Kind::Object,
            id: format!("saved:{id}"),
            label: format!("{verb} {name} · {} linked uses", current.len()),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rig() -> Studio {
        let mut s = Studio::new();
        let mut p = Project::demo();
        for i in 9..=21 {
            let mut f = p.fixtures[0].clone();
            f.id = format!("fixture-{i}");
            f.address = (i * 3) as _;
            p.content
                .insert(f.id.clone(), p.content["fixture-1"].clone());
            p.fixtures.push(f);
        }
        s.doc = Doc::new(p);
        s
    }
    fn target(i: usize) -> Value {
        json!({"fixture":format!("fixture-{i}"),"layer":1})
    }
    fn apply(d: &mut Doc, a: Value) {
        execute(d, &a, &Scope::from_studio(&Studio::new())).unwrap()
    }
    fn save(d: &mut Doc) -> Value {
        apply(
            d,
            json!({"op":"studio","command":"saved.save","name":"Pulse","targets":[target(1)]}),
        );
        d.saved_catalog()["items"][0]["id"].clone()
    }
    fn period(d: &Doc, i: usize) -> Value {
        d.project.content[&format!("fixture-{i}")][0]
            .as_ref()
            .unwrap()
            .root
            .drivers["Value"]
            .children[0]
            .children[0]
            .properties["Period"]
            .clone()
    }
    fn propose(s: &mut Studio, actions: Vec<Value>) -> Result<(), String> {
        s.stagehand_finish(
            "Reuse pulse".into(),
            Scope::from_studio(s),
            Plan {
                actions,
                reply: "Review".into(),
            },
        )
    }
    #[test]
    fn five_references_share_one_source_and_preserve_a_local_exception() {
        let mut s = rig();
        let targets = (1..=5).map(target).collect::<Vec<_>>();
        let share = json!({"op":"studio","command":"saved.share","name":"Pulse","targets":targets});
        let mut restricted = Scope::from_studio(&s);
        restricted.selected_only = true;
        restricted.fixtures = (1..=4).map(|i| format!("fixture-{i}")).collect();
        assert!(edits::candidate(&s.doc, std::slice::from_ref(&share), &restricted).is_err());
        propose(&mut s, vec![share]).unwrap();
        assert_eq!(
            s.stagehand_preview_doc().unwrap().saved_catalog()["items"][0]["uses"]
                .as_array()
                .unwrap()
                .len(),
            5
        );
        s.stagehand_action("apply").unwrap();
        let id = s.doc.saved_catalog()["items"][0]["id"].clone();
        let path = "/drivers/Value/children/0/children/0";
        apply(
            &mut s.doc,
            json!({"op":"studio","command":"saved.override","id":id,"targets":[target(2)],"path":path,"property":"Period","value":3.}),
        );
        let before = s.doc.clone();
        let set = json!({"op":"studio","command":"saved.set","id":id,"path":path,"property":"Period","value":7.});
        assert!(edits::candidate(&s.doc, std::slice::from_ref(&set), &restricted).is_err());
        propose(&mut s, vec![set]).unwrap();
        let draft = s.stagehand_preview_doc().unwrap();
        for i in 1..=5 {
            assert_eq!(period(draft, i), if i == 2 { 3. } else { 7. });
        }
        assert_eq!(s.doc.project, before.project);
        s.stagehand_action("apply").unwrap();
        s.stagehand_action("undo").unwrap();
        assert_eq!(s.doc.project, before.project);
        assert_eq!(s.doc.saved_catalog(), before.saved_catalog());
    }

    #[test]
    fn four_of_twenty_cannot_publish_and_a_local_override_survives_one_undo() {
        let mut s = rig();
        let id = save(&mut s.doc);
        apply(
            &mut s.doc,
            json!({"op":"studio","command":"saved.link","id":id,"targets":(2..=21).map(target).collect::<Vec<_>>()}),
        );
        let update = json!({"op":"studio","command":"saved.update","id":id,"targets":[target(1)]});
        let mut restricted = Scope::from_studio(&s);
        restricted.selected_only = true;
        restricted.fixtures = (1..=5).map(|i| format!("fixture-{i}")).collect();
        let summary = context(&s.doc, &restricted);
        assert_eq!(summary["items"][0]["uses"].as_array().unwrap().len(), 4);
        assert_eq!(summary["items"][0]["restricted"], true);
        assert!(edits::candidate(&s.doc, std::slice::from_ref(&update), &restricted).is_err());
        let local = json!({"op":"studio","command":"saved.override","id":id,"targets":[target(2)],"path":"/drivers/Value/children/0/children/0","property":"Period","value":3.});
        let (d, _) = edits::candidate(&s.doc, &[local], &restricted).unwrap();
        s.doc = d;
        s.doc.project.content.get_mut("fixture-1").unwrap()[0]
            .as_mut()
            .unwrap()
            .root
            .drivers
            .get_mut("Value")
            .unwrap()
            .children[0]
            .children[0]
            .properties
            .insert("Period".into(), json!(7.));
        let before = s.doc.clone();
        propose(&mut s, vec![update]).unwrap();
        let preview = s.stagehand_preview_doc().unwrap();
        assert_eq!(period(preview, 2), 3.);
        for i in 3..=21 {
            assert_eq!(period(preview, i), 7.);
        }
        assert_eq!(s.doc.project, before.project);
        assert!(control_preview::impact(&before, preview, &restricted).is_err());
        s.stagehand_action("apply").unwrap();
        assert_eq!(period(&s.doc, 21), 7.);
        s.stagehand_action("undo").unwrap();
        assert_eq!(s.doc.project, before.project);
        assert_eq!(s.doc.saved_catalog(), before.saved_catalog());
    }
    #[test]
    fn save_only_requests_approval_and_a_bad_suffix_leaves_no_definition() {
        let mut s = rig();
        let before = s.doc.clone();
        let action =
            json!({"op":"studio","command":"saved.save","name":"First","targets":[target(1)]});
        assert!(
            propose(
                &mut s,
                vec![
                    action.clone(),
                    json!({"op":"studio","command":"saved.export"})
                ]
            )
            .is_err()
        );
        assert_eq!(s.doc.saved_catalog(), before.saved_catalog());
        s.stagehand.lighting = false;
        propose(&mut s, vec![action]).unwrap();
        assert!(s.stagehand_preview_doc().is_none());
        assert!(s.stagehand_action("apply").is_err());
        s.stagehand_action("once").unwrap();
        assert_eq!(
            s.stagehand_preview_doc().unwrap().saved_catalog()["items"][0]["name"],
            "First"
        );
        s.stagehand_action("apply").unwrap();
        assert_eq!(s.doc.project.content, before.project.content);
        s.stagehand_action("undo").unwrap();
        assert_eq!(s.doc.saved_catalog(), before.saved_catalog());
    }
    #[test]
    fn reset_and_delete_use_real_catalogue_and_refuse_unlisted_fields() {
        let mut s = rig();
        let id = save(&mut s.doc);
        let delete = json!({"op":"studio","command":"saved.delete","id":id});
        let scope = Scope::from_studio(&s);
        let (empty, _) = edits::candidate(&s.doc, std::slice::from_ref(&delete), &scope).unwrap();
        assert_eq!(empty.saved_catalog()["items"], json!([]));
        apply(
            &mut s.doc,
            json!({"op":"studio","command":"saved.link","id":id,"targets":[target(2)]}),
        );
        assert!(edits::candidate(&s.doc, &[delete], &scope).is_err());
        let old = period(&s.doc, 2);
        let mut action = json!({"op":"studio","command":"saved.override","id":id,"targets":[target(2)],"path":"/drivers/Value/children/0/children/0","property":"Period","value":3.});
        apply(&mut s.doc, action.clone());
        assert_eq!(period(&s.doc, 2), 3.);
        action["command"] = json!("saved.reset");
        assert!(edits::candidate(&s.doc, std::slice::from_ref(&action), &scope).is_err());
        action.as_object_mut().unwrap().remove("value");
        let (reset, _) = edits::candidate(&s.doc, &[action], &scope).unwrap();
        assert_eq!(period(&reset, 2), old);
    }

    #[test]
    fn implicit_virtual_owner_requires_emitter_approval_even_for_physical_source() {
        let mut s = rig();
        let id = save(&mut s.doc);
        s.doc
            .project
            .fixtures
            .iter_mut()
            .find(|f| f.id == "fixture-2")
            .unwrap()
            .pixel_positions
            .clear();
        let mut scope = Scope::from_studio(&s);
        scope.emitters = false;
        let mut cat = s.doc.saved_catalog();
        cat["items"][0]["uses"] = json!([{"fixture":"fixture-2","layer":0,"node":1}]);
        let update = json!({"op":"studio","command":"saved.update","id":id,"targets":[target(1)]});
        assert!(request(&s.doc, &scope, &update, &cat).is_err());
        scope.review = Some(Default::default());
        let req = request(&s.doc, &scope, &update, &cat).unwrap();
        assert_eq!(req["targets"][0]["layer"], 0);
        assert_eq!(
            scope.review.unwrap().into_inner(),
            BTreeSet::from(["Emitters"])
        );
    }

    #[test]
    fn copy_and_consolidate_keep_content_and_detach_is_local() {
        let mut s = rig();
        let id = save(&mut s.doc);
        apply(
            &mut s.doc,
            json!({"op":"studio","command":"saved.copy","id":id,"targets":[target(2)]}),
        );
        let old = s.doc.project.content.clone();
        let (next,_)=edits::candidate(&s.doc,&[json!({"op":"studio","command":"saved.consolidate","name":"Pair","targets":[target(1),target(2)]})],&Scope::from_studio(&s)).unwrap();
        assert_eq!(next.project.content, old);
        let catalog = next.saved_catalog();
        let item = catalog["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["name"] == "Pair")
            .unwrap();
        let mut restricted = Scope::from_studio(&s);
        restricted.selected_only = true;
        restricted.fixtures = BTreeSet::from(["fixture-2".into()]);
        let (detached,_)=edits::candidate(&next,&[json!({"op":"studio","command":"saved.unique","id":item["id"],"targets":[target(2)]})],&restricted).unwrap();
        assert_eq!(detached.project.content, old);
    }
}
