use super::*;
const EXAMPLES: [(&str, &str); 5] = [
    ("Amber pulse", "Make all lights pulse amber"),
    ("Blue wash", "Wash the lights in blue"),
    ("Growing sphere", "Create an expanding cyan sphere"),
    ("Slower", "Make it slower"),
    ("Add spotlight", "Add a spotlight"),
];
const BUILDER_EXAMPLES: [(&str, &str); 1] = [("Add column", "Place a column")];
// Summarize validated actions, never provider prose. Steps may touch many
// lights with the same tool, so list each only once in execution order.
pub(super) fn step_tools(actions: &[Value]) -> Vec<(&'static str, &'static str)> {
    let mut tools = vec![];
    for action in actions {
        let tool = match action["op"].as_str().unwrap_or_default() {
            "studio" => match action["command"].as_str().unwrap_or_default() {
                "saved.save" => ("layers", "Save stack"),
                "saved.share" => ("layers", "Share stack across lights"),
                "saved.set" => ("sliders-horizontal", "Edit shared definition"),
                "saved.copy" => ("layers", "Copy saved stack"),
                "saved.link" => ("layers", "Link saved stack"),
                "saved.unique" => ("layers", "Detach stack"),
                "saved.update" => ("layers", "Publish linked update"),
                "saved.override" => ("layers", "Override linked field"),
                "saved.reset" => ("layers", "Reset linked field"),
                "saved.consolidate" => ("layers", "Consolidate stacks"),
                "saved.delete" => ("layers", "Delete saved definition"),
                "look.capture" => ("layers", "Capture Look"),
                "dimming.master" => ("sun", "Master brightness"),
                "control.group" => ("sliders-horizontal", "Group brightness"),
                "surface.generate" => ("sliders-horizontal", "Create control surface"),
                "surface.shared" => ("sliders-horizontal", "Create shared control"),
                "parameter.expose" => ("sliders-horizontal", "Expose parameters"),
                _ => ("sliders-horizontal", "Show parameters"),
            },
            "block" => match action["action"].as_str().unwrap_or_default() {
                "connect" => ("workflow", "Connect driver"),
                "disconnect" | "detach" => ("workflow", "Detach driver"),
                "animate" | "range" => ("audio-waveform", "Animate property"),
                "createTree" | "insertTree" => ("blocks", "Insert blocks"),
                "wrapTree" => ("combine", "Wrap branch"),
                "replaceBehavior" => ("blocks", "Replace behavior"),
                "copyTo" | "moveTo" => ("layers", "Transfer branch"),
                _ => ("blocks", "Edit block"),
            },
            "color" => ("sun", "Edit base color"),
            "tint" => ("sun", "Tint lights"),
            "addLight" => ("lamp-ceiling", "Add lights"),
            "removeLight" => ("lamp-ceiling", "Delete lights"),
            "light" => ("lamp-ceiling", "Edit lights"),
            "copyStack" => ("layers", "Copy stack"),
            "spatial" => ("axis-3d", "Spatial effect"),
            "removeSources" => ("axis-3d", "Delete emitters"),
            "cue" | "updateCue" => ("audio-waveform", "Set effect"),
            "removeCue" => ("audio-waveform", "Delete effect"),
            "parent" => ("hierarchy", "Change parent"),
            "place" => ("box", "Place object"),
            "removeBranch" | "removeObject" => ("box", "Delete objects"),
            _ => ("box", "Edit objects"),
        };
        if !tools.contains(&tool) {
            tools.push(tool);
        }
    }
    tools
}
struct Rows {
    r: Box2,
    y: f32,
    mobile: bool,
}
impl Rows {
    fn bubble(&mut self, c: &mut Canvas, prompt: &str, travel: f32) {
        let lines =
            crate::ui_core::interaction::wrap(prompt, self.r.w - 36., |s| panel_kit::width(s, 13.));
        let row = self.row(14. + lines.len() as f32 * 18.);
        let width = lines
            .iter()
            .map(|s| panel_kit::width(s, 13.))
            .fold(38., f32::max);
        let inset = (row.w - width - 25.).max(0.) * travel;
        let bubble = row.part(inset, -5. * (1. - travel), row.w - inset, row.h);
        c.fill(
            bubble,
            4. + 6. * travel,
            panel_kit::blend(BASE, 0x649cff, (travel * 18.) as u32),
        );
        for (i, line) in lines.iter().enumerate() {
            c.caption(
                bubble.part(10., 7. + i as f32 * 18., bubble.w - 20., 18.),
                line,
                13.,
                WHITE,
            )
        }
    }
    fn change(&mut self, c: &mut Canvas, change: &history::Change) {
        let (icon, tone) = match change.kind {
            history::Kind::Emitter => ("axis-3d", LILAC),
            history::Kind::Light => ("lamp-ceiling", GOLD),
            history::Kind::Object => ("box", MINT),
        };
        let tone = if change.label.starts_with("Delete ") {
            DANGER
        } else {
            tone
        };
        let lines =
            crate::ui_core::interaction::wrap(&change.label, (self.r.w - 40.).max(24.), |s| {
                panel_kit::width(s, 12.)
            });
        let row = self.row(10. + lines.len() as f32 * 17.);
        if c.clips
            .last()
            .is_some_and(|clip| row.end().y <= clip.y || row.y >= clip.end().y)
        {
            return;
        }
        c.fill(row, 5., panel_kit::blend(BASE, tone, 7));
        c.icon(row.at() + p(7., 6.), icon, 15., tone);
        for (i, line) in lines.iter().enumerate() {
            c.caption(
                row.part(29., 5. + i as f32 * 17., row.w - 35., 17.),
                line,
                12.,
                if tone == DANGER { DANGER } else { WHITE },
            );
        }
    }
    fn message(
        &mut self,
        c: &mut Canvas,
        index: usize,
        turn: &Turn,
        can_reuse: bool,
        expanded: bool,
        travel: f32,
    ) {
        let label = self.button(24.);
        c.right(label, "You", 11., DIM);
        if can_reuse {
            c.action(
                label.part(0., 0., 78., label.h),
                format!("stagehand:reuse:{index}"),
                "rotate-ccw",
                "Reuse",
                DIM,
            );
        }
        self.bubble(c, &turn.prompt, travel);
        let line = self.row(19.);
        crew::draw(c, line.at() + p(0., 2.), 15., 0., crew::State::Idle, true);
        c.bold(line.at() + p(20., 2.), "Stagehand", 12., MINT);
        c.right(
            line.part(95., 0., line.w - 95., line.h),
            &turn.status,
            11.,
            if turn.applied.is_some() { MINT } else { DIM },
        );
        self.note(c, &turn.reply, WHITE, usize::MAX);
        if let Some(edit) = &turn.applied {
            let count = edit.changes.len();
            let label = if expanded {
                "Hide changes".into()
            } else if count == 1 {
                "View change".into()
            } else {
                format!("View {count} changes")
            };
            c.action(
                self.button(25.),
                format!("stagehand:changes:{index}"),
                "layers",
                &label,
                WHITE,
            );
            if expanded {
                let id = edit.transaction.chars().take(8).collect::<String>();
                self.note(c, &format!("History · {id}"), DIM, 1);
                for change in &edit.changes {
                    self.change(c, change);
                }
            }
        }
        self.y += 6.;
    }
    fn row(&mut self, h: f32) -> Box2 {
        let q = self.r.part(0., self.y, self.r.w, h);
        self.y += h + 5.;
        q
    }
    fn button(&mut self, h: f32) -> Box2 {
        self.row(if self.mobile { 44. } else { h })
    }
    fn note(&mut self, c: &mut Canvas, text: &str, tone: u32, n: usize) {
        let lines = crate::ui_core::interaction::wrap(text, (self.r.w - 10.).max(24.), |s| {
            panel_kit::width(s, 12.)
        });
        for l in lines.iter().take(n) {
            let q = self.row(13.);
            c.caption(q, l, 12., tone)
        }
        self.y += 4.;
    }
}
fn cell(r: Box2, i: usize, n: usize) -> Box2 {
    let w = (r.w + 5.) / n as f32;
    r.part(w * i as f32, 0., w - 5., r.h)
}
impl Studio {
    pub(super) fn stagehand_examples(
        &self,
    ) -> impl Iterator<Item = &'static (&'static str, &'static str)> {
        let kit = if self.extension_enabled(BUILDER_ID) {
            BUILDER_EXAMPLES.as_slice()
        } else {
            &[("Add group", "Add a group")]
        };
        EXAMPLES.iter().chain(kit)
    }
    pub(crate) fn stagehand_feed(&self, r: Box2) -> Box2 {
        let dock = Dock::layout(&self.stagehand, r, phone::compact(self.size));
        let feed = dock.feed(r);
        let header = if !dock.mobile && self.stagehand.transcript.iter().any(Turn::publishable) {
            32_f32.min(feed.h)
        } else {
            0.
        };
        feed.part(0., header, feed.w, feed.h - header)
    }
    // Expanding a list in place should reveal its beginning, even if the
    // previous compact summary ended at the bottom of the viewport.
    pub(crate) fn stagehand_scroll(&mut self, id: u32, r: Box2, offset: f32) -> (f32, bool) {
        if let Some(key) = self.stagehand.reveal_list.take()
            && let Some(hit) = self
                .canvas
                .hits
                .iter()
                .find(|h| h.pane == id && h.key == key)
        {
            let body = self.stagehand_feed(r);
            let room = (body.h - hit.r.h - 82.).max(6.);
            return (offset + (hit.r.y - body.y - room).max(0.), false);
        }
        let at_end = self
            .canvas
            .scroll_limits
            .get(&id)
            .is_some_and(|end| offset >= *end);
        (offset, !self.scroll.contains_key(&id) || at_end)
    }

    pub(crate) fn stagehand_access_button(&self, c: &mut Canvas, h: Box2, end: f32) {
        let w = if end >= 235. { 92. } else { 44. };
        if end < w + 36. {
            return;
        }
        let b = h.part(end - w, 0., w, h.h);
        c.named_action(
            b,
            "stagehand:controls",
            "sliders-horizontal",
            if w > 44. { "Settings" } else { "" },
            "Stagehand access and permissions",
            if b.has(c.at) { MINT } else { WHITE },
        );
    }

    pub(crate) fn stagehand_controls_menu(&mut self) {
        let st = &self.stagehand;
        let (scope, _) = scope_readout(self);
        let mut rows = Vec::new();
        if cfg!(target_arch = "wasm32") && self.extension_enabled("schema.sharing") {
            rows.push((
                "cloud:invite".into(),
                if provider::available() {
                    "Manage AI invites"
                } else {
                    "AI access and invites"
                }
                .into(),
            ));
        }
        if st.transcript.iter().any(Turn::publishable) {
            rows.push((
                "stagehand:copy-transcript".to_string(),
                "Copy transcript".to_string(),
            ));
        }
        for (key, label, on) in [
            ("local", "Local recipes", !st.ai),
            ("ai", "AI assistant", st.ai),
            ("all", "Entire scene", !st.selected_only),
            ("selected", "Selected only", st.selected_only),
        ] {
            rows.push((
                format!("stagehand:{key}"),
                if on && matches!(key, "all" | "selected") {
                    format!("{label} · {scope}")
                } else if on {
                    format!("{label} · Active")
                } else {
                    label.into()
                },
            ));
        }
        for (key, _, label, on, detail) in toggles(st) {
            rows.push((
                format!("stagehand:{key}"),
                permission_label(label, on, detail),
            ));
        }
        for (key, label) in [("undo", "Studio undo"), ("redo", "Studio redo")] {
            rows.push((format!("stagehand:{key}"), label.into()));
        }
        self.menu(rows);
    }

    fn stagehand_active_card(&self, c: &mut Canvas, rows: &mut Rows) {
        let st = &self.stagehand;
        let level_card = st
            .control_command
            .as_ref()
            .and_then(|a| match a["command"].as_str()? {
                "dimming.master" => Some(("stagehand:master", "Master brightness")),
                "surface.shared" => Some(("stagehand:shared", a["name"].as_str()?)),
                "control.group" => Some((
                    "stagehand:group",
                    a["name"].as_str().unwrap_or("Group brightness"),
                )),
                _ => None,
            });
        if let Some((key, label)) = level_card {
            if key == "stagehand:shared"
                && let Some((spec, d, current)) = self.shared_typed_card()
            {
                let mut line = rows.button(32.);
                line.w = line.w.min(500.);
                c.caption(
                    line.part(4., 0., line.w - line.h - 10., line.h),
                    label,
                    13.,
                    WHITE,
                );
                c.action(
                    line.part(line.w - line.h, 0., line.h, line.h),
                    "stagehand:close-parameters",
                    "x",
                    "Close parameters",
                    DIM,
                );
                rows.typed_options(c, &d, &current, |text| {
                    format!(
                        "stagehand:shared-typed:{}",
                        json!([self.serial, spec, current, text])
                    )
                });
                return;
            }
            if let Some(value) = self.stagehand_level(key) {
                let slider = format!("slider:{key}");
                let level = self
                    .drag
                    .as_ref()
                    .filter(|d| d.key == slider && d.moved)
                    .map_or(value, |d| d.change);
                let group = st
                    .control_command
                    .as_ref()
                    .and_then(|a| a["macroId"].as_u64())
                    .and_then(|id| self.group_details(id));
                let mixed = group.is_some_and(|(_, mixed)| mixed)
                    && !self
                        .drag
                        .as_ref()
                        .is_some_and(|d| d.key == slider && d.moved);
                let pad = if rows.mobile { 22. } else { 0. };
                let mut card = rows.row(pad + if group.is_some() { 90. } else { 72. });
                card.w = card.w.min(500.);
                c.fill(card, 8., BASE);
                c.label(
                    card.part(12., 5., (card.w - 124.).max(1.), 24.),
                    label,
                    13.,
                    WHITE,
                );
                c.label(
                    card.part(card.w - 108., 5., 60., 24.),
                    &if mixed {
                        "Mixed".into()
                    } else if let Some(label) = st.control_command.as_ref().and_then(|a| {
                        a["shared"]["states"][usize::from(level >= 0.5)]["label"].as_str()
                    }) {
                        label.to_owned()
                    } else {
                        format!("{:.1}%", level * 100.)
                    },
                    13.,
                    MINT,
                );
                c.action(
                    if rows.mobile {
                        card.part(card.w - 44., 0., 44., 44.)
                    } else {
                        card.part(card.w - 32., 2., 30., 26.)
                    },
                    "stagehand:close-parameters",
                    "x",
                    "Close parameters",
                    DIM,
                );
                let track = card.part(
                    16.,
                    if rows.mobile { 44. } else { 29. },
                    (card.w - 32.).max(1.),
                    if rows.mobile { 44. } else { 38. },
                );
                if let Some(states) = st
                    .control_command
                    .as_ref()
                    .and_then(|a| a["shared"]["states"].as_array())
                {
                    for (i, state) in states.iter().enumerate() {
                        let half =
                            track.part(i as f32 * track.w * 0.5, 2., track.w * 0.5, track.h - 4.);
                        let on = !mixed && i == usize::from(level >= 0.5);
                        c.fill(half.inset(1.), 5., if on { 0x20403e } else { EDGE });
                        c.label(
                            half,
                            state["label"].as_str().unwrap_or_default(),
                            13.,
                            if on { MINT } else { WHITE },
                        );
                    }
                } else {
                    let width = track.w * level as f32;
                    c.fill(track.part(0., 16., track.w, 6.), 3., EDGE);
                    if !mixed {
                        if width > 0. {
                            c.fill(track.part(0., 16., width, 6.), 3., MINT);
                        }
                        c.fill(track.part(width - 7., 9., 14., 20.), 7., WHITE);
                    }
                }
                if let Some((n, _)) = group {
                    c.label(
                        card.part(12., 64. + pad, card.w - 24., 20.),
                        &format!(
                            "Layer 1 · {} {}",
                            n,
                            if n == 1 { "fixture" } else { "fixtures" }
                        ),
                        12.,
                        DIM,
                    );
                }
                c.hit(
                    track,
                    slider,
                    if mixed {
                        format!("{label} · Mixed")
                    } else {
                        format!("{label} · {:.1}%", level * 100.)
                    },
                );
            } else if st.pending.is_none() && st.draft.as_ref().is_none_or(|d| !d.awaiting) {
                let line = rows.button(30.);
                c.label(line.part(0., 0., line.w - 34., 30.), label, 13., WHITE);
                c.action(
                    line.part(line.w - line.h, 0., line.h, line.h),
                    "stagehand:close-parameters",
                    "x",
                    "Close parameters",
                    DIM,
                );
                let reason = if st.draft.as_ref().is_some_and(|d| !d.visible) {
                    "Show Preview to adjust."
                } else if self.check_show_access().is_err() {
                    "Unlock and release playback to adjust."
                } else if !st.lighting {
                    "Enable Lighting to adjust."
                } else if st.selected_only {
                    "Check the selection or choose Entire scene."
                } else {
                    "Control unavailable. Reopen it from the project."
                };
                rows.note(c, reason, DIM, 2);
            }
        } else if st.parameters_open && st.pending.is_none() {
            let doc = st
                .draft
                .as_ref()
                .filter(|d| !d.awaiting && d.revision == self.serial)
                .map(|d| &d.doc)
                .unwrap_or(&self.doc);
            let source = if std::ptr::eq(doc, &self.doc) {
                "Selection"
            } else {
                "Draft"
            };
            let heading = rows.button(26.);
            c.label(
                heading.part(0., 0., heading.w - heading.h - 3., heading.h),
                source,
                12.,
                MINT,
            );
            c.action(
                heading.part(heading.w - heading.h, 0., heading.h, heading.h),
                "stagehand:close-parameters",
                "x",
                "Close parameters",
                DIM,
            );
            let descriptors = doc
                .stack()
                .map(|stack| schema_rs::parameters::stack_catalogue(&doc.fixture, doc.layer, stack))
                .unwrap_or_default();
            let can_edit = self.stagehand_check().is_ok()
                && self.check_show_access().is_ok()
                && Scope::from_studio(self)
                    .stack_access(doc, &doc.fixture)
                    .is_ok()
                && st
                    .draft
                    .as_ref()
                    .is_none_or(|d| d.visible && !d.awaiting && d.revision == self.serial);
            let mut exposable = false;
            if let Some(node) = doc.node() {
                rows.note(
                    c,
                    &format!(
                        "{} · Layer {} · {}",
                        doc.fixture,
                        doc.layer + 1,
                        node.behavior
                    ),
                    WHITE,
                    2,
                );
                let mut count = 0;
                for (key, value) in crate::select_block::parameters(node) {
                    if descriptors
                        .iter()
                        .any(|d| d.node == Some(node.id) && d.key == key)
                    {
                        continue;
                    }
                    if !crate::select_block::active(node, &key)
                        || !(value.is_number()
                            || value.is_boolean()
                            || value
                                .as_str()
                                .is_some_and(|v| v.starts_with('#') && v.len() <= 9))
                    {
                        continue;
                    }
                    let display = if let Some([lo, hi]) = node.driver_ranges.get(&key) {
                        format!("{lo} – {hi} · driven")
                    } else if node.drivers.contains_key(&key) {
                        "Driven".into()
                    } else {
                        value.to_string()
                    };
                    let available = can_edit
                        && !node.drivers.contains_key(&key)
                        && !node
                            .drivers
                            .keys()
                            .any(|k| k.starts_with(&format!("{key}.")))
                        && schema_rs::parameters::suggest_definition(node, &key).is_some();
                    if available {
                        exposable = true;
                        let mut line = rows.button(34.);
                        line.w = line.w.min(500.);
                        let label = if value.is_string() {
                            value.as_str().unwrap_or_default().to_string()
                        } else {
                            display
                        };
                        c.label(
                            line.part(0., 0., (line.w - 96.).max(1.), line.h),
                            &format!("{key}   {label}"),
                            12.,
                            WHITE,
                        );
                        let button = line.part(line.w - 90., 0., 90., line.h);
                        let target = json!([doc.fixture, doc.layer, node.id, key, self.serial]);
                        c.btn(
                            button,
                            format!("stagehand:expose-property:{target}"),
                            "Expose",
                            false,
                        );
                    } else {
                        rows.note(c, &format!("{key}   {display}"), WHITE, 2);
                    }
                    count += 1;
                    if count == 8 {
                        break;
                    }
                }
                if count == 0 && descriptors.is_empty() {
                    rows.note(c, "No numeric, switch or color parameters.", DIM, 2);
                }
            } else {
                rows.note(c, "Select a block in Stack.", DIM, 2);
            }

            let mut linked = false;
            let tab = control_preview::new_surface(self, doc);
            let tab = tab.filter(|page| {
                page.root.children.iter().any(|w| {
                    descriptors
                        .iter()
                        .any(|d| w.properties.get("Target") == Some(&json!(d.reference)))
                })
            });
            let numeric = |d: &schema_rs::parameters::Descriptor| {
                d.writable && matches!(d.kind.as_str(), "float" | "integer") && d.value.is_some()
            };
            if let Some(page) = &tab {
                rows.note(
                    c,
                    &format!(
                        "{} · {}",
                        page.name,
                        control_preview::count(page.root.children.len())
                    ),
                    MINT,
                    2,
                );
            }
            for d in &descriptors {
                if let Some(page) = &tab {
                    if !page.root.children.iter().any(|w| {
                        w.properties.get("Target").is_some_and(|v| {
                            schema_rs::surface::target(v).as_ref() == Ok(&d.reference)
                        })
                    }) {
                        continue;
                    }
                } else if d.owner != doc.selection
                    && d.node != Some(doc.selection)
                    && !st.pins.contains(&d.reference)
                {
                    continue;
                }
                if numeric(d) {
                    let slider = format!(
                        "slider:stagehand:param:{}",
                        json!([d.reference, self.serial])
                    );
                    let drag = self
                        .drag
                        .as_ref()
                        .filter(|drag| drag.key == slider && drag.moved);
                    let level = drag
                        .map(|drag| drag.change)
                        .unwrap_or_else(|| schema_rs::surface::level(d).unwrap_or(0.));
                    let value = drag
                        .and_then(|_| controls::slider_value(d, level))
                        .or(d.value)
                        .unwrap();
                    let mut line = rows.row(if rows.mobile { 82. } else { 66. });
                    line.w = line.w.min(500.);
                    c.fill(line, 7., BASE);
                    let width = (line.w - if rows.mobile { 108. } else { 88. }).max(20.);
                    c.label(line.part(9., 1., width, 21.), &d.label, 12., WHITE);
                    let readout = format!("{} {}", controls::display(value), d.unit);
                    c.label(line.part(9., 20., width, 19.), &readout, 12., MINT);
                    let track = line.part(14., 37., (width - 10.).max(1.), line.h - 37.);
                    let length = track.w * level as f32;
                    c.fill(track.part(0., 13., track.w, 5.), 2.5, EDGE);
                    if length > 0. {
                        c.fill(track.part(0., 13., length, 5.), 2.5, MINT);
                    }
                    if can_edit {
                        c.fill(track.part(length - 6., 6., 12., 19.), 6., WHITE);
                        c.hit(track, slider, format!("Adjust {} · {readout}", d.label));
                    }
                    if can_edit {
                        for (i, (dir, icon, verb)) in
                            [(-1i8, "minus", "Decrease"), (1, "plus", "Increase")]
                                .into_iter()
                                .enumerate()
                        {
                            let key = json!([&d.reference, dir, self.serial]);
                            let r = if rows.mobile {
                                line.part(line.w - 96. + 47. * i as f32, 19., 44., 44.)
                            } else {
                                line.part(line.w - 74. + i as f32 * 36., 8., 33., 34.)
                            };
                            c.fill(r, 6., if r.has(c.at) { HOVER } else { BG });
                            c.icon(r.center() - P::splat(8.5), icon, 17., WHITE);
                            c.hit(
                                r,
                                format!("stagehand:adjust:{key}"),
                                format!("{verb} {}", d.label),
                            );
                        }
                    }
                } else if !inline::editable(d) {
                    rows.note(
                        c,
                        &format!(
                            "{} · {}",
                            d.label,
                            d.typed_value
                                .as_ref()
                                .map(Value::to_string)
                                .unwrap_or_else(|| "Unavailable".into())
                        ),
                        MINT,
                        2,
                    );
                }
                if inline::editable(d) {
                    rows.inline_choices(
                        c,
                        d,
                        self.serial,
                        st.pins.contains(&d.reference),
                        can_edit,
                    );
                }
                if !self.stagehand_busy() {
                    let mut destinations = Vec::new();
                    self.parameter_destinations(d, &mut destinations);
                    linked |= !destinations.is_empty();
                    for group in destinations.chunks(if rows.r.w >= 320. { 2 } else { 1 }) {
                        let mut line = rows.button(28.);
                        line.w = line.w.min(500.);
                        for (i, (key, label)) in group.iter().enumerate() {
                            c.action(
                                cell(line, i, group.len()),
                                key.clone(),
                                "arrow-up-right",
                                label,
                                WHITE,
                            );
                        }
                    }
                }
            }
            if tab.is_none() && can_edit && exposable {
                let mut r = rows.button(30.);
                r.w = r.w.min(500.);
                c.action(
                    r,
                    "stagehand:slash:expose",
                    "plus",
                    "Expose all available properties",
                    WHITE,
                );
            }
            if tab.is_none()
                && can_edit
                && (descriptors.iter().any(numeric)
                    || descriptors.is_empty() && doc.node().is_some())
            {
                let mut r = rows.button(32.);
                r.w = r.w.min(500.);
                c.action(
                    r,
                    "stagehand:generate-controls",
                    "sliders-horizontal",
                    "Create surface from this stack",
                    MINT,
                );
            }
            if !linked && !self.stagehand_busy() {
                let mut line = rows.button(28.);
                line.w = line.w.min(500.);
                for (i, (key, label)) in [
                    ("stack", "Stack"),
                    ("inspector", "Inspector"),
                    ("surface", "Surface"),
                ]
                .iter()
                .enumerate()
                {
                    c.action(
                        cell(line, i, 3),
                        format!("stagehand:slash:{key}"),
                        "arrow-up-right",
                        label,
                        WHITE,
                    );
                }
            }
        }
    }

    pub(crate) fn stagehand_panel(&self, c: &mut Canvas, r: Box2, offset: f32) -> f32 {
        if r.w < 100. || r.h < 96. {
            return 0.;
        }
        let st = &self.stagehand;
        let dock = Dock::layout(st, r, phone::compact(self.size));
        let feed = dock.feed(r);
        let body = self.stagehand_feed(r);
        let inset = if r.w >= 260. { 12. } else { 7. };
        if !dock.mobile && st.transcript.iter().any(Turn::publishable) {
            c.action(
                feed.part(inset, 2., feed.w - inset * 2., 28.),
                "stagehand:copy-transcript",
                "copy",
                &format!(
                    "Copy transcript · {}{}",
                    st.transcript.iter().filter(|t| t.publishable()).count(),
                    if st.truncated {
                        if r.w < 300. {
                            " · Partial"
                        } else {
                            " · Earlier turns omitted"
                        }
                    } else {
                        ""
                    }
                ),
                WHITE,
            );
        }
        let mut rows = Rows {
            r: body.part(inset, 0., body.w - inset * 2., body.h),
            y: 10. - offset,
            mobile: dock.mobile,
        };
        let travel = st.sent_at.filter(|_| !self.reduced).map_or(1., |start| {
            let t = ((self.time - start) / 0.24).clamp(0., 1.);
            1. - (1. - t).powi(3)
        });
        c.clip(body);
        let start = st.transcript.len().saturating_sub(st.history_count + 1);
        if start > 0 {
            c.action(
                rows.button(30.),
                "stagehand:earlier",
                "rotate-ccw",
                "Earlier messages",
                DIM,
            );
        }
        for (index, turn) in st.transcript.iter().enumerate().skip(start) {
            rows.message(
                c,
                index,
                turn,
                st.pending.is_none() && !dock.access,
                st.expanded_edit == Some(index),
                if st.pending.is_none() && index + 1 == st.transcript.len() {
                    travel
                } else {
                    1.
                },
            );
        }
        if let Some(pending) = &st.pending {
            rows.bubble(c, &pending.prompt, travel);
        }
        if (st.ai || st.composing)
            && st.draft.is_none()
            && !st.parameters_open
            && st.error.is_empty()
        {
            rows.y += self.stagehand_context_strip(c, rows.r, rows.y);
        }
        if st.draft.is_none()
            && st.pending.is_none()
            && !st.parameters_open
            && !st.prompt.trim_start().starts_with('/')
        {
            if st.transcript.is_empty()
                && body.h >= 152.
                && st.error.is_empty()
                && (!dock.mobile || !st.ai && !st.composing)
            {
                let (target, _) = scope_readout(self);
                let title = rows.row(28.);
                crew::draw(
                    c,
                    title.at() + p(0., 3.),
                    22.,
                    self.time,
                    crew::State::Idle,
                    self.reduced,
                );
                c.label(title.part(30., 0., title.w - 30., 28.), &target, 14., WHITE);
                if !dock.mobile || st.ai {
                    rows.note(
                        c,
                        if st.ai {
                            "Describe a change to preview on Stage."
                        } else {
                            "Choose a recipe or type / for commands."
                        },
                        DIM,
                        2,
                    );
                }
            }
            if !st.ai {
                self.stagehand_examples_view(c, &mut rows, st.transcript.is_empty(), body.h)
            }
        }
        if let Some(draft) = &st.draft {
            let status = rows.row(20.);
            crew::draw(
                c,
                status.at(),
                18.,
                self.time,
                crew::State::Review,
                self.reduced,
            );
            c.label(
                status.part(23., 0., status.w - 23., 20.),
                "Review proposal",
                12.,
                MINT,
            );
            rows.proposal(c, draft, body.h);
        }
        if let Some(v) = &st.comparison
            && v.revision == self.serial
            && self.stagehand_preview_doc().is_some()
            && st.pending.is_none()
        {
            rows.comparison(c, v);
        } else if self.stagehand_preview_doc().is_some() && st.pending.is_none() {
            c.action(
                rows.button(28.),
                "stagehand:slash:compare",
                "layers",
                "Compare original and preview",
                MINT,
            );
        }
        if st.draft.as_ref().is_some_and(|d| !d.visible && !d.awaiting) && st.pending.is_none() {
            // Keep the decisions anchored while comparing with the original.
            let slot = rows.button(28.);
            c.label(slot, "Preview to compare changes", 12., DIM);
        }
        if let Some(v) = &st.capture
            && v.current(self)
            && st.pending.is_none()
        {
            rows.capture(c, v);
            for (id, label) in self.trace_targets() {
                let key = json!([id, self.serial]);
                c.action(
                    rows.button(28.),
                    format!("stagehand:trace-target:{key}"),
                    "arrow-up-right",
                    &label,
                    MINT,
                );
            }
        }
        rows.y += self.stagehand_card_strip(c, rows.r, rows.y);
        if self.stagehand_card_expanded() {
            self.stagehand_active_card(c, &mut rows);
        }
        if let Some(query) = st.prompt.trim_start().strip_prefix('/')
            && st.pending.is_none()
        {
            let query = query.trim().to_ascii_lowercase();
            let mut found = false;
            if query.starts_with("recall") {
                for name in st
                    .recipes
                    .keys()
                    .filter(|n| format!("recall {}", n.to_ascii_lowercase()).starts_with(&query))
                {
                    found = true;
                    c.action(
                        rows.button(28.),
                        format!("stagehand:slash:recall {name}"),
                        "rotate-ccw",
                        &format!("Recall {name}"),
                        MINT,
                    );
                }
            }
            for &(cmd, id, label) in slash::COMMANDS {
                if !id.starts_with(&query) && !label.to_ascii_lowercase().contains(&query) {
                    continue;
                }
                if cmd == slash::Command::Copy && !st.transcript.iter().any(Turn::publishable) {
                    continue;
                }
                found = true;
                c.action(
                    rows.button(28.),
                    format!("stagehand:slash:{id}"),
                    "chevron-right",
                    &format!("/{id}   {label}"),
                    WHITE,
                );
            }
            if !found && !query.contains(' ') {
                rows.note(c, "No local command matches. Type / to see all.", DIM, 2);
            }
        }
        if !st.error.is_empty() {
            let line = rows.row(19.);
            crew::draw(
                c,
                line.at(),
                18.,
                self.time,
                crew::State::Error,
                self.reduced,
            );
            rows.note(c, &st.error, DANGER, usize::MAX);
            if st.ai && st.pending.is_none() {
                rows.note(c, "Check access in Settings or switch to Local.", DIM, 2);
            }
        }
        let end = rows.y + 6.;
        c.pop();
        // Keep the actions directly beneath a short proposal. When the
        // list overflows, reserve the last visible row for those actions.
        let review = rows.r.part(
            0.,
            end.clamp(0., body.h),
            rows.r.w,
            if dock.mobile { 44. } else { 31. },
        );
        dock.paint(self, c, r, review, end - body.h > 36.);
        end + r.h - body.h - 8.
    }

    fn stagehand_examples_view(&self, c: &mut Canvas, rows: &mut Rows, empty: bool, height: f32) {
        let icons = [
            "audio-waveform",
            "palette",
            "axis-3d",
            "motion",
            "lamp-ceiling",
            "box",
        ];
        let columns = if rows.mobile {
            if rows.r.w >= 288. { 3 } else { 2 }
        } else if !empty && rows.r.w >= 230. {
            6
        } else if height < 170. && rows.r.w >= 292. {
            3
        } else {
            2
        };
        if empty && height > 155. && !rows.mobile {
            c.section(rows.row(23.), "", "Try a recipe", "");
        }
        let button_height = if rows.mobile { 44. } else { 32. };
        let mut line = rows.button(button_height);
        for (index, (label, _)) in self.stagehand_examples().enumerate() {
            if index > 0 && index % columns == 0 {
                line = rows.button(button_height);
            }
            let q = cell(line, index % columns, columns);
            c.action(
                q,
                format!("stagehand:example:{index}"),
                icons[index],
                if !empty && *label == "Slower" {
                    "Make it slower"
                } else {
                    label
                },
                if empty { WHITE } else { DIM },
            );
            if q.has(c.at) {
                c.port_hint = Some((*label).into());
            }
        }
    }
}

