//! Card presentation state stays in this session. Only explicit promotion edits a Doc.
use super::*;
use schema_rs::surface::gains;

pub(super) fn binding(doc: &Doc, card: &Value) -> Result<(), String> {
    let stale = "This control changed. Request it again.";
    match card["command"].as_str() {
        Some("dimming.master") => Ok(()),
        Some("surface.shared") => surfaces::card_shared(doc, card)
            .map(|_| ())
            .ok_or_else(|| stale.into()),
        Some("control.group") => {
            let group = doc
                .show
                .controls
                .iter()
                .find(|c| {
                    Some(c.id) == card["macroId"].as_u64()
                        && Some(c.name.as_str()) == card["name"].as_str()
                })
                .ok_or(stale)?;
            if card.get("members").is_some()
                && card["members"]
                    != json!(group.links.iter().map(|l| &l.fixture).collect::<Vec<_>>())
            {
                return Err(stale.into());
            }
            doc.read_group_brightness(group.id).ok_or(stale)?;
            Ok(())
        }
        _ => {
            let id = card["id"].as_str().ok_or(stale)?;
            let layer = card["layer"]
                .as_u64()
                .and_then(|l| l.checked_sub(1))
                .ok_or(stale)? as usize;
            let node = card["node"].as_u64().ok_or(stale)?;
            let n = doc
                .project
                .content
                .get(id)
                .and_then(|l| l.get(layer))
                .and_then(Option::as_ref)
                .and_then(|s| s.root.find(node))
                .ok_or(stale)?;
            if card.get("behavior").is_some() && card["behavior"] != n.behavior {
                return Err(stale.into());
            }
            Ok(())
        }
    }
}
impl Studio {
    fn promote_card(&mut self, card: &Value) -> Result<(), String> {
        self.stagehand_check()?;
        self.check_show_access()?;
        let base = self.stagehand_preview_doc().unwrap_or(&self.doc);
        binding(base, card)?;
        let (doc, title) = match card["command"].as_str() {
            Some("surface.shared") => {
                self.say("Already on Surface");
                return Ok(());
            }
            Some("dimming.master" | "control.group") => {
                let master = card["command"] == "dimming.master";
                let key = if master {
                    "stagehand:master"
                } else {
                    "stagehand:group"
                };
                self.stagehand_level(key)
                    .ok_or("Review brightness access first.")?;
                let reference = if master {
                    gains::master()
                } else {
                    gains::group(card["macroId"].as_u64().ok_or("Missing group")?)
                };
                surfaces::append_gain(
                    base,
                    reference,
                    card["name"].as_str().unwrap_or("Master brightness"),
                )?
            }
            _ => {
                let mut request = card.clone();
                request["command"] = json!("surface.generate");
                if card["stackWide"] == true {
                    request.as_object_mut().unwrap().remove("node");
                }
                Scope::from_studio(self)
                    .stack_access(base, card["id"].as_str().ok_or("Missing fixture")?)?;
                surfaces::run_command(base, &request)?
            }
        };
        if doc.source == base.source && doc.project == base.project {
            self.say("Already on Surface");
            return Ok(());
        }
        self.stagehand_control_update(doc, title)
    }

