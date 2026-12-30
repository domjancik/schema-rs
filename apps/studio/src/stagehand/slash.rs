//! Only explicitly registered commands are callable. No UI action strings from chat.
#[cfg(target_os = "windows")]
use super::bridge;
use super::{Studio, phone, transcript};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Command {
    Help,
    Parameters,
    Stack,
    Inspector,
    Surface,
    Copy,
    Range,
    Animate,
}
use self::Command::*;
pub(super) const COMMANDS: &[(Command, &str, &str)] = &[
    (Parameters, "parameters", "Selected block values"),
    (Stack, "stack", "Open Stack"),
    (Inspector, "inspector", "Open Inspector"),
    (Surface, "surface", "Open control surface"),
    (Range, "range", "Adjust a driver range"),
    (Animate, "animate", "Animate a property"),
    (Copy, "copy", "Copy transcript"),
    (Help, "help", "List local commands"),
];

fn parse(input: &str) -> Result<(Command, &str), String> {
    let (name, args) = input
        .trim()
        .split_once(char::is_whitespace)
        .unwrap_or((input.trim(), ""));
    if name.is_empty() {
        return Ok((Help, ""));
    }
    let command = COMMANDS
        .iter()
        .find(|(_, id, _)| name.eq_ignore_ascii_case(id))
        .map(|entry| entry.0)
        .ok_or("Unknown command. Type / for local commands.")?;
    if !args.is_empty() && !matches!(command, Range | Animate) {
        return Err("This command takes no arguments.".into());
    }
    Ok((command, args.trim()))
}

impl Studio {
    pub(super) fn slash(&mut self, input: &str) -> Result<(), String> {
        let (command, args) = parse(input)?;
        if command == Copy {
            self.copy_conversation()?;
        } else {
            self.stagehand_validate_context()?;
            if self.stagehand.pending.is_some() {
                return Err("Wait for Stagehand or cancel the current request.".into());
            }
            match command {
                Stack | Inspector | Surface => {
                    let panel = match command {
                        Stack => "Stack",
                        Inspector => "Inspector",
                        _ => "Event input",
                    };
                    if !self.panel_available(panel) {
                        return Err(format!("{panel} is unavailable."));
                    }
                    if command == Surface && !self.tools.surface.open {
                        self.surface_action("toggle")?;
                    }
                    self.stagehand.composing = false;
                    if phone::compact(self.size) || !self.reuse_widget(panel, 0) {
                        self.show(panel);
                    }
                }
                Help => {
                    self.stagehand.set_prompt("/".into());
                    self.stagehand_focus();
                    return Ok(());
                }
                Parameters => self.stagehand.parameters_open = true,
                Range | Animate => {
                    let verb = if command == Range { "range" } else { "animate" };
                    if args.is_empty() {
                        let sample = if command == Range {
                            "Value 20% to 80%"
                        } else {
                            "Value 20% to 80% over 4s"
                        };
                        self.stagehand.set_prompt(format!("/{verb} {sample}"));
                        self.stagehand_focus();
                        return Ok(());
                    }
                    // Route through the normal scope, preview and impact checks in either mode.
                    let prompt = format!("Selected block {verb} {args}");
                    self.stagehand_request(prompt, true)?;
                    return Ok(());
                }
                Copy => unreachable!(),
            }
        }
        if self.stagehand.prompt.trim_start().starts_with('/') {
            self.stagehand.set_prompt(String::new())
        }
        Ok(())
    }

    pub(super) fn copy_conversation(&mut self) -> Result<(), String> {
        let text = transcript::markdown(&self.stagehand.transcript)
            .ok_or("No completed messages to copy.")?;
        copy(&text)?;
        self.say("Stagehand transcript copied");
        Ok(())
    }
}

#[cfg(target_os = "windows")]
fn copy(text: &str) -> Result<(), String> {
    bridge::copy_text(text)
        .then_some(())
        .ok_or_else(|| "Clipboard unavailable. Try again.".into())
}
#[cfg(target_arch = "wasm32")]
fn copy(text: &str) -> Result<(), String> {
    use wasm_bindgen::prelude::*;
    #[wasm_bindgen(inline_js = r#"
    export function copyStagehand(text) {
        const focus = document.activeElement;
        const field = document.createElement("textarea");
        field.readOnly = true;
        field.value = text;
        field.style.cssText = 'position:fixed;left:-9999px;top:0';
        document.body.appendChild(field);
        try {
            field.focus({preventScroll:true});
            field.select();
            return document.execCommand('copy');
        } finally {
            field.remove();
            focus?.focus({preventScroll:true});
        }
    }"#)]
    extern "C" {
        #[wasm_bindgen(catch,js_name=copyStagehand)]
        fn write(text: &str) -> Result<bool, JsValue>;
    }
    if matches!(write(text), Ok(true)) {
        Ok(())
    } else {
        Err("Clipboard unavailable. Try again.".into())
    }
}
#[cfg(not(any(target_os = "windows", target_arch = "wasm32")))]
fn copy(_: &str) -> Result<(), String> {
    Err("Transcript clipboard unavailable on this platform.".into())
}
#[cfg(test)]
mod tests {
    use super::super::*;

