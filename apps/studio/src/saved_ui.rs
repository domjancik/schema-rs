//! Presentation only. The shared adapter owns definitions, links and overrides.
//! Keep large requests out of hit keys and freeze the edit target while a menu is open.
use crate::*;

#[cfg(test)]
mod tests;

#[derive(Default)]
pub(crate) struct Browser {
    revision: u64,
    fixture: String,
    layer: usize,
    node: u64,
    selected: BTreeSet<String>,
    generation: u64,
    title: String,
    subtitle: String,
    entries: Vec<Entry>,
    page: usize,
    pending: Option<Value>,
    pub(crate) initial: Value,
}
struct Entry {
    op: &'static str,
    title: String,
    data: Value,
}
fn row(op: &'static str, title: impl Into<String>, data: impl Into<Value>) -> Entry {
    Entry {
        op,
        title: title.into(),
        data: data.into(),
    }
}
fn items<'a>(data: &'a Value, key: &str) -> &'a [Value] {
    data[key].as_array().map_or(&[], Vec::as_slice)
}
fn label(data: &Value, key: &str) -> String {
    data[key].as_str().unwrap_or_default().to_owned()
}
fn name(data: &Value) -> String {
    data["name"]
        .as_str()
        .filter(|s| !s.is_empty())
        .or_else(|| data["id"].as_str())
        .unwrap_or("Unnamed")
        .to_owned()
}
fn short(v: &Value) -> String {
    v.as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| v.to_string())
        .chars()
        .take(36)
        .collect()
}
// A catalogue use includes diagnostics and local values. Only its address may
// cross the edit boundary. The engine rejects unknown target properties.
fn address(t: &Value) -> Value {
    let mut target = json!({"fixture":t["fixture"],"layer":t["layer"]});
    if let Some(node) = t["node"].as_u64() {
        target["node"] = json!(node);
    }
    target
}
fn location(t: &Value) -> String {
    let layer = t["layer"].as_u64().unwrap_or_default() + 1;
    match t["node"].as_u64() {
        Some(node) => format!("L{layer} · Block #{node}"),
        None => format!("L{layer}"),
    }
}
fn field_label(field: &Value) -> String {
    let path = label(field, "path")
        .replace("/children/", " › ")
        .replace("/drivers/", " › ")
        .replace("~1", "/")
        .replace("~0", "~");
    let property = label(field, "property");
    if path.is_empty() {
        property
    } else {
        format!("{property} · Root{path}")
    }
}
fn field_value<'a>(n: &'a Node, field: &Value) -> Option<&'a Value> {
    let mut node = n;
    let mut parts = field["path"].as_str()?.split('/').skip(1);
    while let Some(k) = parts.next() {
        let part = parts.next()?;
        node = match k {
            "children" => node.children.get(part.parse::<usize>().ok()?)?,
            "drivers" => node
                .drivers
                .get(&part.replace("~1", "/").replace("~0", "~"))?,
            _ => return None,
        };
    }
    node.properties.get(field["property"].as_str()?)
}
fn uses_here<'a>(doc: &Doc, item: &'a Value) -> impl Iterator<Item = &'a Value> {
    items(item, "uses")
        .iter()
        .filter(move |t| t["fixture"] == doc.fixture && t["layer"] == doc.layer)
}
fn step(size: P) -> f32 {
    if phone::compact(size) { 44. } else { 36. }
}
fn capacity(size: P) -> usize {
    ((size.y - 92.) / step(size)).floor().clamp(3., 12.) as usize
}

#[derive(Clone, Copy)]
pub(crate) struct Reference<'a> {
    pub id: &'a str,
    pub root: u64,
    pub name: &'a str,
    pub count: usize,
}

