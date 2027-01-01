//! Session-only references. Removing focus never changes authorization.
use super::*;

#[derive(Default)]
pub(super) struct Hints {
    panel: Option<String>,
    property: Option<(String, usize, u64, String, String)>,
    hidden: BTreeSet<String>,
    pub(super) sent: Value,
}

impl Studio {
    pub(super) fn observe_editor(&mut self) {
        let Some(panel) = self
            .layout
            .kind(self.nav.focus)
            .or_else(|| self.layout.kind(self.active))
        else {
            return;
        };
        if panel == crate::extensions::STAGEHAND || self.focus.starts_with("stagehand:") {
            return;
        }
        let state = &mut self.stagehand.hints;
        state.panel = Some(panel.to_owned());
        if let Some(key) = self.focus.split_once("prop:").map(|(_, k)| k)
            && let Some(n) = self.doc.node()
            && n.properties.contains_key(key)
        {
            state.property = Some((
                self.doc.fixture.clone(),
                self.doc.layer,
                n.id,
                n.behavior.clone(),
                key.into(),
            ));
        } else if self.focus.starts_with("block:") {
            state.property = None
        }
    }

    pub(super) fn focus_hints(&self, d: &Doc, scope: &Scope) -> Value {
        let hints = &self.stagehand.hints;
        let enabled = |key: &str| !hints.hidden.contains(key);
        let mut v = json!({});
        if enabled("panel")
            && let Some(panel) = &hints.panel
        {
            v["panel"] = json!(panel)
        }
        if enabled("selection") && (!scope.fixtures.is_empty() || scope.object.is_some()) {
            v["selection"] = json!({"fixtures":scope.fixtures,"object":scope.object});
        }
        if enabled("block")
            && scope.stack_access(d, &d.fixture).is_ok()
            && let Some(n) = d.node()
        {
            v["block"] =
                json!({"fixture":d.fixture,"layer":d.layer+1,"node":n.id,"behavior":n.behavior});
            if enabled("property")
                && let Some((id, l, node, behavior, key)) = &hints.property
                && id == &d.fixture
                && *l == d.layer
                && *node == n.id
                && behavior == &n.behavior
                && n.properties.contains_key(key)
                && crate::select_block::active(n, key)
            {
                v["property"] = json!({"key":key,"driven":n.drivers.contains_key(key)});
            }
        }
        v
    }

    fn hint_doc(&self) -> &Doc {
        self.stagehand_preview_doc().unwrap_or(&self.doc)
    }
    pub(super) fn context_action(&mut self, arg: &str) -> Result<(), String> {
        if self.stagehand.pending.is_some() {
            return Err("Wait for this request or cancel it first.".into());
        }
        match arg {
            "" | "reset" => self.stagehand.hints.hidden.clear(),
            "clear" => self
                .stagehand
                .hints
                .hidden
                .extend(["panel", "selection", "block", "property"].map(String::from)),
            "panel" | "selection" | "block" | "property" => {
                self.stagehand.hints.hidden.insert(arg.into());
            }
            "suggest" => {
                let hints = self.focus_hints(self.hint_doc(), &Scope::from_studio(self));
                let text = suggestion(&hints).1;
                if !self.stagehand.prompt.is_empty() {
                    return Err("Finish your current message first.".into());
                }
                self.stagehand.set_prompt(text.into());
                self.stagehand_focus();
            }
            _ => {
                let key = arg
                    .strip_prefix("property ")
                    .ok_or("Use /context reset, clear, or property <name>.")?
                    .trim();
                let d = self.hint_doc();
                Scope::from_studio(self).stack_access(d, &d.fixture)?;
                let n = d.node().ok_or("Select a block first.")?;
                if !n.properties.contains_key(key) || !crate::select_block::active(n, key) {
                    return Err("Choose an active property on this block.".into());
                }
                self.stagehand.hints.property = Some((
                    d.fixture.clone(),
                    d.layer,
                    n.id,
                    n.behavior.clone(),
                    key.into(),
                ));
                self.stagehand.hints.hidden.remove("block");
                self.stagehand.hints.hidden.remove("property");
            }
        }
        self.stagehand_reveal();
        Ok(())
    }