impl Rows {
    fn proposal(&mut self, c: &mut Canvas, draft: &Draft, available: f32) {
        let tone = if draft.awaiting {
            GOLD
        } else if draft.visible {
            MINT
        } else {
            DIM
        };
        let (title, icon) = if draft.awaiting {
            ("Allow preview?", "sliders-horizontal")
        } else if draft.visible {
            ("Stage preview", "eye")
        } else {
            ("Original shown", "eye-off")
        };
        let line = self.button(28.);
        c.icon(line.at() + p(0., 5.), icon, 18., tone);
        c.bold(line.at() + p(25., 6.), title, 13., tone);
        if line.w > 215. {
            c.right(
                line.part(145., 0., line.w - 145., line.h),
                &change_count(draft.impact.len()),
                12.,
                DIM,
            );
        }
        for (icon, label) in &draft.tools {
            let row = self.row(21.);
            c.icon(row.at() + p(1., 3.), icon, 15., LILAC);
            c.caption(row.part(23., 0., row.w - 23., row.h), label, 13., WHITE);
        }
        let max = if available < 220. {
            0
        } else if self.mobile {
            1
        } else {
            2
        };
        if draft.impact.len() > max {
            let label = if draft.expanded {
                "Hide changes".to_string()
            } else if max == 0 {
                "View changes".to_string()
            } else {
                format!("Review all {}", change_count(draft.impact.len()))
            };
            c.action(
                self.button(32.),
                "stagehand:details",
                if draft.expanded {
                    "chevron-down"
                } else {
                    "layers"
                },
                &label,
                tone,
            );
        }
        for change in draft
            .impact
            .iter()
            .take(if draft.expanded { usize::MAX } else { max })
        {
            self.change(c, change);
        }
        if !draft.once.is_empty() {
            let names = draft.once.iter().copied().collect::<Vec<_>>().join(", ");
            self.note(
                c,
                &if draft.awaiting {
                    format!("Allow {names} for this preview only? You can still discard it.")
                } else {
                    format!("Allowed once · {names}")
                },
                GOLD,
                usize::MAX,
            );
        }
    }
}