    pub(super) fn deck_action(&mut self, arg: &str) -> Result<(), String> {
        self.stagehand_validate_context()?;
        let st = &mut self.stagehand;
        if st.pending.is_some() || st.draft.as_ref().is_some_and(|d| !d.visible || d.awaiting) {
            return Err("Show the approved preview first.".into());
        }
        let (op, token) = arg.split_once(':').ok_or("Missing control")?;
        let card = st
            .control_command
            .as_ref()
            .ok_or("Choose a control")?
            .clone();
        if token != card["handle"].to_string() {
            return Err("Choose this control again.".into());
        }
        let i = st
            .cards
            .iter()
            .position(|c| studio_commands::same_card(c, &card))
            .ok_or("Missing control")?;
        match op {
            "promote" => return self.promote_card(&card),
            "pin" | "collapse" => {
                let enabled = st.cards[i][op] != true;
                st.cards[i][op] = json!(enabled);
                st.control_command = Some(st.cards[i].clone());
                if op == "pin" && enabled {
                    let item = st.cards.remove(i);
                    st.cards.insert(0, item)
                }
            }
            "left" if i > 0 => st.cards.swap(i, i - 1),
            "right" if i + 1 < st.cards.len() => st.cards.swap(i, i + 1),
            "dismiss" => {
                st.cards.remove(i);
                st.control_command = None;
                st.parameters_open = !st.cards.is_empty();
                if st.parameters_open {
                    let next = i.min(st.cards.len() - 1);
                    return self.select_control_card(next);
                }
            }
            _ => return Err("Unavailable card action.".into()),
        }
        self.stagehand_reveal();
        Ok(())
    }
    pub(crate) fn stagehand_card_expanded(&self) -> bool {
        let st = &self.stagehand;
        if st.cards.is_empty() {
            return true;
        }
        let Some(card) = &st.control_command else {
            return false;
        };
        let doc = self.stagehand_preview_doc().unwrap_or(&self.doc);
        // The existing editor renders doc.selection. Never show another block's
        // controls under a retained card after a user changes focus.
        let focused = card["id"].as_str().is_none_or(|id| {
            id == doc.fixture
                && card["layer"].as_u64() == Some(doc.layer as u64 + 1)
                && card["node"].as_u64() == Some(doc.selection)
        });
        focused && card["collapse"] != true && binding(doc, card).is_ok()
    }
    pub(crate) fn stagehand_card_strip(&self, c: &mut Canvas, r: Box2, y: f32) -> f32 {
        let st = &self.stagehand;
        if !st.parameters_open
            || st.pending.is_some()
            || st.cards.is_empty()
            || st.draft.as_ref().is_some_and(|d| d.awaiting || !d.visible)
        {
            return 0.;
        }
        let w = r.w.min(540.);
        let cols = ((w / 115.) as usize).clamp(1, 3).min(st.cards.len());
        let h = if w < 360. || crate::phone::compact(self.size) {
            47.
        } else {
            34.
        };
        let mut active = None;
        for (i, card) in st.cards.iter().enumerate() {
            let selected = st
                .control_command
                .as_ref()
                .is_some_and(|a| studio_commands::same_card(a, card));
            if selected {
                active = Some((i, card))
            }
            let label = match card["command"].as_str() {
                Some("dimming.master") => "Master".into(),
                Some("control.group" | "surface.shared") => {
                    card["name"].as_str().unwrap_or("Group").into()
                }
                _ => format!(
                    "{} · L{} · #{}",
                    card["id"].as_str().unwrap_or("Stack"),
                    card["layer"],
                    card["node"]
                ),
            };
            let width = w / cols as f32;
            c.action(
                r.part(
                    (i % cols) as f32 * width,
                    y + (i / cols) as f32 * h,
                    width - 3.,
                    h - 3.,
                ),
                format!("stagehand:card:{i}"),
                if card["pin"] == true {
                    "pin"
                } else {
                    "sliders-horizontal"
                },
                &label,
                if selected { MINT } else { WHITE },
            );
        }
        let used = st.cards.len().div_ceil(cols) as f32 * h;
        let Some((i, card)) = active else { return used };
        let mut tools = vec![
            (
                "pin",
                "pin",
                if card["pin"] == true { "Unpin" } else { "Pin" },
            ),
            (
                "collapse",
                "layers",
                if card["collapse"] == true {
                    "Expand"
                } else {
                    "Collapse"
                },
            ),
        ];
        if i > 0 {
            tools.push(("left", "chevron-left", "Earlier"))
        }
        if i + 1 < st.cards.len() {
            tools.push(("right", "chevron-right", "Later"))
        }
        tools.extend([("promote", "plus", "Surface"), ("dismiss", "x", "Dismiss")]);
        let cols = ((w / 90.) as usize).clamp(1, tools.len());
        let width = w / cols as f32;
        for (j, (op, icon, name)) in tools.iter().enumerate() {
            c.action(
                r.part(
                    (j % cols) as f32 * width,
                    y + used + (j / cols) as f32 * h,
                    width - 3.,
                    h - 3.,
                ),
                format!("stagehand:deck:{op}:{}", card["handle"]),
                icon,
                name,
                DIM,
            );
        }
        used + tools.len().div_ceil(cols) as f32 * h
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use schema_rs::{surface, surface_tabs};

    fn mixed() -> Studio {
        let mut s = Studio::new();
        let actions = vec![
            json!({"op":"studio","command":"dimming.master","value":0.65}),
            json!({"op":"studio","command":"control.group","name":"Front","ids":[s.doc.fixture],"value":0.45}),
        ];
        s.stagehand_finish(
            "Shared controls".into(),
            Scope::from_studio(&s),
            Plan {
                actions,
                reply: "Review".into(),
            },
        )
        .unwrap();
        s
    }
    fn act(s: &mut Studio, op: &str) -> Result<(), String> {
        let token = s.stagehand.control_command.as_ref().unwrap()["handle"].clone();
        s.stagehand_action(&format!("deck:{op}:{token}"))
    }
    #[test]
    fn deck_mobile_pin_collapse_reorder_and_dismiss_are_session_only() {
        let mut s = mixed();
        let before = s.stagehand_preview_doc().unwrap().project.clone();
        let mut c = Canvas::default();
        let r = rect(0., 0., 242., 460.);
        let h = s.stagehand_card_strip(&mut c, r, 0.);
        assert!(h > 0. && h < r.h);
        assert!(c.hits.iter().all(|hit| hit.r.x >= 0.
            && hit.r.x + hit.r.w <= 242.
            && hit.r.w >= 44.
            && hit.r.h >= 44.));
        let stale = c
            .hits
            .iter()
            .find(|hit| hit.key.starts_with("stagehand:deck:promote:"))
            .unwrap()
            .key
            .clone();
        act(&mut s, "pin").unwrap();
        assert_eq!(s.stagehand.cards[0]["name"], "Front");
        act(&mut s, "right").unwrap();
        assert_eq!(s.stagehand.cards[1]["name"], "Front");
        act(&mut s, "collapse").unwrap();
        assert!(!s.stagehand_card_expanded());
        s.stagehand_action("card:0").unwrap();
        assert!(
            s.stagehand_action(stale.strip_prefix("stagehand:").unwrap())
                .is_err()
        );
        act(&mut s, "dismiss").unwrap();
        assert_eq!(s.stagehand.cards.len(), 1);
        assert!(!s.stagehand_card_expanded());
        act(&mut s, "collapse").unwrap();
        assert!(s.stagehand_card_expanded());
        s.stagehand_action("close-parameters").unwrap();
        assert_eq!(s.stagehand.cards.len(), 1);
        s.stagehand_action("card:0").unwrap();
        assert_eq!(s.stagehand_preview_doc().unwrap().project, before);
        s.stagehand_action("cancel").unwrap();
        assert!(s.stagehand.cards.is_empty());
    }
    #[test]
    fn gain_cards_share_surface_bindings_and_a_single_undo() {
        let mut s = mixed();
        let before = s.doc.clone();
        let id = s.stagehand.cards[1]["macroId"].as_u64().unwrap();
        act(&mut s, "promote").unwrap();
        act(&mut s, "promote").unwrap();
        s.stagehand_action("card:0").unwrap();
        act(&mut s, "promote").unwrap();
        let base = surface_tabs::load(before.source.as_deref()).unwrap().len();
        let preview = s.stagehand_preview_doc().unwrap();
        let tabs = surface_tabs::load(preview.source.as_deref()).unwrap();
        assert_eq!(tabs.len(), base + 2);
        for (tab, reference) in tabs[base..].iter().zip([gains::group(id), gains::master()]) {
            let slider = &tab.root.children[0];
            assert_eq!(
                surface::target(&slider.properties["Target"]).unwrap(),
                reference
            );
            assert_eq!(
                slider.drivers["Level"].properties["Target"],
                json!(reference)
            );
        }
        assert_eq!(s.doc.source, before.source);
        let mut limited = Scope::from_studio(&s);
        limited.selected_only = true;
        assert!(control_preview::impact(&before, preview, &limited).is_err());
        s.stagehand_action("apply").unwrap();
        assert_eq!(surface_tabs::load(s.doc.source.as_deref()).unwrap(), tabs);
        s.stagehand_action("undo").unwrap();
        assert_eq!(s.doc.source, before.source);
        assert_eq!(s.doc.project, before.project);
    }
    #[test]
    fn promotion_rejects_changed_group_and_locked_show() {
        let mut s = mixed();
        s.desk.locked = true;
        assert!(act(&mut s, "promote").is_err());
        s.desk.locked = false;
        s.stagehand.control_command.as_mut().unwrap()["members"] = json!(["other"]);
        assert!(act(&mut s, "promote").is_err());
    }
    #[test]
    fn block_card_does_not_follow_an_unrelated_selection() {
        let mut s = Studio::new();
        s.doc = Doc::new(schema_rs::model::Project::demo());
        s.doc.switch("fixture-1".into(), 0);
        let node = s.doc.stack().unwrap().root.drivers["Value"].children[0].children[0].id;
        s.doc.navigate(node);
        s.stagehand_submit("/parameters").unwrap();
        s.doc.switch("fixture-2".into(), 0);
        assert!(!s.stagehand_card_expanded());
        act(&mut s, "promote").unwrap();
        let preview = s.stagehand_preview_doc().unwrap();
        let catalog = schema_rs::parameters::catalogue(&preview.project);
        assert!(
            catalog
                .iter()
                .any(|d| d.node == Some(node) && d.fixture == "fixture-1")
        );
        assert!(catalog.iter().all(|d| d.fixture == "fixture-1"));
    }
}
