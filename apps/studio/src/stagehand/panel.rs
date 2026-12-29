use super::*;
pub(super) const EXAMPLES: [(&str, &str); 6] = [
    ("Amber pulse", "Make all lights pulse amber"),
    ("Blue wash", "Wash the lights in blue"),
    ("Growing sphere", "Create an expanding cyan sphere"),
    ("Slower", "Make it slower"),
    ("Add spotlight", "Add a spotlight"),
    ("Add column", "Place a column"),
];
struct Rows {
    r: Box2,
    y: f32,
}
impl Rows {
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
    pub(crate) fn stagehand_panel(&self, c: &mut Canvas, r: Box2, offset: f32) -> f32 {
        let st = &self.stagehand;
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
            c.action(
                line.part(line.w - 72., 0., 72., line.h),
                "open:Share",
                "",
                "Share",
                WHITE,
            );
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
        let count = if r.w >= 335. { 4 } else { 2 };
        for row in scopes.chunks(count) {
            let line = rows.row(27.);
            for (i, (key, label, on)) in row.iter().enumerate() {
                choice(c, cell(line, i, count), key, label, *on)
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
        rows.y += 4.;
        let line = rows.row(39.);
        let caption = if !st.prompt.is_empty() {
            st.prompt.as_str()
        } else if st.draft.is_some() {
            "Refine this draft…"
        } else {
            "Describe an edit…"
        };
        c.outline(line, 7., 0x0c1420, 0x3c766f);
        c.caption(line.inset(9.), caption, 13., WHITE);
        c.hit(line, "stagehand:prompt", "Message Stagehand");
        if !st.error.is_empty() {
            rows.note(c, &st.error, DANGER, 6)
        }
        if st.pending.is_some() {
            rows.note(c, "Planning your request…", MINT, 1);
            c.action(rows.row(30.), "stagehand:cancel", "", "Cancel", DIM)
        } else if let Some(draft) = &st.draft {
            let row = rows.row(22.);
            c.section(
                row,
                "",
                if draft.visible { "Preview" } else { "Original" },
                &format!("{} affected", draft.impact.len()),
            );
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
            if draft.impact.len() > 3 {
                let label = if draft.expanded {
                    "Show fewer"
                } else {
                    "Review all changes"
                };
                c.action(rows.row(25.), "stagehand:details", "", label, WHITE);
            }
            for change in draft
                .impact
                .iter()
                .take(if draft.expanded { usize::MAX } else { 3 })
            {
                let tone = if change.starts_with("Delete ") {
                    DANGER
                } else {
                    DIM
                };
                let line = rows.row(15.);
                if line.y + line.h >= r.y && line.y < r.y + r.h {
                    c.caption(line, change, 12., tone);
                }
            }
        }
        if let Some(last) = st.transcript.last() {
            rows.note(c, &last.prompt, WHITE, 3);
            rows.note(c, &last.reply, MINT, 10);
        }
        if st.pending.is_none() && !st.ai {
            c.section(rows.row(18.), "", "Try a recipe", "");
            for pair in EXAMPLES.chunks(2).enumerate() {
                let line = rows.row(29.);
                for (i, (label, _)) in pair.1.iter().enumerate() {
                    c.action(
                        cell(line, i, 2),
                        format!("stagehand:example:{}", pair.0 * 2 + i),
                        "",
                        label,
                        if i == 0 { LILAC } else { WHITE },
                    )
                }
            }
            if st.transcript.is_empty() {
                rows.note(c,"Recipes preview locally. Apply saves your edits and conversation to this project.",DIM,4)
            }
        }
        let line = rows.row(28.);
        c.action(cell(line, 0, 2), "stagehand:undo", "", "Studio undo", WHITE);
        c.action(cell(line, 1, 2), "stagehand:redo", "", "Studio redo", WHITE);
        if st.transcript.len() > 1 {
            c.section(rows.row(20.), "", "Earlier messages", "");
            for turn in st.transcript.iter().rev().skip(1) {
                rows.note(c, &format!("{} · {}", turn.status, turn.prompt), LILAC, 3);
                rows.note(c, &turn.reply, DIM, 6);
            }
        }
        rows.y + offset + 20.
    }
}