fn change_count(n: usize) -> String {
    if n == 1 {
        "1 change".into()
    } else {
        format!("{n} changes")
    }
}

// Show the eligible lights, independently of which kinds of edits are enabled.
// A focused fixture must not look like a selection restriction in Entire scene.
fn scope_readout(s: &Studio) -> (String, String) {
    let scope = Scope::from_studio(s);
    if scope.selected_only && scope.object.is_some() {
        return ("Selected object".into(), "Object".into());
    }
    let total = s
        .doc
        .project
        .fixtures
        .iter()
        .filter(|f| !f.pixel_positions.is_empty())
        .count();
    let helpers = s
        .doc
        .project
        .fixtures
        .iter()
        .filter(|f| {
            f.pixel_positions.is_empty() && (!scope.selected_only || scope.fixtures.contains(&f.id))
        })
        .count();
    if scope.selected_only && helpers > 0 {
        let lights = scope.targets(&s.doc).len();
        let label = if lights == 0 && helpers == 1 {
            "Virtual".to_owned()
        } else {
            format!("{} picked", lights + helpers)
        };
        return (
            format!("Selected · {lights} lights · {helpers} virtual"),
            label,
        );
    }
    let unit = if total == 1 { "light" } else { "lights" };
    let short = if scope.selected_only {
        format!("{} of {total}", scope.targets(&s.doc).len())
    } else {
        format!("All {total}")
    };
    if helpers > 0 {
        return (
            format!("All {total} {unit} · {helpers} virtual"),
            "All".into(),
        );
    }
    (format!("{short} {unit}"), short)
}

