//! Present one proposed layer at a time. Never substitute the draft for Studio's
//! committed Doc, route a gesture through the original graph or reuse its slots.
use super::*;
mod graph;
mod values;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Change {
    Added,
    Edited,
    Removed,
    Same,
}

impl Change {
    fn label(self) -> &'static str {
        match self {
            Self::Added => "Added",
            Self::Removed => "Removed",
            Self::Edited => "Changed",
            Self::Same => "Unchanged",
        }
    }
    fn tone(self) -> u32 {
        match self {
            Self::Added => MINT,
            Self::Removed => ROSE,
            Self::Edited => GOLD,
            Self::Same => DIM,
        }
    }
}

type Index<'a> = BTreeMap<u64, &'a Node>;

fn index<'a>(map: &mut Index<'a>, n: &'a Node) {
    map.insert(n.id, n);
    for child in n.children.iter().chain(n.drivers.values()) {
        index(map, child)
    }
}

fn classify(a: Option<&Node>, b: Option<&Node>) -> Change {
    match (a, b) {
        (None, Some(_)) => Change::Added,
        (Some(_), None) => Change::Removed,
        (Some(a), Some(b))
            if a.behavior != b.behavior
                || a.bypassed != b.bypassed
                || a.properties != b.properties
                || a.instrument != b.instrument
                || a.driver_ranges != b.driver_ranges
                || a.vector_ranges != b.vector_ranges
                || a.effect_presets != b.effect_presets
                || a.children
                    .iter()
                    .map(|n| n.id)
                    .ne(b.children.iter().map(|n| n.id))
                || a.drivers
                    .iter()
                    .map(|(k, n)| (k, n.id))
                    .ne(b.drivers.iter().map(|(k, n)| (k, n.id))) =>
        {
            Change::Edited
        }
        _ => Change::Same,
    }
}

pub(super) struct Layer<'a> {
    before: Index<'a>,
    after: Index<'a>,
    changes: BTreeMap<u64, Change>,
    root: Option<&'a Node>,
    pub(super) selected: u64,
}

impl<'a> Layer<'a> {
    fn new(
        old: Option<&'a Node>,
        root: Option<&'a Node>,
        selection: u64,
        manual: Option<u64>,
    ) -> Self {
        let mut before = Index::new();
        let mut after = Index::new();
        if let Some(n) = old {
            index(&mut before, n)
        }
        if let Some(n) = root {
            index(&mut after, n)
        }
        let mut changes = BTreeMap::new();
        for (&id, &n) in &before {
            let change = classify(Some(n), after.get(&id).copied());
            if change != Change::Same {
                changes.insert(id, change);
            }
        }
        for id in after.keys() {
            if !before.contains_key(id) {
                changes.insert(*id, Change::Added);
            }
        }
        let selected = manual
            .filter(|k| before.contains_key(k) || after.contains_key(k))
            .or_else(|| changes.contains_key(&selection).then_some(selection))
            .or_else(|| changes.keys().find(|k| after.contains_key(*k)).copied())
            .or_else(|| changes.keys().next().copied())
            .unwrap_or(selection);
        Self {
            before,
            after,
            changes,
            root,
            selected,
        }
    }
    fn node(&self, id: u64) -> Option<&Node> {
        self.after
            .get(&id)
            .or_else(|| self.before.get(&id))
            .copied()
    }
    fn key(s: &Studio, id: u64) -> String {
        format!(
            "reviewnode:{}:{}:{id}:{}",
            s.serial, s.doc.layer, s.doc.fixture
        )
    }
    pub(super) fn mark(&self, s: &Studio, c: &mut Canvas, r: Box2, n: &Node) {
        let change = self.changes.get(&n.id).copied().unwrap_or(Change::Same);
        let name = title(&n.behavior);
        if change != Change::Same {
            let tone = change.tone();
            if r.w >= 62. && r.h >= 39. {
                let chip = r.part(r.w - 21., 4., 17., 17.);
                c.fill(chip, 5., BASE);
                c.icon(
                    chip.at() + P::splat(2.),
                    if change == Change::Added {
                        "plus"
                    } else {
                        "pencil"
                    },
                    13.,
                    tone,
                );
            }
            c.line(r.at() + p(2., 2.), r.at() + p(2., r.h - 2.), 3., tone);
        }
        c.hit(
            r,
            Self::key(s, n.id),
            format!("{} · {name} · Inspect draft", change.label()),
        );
    }
}

