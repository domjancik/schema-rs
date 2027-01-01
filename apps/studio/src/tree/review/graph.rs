//! Picks reference one selection at one draft revision. Materialize graph
//! commands here, never accept serialized nodes or property values from a hit.
use super::*;
use crate::stagehand::draft_graph as graph;

#[derive(serde::Serialize, serde::Deserialize)]
enum Pick {
    Menu,
    Wrap,
    Input,
    Drive(String),
    Copy(String),
    Disconnect(String),
    New(Box<Pick>, String),
    Source(String, u64),
    Page(Box<Pick>, usize),
}

fn key(s: &Studio, id: u64, pick: Pick) -> String {
    let token = json!([s.serial, s.doc.fixture, s.doc.layer, id, pick]);
    format!("reviewnode:graph:{token}")
}

pub(super) fn button(s: &Studio, view: &Layer<'_>) -> Option<String> {
    let n = *view.after.get(&view.selected)?;
    s.stagehand_draft_version()?;
    graph::allowed(&n.behavior).then(|| key(s, n.id, Pick::Menu))
}

fn choices(view: &Layer<'_>, n: &Node, pick: &Pick) -> Vec<(Pick, String)> {
    let mut rows = vec![];
    match pick {
        Pick::Menu => {
            rows.push((Pick::Wrap, format!("Wrap {}", title(&n.behavior))));
            if Ports::for_node(n).input.is_some() {
                rows.push((Pick::Input, "Add input".into()));
            }
            for k in n
                .properties
                .keys()
                .filter(|k| graph::target(n, k).is_some())
            {
                let verb = if let Some(driver) = n.drivers.get(k) {
                    if !graph::transferable(driver) {
                        continue;
                    }
                    rows.push((Pick::Disconnect(k.clone()), format!("Disconnect {k}")));
                    "Replace"
                } else {
                    "Connect"
                };
                rows.push((Pick::Drive(k.clone()), format!("{verb} {k} driver")));
            }
        }
        Pick::Copy(k) => {
            for &other in view.after.values() {
                if other.find(n.id).is_none()
                    && graph::transferable(other)
                    && graph::check_link(n, k, other).is_ok()
                    && n.drivers.get(k).is_none_or(|d| d.id != other.id)
                {
                    rows.push((
                        Pick::Source(k.clone(), other.id),
                        format!("Copy #{} · {}", other.id, title(&other.behavior)),
                    ));
                }
            }
        }
        Pick::Wrap | Pick::Input | Pick::Drive(_) => {
            if let Pick::Drive(k) = pick {
                let copy = Pick::Copy(k.clone());
                if !choices(view, n, &copy).is_empty() {
                    rows.push((copy, "Copy from this layer…".into()));
                }
            }
            for b in scenic::catalog().iter().filter(|b| graph::allowed(b.key)) {
                let Ok(candidate) = scenic::new_node(b.key, 1) else {
                    continue;
                };
                let op = match pick {
                    Pick::Wrap
                        if graph::check_input(&candidate, n).is_ok()
                            && view.root.is_some_and(|r| {
                                graph::compatible_parent(r, n.id, &candidate).is_ok()
                            }) =>
                    {
                        Pick::Wrap
                    }
                    Pick::Input if graph::check_input(n, &candidate).is_ok() => Pick::Input,
                    Pick::Drive(k) if graph::check_link(n, k, &candidate).is_ok() => {
                        Pick::Drive(k.clone())
                    }
                    _ => continue,
                };
                rows.push((Pick::New(Box::new(op), b.key.into()), title(b.key)));
            }
        }
        _ => {}
    }
    rows
}