fn permission_label(label: &str, on: bool, detail: &str) -> String {
    format!("{label} · {} · {detail}", if on { "On" } else { "Off" })
}

type Toggle = (&'static str, &'static str, &'static str, bool, &'static str);
fn toggles(st: &Stagehand) -> [Toggle; 4] {
    [
        (
            "lighting",
            "sun",
            "Lighting",
            st.lighting,
            "Color and animation",
        ),
        (
            "emitters",
            "axis-3d",
            "Emitters",
            st.emitters,
            "Emitters and other virtual stacks",
        ),
        (
            "lights",
            "lamp-ceiling",
            "Lights",
            st.lights,
            "Fixture setup and placement",
        ),
        ("scene", "box", "Scene", st.scene, "Objects and parenting"),
    ]
}

struct Dock {
    mobile: bool,
    top: f32,
    review_height: f32,
    editor: Option<Box2>,
    access: bool,
    toolbar: usize,
}
impl Dock {
    fn layout(st: &Stagehand, r: Box2, mobile: bool) -> Self {
        let access = st.draft.as_ref().is_some_and(|d| d.awaiting);
        if mobile {
            let review_height = if st.pending.is_some() || st.draft.is_some() {
                49.
            } else {
                0.
            };
            let show_editor = st.pending.is_none() && !access;
            // Peek fits the composer and scope, or review and composer. Reserve
            // a complete row for each so shrinking the keyboard never overlaps.
            let toolbar =
                usize::from(r.h >= 56. + review_height + if show_editor { 49. } else { 0. });
            let remaining = r.h - 7. - 49. * toolbar as f32 - review_height;
            let height = if show_editor {
                let lines =
                    crate::text_edit::Editor::wrapped_lines(&st.prompt, (r.w - 84.).max(24.), 16.);
                let max = if remaining < 108. {
                    44.
                } else {
                    (remaining - 64.).clamp(44., 140.)
                };
                (20. + 24. * lines as f32).min(max)
            } else {
                0.
            };
            let top = (r.end().y
                - 7.
                - 49. * toolbar as f32
                - if show_editor { height + 5. } else { 0. })
            .max(r.y + review_height);
            return Self {
                mobile,
                top,
                review_height,
                editor: show_editor.then(|| rect(r.x + 7., top + 5., r.w - 14., height)),
                access,
                toolbar,
            };
        }
        let editor_height = if st.pending.is_some() || access {
            None
        } else {
            let lines = crate::ui_core::interaction::wrap(&st.prompt, (r.w - 94.).max(24.), |s| {
                panel_kit::width(s, 13.)
            })
            .len();
            let h = (20. + 20. * lines.max(1) as f32).min((r.h * 0.24).clamp(40., 140.));
            Some(h)
        };
        let review_height = if st.pending.is_some() || st.draft.is_some() {
            36.
        } else {
            0.
        };
        let editor_space = editor_height.map_or(0., |h| h + 5.);
        let space = r.h - 7. - editor_space;
        let toolbar = if space >= 320. && r.w >= 240. {
            3
        } else if space - review_height >= 80. {
            1
        } else {
            0
        };
        // Anchor the last control row to the bottom. A multiline message
        // expands up into the conversation, keeping the controls in place.
        let top = r.y + space - 36. * toolbar as f32;
        Self {
            mobile,
            top,
            review_height,
            editor: editor_height.map(|h| rect(r.x + 7., top + 5., r.w - 14., h)),
            access,
            toolbar,
        }
    }
    fn feed(&self, r: Box2) -> Box2 {
        r.part(0., 0., r.w, (self.top - self.review_height - r.y).max(0.))
    }
    fn mode_switch(&self, c: &mut Canvas, r: Box2, ai: bool) {
        c.fill(r, 6., 0x172132);
        let w = r.w * 0.5;
        for (i, (key, icon, short, name, active)) in [
            ("stagehand:local", "workflow", "Local", "Local recipes", !ai),
            ("stagehand:ai", "spark", "AI", "AI assistant", ai),
        ]
        .into_iter()
        .enumerate()
        {
            let b = r.part(i as f32 * w, 0., w, r.h);
            let hot = b.has(c.at) && c.clips.last().is_none_or(|clip| clip.has(c.at));
            if active || hot {
                c.fill(
                    b.part(1., 1., b.w - 2., b.h - 2.),
                    5.,
                    if active {
                        panel_kit::blend(BASE, LILAC, 22)
                    } else {
                        HOVER
                    },
                );
            }
            let tone = if active {
                LILAC
            } else if hot {
                WHITE
            } else {
                DIM
            };
            let label = if w >= 114. { name } else { short };
            let width = panel_kit::width(label, 12.5);
            let show_label = w >= width + 9.;
            let show_icon = !show_label || w >= width + 28.;
            let total = if show_label {
                width + if show_icon { 20. } else { 0. }
            } else {
                15.
            };
            let mut x = (w - total) * 0.5;
            if show_icon {
                c.icon(b.at() + p(x, (b.h - 15.) * 0.5), icon, 15., tone);
                x += 20.;
            }
            if show_label {
                c.text(b.at() + p(x, (b.h - 15.) * 0.5), label, 12.5, tone);
            }
            c.hit(b, key, name);
            if hot {
                c.port_hint = Some(name.into());
            }
        }
    }
    fn paint(&self, s: &Studio, c: &mut Canvas, r: Box2, review: Box2, away_from_end: bool) {
        let st = &s.stagehand;
        let controls_y = self.editor.map_or(self.top, |editor| editor.end().y) + 5.;
        let mut line = rect(
            r.x + 7.,
            controls_y,
            r.w - 14.,
            if self.mobile { 44. } else { 31. },
        );
        c.line(p(r.x, self.top), p(r.end().x, self.top), 1., EDGE);
        let attached = self.toolbar == 3 && self.editor.is_some();
        if let Some(editor) = self.editor {
            let frame = editor.part(0., 0., editor.w, editor.h + if attached { 36. } else { 0. });
            let hot = st.composing || editor.has(c.at);
            c.outline(frame, 9., BG, if hot { MINT } else { EDGE });
        }
        if self.toolbar > 0 {
            let compact = self.toolbar == 1;
            let mode_width = if self.mobile {
                ((line.w - 10.) * 0.45).round().max(88.).min(line.w * 0.5)
            } else if compact {
                ((line.w - 51.) * 0.46).round()
            } else {
                line.w
            };
            let pad = if attached { 5. } else { 0. };
            let mode = line.part(pad, 0., mode_width - 2. * pad, line.h);
            self.mode_switch(c, mode, st.ai);
            let (target, short) = scope_readout(s);
            let pair = if self.mobile {
                line.part(mode_width + 10., 0., line.w - mode_width - 10., line.h)
            } else if compact {
                c.action(
                    line.part(line.w - 36., 0., 36., 31.),
                    "stagehand:controls",
                    "sliders-horizontal",
                    "Controls",
                    WHITE,
                );
                line.part(mode_width + 10., 0., line.w - mode_width - 51., line.h)
            } else {
                line.y += 36.;
                let start = if line.w >= 345. {
                    124.
                } else if line.w >= 293. {
                    95.
                } else {
                    24.
                };
                if start > 24. {
                    c.section(
                        line.part(0., 0., start - 4., line.h),
                        "",
                        if start >= 124. {
                            "Allow changes"
                        } else {
                            "Allow"
                        },
                        "",
                    );
                } else {
                    c.icon(line.at() + p(0., 8.), "sliders-horizontal", 15., MINT);
                }
                for (i, (key, icon, label)) in [
                    ("undo", "undo-2", "Studio undo"),
                    ("redo", "redo-2", "Studio redo"),
                ]
                .into_iter()
                .enumerate()
                {
                    let b = line.part(line.w - 65. + i as f32 * 35., 0., 30., 31.);
                    c.action(b, format!("stagehand:{key}"), icon, label, DIM);
                }
                line.part(start, 0., line.w - 75. - start, line.h)
            };
            for (i, (key, icon, label, on, hint)) in [
                ("all", "layers", "All", !st.selected_only, "Entire scene"),
                (
                    "selected",
                    "locate",
                    "Selected",
                    st.selected_only,
                    "Selected only",
                ),
            ]
            .into_iter()
            .enumerate()
            {
                let b = cell(pair, i, 2);
                let show_count = on && panel_kit::width(&short, 12.5) + 10. <= b.w;
                c.named_action(
                    b,
                    format!("stagehand:{key}"),
                    icon,
                    if show_count { &short } else { label },
                    hint,
                    if on { MINT } else { DIM },
                );
                if on {
                    c.fill(b.part(8., b.h - 3., b.w - 16., 2.), 1., MINT);
                }
                if b.has(c.at) {
                    c.port_hint = Some(if on {
                        format!("{hint} · {target}")
                    } else {
                        format!("{hint} · Keeps current permissions")
                    });
                }
            }
            if !compact {
                line.y += 36.;
                for (i, (key, icon, label, on, detail)) in toggles(st).into_iter().enumerate() {
                    let b = cell(line, i, 4);
                    c.named_action(
                        b,
                        format!("stagehand:{key}"),
                        icon,
                        label,
                        &permission_label(label, on, detail),
                        if on { MINT } else { DIM },
                    );
                    if on {
                        c.fill(b.part(8., b.h - 3., b.w - 16., 2.), 1., MINT);
                    }
                }
            }
        }
        let line = review;
        if let Some(draft) = st.draft.as_ref().filter(|_| st.pending.is_none()) {
            if self.access {
                c.action(cell(line, 0, 2), "stagehand:cancel", "x", "Cancel", DIM);
                c.action(
                    cell(line, 1, 2),
                    "stagehand:once",
                    "check",
                    "Allow once",
                    GOLD,
                );
            } else {
                let (key, label, icon) = if draft.visible {
                    ("original", "Original", "eye-off")
                } else {
                    ("preview", "Preview", "eye")
                };
                c.action(
                    cell(line, 0, 3),
                    format!("stagehand:{key}"),
                    icon,
                    label,
                    WHITE,
                );
                c.action(cell(line, 1, 3), "stagehand:cancel", "x", "Discard", ROSE);
                c.action(cell(line, 2, 3), "stagehand:apply", "check", "Apply", MINT);
            }
        } else if st.pending.is_some() {
            crew::draw(
                c,
                line.at() + p(0., 8.),
                17.,
                s.time,
                crew::State::Working,
                s.reduced,
            );
            c.label(
                line.part(21., 0., line.w - 104., line.h),
                if st.repair_hints.is_empty() {
                    "Planning…"
                } else {
                    "Adjusting proposal…"
                },
                13.,
                WHITE,
            );
            c.action(
                line.part(line.w - 80., 0., 80., line.h),
                "stagehand:cancel",
                "x",
                "Cancel",
                DIM,
            );
        }
        // Register the composer last so Shift+Tab still reaches review
        // actions immediately and Tab still reaches Send.
        if let Some(editor) = self.editor {
            st.composer(c, editor, away_from_end, self.mobile);
        }
    }
}

