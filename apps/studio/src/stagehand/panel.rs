use super::*;
const EXAMPLES: [(&str, &str); 5] = [
    ("Amber pulse", "Make all lights pulse amber"),
    ("Blue wash", "Wash the lights in blue"),
    ("Growing sphere", "Create an expanding cyan sphere"),
    ("Slower", "Make it slower"),
    ("Add spotlight", "Add a spotlight"),
];
const BUILDER_EXAMPLES: [(&str, &str); 1] = [("Add column", "Place a column")];
struct Rows {
    r: Box2,
    y: f32,
}
impl Rows {
    fn message(
        &mut self,
        c: &mut Canvas,
        index: usize,
        turn: &Turn,
        can_reuse: bool,
        expanded: bool,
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
        let lines = crate::ui_core::interaction::wrap(&turn.prompt, self.r.w - 23., |s| {
            panel_kit::width(s, 13.)
        });
        let box_r = self.row(14. + lines.len() as f32 * 18.);
        c.fill(box_r, 7., 0x1a293b);
        for (i, line) in lines.iter().enumerate() {
            c.caption(
                box_r.part(10., 7. + i as f32 * 18., box_r.w - 20., 18.),
                line,
                13.,
                WHITE,
            )
        }
        let line = self.row(19.);
        c.bold(line.at() + p(0., 2.), "Stagehand", 12., MINT);
        c.right(
            line.part(84., 0., line.w - 84., line.h),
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
                "",
                &label,
                WHITE,
            );
            if expanded {
                let id = edit.transaction.chars().take(8).collect::<String>();
                self.note(c, &format!("History · {id}"), DIM, 1);
                for change in &edit.changes {
                    self.note(
                        c,
                        &change.label,
                        if change.label.starts_with("Delete ") {
                            DANGER
                        } else {
                            DIM
                        },
                        4,
                    );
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
        } else if r.h >= 480. {
            108.
        } else if r.h >= 270. {
            88.
        } else {
            68.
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
        let body = r.part(0., 0., r.w, (r.h - dock).max(1.));
        c.clip(body);
        let mut rows = Rows {
            r: r.inset(10.),
            y: -offset,
        };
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
        c.section(line, "", "Allow changes", "");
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
            let scope = Scope::from_studio(self);
            let names = if let Some(object) = scope.object {
                object
            } else {
                scope.fixtures.into_iter().collect::<Vec<_>>().join(", ")
            };
            rows.note(c, &names, MINT, 2);
        }
        rows.y += 5.;
        if !st.error.is_empty() {
            rows.note(c, &st.error, DANGER, usize::MAX)
        }
        if let Some(pending) = &st.pending {
            c.section(rows.row(20.), "", "You", "Sending");
            rows.note(c, &pending.prompt, WHITE, usize::MAX);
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
            if draft.impact.len() > 3 {
                let label = if draft.expanded {
                    "Show fewer".into()
                } else {
                    format!("Review all {} changes", draft.impact.len())
                };
                c.action(rows.row(25.), "stagehand:details", "", &label, WHITE);
            }
            for change in draft
                .impact
                .iter()
                .take(if draft.expanded { usize::MAX } else { 3 })
            {
                let change = &change.label;
                let tone = if change.starts_with("Delete ") {
                    DANGER
                } else {
                    DIM
                };
                let line = rows.row(15.);
                if line.y + line.h >= r.y && line.y < body.end().y {
                    c.caption(line, change, 12., tone);
                }
            }
        }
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
        if st.transcript.is_empty() && st.pending.is_none() {
            rows.note(c,"Preview a change, then refine it in chat. Apply saves the edit and conversation together.",DIM,5);
        }
        let line = rows.row(28.);
        c.action(cell(line, 0, 2), "stagehand:undo", "", "Studio undo", WHITE);
        c.action(cell(line, 1, 2), "stagehand:redo", "", "Studio redo", WHITE);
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
        rows.y = body.h - 4.;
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
                    "",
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
        if st.pending.is_none() && access.is_none() {
            st.composer(c, r.part(10., r.h - editor_h - 9., r.w - 20., editor_h));
        }
        limit
    }
}