impl Studio {
    fn preview_stack_pair(&self) -> Option<(Option<&Node>, Option<&Node>)> {
        let draft = self.stagehand_preview_doc()?;
        if self.doc.fixture == DIR {
            return None;
        }
        let a = self.doc.stack();
        let b = draft
            .project
            .content
            .get(&self.doc.fixture)
            .and_then(|layers| layers.get(self.doc.layer))
            .and_then(Option::as_ref);
        (a != b).then(|| (a.map(|s| &s.root), b.map(|s| &s.root)))
    }
    pub(super) fn reviewing_stack(&self) -> bool {
        self.preview_stack_pair().is_some()
    }
    fn review_layer(&self) -> Option<Layer<'_>> {
        let (old, new) = self.preview_stack_pair()?;
        let manual = self
            .review_node
            .as_ref()
            .filter(|(serial, fixture, layer, _)| {
                *serial == self.serial && fixture == &self.doc.fixture && *layer == self.doc.layer
            })
            .map(|v| v.3);
        Some(Layer::new(old, new, self.doc.selection, manual))
    }
    pub(crate) fn select_review_node(&mut self, key: &str) -> Result<(), String> {
        if let Some(data) = key.strip_prefix("graph:") {
            return self.review_graph(data);
        }
        if let Some(data) = key.strip_prefix("edit:") {
            return self.begin_review_value(data);
        }
        let mut fields = key.splitn(4, ':');
        let serial = fields.next().and_then(|s| s.parse::<u64>().ok());
        let layer = fields.next().and_then(|s| s.parse::<usize>().ok());
        let id = fields
            .next()
            .and_then(|s| s.parse::<u64>().ok())
            .ok_or("Choose a block")?;
        if serial != Some(self.serial)
            || layer != Some(self.doc.layer)
            || fields.next() != Some(self.doc.fixture.as_str())
            || self
                .review_layer()
                .is_none_or(|view| view.node(id).is_none())
        {
            return Err("The preview changed. Choose a block again.".into());
        }
        self.review_node = Some((self.serial, self.doc.fixture.clone(), self.doc.layer, id));
        let inspector = self.layout.phone_id("Inspector");
        self.scroll.remove(&inspector);
        if phone::compact(self.size)
            && !self.layout.phone.handheld
            && self.layout.phone.panel != "Inspector"
        {
            self.phone_open("Inspector");
        }
        Ok(())
    }
    pub(super) fn review_stack(&mut self, c: &mut Canvas, r: Box2, pane: u32) {
        self.stack_area = r;
        self.last_stack = pane;
        let Some(view) = self.review_layer() else {
            return;
        };
        c.clip(r);
        c.fill(r, 0., BG);
        c.hit(r, "pan", "Pan proposed stack");
        let graph = graph::button(self, &view).filter(|_| r.w >= 255.);
        let summary = r.part(8., 1., r.w - if graph.is_some() { 99. } else { 16. }, 34.);
        if let Some(key) = graph {
            c.action(r.part(r.w - 87., 1., 80., 33.), key, "plus", "Edit", LILAC);
        }
        let removed = view
            .changes
            .iter()
            .filter(|(_, v)| **v == Change::Removed)
            .count();
        let added = view
            .changes
            .iter()
            .filter(|(_, v)| **v == Change::Added)
            .count();
        let edited = view.changes.len() - added - removed;
        c.caption(
            summary,
            &format!(
                "Draft · L{}   +{added}   ~{edited}   −{removed}",
                self.doc.layer + 1
            ),
            13.,
            LILAC,
        );
        if let Some(root) = view.root {
            let folded = BTreeSet::new();
            let grid = Grid::new(root, &folded, true);
            let span = grid.span(root);
            let scale = scale_for(r, span.w, span.h, self.zoom, true, self.grid_cell(1., 1.));
            let [unit, rh] = self.grid_cell(scale, self.zoom).to_array();
            let a = origin(r, self.pan, span.w, span.h, unit, rh) + p(0., 20.);
            c.clip(r.part(0., 35., r.w, (r.h - 79.).max(0.)));
            let mut motion = crate::motion::Motion::default();
            motion.begin(self, r);
            Tree {
                references: Vec::new(),
                review: Some(&view),
                grid: &grid,
                s: self,
                pane,
                unit,
                h: rh,
                targets: vec![],
                drag: false,
                targets_only: false,
                area: r,
                folded: &folded,
                carried: None,
            }
            .paint(c, a, root, None, &mut motion);
            c.pop();
        }
        if let Some((&id, _)) = view.changes.iter().find(|(_, v)| **v == Change::Removed) {
            let name = title(&view.before[&id].behavior);
            let suffix = if removed > 1 {
                format!(" +{}", removed - 1)
            } else {
                String::new()
            };
            let q = r.part(5., r.h - 43., (r.w - 133.).max(0.), 42.);
            c.action(
                q,
                Layer::key(self, id),
                "minus",
                &format!("Removed · {name}{suffix}"),
                ROSE,
            );
        }
        for (i, (key, label)) in [("zoom:out", "−"), ("fit", "Fit"), ("zoom:in", "+")]
            .into_iter()
            .enumerate()
        {
            c.btn(
                r.part(r.w - 126. + 41. * i as f32, r.h - 42., 40., 39.),
                key,
                label,
                false,
            );
        }
        c.pop();
    }
}