impl Rows {
    fn capture(&mut self, c: &mut Canvas, v: &capture::Capture) {
        let sample = &v.samples[v.index];
        let heading = self.button(28.);
        let source = if v.draft { "Draft" } else { "Original" };
        c.label(
            heading.part(0., 0., heading.w - 34., 26.),
            &format!("{source} · {} · Layer {}", v.fixture, v.layer + 1),
            12.,
            MINT,
        );
        c.action(
            heading.part(heading.w - heading.h, 0., heading.h, heading.h),
            "stagehand:sample:close",
            "x",
            "Close samples",
            DIM,
        );
        self.note(
            c,
            &format!(
                "Offline · {:.3} s / {:.3} s · pixel 1",
                sample.seconds,
                v.samples.last().unwrap().seconds
            ),
            WHITE,
            2,
        );
        let line = self.button(30.);
        let w = line.w / v.samples.len() as f32;
        for (i, s) in v.samples.iter().enumerate() {
            let r = line.part(w * i as f32, 0., w, line.h);
            let color = if i == v.index {
                MINT
            } else if r.has(c.at) {
                HOVER
            } else {
                EDGE
            };
            c.fill(
                r.part(0., (line.h - 24.) * 0.5, (w - 1.).max(1.), 24.),
                2.,
                color,
            );
            c.hit(
                r,
                format!("stagehand:sample:{i}"),
                format!("Frame {} · {:.3} s", i + 1, s.seconds),
            );
        }
        for (label, level) in [("Layer", &sample.layer), ("Combined", &sample.output)] {
            let r = self.row(24.);
            let text = if let Some(rgb) = level.rgb {
                let [red, green, blue] = rgb.map(|x| (x.clamp(0., 1.) * 255.).round() as u32);
                let color = red << 16 | green << 8 | blue;
                c.fill(r.part(0., 2., 18., 18.), 4., color);
                format!("#{color:06X}")
            } else {
                "No RGB".into()
            };
            let value = level
                .value
                .map_or_else(|| "—".to_string(), |n| format!("{n:.3}"));
            c.label(
                r.part(24., 0., r.w - 24., 22.),
                &format!("{label} · {text} · Value {value}"),
                12.,
                WHITE,
            );
        }
        self.frames(c, v);
        if let Some(series) = &v.traces {
            if series.is_empty() {
                self.note(c, "No numeric trace for this block.", DIM, 2);
            }
            for row in series {
                let current =
                    row.values[v.index].map_or_else(|| "—".to_string(), |x| format!("{x:.3}"));
                let r = self.row(38.);
                c.label(
                    r.part(0., 0., r.w, 18.),
                    &format!("{} · {current}", row.label),
                    12.,
                    WHITE,
                );
                let low = row
                    .values
                    .iter()
                    .flatten()
                    .copied()
                    .fold(f64::INFINITY, f64::min);
                let high = row
                    .values
                    .iter()
                    .flatten()
                    .copied()
                    .fold(f64::NEG_INFINITY, f64::max);
                c.fill(r.part(0., 19., r.w, 16.), 3., BASE);
                for (i, x) in row.values.iter().enumerate() {
                    if let Some(x) = x {
                        let amount = if high > low {
                            ((x - low) / (high - low)) as f32
                        } else {
                            0.5
                        };
                        c.fill(
                            r.part(i as f32 * w, 31. - amount * 11., (w - 1.).max(1.), 3.),
                            1.,
                            if i == v.index { WHITE } else { MINT },
                        );
                    }
                }
            }
            self.note(c,"Each trace uses its own range. Gaps mean no sample. Probe values exclude receiver filtering.",DIM,3);
        }
    }
}
impl Rows {
    fn comparison(&mut self, c: &mut Canvas, v: &compare::Card) {
        use compare::View::*;
        let head = self.button(28.);
        c.label(
            head.part(0., 0., head.w - 32., 26.),
            &format!("Scene comparison · {:.3} s", v.seconds),
            12.,
            MINT,
        );
        c.action(
            head.part(head.w - head.h, 0., head.h, head.h),
            "stagehand:compare:close",
            "x",
            "Close comparison",
            DIM,
        );
        let buttons = self.button(30.);
        for (i, (key, label, mode)) in [
            ("camera", "Camera", Camera),
            ("top", "Top", Top),
            ("front", "Front", Front),
            ("side", "Side", Side),
        ]
        .iter()
        .enumerate()
        {
            c.btn(
                cell(buttons, i, 4),
                format!("stagehand:compare:{key}"),
                label,
                *mode == v.view,
            );
        }
        let scene = self.row(if self.r.w < 520. { 340. } else { 240. });
        v.scene.draw(c, scene, v.view, v.overlays);
        let o = v.overlays;
        for group in [
            ("bounds", "Bounds", o.bounds),
            ("axes", "Axes", o.axes),
            ("beams", "Beams", o.beams),
            ("emitters", "Emitters", o.emitters),
        ]
        .chunks(if self.r.w < 340. { 2 } else { 4 })
        {
            let line = self.button(28.);
            for (i, (key, label, on)) in group.iter().enumerate() {
                c.btn(
                    cell(line, i, group.len()),
                    format!("stagehand:compare:{key}"),
                    label,
                    *on,
                );
            }
        }
        self.note(c,"Schematic · Beam lengths are illustrative. Brightness and mesh surfaces are not simulated.",DIM,3);
    }
}