impl Doc {
    // Read just the link index while painting. Building the full edit catalogue
    // here would clone graphs and verify every linked use on each frame.
    pub(crate) fn stack_references(&self, layer: usize) -> impl Iterator<Item = Reference<'_>> {
        self.source
            .as_deref()
            .and_then(|a| a.extra.get("saved_stacks"))
            .or_else(|| self.project.authoring.as_ref()?.extra.get("saved_stacks"))
            .and_then(|lib| lib.get("items")?.as_object())
            .into_iter()
            .flatten()
            .flat_map(move |(id, item)| {
                let uses = items(item, "uses");
                uses.iter().filter_map(move |link| {
                    let t = &link["target"];
                    if t["fixture"] != self.fixture || t["layer"] != layer {
                        return None;
                    }
                    Some(Reference {
                        id,
                        root: link["ids"].get(0)?.as_u64()?,
                        name: item["stack"]["name"].as_str().unwrap_or(id),
                        count: uses.len(),
                    })
                })
            })
    }

    pub(crate) fn stack_reference(&self, node: u64) -> Option<Reference<'_>> {
        self.stack_references(self.layer).find(|link| {
            self.stack()
                .and_then(|s| s.root.find(link.root))
                .and_then(|n| n.find(node))
                .is_some()
        })
    }
}

impl Studio {
    pub(crate) fn stack_reference_key(&self, op: &str) -> String {
        format!(
            "reuse:{op}:{}:{}:{}:{}",
            self.serial, self.doc.selection, self.doc.layer, self.doc.fixture
        )
    }

    fn stack_reference_action(&mut self, op: &str, arg: &str) -> Result<(), String> {
        if self.stack_reference_key(op).strip_prefix("reuse:") != Some(arg) {
            return Err("Choose the current stack reference again".into());
        }
        let link = self
            .doc
            .stack_reference(self.doc.selection)
            .ok_or("This link has changed")?;
        let id = link.id.to_owned();
        let root = link.root;
        let def = self.reuse_definition(&id)?;
        let usage = uses_here(&self.doc, &def)
            .find(|t| t["node"] == root)
            .ok_or("Reference is unavailable")?;
        if op == "reference" {
            let target = address(usage);
            self.reuse_begin_session();
            return self.reuse_local(&id, &target);
        }
        if self.definition_edit.as_deref() == Some(id.as_str()) {
            self.set_definition_edit(None);
            self.say("Editing this instance");
        } else {
            if self.desk.locked {
                return Err("Unlock Perform to edit stacks".into());
            }
            if items(&def, "uses").iter().any(|t| t["diverged"] == true) {
                return Err(
                    "Publish or detach modified instances before editing the definition".into(),
                );
            }
            let message = format!("Editing {} · {} linked uses", name(&def), link.count);
            self.set_definition_edit(Some(id));
            self.say(message);
        }
        Ok(())
    }
}

impl Studio {
    pub(crate) fn reuse_button(&self, c: &mut Canvas, r: Box2) {
        c.action(
            r,
            "reuse",
            "bookmark",
            if r.w >= 78. { "Saved" } else { "" },
            MINT,
        );
        if let Some(hit) = c.hits.last_mut().filter(|h| h.key == "reuse") {
            hit.label = "Saved stacks · Save, copy or insert a Stack Reference".into();
        }
        if r.has(c.at) {
            c.port_hint = Some("Saved stacks · Save, copy or insert a Stack Reference".into());
        }
    }

