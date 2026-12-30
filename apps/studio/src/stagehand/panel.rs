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
        let label = self.row(23.);
        c.section(label, "", "You", "");
        if can_reuse {
            c.action(
                label.part(label.w - 62., 0., 62., label.h),
                format!("stagehand:reuse:{index}"),
                "",
                "Reuse",
                DIM,
            );
        }
        self.bubble(c, &turn.prompt, travel);
        let line = self.row(19.);
        c.icon(line.at() + p(0., 2.), "spark", 15., MINT);
        c.bold(line.at() + p(20., 2.), "Stagehand", 12., MINT);
        c.right(
            line.part(95., 0., line.w - 95., line.h),
            &turn.status,
            11.,
            DIM,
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
                self.row(25.),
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
fn choice(c: &mut Canvas, r: Box2, key: &str, label: &str, on: bool) {
    c.btn(r, format!("stagehand:{key}"), label, on)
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
    pub(crate) fn stagehand_panel(&self, c: &mut Canvas, r: Box2, offset: f32) -> f32 {
        let st = &self.stagehand;
        let access = st.draft.as_ref().filter(|d| d.awaiting);
        if r.w < 80. || r.h < 100. {
            return 0.;
        }
        let compact = r.h < 180. && st.draft.is_some();
        let editor_h = if compact {
            36.
        } else {
            let lines = crate::ui_core::interaction::wrap(&st.prompt, (r.w - 40.).max(24.), |s| {
                panel_kit::width(s, 13.)
            })
            .len();
            let min = if r.h >= 480. {
                108.
            } else if r.h >= 270. {
                88.
            } else {
                68.
            };
            (48. + 20. * lines as f32).min(r.h * 0.4).max(min)
        };
        let draft_h = if st.pending.is_none() && st.draft.is_some() {
            if compact { 31. } else { 58. }
        } else {
            0.
        };
        let dock = if access.is_some() {
            70.
        } else if st.pending.is_some() {
            47.
        } else {
            editor_h + 17. + draft_h
        };
        let body = r.part(0., dock, r.w, (r.h - dock).max(1.));
        let travel = st.sent_at.filter(|_| !self.reduced).map_or(1., |start| {
            let t = ((self.time - start) / 0.24).clamp(0., 1.);
            1. - (1. - t).powi(3)
        });
        c.clip(body);
        let mut rows = Rows {
            r: body.inset(10.),
            y: -offset,
        };
        if !st.error.is_empty() {
            rows.note(c, &st.error, DANGER, usize::MAX)
        }
        if let Some(pending) = &st.pending {
            c.section(rows.row(20.), "", "You", "Sent");
            rows.bubble(c, &pending.prompt, travel);
        }
        if let Some(draft) = access {
            rows.note(
                c,
                &format!(
                    "Allow {} for this draft? Review the changes before previewing.",
                    draft.once.iter().copied().collect::<Vec<_>>().join(", ")
                ),
                GOLD,
                usize::MAX,
            );
        }
        if let Some(last) = st.transcript.last() {
            rows.message(
                c,
                st.transcript.len() - 1,
                last,
                st.pending.is_none() && access.is_none(),
                st.expanded_edit == Some(st.transcript.len() - 1),
                if st.pending.is_some() { 1. } else { travel },
            );
        }
        if let Some(draft) = &st.draft {
            if !draft.awaiting && !draft.once.is_empty() {
                rows.note(
                    c,
                    &format!(
                        "This draft only · {}",
                        draft.once.iter().copied().collect::<Vec<_>>().join(", ")
                    ),
                    GOLD,
                    3,
                );
            }
            c.section(rows.row(18.), "workflow", "Latest step", "");
            let columns = if rows.r.w >= 328. { 2 } else { 1 };
            for tools in draft.tools.chunks(columns) {
                let line = rows.row(21.);
                for (i, (icon, label)) in tools.iter().enumerate() {
                    let slot = cell(line, i, columns);
                    c.icon(slot.at() + p(0., 3.), icon, 15., LILAC);
                    c.caption(slot.part(21., 0., slot.w - 21., slot.h), label, 12., WHITE);
                }
            }
            if draft.impact.len() > 3 {
                let label = if draft.expanded {
                    "Show fewer".into()
                } else {
                    format!("Review all {} changes", draft.impact.len())
                };
                c.action(rows.row(25.), "stagehand:details", "layers", &label, WHITE);
            }
            for change in draft
                .impact
                .iter()
                .take(if draft.expanded { usize::MAX } else { 3 })
            {
                rows.change(c, change);
            }
        }
        if st.transcript.is_empty() && st.pending.is_none() {
            rows.note(
                c,
                "Send a request to preview it. Refine in chat or apply as one undoable edit.",
                DIM,
                3,
            );
        }
        let line = rows.row(29.);
        choice(c, cell(line, 0, 2), "local", "Local recipes", !st.ai);
        choice(c, cell(line, 1, 2), "ai", "AI assistant", st.ai);
        if st.ai {
            let available = provider::available();
            let line = rows.row(26.);
            c.caption(
                line.part(0., 0., (line.w - 77.).max(0.), line.h),
                if available {
                    "Invite loaded"
                } else {
                    "Invite required"
                },
                12.,
                if available { MINT } else { GOLD },
            );
            if cfg!(target_arch = "wasm32") && self.extension_enabled("schema.sharing") {
                c.action(
                    line.part(line.w - 72., 0., 72., line.h),
                    "cloud:invite",
                    "",
                    "Invite…",
                    WHITE,
                );
            }
            rows.note(
                c,
                if available {
                    "Sends scene and stack details plus recent messages with your request."
                } else {
                    "AI needs an invite. Open an invite link or choose Local recipes."
                },
                if available { DIM } else { GOLD },
                4,
            )
        }
        let line = rows.row(20.);
        let scope = Scope::from_studio(self);
        let n = scope.targets(&self.doc).len();
        let detail = match n {
            1 => "1 light".into(),
            _ => format!("{n} lights"),
        };
        c.section(line, "sliders-horizontal", "Allow changes", &detail);
        let scopes = [
            ("lighting", "Lighting", st.lighting),
            ("emitters", "Emitters", st.emitters),
            ("lights", "Lights", st.lights),
            ("scene", "Scene", st.scene),
        ];
        let count = if r.w >= 335. { scopes.len() } else { 2 };
        for row in scopes.chunks(count) {
            let line = rows.row(27.);
            for (i, (key, label, on)) in row.iter().enumerate() {
                choice(c, cell(line, i, row.len()), key, label, *on)
            }
        }
        let line = rows.row(28.);
        choice(
            c,
            cell(line, 0, 2),
            "all",
            "Entire scene",
            !st.selected_only,
        );
        choice(
            c,
            cell(line, 1, 2),
            "selected",
            "Selected",
            st.selected_only,
        );
        if st.selected_only {
            let names = if let Some(object) = scope.object {
                object
            } else {
                scope.fixtures.into_iter().collect::<Vec<_>>().join(", ")
            };
            rows.note(c, &names, MINT, 2);
        }
        rows.y += 5.;
        if st.pending.is_none() && !st.ai && access.is_none() {
            c.section(rows.row(18.), "", "Try a recipe", "");
            let mut line = rows.row(29.);
            for (index, (label, _)) in self.stagehand_examples().enumerate() {
                if index > 0 && index % 2 == 0 {
                    line = rows.row(29.);
                }
                c.action(
                    cell(line, index % 2, 2),
                    format!("stagehand:example:{index}"),
                    "",
                    label,
                    if index % 2 == 0 { LILAC } else { WHITE },
                )
            }
        }
        if st.transcript.len() > 1 {
            c.section(rows.row(20.), "", "Earlier messages", "Newest first");
            for (index, turn) in st
                .transcript
                .iter()
                .enumerate()
                .rev()
                .skip(1)
                .take(st.history_count)
            {
                rows.message(
                    c,
                    index,
                    turn,
                    st.pending.is_none() && access.is_none(),
                    st.expanded_edit == Some(index),
                    1.,
                );
            }
            if st.transcript.len() > st.history_count + 1 {
                c.action(
                    rows.row(28.),
                    "stagehand:earlier",
                    "",
                    "Show older messages",
                    DIM,
                );
            }
        }
        c.pop();
        let limit = rows.y + 20. + dock;
        // Draw controls in keyboard review order, independent of the scroll position.
        let show_editor = st.pending.is_none() && access.is_none();
        let editor = r.part(4., 5., r.w - 8., editor_h);
        rows.r = r.inset(10.);
        rows.y = if show_editor { editor_h } else { -5. };
        if show_editor && editor_h >= 60. && editor.w > 171. {
            for (i, (key, icon, label)) in [
                ("stagehand:undo", "undo-2", "Studio undo"),
                ("stagehand:redo", "redo-2", "Studio redo"),
            ]
            .iter()
            .enumerate()
            {
                c.action(
                    editor.part(8. + i as f32 * 33., editor.h - 35., 29., 28.),
                    *key,
                    icon,
                    label,
                    DIM,
                );
            }
        }
        if let Some(draft) = access {
            let names = draft.once.iter().copied().collect::<Vec<_>>().join(", ");
            let row = rows.row(25.);
            c.caption(row, &names, 12., GOLD);
            let line = rows.row(30.);
            c.action(cell(line, 0, 2), "stagehand:cancel", "", "Cancel", DIM);
            c.action(cell(line, 1, 2), "stagehand:once", "", "Allow once", GOLD);
        } else if st.pending.is_some() {
            let line = rows.row(30.);
            c.caption(
                line.part(0., 0., line.w - 77., line.h),
                "Planning…",
                13.,
                MINT,
            );
            let width = (line.w - 77.).max(1.);
            let travel = if self.reduced {
                0.
            } else {
                0.5 - 0.5 * (self.time * 4.).cos()
            };
            c.fill(line.part(0., 29., width, 2.), 1., EDGE);
            c.fill(
                line.part(width * 0.65 * travel, 29., width * 0.35, 2.),
                1.,
                MINT,
            );
            c.action(
                line.part(line.w - 72., 0., 72., line.h),
                "stagehand:cancel",
                "",
                "Cancel",
                DIM,
            )
        } else if let Some(draft) = &st.draft {
            if !compact {
                let row = rows.row(22.);
                c.section(
                    row,
                    "layers",
                    if draft.visible { "Preview" } else { "Original" },
                    &format!("{} affected", draft.impact.len()),
                );
            }
            let line = rows.row(30.);
            if draft.visible {
                c.action(
                    cell(line, 0, 3),
                    "stagehand:original",
                    "",
                    "Original",
                    WHITE,
                )
            } else {
                c.action(cell(line, 0, 3), "stagehand:preview", "", "Preview", WHITE)
            }
            c.action(cell(line, 1, 3), "stagehand:cancel", "", "Cancel", DIM);
            c.action(cell(line, 2, 3), "stagehand:apply", "", "Apply", MINT);
        }
        if show_editor {
            st.composer(c, editor);
        }
        c.line(body.at(), body.at() + p(r.w, 0.), 1., EDGE);
        limit
    }
}