    #[test]
    fn slash_is_local_even_in_ai_mode() {
        let mut s = Studio::new();
        s.stagehand.ai = true;
        let before = s.doc.project.clone();
        for query in ["/", "/help", "/parameters"] {
            s.stagehand_submit(query).unwrap();
            assert!(s.stagehand.pending.is_none());
        }
        assert!(s.stagehand_submit("/delete").is_err());
        assert!(s.stagehand_submit("/stack --save").is_err());
        assert_eq!(before, s.doc.project);
        assert!(s.stagehand.transcript.is_empty());
    }

    #[test]
    fn slash_range_refines_a_single_candidate_in_ai_mode() {
        let mut s = Studio::new();
        s.stagehand.ai = true;
        s.doc.switch(s.doc.fixture.clone(), 0);
        s.doc.selection = s.doc.stack().unwrap().root.id;
        assert!(s.doc.node().is_some());
        let original = s.doc.project.clone();
        s.stagehand_submit("/range Value 20% to 80%").unwrap();
        let draft = s.stagehand.draft.as_ref().unwrap().doc.project.clone();
        assert_ne!(draft, original);
        assert_eq!(
            s.stagehand_preview_doc()
                .unwrap()
                .root()
                .unwrap()
                .driver_ranges["Value"],
            [0.2, 0.8]
        );
        assert!(s.stagehand_submit("/range Value 30% to nope").is_err());
        assert_eq!(s.stagehand.draft.as_ref().unwrap().doc.project, draft);
        assert_eq!(s.doc.project, original);
        assert!(s.stagehand.pending.is_none());
        s.stagehand_action("apply").unwrap();
        s.stagehand_action("undo").unwrap();
        assert_eq!(s.doc.project, original);
    }

    #[test]
    fn navigation_is_local_and_preserves_history() {
        let mut s = Studio::new();
        let before = s.doc.project.clone();
        for name in ["/stack", "/inspector", "/surface", "/surface"] {
            s.stagehand_submit(name).unwrap();
        }
        assert!(s.tools.surface.open);
        assert_eq!(before, s.doc.project);
        assert!(s.stagehand.transcript.is_empty());
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn copy_does_not_send_or_replace_composer_text() {
        let mut s = Studio::new();
        s.stagehand_submit("Make all lights pulse blue").unwrap();
        assert!(s.stagehand_action("copy-transcript").is_err());
        s.stagehand_action("apply").unwrap();
        s.stagehand.set_prompt("Unsent".into());
        s.stagehand_action("copy-transcript").unwrap();
        let text = bridge::paste().unwrap();
        assert!(text.contains("Make all lights pulse blue"));
        assert!(!text.contains("Unsent"));
        assert_eq!(s.stagehand.prompt, "Unsent");
    }

    #[test]
    fn filtered_discovery_and_inline_targets() {
        let mut s = Studio::new();
        s.doc.switch(s.doc.fixture.clone(), 0);
        s.doc.selection = s.doc.stack().unwrap().root.id;
        assert!(s.doc.node().is_some());
        s.stagehand.set_prompt("/para".into());
        let mut c = Canvas::default();
        s.stagehand_panel(&mut c, rect(0., 0., 340., 950.), 0.);
        assert!(c.hits.iter().any(|h| h.key == "stagehand:slash:parameters"));
        assert!(!c.hits.iter().any(|h| h.key == "stagehand:slash:stack"));
        s.stagehand_action("slash:parameters").unwrap();
        let mut c = Canvas::default();
        s.stagehand_panel(&mut c, rect(0., 0., 340., 950.), 0.);
        for key in ["stack", "inspector"] {
            assert!(
                c.hits
                    .iter()
                    .any(|h| h.key == format!("stagehand:slash:{key}"))
            );
        }
    }
}
