use super::*;
use crate::text_edit::Editor;

impl Stagehand {
    pub(crate) fn set_prompt(&mut self, text: String) {
        self.editor = Editor::new(&text, false);
        self.prompt = text;
    }
    pub(super) fn composer(&self, c: &mut Canvas, r: Box2) {
        let hot = self.composing || r.has(c.at);
        if hot {
            c.line(r.at(), r.at() + p(r.w, 0.), 2., MINT);
        }
        let compact = r.h < 60.;
        let input = if compact {
            r.part(6., 6., (r.w - 68.).max(1.), r.h - 12.)
        } else {
            r.part(8., 6., r.w - 16., r.h - 46.)
        };
        let placeholder = if self.draft.is_some() {
            "Refine the preview…"
        } else if self.ai {
            "Ask Stagehand…"
        } else {
            "Describe a lighting edit…"
        };
        if self.composing {
            self.editor
                .draw_wrapped(c, input, &self.prompt, 13., placeholder);
        } else if self.prompt.is_empty() {
            Editor::preview(c, input.part(0., 0., input.w, 20.), "", 13., placeholder)
        } else {
            let wrapped = crate::ui_core::interaction::wrap(&self.prompt, input.w - 4., |s| {
                panel_kit::width(s, 13.)
            });
            for (i, line) in wrapped.iter().take((input.h / 20.) as usize).enumerate() {
                c.caption(
                    input.part(2., i as f32 * 20., input.w - 2., 20.),
                    line,
                    13.,
                    WHITE,
                );
            }
        }
        if compact {
            c.hit(
                r.part(0., 0., r.w - 58., r.h),
                "stagehand:prompt",
                "Message Stagehand",
            );
            let send = r.part(r.w - 56., 3., 53., r.h - 6.);
            if self.prompt.trim().is_empty() {
                c.label(send, "Send", 12., MUTED);
            } else {
                c.action(send, "stagehand:send", "", "Send", MINT);
            }
            return;
        }
        c.hit(
            r.part(0., 0., r.w, r.h - 37.),
            "stagehand:prompt",
            "Message Stagehand",
        );
        let line = r.part(8., r.h - 35., r.w - 16., 28.);
        let w = 68f32.min(line.w * 0.42);
        let count = self.prompt.chars().count();
        let hint = if count >= 1700 {
            format!("{count} / 2000")
        } else if line.w > 292. {
            "Shift + Enter · New line".into()
        } else {
            "Enter to send".into()
        };
        let start = if line.w > 155. { 69. } else { 2. };
        c.caption(
            line.part(start, 0., (line.w - w - start - 6.).max(0.), line.h),
            &hint,
            11.,
            if count >= 2000 { GOLD } else { DIM },
        );
        let send = line.part(line.w - w, 0., w, line.h);
        if self.prompt.trim().is_empty() {
            c.fill(send, 6., 0x16232f);
            c.label(send, "Send", 12., MUTED);
        } else {
            c.action(send, "stagehand:send", "", "Send", MINT);
        }
    }
}

impl Studio {
    // Comparing a draft replaces the button under the keyboard cursor.
    // Follow the same control within this pane, never default to Apply.
    pub(crate) fn stagehand_review_focus(&mut self, c: &Canvas) {
        let fallback = match self.focus.as_str() {
            "stagehand:original" => "stagehand:preview",
            "stagehand:preview" => "stagehand:original",
            "stagehand:once" => "stagehand:original",
            "stagehand:cancel" | "stagehand:apply" | "stagehand:send" => "stagehand:prompt",
            "stagehand:prompt"
                if self.stagehand.pending.is_some()
                    || self.stagehand.draft.as_ref().is_some_and(|d| d.awaiting) =>
            {
                "stagehand:cancel"
            }
            _ => return,
        };
        let has = |key: &str| {
            c.hits
                .iter()
                .any(|h| h.pane == self.nav.focus && h.key == key)
        };
        if !has(&self.focus) {
            for key in [fallback, "stagehand:prompt", "stagehand:cancel"] {
                if has(key) {
                    self.focus = key.into();
                    break;
                }
            }
        }
    }
    pub(super) fn stagehand_focus(&mut self) {
        self.browser.editing = false;
        self.stagehand.composing = true;
        self.focus = "stagehand:prompt".into();
    }
    pub(super) fn stagehand_reveal(&mut self) {
        for (id, title) in &self.layout.items {
            if title == crate::extensions::STAGEHAND {
                self.scroll.insert(*id, 0.);
                self.motions.remove(id);
            }
        }
    }
    pub(crate) fn stagehand_key(&mut self, k: &str, ctrl: bool, shift: bool) {
        match k {
            "escape" => {
                self.stagehand.composing = false;
                self.focus.clear();
            }
            "tab" => {
                self.stagehand.composing = false;
                self.tab_control(shift);
            }
            "enter" if !shift => {
                if !self.stagehand.prompt.trim().is_empty() {
                    self.action("stagehand:send");
                }
            }
            "arrowup" | "arrowdown" if !ctrl && self.canvas.text_area.is_some() => {
                let st = &mut self.stagehand;
                if let Some(area) = &self.canvas.text_area {
                    st.editor.wrapped_vertical(&st.prompt, area, k, shift)
                }
            }
            _ => {
                let st = &mut self.stagehand;
                if st.editor.key(&mut st.prompt, k, ctrl, shift, 2000, true) {
                    st.error.clear();
                }
            }
        }
    }
}
