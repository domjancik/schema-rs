use super::*;
use crate::text_edit::Editor;

impl Stagehand {
    pub(crate) fn set_prompt(&mut self, text: String) {
        self.editor = Editor::new(&text, false);
        self.prompt = text;
    }
    pub(super) fn composer(&self, c: &mut Canvas, r: Box2, away_from_end: bool, mobile: bool) {
        let send = if mobile {
            r.part(r.w - 50., r.h - 44., 48., 44.)
        } else {
            r.part(r.w - 53., r.h - 34., 48., 30.)
        };
        let font = if mobile { 16. } else { 13. };
        let input = r.part(
            10.,
            if mobile { 9. } else { 10. },
            r.w - 70.,
            (r.h - 18.).max(20.),
        );
        let placeholder = if self.draft.is_some() {
            "Refine this draft…"
        } else if self.ai {
            "Ask Stagehand or type /"
        } else {
            "Describe an edit or type /"
        };
        if self.composing {
            self.editor
                .draw_wrapped(c, input, &self.prompt, font, placeholder);
        } else if self.prompt.is_empty() {
            Editor::preview(c, input, "", font, placeholder);
        } else {
            for (i, line) in crate::ui_core::interaction::wrap(&self.prompt, input.w - 4., |s| {
                panel_kit::width(s, font)
            })
            .iter()
            .take((input.h / 20.) as usize)
            .enumerate()
            {
                c.caption(
                    input.part(2., i as f32 * 20., input.w - 2., 20.),
                    line,
                    font,
                    WHITE,
                );
            }
        }
        c.hit(
            r.part(0., 0., r.w - 56., r.h),
            "stagehand:prompt",
            "Message Stagehand",
        );
        let count = self.prompt.chars().count();
        if count >= 1700 && r.h >= 57. {
            c.right(
                r.part(r.w - 59., 4., 52., 18.),
                &format!("{count}/2k"),
                11.,
                if count >= 2000 { GOLD } else { DIM },
            );
        }
        let ready = !self.prompt.trim().is_empty();
        if !ready && away_from_end {
            c.action(
                send,
                "stagehand:latest",
                "chevron-down",
                "Latest message",
                MINT,
            );
            return;
        }
        let face = if mobile {
            send.part(4., 4., 40., 36.)
        } else {
            send
        };
        c.fill(face, 7., if ready { MINT } else { 0x202d3e });
        let color = if ready { BG } else { MUTED };
        let a = send.center();
        c.line(a + p(0., 7.), a - p(0., 7.), 2., color);
        for dx in [-6., 6.] {
            c.line(a + p(dx, -1.), a - p(0., 7.), 2., color);
        }
        if ready {
            c.hit(send, "stagehand:send", "Send message");
            if send.has(c.at) {
                c.port_hint = Some("Enter to send · Shift + Enter for a new line".into());
            }
        }
    }
}

impl Studio {
    // Comparing a draft replaces the button under the keyboard cursor.
    // Follow the same control within this pane, never default to Apply.
    pub(crate) fn stagehand_review_focus(&mut self, c: &Canvas) {
        self.observe_editor();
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
        self.stagehand.reveal_list = None;
        self.scroll
            .remove(&self.layout.phone_id(crate::extensions::STAGEHAND));
        for (id, title) in &self.layout.items {
            if title == crate::extensions::STAGEHAND {
                self.scroll.remove(id);
                self.motions.remove(id);
            }
        }
    }
    pub(crate) fn stagehand_text_changed(&mut self) {
        self.stagehand.error.clear();
        if self.stagehand.prompt.trim_start().starts_with('/') {
            self.stagehand_reveal();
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
                    self.stagehand_text_changed();
                }
            }
        }
    }
}