    pub(crate) fn paint_reuse(&self, c: &mut Canvas, m: &Popup) {
        let w = (self.size.x - 16.).min(376.);
        let h = (self.size.y - 16.).min(70. + step(self.size) * m.rows.len() as f32);
        let at = m.pos.min(self.size - p(w + 8., h + 8.)).max(P::splat(8.));
        let r = rect(at.x, at.y, w, h);
        c.outline(r, 11., BASE, 0x46627c);
        c.hit(r, "body", "Saved stacks");
        c.icon(r.at() + p(15., 14.), "bookmark", 17., MINT);
        c.caption(r.part(41., 6., w - 53., 30.), &self.reuse.title, 15., WHITE);
        c.caption(
            r.part(15., 32., w - 30., 24.),
            &self.reuse.subtitle,
            12.,
            DIM,
        );
        c.fill(r.part(12., 59., w - 24., 1.), 0., EDGE);
        let dy = (h - 70.) / m.rows.len().max(1) as f32;
        for (i, (key, title)) in m.rows.iter().enumerate() {
            let q = r.part(6., 64. + dy * i as f32, w - 12., dy);
            let op = key.split(':').nth(1).unwrap_or_default();
            let (icon, tone) = match op {
                "link" => ("workflow", MINT),
                "copy" => ("copy", BLUE),
                "unique" => ("copy-plus", BLUE),
                "update" | "confirm" => ("check", MINT),
                "delete" | "delete-now" => ("trash", DANGER),
                "save-layer" | "save-branch" | "keep" => ("bookmark", MINT),
                "reset" => ("rotate-ccw", GOLD),
                "consolidate" => ("layers", LILAC),
                "back" | "prev" => ("chevron-left", DIM),
                "next" => ("chevron-right", MINT),
                "open" | "uses" => ("locate", BLUE),
                "override" | "field" | "local" => ("sliders-horizontal", LILAC),
                "export" => ("download", DIM),
                "import" => ("upload", DIM),
                "item" | "project" => ("layers", MINT),
                _ => ("folder-open", DIM),
            };
            let active = q.has(self.at) || self.focus.strip_prefix("menu:") == Some(key);
            if active {
                c.fill(q.inset(1.), 6., HOVER);
            }
            c.icon(q.at() + p(10., (dy - 17.) / 2.), icon, 17., tone);
            c.caption(
                q.part(36., 0., q.w - 46., dy),
                title,
                13.5,
                if tone == DANGER {
                    DANGER
                } else if active {
                    MINT
                } else {
                    WHITE
                },
            );
            c.hit(q, format!("menu:{key}"), title);
        }
    }

