//! Repair validation failures only. Never echo project-derived diagnostics,
//! provider prose or raw actions into a new request.
use super::*;

const LIMIT: usize = 3;
const CORRECTABLE: &[&str] = &[
    "Use a valid target reference from the inspected scene.",
    "Choose a hex color.",
    "Expected a positive scale.",
    "Expected full beam angle 1–179°",
    "Position or rotation outside the supported range.",
    "Choose layer 1, 2 or 3",
    "Choose a period between 0.05 and 3600 seconds",
    "Choose sine, triangle or sawtooth",
    "Driver endpoints exceed the allowed range",
    "Choose a numeric property",
    "Use a value from 0 to 1",
    "Unsupported property type or value",
];

fn correction(original: &str, seen: &[&str], error: &str) -> Option<(&'static str, String)> {
    let hint = CORRECTABLE.iter().copied().find(|&item| item == error)?;
    if seen.len() >= LIMIT || seen.contains(&hint) {
        return None;
    }
    let text = format!(
        "{original}\n\nStudio rejected the previous proposal. Rebuild the complete proposal from the current state. Keep the same intent, targets and permissions. Fix this validation issue: {hint}"
    );
    // Never truncate the original request to make room for diagnostics.
    (text.encode_utf16().count() <= 4000).then_some((hint, text))
}