fn fields(n: &Node) -> BTreeMap<String, Value> {
    let mut out = n.properties.clone();
    out.insert("Block".into(), Value::String(title(&n.behavior)));
    out.insert("Bypassed".into(), Value::Bool(n.bypassed));
    for (i, child) in n.children.iter().enumerate() {
        out.insert(
            format!("Input {}", i + 1),
            Value::String(format!("{} #{}", title(&child.behavior), child.id)),
        );
    }
    for (name, child) in &n.drivers {
        out.insert(
            format!("{name} driver"),
            Value::String(format!("{} #{}", title(&child.behavior), child.id)),
        );
    }
    for (name, span) in &n.driver_ranges {
        out.insert(format!("{name} range"), json!(span));
    }
    for (name, span) in &n.vector_ranges {
        out.insert(format!("{name} range"), json!(span));
    }
    out
}

fn display(v: Option<&Value>) -> String {
    match v {
        None => "—".into(),
        Some(Value::String(s)) => s.clone(),
        Some(v) => v.to_string(),
    }
}

impl Studio {
    pub(crate) fn review_inspector(&self, c: &mut Canvas, r: Box2, offset: f32) -> Option<f32> {
        let view = self.review_layer()?;
        let id = view.selected;
        let node = view.node(id)?;
        let change = view.changes.get(&id).copied().unwrap_or(Change::Same);
        let w = r.w - 20.;
        let mut y = 8. - offset;
        let mut row = |h: f32| {
            let q = r.part(10., y, w, h);
            y += h;
            q
        };
        let q = row(42.);
        block::chip(c, q.at(), &node.behavior, 34.);
        c.caption(
            q.part(44., 0., w - 44., 19.),
            &title(&node.behavior),
            14.,
            WHITE,
        );
        c.caption(
            q.part(44., 20., w - 44., 17.),
            &format!("Draft · {} · L{}", change.label(), self.doc.layer + 1),
            12.,
            change.tone(),
        );
        if let Some(key) = graph::button(self, &view) {
            c.action(row(46.).inset(1.), key, "plus", "Blocks and drivers", LILAC);
        }
        let old = view.before.get(&id).map(|n| fields(n)).unwrap_or_default();
        let new = view.after.get(&id).map(|n| fields(n)).unwrap_or_default();
        let keys = old.keys().chain(new.keys()).collect::<BTreeSet<_>>();
        let header = row(24.);
        let half = (w - 8.) / 2.;
        c.caption(header.part(0., 0., half, 24.), "Before", 12., DIM);
        c.caption(header.part(half + 8., 0., half, 24.), "Preview", 12., MINT);
        let editable = self.stagehand_draft_version().is_some() && view.after.contains_key(&id);
        for key in keys {
            let a = old.get(key);
            let b = new.get(key);
            let control = editable && values::supported(node, key);
            if a == b && change != Change::Same && !control {
                continue;
            }
            let q = row(if control { 68. } else { 48. });
            if !r.intersects(q) {
                continue;
            }
            let before = display(a);
            let after = display(b);
            c.caption(q.part(0., 0., w, 20.), key, 12., DIM);
            c.caption(
                q.part(0., 20., half, 23.),
                &before,
                13.,
                if b.is_some() { WHITE } else { ROSE },
            );
            if control {
                let target = q.part(half + 8., 20., half, 44.);
                let data = values::token(self, id, key);
                c.outline(
                    target.inset(1.),
                    6.,
                    BG,
                    if target.has(c.at) { MINT } else { EDGE },
                );
                c.caption(
                    target.part(7., 0., half - 28., 44.),
                    &after,
                    13.,
                    if a == b { WHITE } else { MINT },
                );
                c.icon(target.at() + p(half - 20., 15.), "pencil", 14., DIM);
                c.hit(
                    target,
                    format!("reviewnode:edit:{data}"),
                    format!("Edit draft {key} · {after}"),
                );
            } else {
                c.caption(
                    q.part(half + 8., 20., half, 23.),
                    &after,
                    13.,
                    if a == b { WHITE } else { MINT },
                );
            }
            if q.has(c.at) {
                c.port_hint = Some(format!("{key} · {before} → {after}"));
            }
        }
        if view.changes.len() > 1 || change == Change::Same {
            c.caption(row(30.), "Other block changes", 12., DIM);
            for (&other, &mark) in &view.changes {
                if other == id {
                    continue;
                }
                let Some(target) = view.node(other) else {
                    continue;
                };
                c.action(
                    row(45.).inset(1.),
                    Layer::key(self, other),
                    match mark {
                        Change::Removed => "minus",
                        Change::Added => "plus",
                        _ => "pencil",
                    },
                    &format!("{} · {} #{}", mark.label(), title(&target.behavior), other),
                    mark.tone(),
                );
            }
        }
        Some(y + 8.)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rewire_and_driver_value_changes_remain_distinct() {
        let a = Studio::new();
        let mut n = a.doc.stack().unwrap().root.clone();
        let mut d = n.clone();
        d.reidentify(&mut (n.max_id() + 1));
        let target = d.id;
        n.drivers.insert("Test".into(), d);
        let mut edited = n.clone();
        edited
            .drivers
            .get_mut("Test")
            .unwrap()
            .properties
            .insert("Value".into(), json!(0.4));
        let changes = Layer::new(Some(&n), Some(&edited), n.id, None);
        assert_eq!(changes.selected, target);
        assert_eq!(changes.changes.len(), 1);
        assert_eq!(changes.changes[&target], Change::Edited);
        let mut next = edited.clone();
        next.drivers
            .get_mut("Test")
            .unwrap()
            .reidentify(&mut (edited.max_id() + 1));
        let changes = Layer::new(Some(&edited), Some(&next), n.id, None);
        assert_eq!(changes.changes[&target], Change::Removed);
        assert_eq!(changes.changes[&next.drivers["Test"].id], Change::Added);
        assert_eq!(changes.changes[&n.id], Change::Edited);
    }

    #[test]
    fn proposal_hits_cannot_mutate_saved_stack_or_retarget_after_compare() {
        let mut s = Studio::new();
        s.size = p(1280., 800.);
        let original = s.doc.project.clone();
        let old_selection = s.doc.selection;
        s.stagehand_submit("Make all lights pulse amber").unwrap();
        let mut c = Canvas::default();
        let r = rect(0., 0., 710., 580.);
        s.tree(&mut c, r, 4);
        let key = c
            .hits
            .iter()
            .find_map(|h| h.key.strip_prefix("reviewnode:"))
            .expect("draft tree")
            .to_owned();
        assert!(!c.hits.iter().any(|h| h.key.starts_with("block:")));
        s.select_review_node(&key).unwrap();
        assert!(s.review_inspector(&mut c, r, 0.).is_some());
        assert_eq!(s.doc.project, original);
        assert_eq!(s.doc.selection, old_selection);
        s.stagehand_action("original").unwrap();
        assert!(s.select_review_node(&key).is_err());
        assert!(!s.reviewing_stack());
        s.stagehand_action("preview").unwrap();
        assert!(s.select_review_node(&key).is_err());
        s.stagehand_action("cancel").unwrap();
        assert_eq!(s.doc.project, original);
    }
}