    fn reuse_page(&mut self, page: usize) {
        let ui = &mut self.reuse;
        ui.generation = ui.generation.wrapping_add(1);
        let n = ui.entries.len();
        let limit = capacity(self.size);
        let per = if n > limit { limit - 2 } else { limit };
        let pages = n.div_ceil(per).max(1);
        ui.page = page.min(pages - 1);
        let mut rows = Vec::new();
        if ui.page > 0 {
            rows.push((
                format!("reuse:prev:{}", ui.generation),
                "Previous page".to_string(),
            ));
        }
        for (i, e) in ui.entries.iter().enumerate().skip(ui.page * per).take(per) {
            rows.push((
                format!("reuse:{}:{}:{i}", e.op, ui.generation),
                e.title.clone(),
            ));
        }
        if ui.page + 1 < pages {
            rows.push((
                format!("reuse:next:{}", ui.generation),
                format!("More · {} / {pages}", ui.page + 1),
            ));
        }
        self.focus.clear();
        self.menu(rows);
    }
    fn reuse_menu(
        &mut self,
        title: impl Into<String>,
        subtitle: impl Into<String>,
        entries: Vec<Entry>,
    ) {
        let ui = &mut self.reuse;
        ui.title = title.into();
        ui.subtitle = subtitle.into();
        ui.entries = entries;
        self.reuse_page(0);
    }
    fn reuse_validate(&self) -> Result<(), String> {
        let ui = &self.reuse;
        if ui.revision != self.serial
            || ui.fixture != self.doc.fixture
            || ui.layer != self.doc.layer
            || ui.node != self.doc.selection
            || ui.selected != self.group
        {
            return Err("Selection or project changed. Reopen Saved stacks.".into());
        }
        Ok(())
    }
    fn reuse_targets(&self, scope: &str) -> Result<Vec<Value>, String> {
        let doc = &self.doc;
        let layer = doc.layer;
        let mut target = json!({"fixture":doc.fixture,"layer":layer});
        match scope {
            "branch" => target["node"] = json!(doc.node().ok_or("Choose a Block")?.id),
            "layer" => (),
            "selection" => {
                let targets = doc
                    .project
                    .fixtures
                    .iter()
                    .filter(|f| self.group.contains(&f.id))
                    .map(|f| json!({"fixture":f.id,"layer":layer}))
                    .collect::<Vec<_>>();
                if targets.len() < 2 || targets.len() != self.group.len() {
                    return Err("Select at least two fixtures".into());
                }
                return Ok(targets);
            }
            _ => return Err("Choose a stack target".into()),
        }
        Ok(vec![target])
    }
    fn reuse_fixture(&self, id: &str) -> String {
        self.doc
            .project
            .fixtures
            .iter()
            .find(|f| f.id == id)
            .map(|f| f.name.clone())
            .unwrap_or_else(|| {
                if id == DIR {
                    "Director".into()
                } else {
                    id.to_string()
                }
            })
    }
    fn reuse_home(&mut self) {
        let d = &self.doc;
        let catalog = d.saved_catalog();
        let defs = items(&catalog, "items");
        let mut rows = vec![];
        for def in defs {
            for target in uses_here(d, def) {
                rows.push(row(
                    "local",
                    format!(
                        "{} · {} · {}",
                        if target["diverged"] == true {
                            "Modified"
                        } else {
                            "Linked"
                        },
                        name(def),
                        location(target)
                    ),
                    json!([def["id"], address(target)]),
                ));
            }
        }
        if d.fixture_index().is_some() && d.stack().is_some() {
            rows.push(row(
                "save-layer",
                format!("Save layer {}…", d.layer + 1),
                "layer",
            ));
            if let Some(n) = d.node() {
                rows.push(row(
                    "save-branch",
                    format!("Save branch · {}…", title(&n.behavior)),
                    "branch",
                ));
            }
        }
        if self.group.len() > 1 {
            rows.push(row(
                "consolidate",
                format!("Consolidate {} selected layers…", self.group.len()),
                "selection",
            ));
        } else {
            let matches = d.saved_matches(&catalog);
            if matches.len() > 1 {
                rows.push(row(
                    "matches",
                    format!("Link {} matching layers…", matches.len()),
                    json!(matches),
                ));
            }
        }
        rows.push(row("storage", "Personal, recent and import…", ""));
        for def in defs {
            rows.push(row(
                "item",
                format!("{} linked · {}", items(def, "uses").len(), name(def)),
                def["id"].clone(),
            ));
        }
        let caption = format!(
            "{} · L{} · {} saved",
            self.reuse_fixture(&d.fixture),
            d.layer + 1,
            defs.len()
        );
        self.reuse_menu("Saved stacks", caption, rows)
    }
    fn reuse_definition(&self, id: &str) -> Result<Value, String> {
        let catalog = self.doc.saved_catalog();
        items(&catalog, "items")
            .iter()
            .find(|e| e["id"] == id)
            .cloned()
            .ok_or_else(|| "Stack changed. Reopen Saved stacks.".into())
    }
    fn reuse_detail(&mut self, id: &str) -> Result<(), String> {
        let def = self.reuse_definition(id)?;
        let count = items(&def, "uses").len();
        let mut rows = vec![
            row("back", "Saved stacks", ""),
            row("copy", "Place independent copy…", id),
            row("link", "Insert Stack Reference…", id),
        ];
        for target in uses_here(&self.doc, &def) {
            rows.push(row(
                "local",
                format!("Local overrides · {}", location(target)),
                json!([id, address(target)]),
            ));
        }
        if count > 0 {
            rows.push(row("uses", format!("Show {count} linked uses"), id));
        }
        if self.doc.fixture_index().is_some() && self.doc.stack().is_some() {
            rows.push(row(
                "update",
                format!("Update from current stack · {count} linked…"),
                id,
            ));
        }
        rows.push(row("keep", "Keep in personal library", id));
        rows.push(row("export", "Export stack…", id));
        if count == 0 {
            rows.push(row("delete", "Delete saved stack…", id));
        }
        self.reuse_menu(
            name(&def),
            format!("{} · {count} linked", title(&label(&def, "behavior"))),
            rows,
        );
        Ok(())
    }
    fn reuse_place(&mut self, op: &str, id: &str) -> Result<(), String> {
        let def = self.reuse_definition(id)?;
        let mut rows = vec![row("item", "Back to stack", id)];
        let mut add = |scope: &str, caption: String| {
            rows.push(row("target", caption, json!([op, id, scope])));
        };
        if self.doc.fixture_index().is_some() && (op != "update" || self.doc.stack().is_some()) {
            add(
                "layer",
                format!(
                    "Layer {} · {}",
                    self.doc.layer + 1,
                    self.reuse_fixture(&self.doc.fixture)
                ),
            );
        }
        if self.doc.fixture_index().is_some()
            && let Some(n) = self.doc.node()
        {
            add(
                "branch",
                format!("Branch · {} #{}", title(&n.behavior), n.id),
            );
        }
        if self.group.len() > 1 && op != "update" {
            add(
                "selection",
                format!(
                    "All {} selected fixtures · L{}",
                    self.group.len(),
                    self.doc.layer + 1
                ),
            );
        }
        let hint = match op {
            "copy" => "Independent copy · Choose destination",
            "link" => "Receives shared updates · Choose destination",
            _ => "Update shared stack · Choose source",
        };
        self.reuse_menu(name(&def), hint, rows);
        Ok(())
    }

