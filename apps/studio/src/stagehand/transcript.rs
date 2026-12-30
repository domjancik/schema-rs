//! Clipboard text uses the same publication filter as project sharing.
//! Indent user-controlled text as literal Markdown, including multiline labels.
use super::Turn;

fn literal(out: &mut String, text: &str) {
    for line in text.lines() {
        out.push_str("    ");
        out.push_str(line);
        out.push('\n');
    }
}

pub(super) fn markdown(turns: &[Turn]) -> Option<String> {
    let mut out = String::new();
    for turn in turns.iter().filter(|t| t.publishable()) {
        if out.is_empty() {
            out.push_str("# Stagehand transcript\n");
        }
        out.push_str("\n## You\n\n");
        literal(&mut out, &turn.prompt);
        out.push_str("\n## Stagehand\n\n");
        literal(&mut out, &turn.status);
        out.push('\n');
        literal(&mut out, &turn.reply);
        if let Some(edit) = &turn.applied
            && !edit.changes.is_empty()
        {
            out.push_str("\n### Changes\n\n");
            for change in &edit.changes {
                literal(&mut out, &format!("• {}", change.label));
            }
        }
    }
    schema_stagehand::privacy::mask_text(&mut out);
    (!out.is_empty()).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use schema_stagehand::{Applied, Change, Effect, Kind};

    fn turn(prompt: &str, status: &str) -> Turn {
        Turn {
            prompt: prompt.into(),
            reply: "Schéma\nsecond line".into(),
            status: status.into(),
            applied: None,
        }
    }

    #[test]
    fn copy_masks_credentials_without_editing_the_conversation() {
        let mut t = turn(&format!("#invite={}", "x".repeat(32)), "Answer");
        t.reply = format!("#edit={}", "y".repeat(32));
        let original = t.prompt.clone();
        let text = markdown(std::slice::from_ref(&t)).unwrap();
        assert!(text.contains("#invite=[hidden]"));
        assert!(text.contains("#edit=[hidden]"));
        assert_eq!(t.prompt, original);
    }

    #[test]
    fn no_copy_when_nothing_is_publishable() {
        assert_eq!(markdown(&[]), None);
        let turns = ["Draft", "Draft answer", "Discarded"].map(|s| turn("private", s));
        assert_eq!(markdown(&turns), None);
    }

    #[test]
    fn retains_earlier_turns_in_order_and_omits_private_receipts() {
        let mut turns = vec![turn("First", "Answer"), turn("private", "Draft")];
        turns.extend((0..97).map(|_| turn("Middle", "Answer")));
        let mut last = turn("Last", "Applied");
        last.applied = Some(Applied {
            transaction: "private transaction".into(),
            changes: vec![Change {
                kind: Kind::Light,
                id: "private target".into(),
                label: "Rotate lamp".into(),
            }],
            effect: Some(Effect::Source {
                id: "private source".into(),
                receivers: Default::default(),
            }),
        });
        turns.push(last);
        let text = markdown(&turns).unwrap();
        assert_eq!(text.matches("\n## You\n").count(), 99);
        assert!(text.find("First").unwrap() < text.find("Last").unwrap());
        assert!(text.contains("    Schéma\n    second line"));
        assert!(text.contains("    Applied\n"));
        assert!(text.ends_with("    • Rotate lamp\n"));
        assert!(!text.contains("private"));
    }
}