impl Studio {
    pub(super) fn finish_or_repair(
        &mut self,
        mut pending: Pending,
        plan: Plan,
        start: impl FnOnce(
            &Studio,
            &Doc,
            &str,
            &Scope,
            &[Turn],
            bool,
        ) -> Result<provider::Response, String>,
    ) -> Result<(), String> {
        if self.serial != pending.revision || Scope::from_studio(self) != pending.scope {
            return Err("Project or selection changed while planning. Try again.".into());
        }
        if plan.actions.iter().any(|op| op["op"] == "inspectAnimation") {
            self.stagehand_check()?;
            let st = &self.stagehand;
            let base = st.draft.as_ref().map(|d| &d.doc).unwrap_or(&self.doc);
            let op = &plan.actions[0];
            if !st.ai
                || plan.actions.len() != 1
                || st.windows.len() >= 2
                || st.draft.as_ref().is_some_and(|d| d.awaiting)
                || st.window_target != Some((base.fixture.clone(), base.layer, base.selection))
                || st.windows.iter().any(|m| m["window"] == *op)
            {
                return Err("Animation inspection unavailable or repeated. Try /trace.".into());
            }
            let measured = capture::measure(base, &pending.scope, op)?;
            self.stagehand.windows.push(measured);
            let st = &self.stagehand;
            let base = st.draft.as_ref().map(|d| &d.doc).unwrap_or(&self.doc);
            pending.rx = start(
                self,
                base,
                &pending.prompt,
                &pending.scope,
                &st.transcript,
                st.draft.is_some(),
            )?;
            self.stagehand.pending = Some(pending);
            self.say("Inspecting animation…");
            return Ok(());
        }
        // Retain only references to known fixtures for a possible correction.
        let base = self
            .stagehand
            .draft
            .as_ref()
            .map(|d| &d.doc)
            .unwrap_or(&self.doc);
        let allowed: BTreeSet<_> = base
            .project
            .fixtures
            .iter()
            .filter(|f| pending.scope.stack_access(base, &f.id).is_ok())
            .map(|f| f.id.clone())
            .collect();
        let targets: Vec<_> = plan
            .actions
            .iter()
            .map(|a| {
                let id = a["id"]
                    .as_str()
                    .or_else(|| a["ids"].as_array()?.first()?.as_str());
                id.and_then(|id| allowed.get(id)).cloned()
            })
            .collect();
        let mut issue = None;
        let Err(error) = self.finish_checked(
            pending.prompt.clone(),
            pending.scope.clone(),
            plan,
            &mut issue,
        ) else {
            return Ok(());
        };
        let Some(detail) = issue else {
            return Err(error);
        };
        if detail.code != "invalid_action" && !detail.retryable {
            return Err(error);
        }
        let safe = if detail.retryable && detail.code == "reference" {
            "Use a valid target reference from the inspected scene."
        } else {
            &error
        };
        let Some((hint, mut request)) =
            correction(&pending.prompt, &self.stagehand.repair_hints, safe)
        else {
            return Err(error);
        };
        if let Some(index) = detail.action_index {
            request.push_str(&format!(
                " Recheck action {} ({}).",
                index + 1,
                detail.field.unwrap_or("arguments")
            ));
            if request.encode_utf16().count() > 4000 {
                return Err(error);
            }
        }
        self.stagehand_check()?;
        let field = match hint {
            "Choose a hex color." => "color",
            "Choose layer 1, 2 or 3" => "layer",
            "Choose a period between 0.05 and 3600 seconds" => "period",
            "Choose sine, triangle or sawtooth" => "wave",
            _ => detail.field.unwrap_or("arguments"),
        };
        self.stagehand.validation = Some(json!({"revision":pending.revision,"code":detail.code,
            "actionIndex":detail.action_index,"target":detail.action_index.and_then(|i|targets.get(i)).cloned().flatten(),"field":field,"allowed":hint}));
        let st = &self.stagehand;
        if !st.ai || st.draft.as_ref().is_some_and(|draft| draft.awaiting) {
            return Err(error);
        }
        let base = st.draft.as_ref().map(|d| &d.doc).unwrap_or(&self.doc);
        pending.rx = start(
            self,
            base,
            &request,
            &pending.scope,
            &st.transcript,
            st.draft.is_some(),
        )?;
        self.stagehand.repair_hints.push(hint);
        self.stagehand.pending = Some(pending);
        self.say("Adjusting proposal…");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tint(color: &str) -> Plan {
        Plan {
            actions: vec![json!({"op":"tint","ids":"all","color":color})],
            reply: "Blue".into(),
        }
    }
    fn pending(s: &Studio) -> Pending {
        Pending {
            prompt: "A blue wash".into(),
            scope: Scope::from_studio(s),
            revision: s.serial,
            rx: std::sync::mpsc::channel().1,
        }
    }

    #[test]
    fn validation_repair_returns_one_suggestion_without_extra_turns() {
        let mut s = Studio::new();
        s.stagehand.ai = true;
        let before = s.doc.project.clone();
        s.finish_or_repair(
            pending(&s),
            tint("blue"),
            |studio, _, request, _, history, draft| {
                let issue = studio.stagehand.validation.as_ref().unwrap();
                assert_eq!(issue["field"], "color");
                assert_eq!(issue["revision"], studio.serial);
                assert_eq!(issue["actionIndex"], 0);
                assert!(request.contains("Choose a hex color."));
                assert!(history.is_empty() && !draft);
                let (tx, rx) = std::sync::mpsc::channel();
                assert!(tx.send(Ok(tint("#3366ff"))).is_ok());
                Ok(rx)
            },
        )
        .unwrap();
        assert!(s.stagehand.transcript.is_empty());
        s.stagehand_poll();
        assert!(s.stagehand.pending.is_none());
        assert!(s.stagehand.draft.is_some());
        assert_eq!(s.stagehand.transcript.len(), 1);
        assert_eq!(s.stagehand.transcript[0].prompt, "A blue wash");
        assert_eq!(before, s.doc.project);
    }

    #[test]
    fn cancelled_or_retargeted_repair_discards_late_success() {
        for cancel in [false, true] {
            let mut s = Studio::new();
            s.stagehand.ai = true;
            let original = s.doc.project.clone();
            s.stagehand.window_target = Some((s.doc.fixture.clone(), s.doc.layer, s.doc.selection));
            let (tx, rx) = std::sync::mpsc::channel();
            s.finish_or_repair(pending(&s), tint("blue"), |_, _, _, _, _, _| Ok(rx))
                .unwrap();
            assert!(tx.send(Ok(tint("#3366ff"))).is_ok());
            if cancel {
                s.stagehand_cancel()
            } else {
                s.doc.selection += 1;
            }
            s.stagehand_poll();
            assert!(
                s.stagehand.pending.is_none()
                    && s.stagehand.draft.is_none()
                    && s.stagehand.transcript.is_empty()
            );
            assert_eq!(original, s.doc.project);
        }
    }
    #[test]
    fn correction_does_not_repeat_leak_or_overrun() {
        for error in [
            "Enable Lighting",
            "Unknown target: private",
            "Unsupported command",
        ] {
            assert!(correction("wash", &[], error).is_none());
        }
        assert!(correction("wash", &CORRECTABLE[..1], CORRECTABLE[0]).is_none());
        assert!(correction("wash", &CORRECTABLE[..3], CORRECTABLE[3]).is_none());
        assert!(correction(&"🟢".repeat(2000), &[], CORRECTABLE[0]).is_none());
    }

    #[test]
    fn repair_preserves_prior_draft_and_stops_on_scope_change() {
        let mut s = Studio::new();
        s.stagehand_submit("Make all lights pulse blue").unwrap();
        let draft = s.stagehand.draft.as_ref().unwrap().doc.project.clone();
        s.stagehand.ai = true;
        let (tx, rx) = std::sync::mpsc::channel();
        s.finish_or_repair(pending(&s), tint("blue"), |_, base, _, _, _, has_draft| {
            assert!(has_draft);
            assert_eq!(base.project, draft);
            Ok(rx)
        })
        .unwrap();
        assert_eq!(s.stagehand.draft.as_ref().unwrap().doc.project, draft);
        s.stagehand_action("lighting").unwrap();
        assert!(tx.send(Ok(tint("#3366ff"))).is_err());
        assert!(s.stagehand.pending.is_none());
    }
}