    fn reuse_local(&mut self, id: &str, target: &Value) -> Result<(), String> {
        let def = self.reuse_definition(id)?;
        let usage = uses_here(&self.doc, &def)
            .find(|t| address(t) == *target)
            .ok_or("This link has changed")?;
        let mut rows = vec![
            row("item", "Back to shared stack", id),
            row("unique", "Make unique · Stop updates…", json!([id, target])),
        ];
        if usage["diverged"] == true {
            rows.push(row("publish", "Review shared update…", json!([id, target])));
            self.reuse_menu(
                name(&def),
                "Modified independently · Publish or detach",
                rows,
            );
            return Ok(());
        }
        let root = &self.doc.stack().ok_or("Layer is empty")?.root;
        let node = target["node"]
            .as_u64()
            .and_then(|n| root.find(n))
            .unwrap_or(root);
        for field in items(&def, "fields") {
            let shared = &field["value"];
            let current = field_value(node, field).unwrap_or(shared);
            let mark = if usage["overrides"][label(field, "path")]
                .get(label(field, "property"))
                .is_some()
            {
                "Local · "
            } else {
                ""
            };
            rows.push(row(
                "field",
                format!("{mark}{} · {}", field_label(field), short(current)),
                json!([id, target, field, current]),
            ));
        }
        self.reuse_menu(
            name(&def),
            format!(
                "{} · {} · Local overrides",
                self.reuse_fixture(&self.doc.fixture),
                location(target)
            ),
            rows,
        );
        Ok(())
    }
    fn reuse_confirmation(&mut self, req: Value) -> Result<(), String> {
        let id = label(&req, "id");
        let def = self.reuse_definition(&id)?;
        let count = items(&def, "uses").len();
        let targets = items(&req, "targets");
        let dest = if targets.len() > 1 {
            format!("{} fixtures · L{}", targets.len(), self.doc.layer + 1)
        } else if let Some(t) = targets.first() {
            format!(
                "{} · {}",
                location(t),
                self.reuse_fixture(&label(t, "fixture"))
            )
        } else {
            String::new()
        };
        let (hint, verb) = match req["action"].as_str() {
            Some("update") => (
                format!("Publish from {dest}"),
                format!("Update shared stack · {count} linked uses"),
            ),
            Some("unique") => (dest, "Detach and keep current values".into()),
            Some("copy") => (dest, "Replace with independent copy".into()),
            Some("link") => (dest, "Replace and link to shared updates".into()),
            Some("delete") if count == 0 => {
                ("No linked uses".into(), "Delete from this project".into())
            }
            _ => return Err("Detach linked uses before deleting".into()),
        };
        let op = if req["action"] == "delete" {
            "delete-now"
        } else {
            "confirm"
        };
        let affected = if req["action"] == "update" {
            items(&def, "uses")
        } else {
            targets
        };
        let mut rows = vec![row("item", "Cancel · Back to stack", id)];
        if !affected.is_empty() {
            rows.push(row(
                "impact",
                format!("Review {} destinations…", affected.len()),
                req.clone(),
            ));
        }
        rows.push(row(op, verb, req));
        self.reuse_menu(name(&def), hint, rows);
        Ok(())
    }

