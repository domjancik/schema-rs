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
        c.right(label, "You", 11., DIM);
        if can_reuse {
            c.action(
                label.part(0., 0., 66., label.h),
                format!("stagehand:reuse:{index}"),
                "rotate-ccw",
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
        let dock = Dock::layout(&self.stagehand, r);
        r.part(0., 0., r.w, (dock.top - r.y).max(0.))
    }

    pub(crate) fn stagehand_controls_menu(&mut self) {
        let st = &self.stagehand;
        let mut rows = Vec::new();
        for (key, _, label, on) in toggles(st) {
            rows.push((
                format!("stagehand:{key}"),
                format!("{}  {label}", if on { "✓" } else { "○" }),
            ));
        }
        for (key, label) in [("undo", "Studio undo"), ("redo", "Studio redo")] {
            rows.push((format!("stagehand:{key}"), label.into()));
        }
        self.menu(rows);
    }

    pub(crate) fn stagehand_panel(&self, c: &mut Canvas, r: Box2, offset: f32) -> f32 {
        if r.w < 100. || r.h < 96. {
            return 0.;
        }
        let st = &self.stagehand;
        let dock = Dock::layout(st, r);
        let body = self.stagehand_feed(r);
        let inset = if r.w >= 260. { 12. } else { 7. };
        let mut rows = Rows {
            r: body.part(inset, 0., body.w - inset * 2., body.h),
            y: 10. - offset,
        };
        let travel = st.sent_at.filter(|_| !self.reduced).map_or(1., |start| {
            let t = ((self.time - start) / 0.24).clamp(0., 1.);
            1. - (1. - t).powi(3)
        });
        c.clip(body);
        let start = st.transcript.len().saturating_sub(st.history_count + 1);
        if start > 0 {
            c.action(
                rows.row(30.),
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
        if let Some(draft) = &st.draft {
            rows.proposal(c, draft, body.h);
        } else if st.pending.is_none() {
            if st.transcript.is_empty() && body.h >= 198. {
                rows.y += 8.;
                let title = rows.row(30.);
                c.icon(title.at() + p(0., 3.), "spark", 22., MINT);
                c.heading(title.at() + p(30., 4.), "What should change?", 15., WHITE);
                rows.note(
                    c,
                    "Preview a change on Stage. Refine it here or apply it as one undoable edit.",
                    DIM,
                    usize::MAX,
                );
                rows.y += 8.;
            }
            if !st.ai {
                self.stagehand_examples_view(c, &mut rows, st.transcript.is_empty(), body.h)
            }
        }
        if st.ai {
            let allowed = provider::available();
            let line = rows.row(29.);
            let invite = cfg!(target_arch = "wasm32") && self.extension_enabled("schema.sharing");
            if invite {
                c.action(
                    line.part(line.w - 78., 0., 78., 29.),
                    "cloud:invite",
                    "plus",
                    "Invite",
                    WHITE,
                )
            }
            c.label(
                line.part(0., 0., line.w - if invite { 84. } else { 0. }, 29.),
                if allowed {
                    "Invite loaded"
                } else {
                    "Invite required"
                },
                12.,
                if allowed { MINT } else { GOLD },
            );
            rows.note(
                c,
                if allowed {
                    "AI receives scene and stack details and recent messages with your request."
                } else {
                    "Open an invite link or choose Local recipes."
                },
                DIM,
                usize::MAX,
            );
        }
        if !st.error.is_empty() {
            rows.note(c, &st.error, DANGER, usize::MAX)
        }
        let remaining = rows.y + 6. - body.h;
        if remaining > 36. && body.h >= 80. {
            let b = body.part(body.w - 94., body.h - 36., 82., 30.);
            c.action(b, "stagehand:latest", "chevron-down", "Latest", MINT);
        }
        c.pop();
        dock.paint(self, c, r);
        rows.y + 6. + r.h - body.h - 8.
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
        let columns = if !empty && rows.r.w >= 230. {
            6
        } else if height < 170. && rows.r.w >= 292. {
            3
        } else {
            2
        };
        if empty && height > 155. {
            c.section(rows.row(23.), "", "Try a recipe", "");
        }
        let mut line = rows.row(32.);
        for (index, (label, _)) in self.stagehand_examples().enumerate() {
            if index > 0 && index % columns == 0 {
                line = rows.row(32.);
            }
            let q = cell(line, index % columns, columns);
            c.action(
                q,
                format!("stagehand:example:{index}"),
                icons[index],
                label,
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
        let title = if draft.awaiting {
            "Needs approval"
        } else if draft.visible {
            "Previewing"
        } else {
            "Original shown"
        };
        let line = self.row(26.);
        c.section(
            line,
            "eye",
            title,
            &format!("{} changes", draft.impact.len()),
        );
        for (icon, label) in &draft.tools {
            let row = self.row(21.);
            c.icon(row.at() + p(1., 3.), icon, 15., LILAC);
            c.caption(row.part(23., 0., row.w - 23., row.h), label, 13., WHITE);
        }
        let max = if available < 220. { 0 } else { 3 };
        if draft.impact.len() > max {
            let label = if draft.expanded {
                "Hide changes".to_string()
            } else {
                format!("Review {} changes", draft.impact.len())
            };
            c.action(self.row(29.), "stagehand:details", "layers", &label, tone);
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

type Toggle = (&'static str, &'static str, &'static str, bool);
fn toggles(st: &Stagehand) -> [Toggle; 4] {
    [
        ("lighting", "sun", "Lighting", st.lighting),
        ("emitters", "axis-3d", "Emitters", st.emitters),
        ("lights", "lamp-ceiling", "Lights", st.lights),
        ("scene", "box", "Scene", st.scene),
    ]
}

struct Dock {
    top: f32,
    editor: Option<Box2>,
    access: bool,
    toolbar: usize,
}
impl Dock {
    fn layout(st: &Stagehand, r: Box2) -> Self {
        let access = st.draft.as_ref().is_some_and(|d| d.awaiting);
        let editor = if st.pending.is_some() || access {
            None
        } else {
            let lines = crate::ui_core::interaction::wrap(&st.prompt, (r.w - 94.).max(24.), |s| {
                panel_kit::width(s, 13.)
            })
            .len();
            let h = (20. + 20. * lines as f32).min((r.h * 0.24).clamp(40., 140.));
            Some(r.part(7., r.h - h - 7., r.w - 14., h))
        };
        let review = st.pending.is_some() || st.draft.is_some();
        let bottom = editor.map_or(r.end().y - 6., |v| v.y - 5.) - if review { 37. } else { 0. };
        let space = bottom - r.y;
        let toolbar = if space >= 280. && r.w >= 240. {
            2
        } else if space >= 80. {
            1
        } else {
            0
        };
        Self {
            top: bottom - 36. * toolbar as f32 - 5.,
            editor,
            access,
            toolbar,
        }
    }
    fn paint(&self, s: &Studio, c: &mut Canvas, r: Box2) {
        let st = &s.stagehand;
        let mut line = rect(r.x + 7., self.top + 5., r.w - 14., 31.);
        c.line(p(r.x, self.top), p(r.end().x, self.top), 1., EDGE);
        if self.toolbar > 0 {
            let compact = self.toolbar == 1;
            let count = if compact { 5 } else { 4 };
            let scope = Scope::from_studio(s);
            let n = scope.targets(&s.doc).len();
            for (i, (key, icon, label, on)) in [
                ("local", "workflow", "Local", !st.ai),
                ("ai", "spark", "AI", st.ai),
                ("all", "layers", "All", !st.selected_only),
                ("selected", "locate", "Selected", st.selected_only),
            ]
            .into_iter()
            .enumerate()
            {
                let b = cell(line, i, count);
                c.action(
                    b,
                    format!("stagehand:{key}"),
                    icon,
                    label,
                    if on { MINT } else { DIM },
                );
                if b.has(c.at) {
                    c.port_hint = Some(match key {
                        "local" => "Local recipes".into(),
                        "ai" => "AI assistant".into(),
                        _ => format!("{label} · {n} targeted lights"),
                    });
                }
            }
            if compact {
                c.action(
                    cell(line, 4, count),
                    "stagehand:controls",
                    "sliders-horizontal",
                    "Controls",
                    WHITE,
                );
            } else {
                line.y += 36.;
                let width = (line.w - 71.).max(120.);
                for (i, (key, icon, label, on)) in toggles(st).into_iter().enumerate() {
                    let b = cell(line.part(0., 0., width, line.h), i, 4);
                    c.action(
                        b,
                        format!("stagehand:{key}"),
                        icon,
                        label,
                        if on { MINT } else { DIM },
                    );
                    if b.has(c.at) {
                        c.port_hint = Some(format!(
                            "Allow {label} changes · {}",
                            if on { "On" } else { "Off" }
                        ));
                    }
                }
                for (i, (key, icon, label)) in [
                    ("undo", "undo-2", "Studio undo"),
                    ("redo", "redo-2", "Studio redo"),
                ]
                .into_iter()
                .enumerate()
                {
                    c.action(
                        line.part(line.w - 65. + i as f32 * 35., 0., 30., 31.),
                        format!("stagehand:{key}"),
                        icon,
                        label,
                        DIM,
                    );
                }
            }
            line.y += 36.;
        }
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
            c.icon(line.at() + p(0., 8.), "spark", 15., MINT);
            c.label(
                line.part(21., 0., line.w - 104., line.h),
                "Planning…",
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
        if let Some(editor) = self.editor {
            st.composer(c, editor);
        }
    }
}
