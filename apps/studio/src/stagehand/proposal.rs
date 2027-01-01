use super::*;
use schema_rs::{parameters, timeline as tl};

// Check both sides of a lane edit, including removal and retargeting. This
// runs again on refinement and Apply, with the current approved scope.
pub(super) fn audit_lanes(
    a: &Doc,
    b: &Doc,
    scope: &Scope,
    changes: &mut Vec<history::Change>,
) -> Result<(), String> {
    let old = tl::load(a.source.as_deref())?;
    let new = tl::load(b.source.as_deref())?;
    if old == new {
        return Ok(());
    }
    if old.assets != new.assets || old.timelines.keys().ne(new.timelines.keys()) {
        return Err("Only automation lanes may change.".into());
    }
    new.validate()?;
    let params = parameters::catalogue(&b.project);
    for (id, t) in &new.timelines {
        let mut prior = old.timelines[id].clone();
        if &prior == t {
            continue;
        }
        let previous = std::mem::replace(&mut prior.lanes, t.lanes.clone());
        if &prior != t {
            return Err("Clip, tempo and duration changes are protected.".into());
        }
        let mut targets = BTreeSet::new();
        for lane in &t.lanes {
            if !targets.insert((&lane.target.instance, &lane.target.parameter)) {
                return Err("Parameter already has a lane.".into());
            }
        }
        for (from, to) in [(&previous, &t.lanes), (&t.lanes, &previous)] {
            for (i, l) in from.iter().enumerate() {
                if to.get(i) == Some(l) {
                    continue;
                }
                let d = params
                    .iter()
                    .find(|d| d.reference == l.target && parameters::remote_writable(&b.project, d))
                    .ok_or("Missing or protected automation target.")?;
                scope.stack_access(b, &d.fixture)?;
                if d.kind != "float"
                    || l.keys.iter().any(|k| {
                        !k.value
                            .as_f64()
                            .is_some_and(|v| (d.min..=d.max).contains(&v))
                    })
                {
                    return Err(
                        "Use continuous controls and keys inside their public range.".into(),
                    );
                }
            }
        }
        changes.push(history::Change {
            kind: history::Kind::Object,
            id: format!("timeline:{id}"),
            label: format!("Edit automation · {}", t.name),
        });
    }
    Ok(())
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct DraftChange {
    pub area: String,
    pub fixture: Option<String>,
    pub layer: Option<usize>,
    pub node: Option<u64>,
    pub field: String,
    pub before: Option<Value>,
    pub after: Option<Value>,
}

impl DraftChange {
    fn compare(&self, out: &mut Vec<Self>, path: String, a: Option<&Value>, b: Option<&Value>) {
        if a == b {
            return;
        }
        let mut row = self.clone();
        if let (Some(Value::Object(x)), Some(Value::Object(y))) = (a, b) {
            if x.get("behavior").is_some() && x.get("id") == y.get("id") {
                row.node = x.get("id").and_then(Value::as_u64);
            }
            for key in x.keys().chain(y.keys()).collect::<BTreeSet<_>>() {
                row.compare(
                    out,
                    format!("{path}/{}", key.replace('~', "~0").replace('/', "~1")),
                    x.get(key),
                    y.get(key),
                );
            }
            return;
        }
        if let (Some(Value::Array(x)), Some(Value::Array(y))) = (a, b)
            && path.ends_with("/children")
        {
            for i in 0..x.len().max(y.len()) {
                row.compare(out, format!("{path}/{i}"), x.get(i), y.get(i))
            }
            return;
        }
        row.field = path;
        row.before = a.cloned();
        row.after = b.cloned();
        out.push(row)
    }
}

impl Studio {
    pub(crate) fn stagehand_edit_node(
        &mut self,
        version: u64,
        fixture: &str,
        layer: usize,
        node: u64,
        edit: impl FnOnce(&mut Node) -> Result<(), String>,
    ) -> Result<(), String> {
        self.stagehand_edit_draft(version, "Edit block", |doc| {
            let n = doc
                .project
                .content
                .get_mut(fixture)
                .and_then(|v| v.get_mut(layer))
                .and_then(Option::as_mut)
                .and_then(|s| s.root.find_mut(node))
                .ok_or("Block no longer available.")?;
            edit(n)
        })
    }

    pub(crate) fn stagehand_edit_lanes(
        &mut self,
        version: u64,
        timeline: &str,
        edit: impl FnOnce(&mut Vec<tl::Lane>) -> Result<(), String>,
    ) -> Result<(), String> {
        self.stagehand_check()?;
        self.check_show_access()?;
        self.stagehand_validate_context()?;
        if self.stagehand_draft_version() != Some(version) {
            return Err("Reopen the current preview before editing.".into());
        }
        let mut next = self.stagehand_preview_doc().unwrap().clone();
        let mut lib = tl::load(next.source.as_deref())?;
        let lanes = &mut lib
            .timelines
            .get_mut(timeline)
            .ok_or("Missing timeline.")?
            .lanes;
        let previous = lanes.clone();
        edit(lanes)?;
        if *lanes == previous {
            return Ok(());
        }
        next.source = Some(tl::store(next.source.as_deref(), lib)?.into());
        self.stagehand_control_update(next, "Edit automation".into())
    }
    // Filter Stage handles cheaply for each candidate. The version and full
    // impact audit still run at release, including changes to descendants.
    pub(crate) fn stagehand_draft_can_move(&self, target: &crate::hierarchy::Target) -> bool {
        use crate::hierarchy::Target;
        let Some(d) = self.stagehand.draft.as_ref() else {
            return false;
        };
        let allowed = |area| d.once.contains(area) || d.scope.allow(area).is_ok();
        match target {
            Target::Object(id) => {
                d.scope.builder
                    && allowed("Scene")
                    && d.scope.selected_object(id).is_ok()
                    && d.doc.project.scene.nodes.contains_key(id)
            }
            Target::Light(id) => d
                .doc
                .project
                .fixtures
                .iter()
                .find(|f| f.id == *id)
                .is_some_and(|f| {
                    self.stagehand_draft_fixture_allowed(id, f.pixel_positions.is_empty())
                }),
        }
    }

    pub(crate) fn stagehand_draft_fixture_allowed(&self, id: &str, virtual_source: bool) -> bool {
        self.stagehand.draft.as_ref().is_some_and(|d| {
            let area = if virtual_source { "Emitters" } else { "Lights" };
            (d.once.contains(area) || d.scope.allow(area).is_ok()) && d.scope.selected(id).is_ok()
        })
    }

    pub(crate) fn stagehand_draft_version(&self) -> Option<u64> {
        self.stagehand_preview_doc()?;
        self.stagehand_check().ok()?;
        let d = self.stagehand.draft.as_ref()?;
        (self.stagehand.pending.is_none() && d.scope == Scope::from_studio(self))
            .then_some(self.serial)
    }

    // Accept panel changes on a disposable copy. Explicitly project the allowed
    // fields so a panel cannot smuggle in output, storage or session mutations.
    pub(crate) fn stagehand_edit_draft(
        &mut self,
        version: u64,
        title: &str,
        edit: impl FnOnce(&mut Doc) -> Result<(), String>,
    ) -> Result<(), String> {
        self.stagehand_check()?;
        self.check_show_access()?;
        self.stagehand_validate_context()?;
        if self.stagehand_draft_version() != Some(version) {
            return Err("Reopen the current preview before editing.".into());
        }
        let base = self.stagehand_preview_doc().unwrap();
        let mut edited = base.clone();
        edit(&mut edited)?;
        let mut next = base.clone();
        next.project.content = edited.project.content.clone();
        if next.project.content.keys().ne(base.project.content.keys()) {
            return Err("Edit existing fixture stacks only.".into());
        }
        for (a, b) in next
            .project
            .fixtures
            .iter_mut()
            .zip(&edited.project.fixtures)
        {
            a.position = b.position;
            a.rotation = b.rotation;
        }
        for (key, n) in &mut next.project.scene.nodes {
            let candidate = edited
                .project
                .scene
                .nodes
                .get(key)
                .ok_or("Cannot delete scene nodes here.")?;
            n.local = candidate.local.clone();
            if let Some(fixture) = &n.fixture
                && n.data != candidate.data
            {
                if !next
                    .project
                    .fixtures
                    .iter()
                    .any(|f| &f.id == fixture && !f.pixel_positions.is_empty())
                    || !(n.data.is_null() || n.data.is_object())
                {
                    return Err("Select a linked light.".into());
                }
                let angle = &candidate.data["angle"];
                if !angle.as_f64().is_some_and(|v| (1.0..=179.).contains(&v)) {
                    return Err("Choose a beam angle from 1 to 179 degrees.".into());
                }
                n.data["angle"] = angle.clone();
            }
        }
        if next.project != edited.project
            || base.source != edited.source
            || base.show != edited.show
            || base.extras != edited.extras
        {
            return Err(
                "Only local transforms, beam angles and layer stacks can be changed here.".into(),
            );
        }
        if next.project == base.project {
            return Ok(());
        }
        next.reconcile_pose(base)?;
        self.stagehand_control_update(next, short(title, 100))
    }

    // On demand only. Compare the visible proposal to the committed document
    // even while Original is selected. Never serialize the conversation or media.
    pub(crate) fn stagehand_diff(&self) -> Vec<DraftChange> {
        let mut out = vec![];
        let Some(d) = self.stagehand.draft.as_ref().filter(|d| {
            !d.awaiting && d.revision == self.serial && d.scope == Scope::from_studio(self)
        }) else {
            return out;
        };
        let a = &self.doc.project;
        let b = &d.doc.project;
        let mut row = DraftChange {
            area: "master".into(),
            fixture: None,
            layer: None,
            node: None,
            field: String::new(),
            before: None,
            after: None,
        };
        row.compare(
            &mut out,
            "/master".into(),
            Some(&json!(a.dimming.master)),
            Some(&json!(b.dimming.master)),
        );
        if self.doc.source != d.doc.source
            && let (Ok(x), Ok(y)) = (
                tl::load(self.doc.source.as_deref()),
                tl::load(d.doc.source.as_deref()),
            )
        {
            row.area = "timeline".into();
            for (id, t) in &y.timelines {
                if let Some(old) = x.timelines.get(id)
                    && old.lanes != t.lanes
                {
                    row.compare(
                        &mut out,
                        format!("/{id}/lanes"),
                        Some(&json!(old.lanes)),
                        Some(&json!(t.lanes)),
                    );
                }
            }
        }
        row.area = "scene".into();
        for (key, n) in &b.scene.nodes {
            if let Some(old) = a.scene.nodes.get(key) {
                row.fixture = n.fixture.clone();
                let path = key.replace('~', "~0").replace('/', "~1");
                if old.local != n.local {
                    row.compare(
                        &mut out,
                        format!("/{path}/local"),
                        Some(&json!(old.local)),
                        Some(&json!(n.local)),
                    );
                }
                if n.fixture.is_some() {
                    row.compare(
                        &mut out,
                        format!("/{path}/angle"),
                        old.data.get("angle"),
                        n.data.get("angle"),
                    );
                }
            }
        }
        let old: BTreeMap<_, _> = a.fixtures.iter().map(|f| (&f.id, f)).collect();
        let new: BTreeMap<_, _> = b.fixtures.iter().map(|f| (&f.id, f)).collect();
        for id in old
            .keys()
            .chain(new.keys())
            .copied()
            .collect::<BTreeSet<_>>()
        {
            row.fixture = Some(id.clone());
            row.layer = None;
            row.area = "stage".into();
            let x = old.get(id);
            let y = new.get(id);
            if x != y {
                row.compare(
                    &mut out,
                    String::new(),
                    x.map(|v| json!(v)).as_ref(),
                    y.map(|v| json!(v)).as_ref(),
                )
            }
            let left = a.content.get(id);
            let right = b.content.get(id);
            if left == right {
                continue;
            }
            row.area = "stack".into();
            for i in 0..left
                .map_or(0, |v| v.len())
                .max(right.map_or(0, |v| v.len()))
            {
                row.layer = Some(i);
                let x = left.and_then(|v| v.get(i)).and_then(Option::as_ref);
                let y = right.and_then(|v| v.get(i)).and_then(Option::as_ref);
                if x != y {
                    row.compare(
                        &mut out,
                        String::new(),
                        x.map(|v| json!(v)).as_ref(),
                        y.map(|v| json!(v)).as_ref(),
                    )
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn start() -> Studio {
        let mut s = Studio::new();
        s.stagehand_finish(
            "Master".into(),
            Scope::from_studio(&s),
            Plan {
                actions: vec![json!({"op":"studio","command":"dimming.master","value":0.2})],
                reply: "Review".into(),
            },
        )
        .unwrap();
        s
    }
    #[test]
    fn retain_manual_edit_on_refine() {
        let mut s = start();
        let original = s.doc.project.clone();
        let count = s.undo.len();
        let v = s.stagehand_draft_version().unwrap();
        let id = s.doc.fixture.clone();
        s.stagehand_edit_draft(v, "Rename layer", |d| {
            d.project.content.get_mut(&id).unwrap()[0]
                .as_mut()
                .unwrap()
                .name = "Manual".into();
            Ok(())
        })
        .unwrap();
        assert!(s.stagehand_edit_draft(v, "Late", |_| panic!()).is_err());
        s.stagehand_finish(
            "Refine".into(),
            Scope::from_studio(&s),
            Plan {
                actions: vec![json!({"op":"studio","command":"dimming.master","value":0.7})],
                reply: "Review".into(),
            },
        )
        .unwrap();
        s.stagehand_action("original").unwrap();
        assert!(s.stagehand_draft_version().is_none());
        assert!(
            s.stagehand_diff()
                .iter()
                .any(|c| c.field == "/name" && c.after == Some(json!("Manual")))
        );
        assert_eq!(s.doc.project, original);
        s.stagehand_action("preview").unwrap();
        s.stagehand_action("apply").unwrap();
        assert_eq!(s.doc.project.dimming.master, 0.7);
        assert_eq!(
            s.doc.project.content[&id][0].as_ref().unwrap().name,
            "Manual"
        );
        assert_eq!(s.undo.len(), count + 1);
        s.stagehand_action("undo").unwrap();
        assert_eq!(s.doc.project.content, original.content);
    }
    #[test]
    fn lanes_and_graph_share_one_transaction() {
        let mut s = Studio::new();
        s.write(
            "bundle",
            json!(schema_rs::instrument_package::breathing_demo().unwrap()),
        )
        .unwrap();
        let d = parameters::catalogue(&s.doc.project)
            .into_iter()
            .find(|d| d.kind == "float" && parameters::remote_writable(&s.doc.project, d))
            .unwrap();
        let mut lib = tl::load(s.doc.source.as_deref()).unwrap();
        lib.timelines.insert(
            "main".into(),
            tl::Timeline {
                name: "Main".into(),
                duration: 10.,
                tempo: vec![tl::Tempo { at: 0., bpm: 120. }],
                lanes: vec![],
                clips: vec![],
            },
        );
        s.doc.source = Some(tl::store(s.doc.source.as_deref(), lib).unwrap().into());
        let original = s.doc.clone();
        s.stagehand_finish(
            "Master".into(),
            Scope::from_studio(&s),
            Plan {
                actions: vec![json!({"op":"studio","command":"dimming.master","value":0.2})],
                reply: "Review".into(),
            },
        )
        .unwrap();
        let root = s.doc.project.content[&d.fixture][d.layer]
            .as_ref()
            .unwrap()
            .root
            .id;
        s.stagehand_edit_node(s.serial, &d.fixture, d.layer, root, |n| {
            n.bypassed = !n.bypassed;
            Ok(())
        })
        .unwrap();
        let lane = tl::Lane {
            id: "level".into(),
            target: d.reference,
            keys: vec![tl::Key {
                at: 0.,
                value: json!(d.min),
                linear: true,
                ease: None,
            }],
            stack: None,
            muted: false,
        };
        s.stagehand_edit_lanes(s.serial, "main", |v| {
            v.push(lane);
            Ok(())
        })
        .unwrap();
        let rev = s.serial;
        assert!(
            s.stagehand_edit_lanes(rev, "main", |v| {
                v[0].keys[0].value = json!(d.max + 1.);
                Ok(())
            })
            .is_err()
        );
        assert_eq!(s.serial, rev);
        assert!(s.stagehand_diff().iter().any(|r| r.area == "timeline"));
        assert!(s.stagehand_diff().iter().any(|r| r.node == Some(root)));
        s.stagehand_action("apply").unwrap();
        assert_eq!(
            tl::load(s.doc.source.as_deref()).unwrap().timelines["main"]
                .lanes
                .len(),
            1
        );
        s.stagehand_action("undo").unwrap();
        assert_eq!(s.doc.source, original.source);
        assert_eq!(s.doc.project.content, original.project.content);
    }
    #[test]
    fn handles_preserve_links_and_reject_metadata() {
        let mut s = Studio::new();
        s.stagehand.lights = true;
        let id = s.doc.fixture.clone();
        let key = s.doc.project.ensure_fixture_node(&id).unwrap();
        let original = s.doc.project.clone();
        s.stagehand_finish(
            "Master".into(),
            Scope::from_studio(&s),
            Plan {
                actions: vec![json!({"op":"studio","command":"dimming.master","value":0.2})],
                reply: "Review".into(),
            },
        )
        .unwrap();
        s.stagehand_edit_draft(s.serial, "Aim", |doc| {
            let n = doc.project.scene.nodes.get_mut(&key).unwrap();
            n.local.position[0] += 1.;
            n.data["angle"] = json!(52.);
            Ok(())
        })
        .unwrap();
        let rev = s.serial;
        for i in 0..4 {
            assert!(
                s.stagehand_edit_draft(rev, "Invalid", |doc| {
                    let n = doc.project.scene.nodes.get_mut(&key).unwrap();
                    match i {
                        0 => n.data["angle"] = json!(180.),
                        1 => n.data["other"] = json!(12),
                        2 => n.parent = Some(key.clone()),
                        _ => {
                            doc.project.scene.nodes.remove(&key);
                        }
                    }
                    Ok(())
                })
                .is_err()
            );
        }
        assert_eq!(rev, s.serial);
        assert!(
            s.stagehand_diff()
                .iter()
                .any(|r| r.field.ends_with("/angle"))
        );
        assert_eq!(s.doc.project, original);
        s.stagehand_action("apply").unwrap();
        assert_eq!(crate::builder::angle(&s.doc.project, &id), 52.);
        s.stagehand_action("undo").unwrap();
        assert_eq!(s.doc.project.scene.nodes, original.scene.nodes);
    }
    #[test]
    fn reject_output_and_discard() {
        let mut s = start();
        let v = s.stagehand_draft_version().unwrap();
        let before = s.doc.project.clone();
        assert!(
            s.stagehand_edit_draft(v, "Output", |d| {
                d.project.output.enabled = true;
                Ok(())
            })
            .is_err()
        );
        assert_eq!(s.stagehand_draft_version(), Some(v));
        s.stagehand_action("cancel").unwrap();
        assert_eq!(s.doc.project, before);
        assert!(s.stagehand_diff().is_empty());
    }
}