impl Studio {
    pub(super) fn review_graph(&mut self, data: &str) -> Result<(), String> {
        let (revision, fixture, layer, id, pick): (u64, String, usize, u64, Pick) =
            serde_json::from_str(data).map_err(|_| "Invalid graph target")?;
        if self.stagehand_draft_version() != Some(revision)
            || self.doc.fixture != fixture
            || self.doc.layer != layer
        {
            return Err("The draft changed. Choose a block again.".into());
        }
        let view = self.review_layer().ok_or("Reopen the preview.")?;
        let n = *view
            .after
            .get(&id)
            .filter(|n| view.selected == id && graph::allowed(&n.behavior))
            .ok_or("Select an editable block.")?;
        let mut v = json!({"node":id,"behavior":n.behavior});
        let (op, prop) = match pick {
            Pick::Disconnect(k) => ("disconnect", Some(k)),
            Pick::Source(k, from) => {
                let src = view
                    .after
                    .get(&from)
                    .filter(|s| s.find(id).is_none())
                    .ok_or("Choose another branch.")?;
                v["from"] = json!({"layer":layer+1,"node":from,"behavior":src.behavior});
                ("connect", Some(k))
            }
            Pick::New(kind, behavior) => {
                v["tree"] = json!({"behavior":behavior});
                match *kind {
                    Pick::Drive(k) => ("connect", Some(k)),
                    Pick::Wrap => ("wrapTree", None),
                    Pick::Input => {
                        v["index"] = json!(n.children.len());
                        ("insertTree", None)
                    }
                    _ => return Err("Choose a block operation.".into()),
                }
            }
            menu => {
                let (kind, skip) = match menu {
                    Pick::Page(kind, skip) => (*kind, skip),
                    other => (other, 0),
                };
                let items = choices(&view, n, &kind);
                if skip >= items.len() {
                    return Err("No compatible blocks.".into());
                }
                let count = items.len();
                let page = (((self.size.y - 120.) / 44.) as usize).clamp(3, 10);
                let mut rows = items
                    .into_iter()
                    .skip(skip)
                    .take(page)
                    .map(|(p, label)| (key(self, id, p), label))
                    .collect::<Vec<_>>();
                if skip + page < count {
                    rows.push((
                        key(self, id, Pick::Page(Box::new(kind), skip + page)),
                        "More…".into(),
                    ));
                }
                self.menu(rows);
                return Ok(());
            }
        };
        if let Some(k) = prop {
            graph::target(n, &k).ok_or("Unavailable property")?;
            if let Some(old) = n.drivers.get(&k) {
                v["driver"] = json!(old.id);
                v["driverBehavior"] = json!(old.behavior);
            }
            v["property"] = json!(k);
        }
        let mut focus = id;
        self.stagehand_edit_draft(revision, "Edit draft graph", |d| {
            d.switch(fixture.clone(), layer);
            if d.fixture != fixture || d.layer != layer {
                return Err("Layer unavailable.".into());
            }
            let new_id = d
                .root()
                .and_then(|r| r.max_id().checked_add(1))
                .ok_or("Layer unavailable.")?;
            graph::apply(d, &v, op)?;
            if op != "disconnect" {
                focus = new_id;
            }
            Ok(())
        })?;
        self.review_node = self
            .stagehand_preview_doc()
            .map(|_| (self.serial, fixture, layer, focus));
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    fn run(s: &mut Studio, id: u64, pick: Pick) -> Result<(), String> {
        let k = key(s, id, pick);
        s.select_review_node(k.strip_prefix("reviewnode:").unwrap())
    }
    #[test]
    fn wrap_and_reconnect_draft_drivers_in_one_undo() {
        let mut s = Studio::new();
        s.size = p(1280., 800.);
        let baseline = s.doc.project.clone();
        let undo = s.undo.len();
        s.stagehand_submit("Make all lights pulse amber").unwrap();
        let view = s.review_layer().unwrap();
        let dim = view
            .after
            .values()
            .find(|n| n.behavior == "Modify.Color.Dim" && n.drivers.contains_key("Value"))
            .unwrap();
        let owner = dim.id;
        let initial = dim.drivers["Value"].clone();
        let choose = |s: &mut Studio, id: u64| {
            s.select_review_node(Layer::key(s, id).strip_prefix("reviewnode:").unwrap())
                .unwrap();
        };
        choose(&mut s, initial.id);
        let stale = key(&s, initial.id, Pick::Menu);
        run(
            &mut s,
            initial.id,
            Pick::New(Box::new(Pick::Wrap), "Modify.Value.Hold".into()),
        )
        .unwrap();
        let view = s.review_layer().unwrap();
        let hold = &view.after[&owner].drivers["Value"];
        assert_eq!(hold.behavior, "Modify.Value.Hold");
        assert_eq!(hold.children[0], initial);
        assert!(
            s.select_review_node(stale.strip_prefix("reviewnode:").unwrap())
                .is_err()
        );
        choose(&mut s, owner);
        run(&mut s, owner, Pick::Source("Value".into(), initial.id)).unwrap();
        assert_eq!(
            s.review_layer().unwrap().after[&owner].drivers["Value"].behavior,
            initial.behavior
        );
        choose(&mut s, owner);
        run(&mut s, owner, Pick::Disconnect("Value".into())).unwrap();
        assert!(
            !s.review_layer().unwrap().after[&owner]
                .drivers
                .contains_key("Value")
        );
        run(
            &mut s,
            owner,
            Pick::New(
                Box::new(Pick::Drive("Value".into())),
                "Create.Value.Trigger".into(),
            ),
        )
        .unwrap();
        assert_eq!(s.doc.project, baseline);
        assert_eq!(s.undo.len(), undo);
        s.stagehand_action("apply").unwrap();
        assert_eq!(
            s.doc.stack().unwrap().root.find(owner).unwrap().drivers["Value"].behavior,
            "Create.Value.Trigger"
        );
        assert_eq!(s.undo.len(), undo + 1);
        s.history_step(false);
        assert_eq!(s.doc.project, baseline);
    }
}