impl Rows {
    fn inline_choices(
        &mut self,
        c: &mut Canvas,
        d: &schema_rs::parameters::Descriptor,
        serial: u64,
        pinned: bool,
        can_edit: bool,
    ) {
        use crate::instruments::typed;
        let current = typed::current(d);
        let key = |text: &str| format!("stagehand:typed:{}", json!([d.reference, text, serial]));
        if !typed::numeric(d) {
            self.note(
                c,
                &format!("{} · {}", d.label, typed::display(d, &current)),
                WHITE,
                2,
            );
            if can_edit {
                self.typed_options(c, d, &current, key)
            }
        }
        let mut line = self.button(26.);
        line.w = line.w.min(500.);
        let pin = if pinned { "Unpin" } else { "Pin to chat" };
        c.btn(
            cell(line, 0, 2),
            format!("stagehand:pin:{}", json!([d.reference, serial])),
            pin,
            pinned,
        );
        if can_edit {
            c.btn(
                cell(line, 1, 2),
                format!("stagehand:fill:{}", json!([d.reference, serial])),
                "Enter value",
                false,
            );
        }
    }

    fn typed_options(
        &mut self,
        c: &mut Canvas,
        d: &schema_rs::parameters::Descriptor,
        current: &Value,
        key: impl Fn(&str) -> String,
    ) {
        use crate::instruments::typed;
        match d.kind.as_str() {
            "bool" => {
                let on = current.as_bool().unwrap_or_default();
                let mut line = self.button(38.);
                line.w = line.w.min(500.);
                let name = if current.is_null() {
                    "Mixed"
                } else if on {
                    "On"
                } else {
                    "Off"
                };
                c.fill(line, 6., BASE);
                c.caption(
                    line.part(12., 0., line.w - 68., line.h),
                    name,
                    13.,
                    if on { MINT } else { WHITE },
                );
                let rail = line.part(line.w - 50., (line.h - 20.) / 2., 40., 20.);
                c.fill(rail, 10., if on { MINT } else { EDGE });
                c.dot(
                    rail.at()
                        + p(
                            if current.is_null() {
                                20.
                            } else if on {
                                30.
                            } else {
                                10.
                            },
                            10.,
                        ),
                    7.,
                    if on { BG } else { WHITE },
                );
                c.hit(
                    line,
                    key(if on { "Off" } else { "On" }),
                    format!("{} · {name}", d.label),
                );
            }
            "enum" => {
                let cols = if self.r.w >= 320. { 3 } else { 2 };
                for group in d.options.chunks(cols) {
                    let mut line = self.button(30.);
                    line.w = line.w.min(500.);
                    for (i, name) in group.iter().enumerate() {
                        c.btn(
                            cell(line, i, group.len()),
                            key(name),
                            name,
                            typed::display(d, current) == *name,
                        );
                    }
                }
            }
            "color" => {
                let mut select = self.button(30.);
                select.w = select.w.min(500.);
                let label = if current.is_null() {
                    "Mixed".into()
                } else {
                    typed::display(d, current)
                };
                c.btn(
                    select,
                    key("@picker"),
                    &format!("Choose color · {label}"),
                    false,
                );
                let colors = [
                    0xffffffu32,
                    0xffbc6e,
                    0xff5454,
                    0xf35cb6,
                    0x9464ff,
                    0x398bff,
                    0x72dec2,
                    0x43d163,
                ];
                let cols = if self.mobile {
                    ((self.r.w + 5.) / 49.).floor().clamp(1., 4.) as usize
                } else {
                    8
                };
                for group in colors.chunks(cols) {
                    let mut line = self.button(34.);
                    line.w = line.w.min(500.);
                    for (i, rgb) in group.iter().enumerate() {
                        let r = cell(line, i, group.len());
                        let text = format!("#{rgb:06X}");
                        c.outline(r, 6., *rgb, if r.has(c.at) { WHITE } else { EDGE });
                        c.hit(r, key(&text), format!("{} · {text}", d.label));
                    }
                }
            }
            _ => {}
        }
    }
}