    pub(crate) fn stagehand_context_strip(&self, c: &mut Canvas, r: Box2, y: f32) -> f32 {
        if self.stagehand.pending.is_some() || self.stagehand.prompt.starts_with('/') {
            return 0.;
        }
        let scope = Scope::from_studio(self);
        let hints = self.focus_hints(self.hint_doc(), &scope);
        let mut chips = Vec::new();
        if let Some(panel) = hints["panel"].as_str() {
            chips.push(("panel", panel.to_string()))
        }
        if hints.get("selection").is_some() {
            let label = if let Some(o) = scope.object {
                format!("Object {o}")
            } else if scope.fixtures.len() == 1 {
                scope.fixtures.first().unwrap().clone()
            } else {
                format!("{} fixtures", scope.fixtures.len())
            };
            chips.push(("selection", label))
        }
        if let Some(b) = hints["block"]["behavior"].as_str() {
            chips.push((
                "block",
                format!(
                    "L{} · {}",
                    hints["block"]["layer"],
                    b.rsplit('.').next().unwrap_or(b)
                ),
            ))
        }
        if let Some(key) = hints["property"]["key"].as_str() {
            chips.push(("property", key.into()))
        }
        if !self.stagehand.hints.hidden.is_empty() {
            chips.push(("reset", "Restore".into()))
        }
        if self.stagehand.prompt.is_empty() && !hints.as_object().unwrap().is_empty() {
            chips.push(("suggest", suggestion(&hints).0.into()))
        }
        let cols = ((r.w / 118.) as usize).clamp(1, 6);
        let h = if crate::phone::compact(self.size) {
            47.
        } else {
            34.
        };
        for (i, (key, label)) in chips.iter().enumerate() {
            let width = r.w / cols.min(chips.len()) as f32;
            let (icon, help) = match *key {
                "reset" => ("rotate-ccw", "Restore focus hints"),
                "suggest" => ("spark", "Draft a question"),
                _ => ("x", "Remove focus hint"),
            };
            c.named_action(
                r.part(
                    (i % cols) as f32 * width,
                    y + (i / cols) as f32 * h,
                    width - 3.,
                    h - 3.,
                ),
                format!("stagehand:context:{key}"),
                icon,
                label,
                &format!("{help} · {label}"),
                if *key == "suggest" { MINT } else { DIM },
            );
        }
        chips.len().div_ceil(cols) as f32 * h
    }
}
fn suggestion(v: &Value) -> (&'static str, &'static str) {
    if v["property"]["driven"] == true {
        (
            "Trace driver",
            "Explain how the driver changes this property over time.",
        )
    } else if v.get("property").is_some() {
        (
            "Expose",
            "Expose this property as an editable inline control.",
        )
    } else if v.get("block").is_some() {
        ("Show controls", "Show the parameters of this block inline.")
    } else if v["selection"]["fixtures"]
        .as_array()
        .is_some_and(|a| a.len() > 1)
    {
        (
            "Group dimmer",
            "Create a shared brightness control for these selected lights.",
        )
    } else if v.get("selection").is_some() {
        (
            "Inspect",
            "Explain the current selection and what I can change.",
        )
    } else {
        ("Panel help", "What can I do in this panel?")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn removable_focus_is_separate_from_scope_and_stale_properties() {
        let mut s = Studio::new();
        s.doc.switch(s.doc.fixture.clone(), 0);
        let n = &s.doc.stack().unwrap().root;
        s.doc.selection = n.id;
        let scope = Scope::from_studio(&s);
        s.stagehand_submit("/context property Value").unwrap();
        let v = s.focus_hints(&s.doc, &scope);
        assert_eq!(v["property"]["key"], "Value");
        assert_eq!(v["block"]["layer"], 1);
        s.stagehand_action("context:property").unwrap();
        assert!(s.focus_hints(&s.doc, &scope).get("property").is_none());
        s.stagehand_submit("/context clear").unwrap();
        assert_eq!(s.focus_hints(&s.doc, &scope), json!({}));
        assert_eq!(Scope::from_studio(&s), scope);
        s.stagehand_action("context:reset").unwrap();
        s.doc.selection = s.doc.stack().unwrap().root.children[0].id;
        assert!(s.focus_hints(&s.doc, &scope).get("property").is_none());
        assert!(s.stagehand_submit("/context property invalid").is_err());
    }
    #[test]
    fn narrow_strip_and_suggestion_never_send() {
        let mut s = Studio::new();
        s.stagehand.ai = true;
        s.stagehand.hints.panel = Some("Stack".into());
        let mut c = Canvas::default();
        let r = rect(0., 0., 242., 440.);
        let h = s.stagehand_context_strip(&mut c, r, 10.);
        assert!(h > 0. && h < r.h);
        assert!(
            c.hits
                .iter()
                .all(|hit| hit.r.x >= 0. && hit.r.x + hit.r.w <= 242.)
        );
        assert!(
            c.hits
                .iter()
                .any(|hit| hit.key == "stagehand:context:panel")
        );
        s.stagehand_action("context:suggest").unwrap();
        assert!(
            !s.stagehand.prompt.is_empty()
                && s.stagehand.pending.is_none()
                && s.stagehand.transcript.is_empty()
        );
    }
}
