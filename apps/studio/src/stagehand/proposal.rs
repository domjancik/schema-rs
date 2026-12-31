use super::*;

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
        if next.project != edited.project
            || base.source != edited.source
            || base.show != edited.show
            || base.extras != edited.extras
        {
            return Err("Only fixture poses and layer stacks can be changed here.".into());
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