    fn reuse_apply(&mut self, req: &Value) -> Result<(), String> {
        self.reuse_validate()?;
        if self.desk.locked {
            return Err("Unlock Perform to edit stacks".into());
        }
        let what = match req["action"].as_str() {
            Some("save") => "Saved named stack",
            Some("copy") => "Placed independent copy",
            Some("link") => "Linked shared stack",
            Some("unique") => "Made stack unique",
            Some("update") => "Updated shared stack",
            Some("override") => "Set local override",
            Some("reset") => "Restored shared value",
            Some("consolidate") => "Consolidated selected stacks",
            Some("delete") => "Deleted saved stack",
            _ => return Err("Choose a saved stack action".into()),
        };
        self.edit(what, |d| d.saved_edit(req))?;
        self.say(format!("{what} · Undo available"));
        Ok(())
    }
    fn reuse_begin(&mut self, title: &str, req: Value, initial: Value) {
        let text = initial
            .as_str()
            .map(str::to_string)
            .unwrap_or_else(|| initial.to_string());
        self.reuse.pending = Some(req);
        self.reuse.initial = initial;
        self.begin("reuse-value", title, text);
    }
    pub(crate) fn reuse_submit(&mut self, v: Value) -> Result<(), String> {
        let mut req = self.reuse.pending.clone().ok_or("Reopen Saved stacks")?;
        if req["action"] == "override" {
            let old = &self.reuse.initial;
            if !old.is_null() && std::mem::discriminant(old) != std::mem::discriminant(&v) {
                return Err("Enter the same type as the original value".into());
            }
            req["value"] = v;
        } else {
            let name = v.as_str().unwrap_or_default().trim();
            if name.is_empty() {
                return Err("Name the stack first".into());
            }
            req["name"] = json!(name);
        }
        self.reuse_apply(&req)?;
        self.reuse.pending = None;
        Ok(())
    }
    fn reuse_begin_session(&mut self) {
        self.reuse = Browser {
            revision: self.serial,
            fixture: self.doc.fixture.clone(),
            layer: self.doc.layer,
            node: self.doc.selection,
            selected: self.group.clone(),
            generation: self.reuse.generation,
            ..Default::default()
        };
    }
    pub(crate) fn reuse_action(&mut self, arg: &str) -> Result<(), String> {
        if let Some((op @ ("reference" | "definition"), _)) = arg.split_once(':') {
            return self.stack_reference_action(op, arg);
        }
        if arg.is_empty() {
            self.reuse_begin_session();
            self.reuse_home();
            return Ok(());
        }
        self.reuse_validate()?;
        let mut parts = arg.split(':');
        let op = parts.next().unwrap_or_default();
        if parts.next().and_then(|n| n.parse::<u64>().ok()) != Some(self.reuse.generation) {
            return Err("Choose the stack again".into());
        }
        if op == "prev" || op == "next" {
            self.reuse_page(if op == "prev" {
                self.reuse.page.saturating_sub(1)
            } else {
                self.reuse.page + 1
            });
            return Ok(());
        }
        let e = parts
            .next()
            .and_then(|n| n.parse::<usize>().ok())
            .and_then(|i| self.reuse.entries.get(i))
            .filter(|e| e.op == op)
            .ok_or("Missing saved stack action")?;
        let data = e.data.clone();
        let id = data.as_str().unwrap_or_default();
        let owner = data[0].as_str().unwrap_or_default();
        match op {
            "back" => self.reuse_home(),
            "item" => self.reuse_detail(id)?,
            "storage" => {
                let catalog = self.saved_storage_catalog();
                let mut rows = vec![
                    row("back", "Saved stacks", ""),
                    row("import", "Import stack…", ""),
                ];
                for (list, verb) in [("personal", "Personal"), ("recent", "Recent")] {
                    for it in items(&catalog, list) {
                        rows.push(row(
                            list,
                            format!("{verb} · {}", name(it)),
                            it["id"].clone(),
                        ));
                    }
                }
                self.reuse_menu(
                    "Stack library",
                    "On this device · Add to this project",
                    rows,
                );
            }
            "import" => self.saved_storage_action("import")?,
            "personal" | "recent" | "keep" | "export" => {
                self.saved_storage_action(&format!("{op}:{id}"))?
            }
            "matches" => {
                let targets = data.as_array().ok_or("No matching layers")?;
                let mut rows = vec![
                    row("back", "Back to saved stacks", ""),
                    row(
                        "name-matches",
                        format!("Name and link {} layers…", targets.len()),
                        data.clone(),
                    ),
                ];
                for t in targets {
                    rows.push(row(
                        "matches-info",
                        format!(
                            "{} · L{}",
                            self.reuse_fixture(&label(t, "fixture")),
                            self.doc.layer + 1
                        ),
                        t.clone(),
                    ));
                }
                self.reuse_menu(
                    "Matching layers",
                    "Keep existing differences as local overrides",
                    rows,
                );
            }
            "matches-info" => {
                self.doc.switch(label(&data, "fixture"), self.doc.layer);
                self.say("Viewing matching layer");
            }
            "name-matches" => {
                let initial = self.doc.stack().map(|s| s.name.clone()).unwrap_or_default();
                self.reuse_begin(
                    "Name shared stack",
                    json!({"action":"consolidate","targets":data}),
                    json!(initial),
                );
            }
            "save-layer" | "save-branch" | "consolidate" => {
                let targets = self.reuse_targets(id)?;
                let consolidate = op == "consolidate";
                let verb = if consolidate { "consolidate" } else { "save" };
                let heading = if consolidate {
                    format!("Link {} stacks · Preserve differences", targets.len())
                } else {
                    "Save stack as".into()
                };
                let initial = if op == "save-branch" {
                    title(&self.doc.node().ok_or("Choose a Block")?.behavior)
                } else {
                    self.doc.stack().map(|s| s.name.clone()).unwrap_or_default()
                };
                self.reuse_begin(
                    &heading,
                    json!({"action":verb,"targets":targets}),
                    json!(initial),
                );
            }
            "copy" | "link" | "update" => self.reuse_place(op, id)?,
            "target" => {
                let targets = self.reuse_targets(data[2].as_str().unwrap_or_default())?;
                self.reuse_confirmation(json!({"action":owner,"id":data[1],"targets":targets}))?;
            }
            "delete" => self.reuse_confirmation(json!({"action":"delete","id":id,"targets":[]}))?,
            "unique" => {
                self.reuse_confirmation(json!({"action":"unique","id":owner,"targets":[data[1]]}))?
            }
            "publish" => {
                self.reuse_confirmation(json!({"action":"update","id":owner,"targets":[data[1]]}))?
            }
            "impact" => {
                let def = self.reuse_definition(&label(&data, "id"))?;
                let targets = if data["action"] == "update" {
                    items(&def, "uses")
                } else {
                    items(&data, "targets")
                };
                let mut rows = vec![row("review", "Back to confirmation", data.clone())];
                for t in targets {
                    let fixture = label(t, "fixture");
                    let mark = if t["diverged"] == true {
                        "Modified · "
                    } else if t["overrides"].as_object().is_some_and(|o| !o.is_empty()) {
                        "Local · "
                    } else {
                        ""
                    };
                    rows.push(row(
                        "review-owner",
                        format!(
                            "{mark}{} · {} · {fixture}",
                            location(t),
                            self.reuse_fixture(&fixture)
                        ),
                        Value::Null,
                    ));
                }
                self.reuse_menu(
                    name(&def),
                    format!(
                        "{} destinations · All linked uses update together",
                        targets.len()
                    ),
                    rows,
                );
            }
            "review" => self.reuse_confirmation(data)?,
            "review-owner" => self.reuse_page(self.reuse.page),
            "confirm" | "delete-now" | "reset" | "toggle" => self.reuse_apply(&data)?,
            "local" => self.reuse_local(owner, &data[1])?,
            "field" => {
                let field = &data[2];
                let current = &data[3];
                let mut req = json!({"action":"override","id":owner,"targets":[data[1]],"path":field["path"],"property":field["property"]});
                let mut rows = vec![row("local", "Back to overrides", json!([owner, data[1]]))];
                if let Some(b) = current.as_bool() {
                    req["value"] = json!(!b);
                    rows.push(row(
                        "toggle",
                        format!("Set locally · {}", if b { "Off" } else { "On" }),
                        req.clone(),
                    ));
                } else {
                    rows.push(row(
                        "override",
                        format!("Edit locally · {}", short(current)),
                        json!([req, current]),
                    ));
                }
                req["action"] = json!("reset");
                req.as_object_mut().unwrap().remove("value");
                rows.push(row(
                    "reset",
                    format!("Reset to shared · {}", short(&field["value"])),
                    req,
                ));
                self.reuse_menu(
                    field_label(field),
                    format!(
                        "Only {} · {}",
                        self.reuse_fixture(&self.doc.fixture),
                        location(&data[1])
                    ),
                    rows,
                );
            }
            "override" => {
                let property = label(&data[0], "property");
                if matches!(property.as_str(), "Fixture" | "Group") && data[1].is_string() {
                    self.reuse.pending = Some(data[0].clone());
                    self.reuse.initial = data[1].clone();
                    self.open_reference(&format!("reuse-{property}"))?;
                } else {
                    self.reuse_begin(
                        &format!("Local · {property}"),
                        data[0].clone(),
                        data[1].clone(),
                    );
                }
            }
            "uses" => {
                let def = self.reuse_definition(id)?;
                let mut rows = vec![row("item", "Back to stack", id)];
                for target in items(&def, "uses") {
                    rows.push(row(
                        "open",
                        format!(
                            "{} · {}",
                            location(target),
                            self.reuse_fixture(&label(target, "fixture"))
                        ),
                        address(target),
                    ));
                }
                self.reuse_menu(name(&def), "Linked uses · Open in Stack", rows);
            }
            "open" => {
                let fixture = label(&data, "fixture");
                let layer = data["layer"].as_u64().ok_or("Missing layer")? as usize;
                self.clear_scene_selection();
                self.activate_view(0);
                self.group.clear();
                self.doc.switch(fixture, layer);
                if let Some(n) = data["node"].as_u64() {
                    self.doc.navigate(n);
                }
                self.layer_pages.clear();
                self.folded.clear();
                self.pan = P::ZERO;
                self.publish(false);
                if phone::compact(self.size) || !self.reuse_widget("Stack", 0) {
                    self.show_from("Stack", None);
                }
            }
            _ => return Err("Unknown saved stack action".into()),
        }
        Ok(())
    }
}