impl Rows {
    fn frames(&mut self, c: &mut Canvas, v: &capture::Capture) {
        use compare::View::*;
        let Some(image) = &v.image else {
            c.action(
                self.button(30.),
                "stagehand:render:camera",
                "eye",
                "Render fixture and layer",
                MINT,
            );
            return;
        };
        let r = self.button(28.);
        for (i, (key, title, view)) in [
            ("camera", "Camera", Camera),
            ("top", "Top", Top),
            ("front", "Front", Front),
            ("side", "Side", Side),
        ]
        .iter()
        .enumerate()
        {
            c.btn(
                cell(r, i, 4),
                format!("stagehand:render:{key}"),
                title,
                *view == v.view,
            );
        }
        let mut area = self.row((self.r.w * 0.32 + 38.).clamp(116., 244.));
        area.w = area.w.min(710.);
        image.draw(c, area);
        let values = |v: Option<f64>| v.map(|n| format!("{n:.3}")).unwrap_or_else(|| "—".into());
        self.note(
            c,
            &format!(
                "Peak RGB · Fixture {} · Layer {}",
                values(image.intensity),
                values(image.layer_intensity)
            ),
            WHITE,
            2,
        );
        if let Some([x, y, z]) = image.direction {
            self.note(
                c,
                &format!("Beam direction · {x:.2}, {y:.2}, {z:.2}"),
                MINT,
                2,
            );
        }
        let row = self.button(27.);
        for (i, w) in [96, 224, 320].iter().enumerate() {
            c.btn(
                cell(row, i, 4),
                format!("stagehand:render:{w}"),
                &format!("{w} px"),
                *w == v.width,
            );
        }
        c.btn(cell(row, 3, 4), "stagehand:render:off", "Hide", false);
        self.note(c,"Offline render · Static geometry and approximate beams. No shadows or device calibration.",DIM,3);
    }
}
