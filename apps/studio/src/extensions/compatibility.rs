//! On-demand checks use the actual export paths, never the transport.
use super::*;

pub(super) struct Report {
    serial: u64,
    revision: (String, String),
    chat: bool,
    rows: Vec<(String, u32)>,
}

impl Studio {
    fn compatibility(&self) -> Option<&Report> {
        self.providers.check.as_ref().filter(|r| {
            r.serial == self.serial
                && r.chat == self.projects.portable_chat
                && r.revision == self.revisions()
        })
    }

    pub(crate) fn check_compatibility(&mut self) -> Result<(), String> {
        if self.compatibility().is_some() {
            self.providers.check = None;
            return Ok(());
        }
        if self.stagehand_preview_doc().is_some() || self.preview || self.drag.is_some() {
            return Err("Finish the current edit before checking the project".into());
        }
        let mut rows = Vec::new();
        let chat = self.projects.portable_chat;
        match self.portable_copy(chat) {
            Ok(raw) => rows.push((
                format!(
                    "Portable file · {} KiB · {}",
                    raw.len().div_ceil(1024),
                    if chat { "with chat" } else { "chat omitted" }
                ),
                MINT,
            )),
            Err(e) => rows.push((format!("Portable file blocked · {}", short(&e, 280)), GOLD)),
        }
        match self.lighting_bundle() {
            Ok(_) => rows.push((
                format!(
                    "Lighting export ready · {} fixtures · output off",
                    self.doc.project.fixtures.len()
                ),
                MINT,
            )),
            Err(e) => rows.push((
                format!("Lighting export blocked · {}", short(&e, 280)),
                GOLD,
            )),
        }
        let mut unavailable = BTreeMap::new();
        let mut supported = 0;
        for node in self.doc.project.scene.nodes.values() {
            if node.fixture.is_some() || node.kind == "group" {
                continue;
            }
            let mut owners = self.providers.modules.iter().filter(|m| {
                m.objects
                    .iter()
                    .any(|r| r.kinds.contains(&node.kind.as_str()))
            });
            let reason = match (owners.next(), owners.next()) {
                (Some(m), None) if self.extension_enabled(m.id) => {
                    supported += 1;
                    continue;
                }
                (Some(m), None) if self.providers.issue(m.id).is_some() => {
                    format!("{} unavailable", m.title)
                }
                (Some(m), None) => format!("Enable {} to edit", m.title),
                (None, _) => format!("No editor for {}", short(&node.kind, 64)),
                _ => format!("Conflicting editors for {}", short(&node.kind, 64)),
            };
            *unavailable.entry(reason).or_insert(0) += 1;
        }
        if supported > 0 {
            rows.push((
                format!("Stage · {supported} objects with an active editor"),
                WHITE,
            ));
        }
        for (reason, count) in unavailable {
            rows.push((format!("{reason} · {count} affected"), GOLD));
        }
        for name in self.protected_records() {
            rows.push((format!("Protected · {}", short(name, 100)), GOLD));
        }
        for m in &self.providers.modules {
            let (status, tone) = match self.providers.issue(m.id) {
                Some(msg) => (msg.as_str(), GOLD),
                None if self.extension_enabled(m.id) => ("on", WHITE),
                None => ("off", DIM),
            };
            rows.push((
                format!("{} {} · {}", m.title, m.version, short(status, 160)),
                tone,
            ));
        }
        let warning = rows.iter().any(|(_, tone)| *tone == GOLD);
        self.providers.check = Some(Report {
            serial: self.serial,
            revision: self.revisions(),
            chat,
            rows,
        });
        self.say(if warning {
            "Project checked · review warnings"
        } else {
            "Project checked · both exports ready"
        });
        Ok(())
    }

    pub(crate) fn compatibility_rows(&self, c: &mut Canvas, r: Box2) -> f32 {
        let check = self.compatibility();
        c.action(
            r.part(0., 0., r.w, 30.),
            "projects:check",
            "check",
            if check.is_some() {
                "Hide compatibility report"
            } else {
                "Check compatibility"
            },
            WHITE,
        );
        let Some(report) = check else { return 36. };
        let mut y = 36.;
        for (text, tone) in &report.rows {
            for line in
                ui_core::interaction::wrap(text, (r.w - 6.).max(32.), |t| panel_kit::width(t, 12.))
            {
                c.caption(r.part(0., y, r.w, 19.), &line, 12., *tone);
                y += 19.;
            }
            y += 4.;
        }
        c.action(
            r.part(0., y, r.w, 30.),
            "extensions",
            "settings",
            "Manage extensions",
            WHITE,
        );
        y + 38.
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn checks_are_read_only_and_expire_on_editor_or_project_change() {
        let mut s = Studio::new();
        s.load_temple(true).unwrap();
        let before = s.doc.project.clone();
        let history = s.undo.len();
        s.check_compatibility().unwrap();
        let report = s.compatibility().unwrap();
        assert!(
            report
                .rows
                .iter()
                .any(|(line, _)| line.contains("15 fixtures"))
        );
        assert!(report.rows.iter().all(|(_, t)| *t != GOLD));
        assert_eq!(before, s.doc.project);
        assert_eq!(history, s.undo.len());
        s.set_extension_enabled("schema.builder", false).unwrap();
        assert!(s.compatibility().is_none());
        s.check_compatibility().unwrap();
        assert!(
            s.compatibility()
                .unwrap()
                .rows
                .iter()
                .any(|(line, _)| line.contains("Enable Builder"))
        );
        s.projects.portable_chat = true;
        assert!(s.compatibility().is_none());
        s.check_compatibility().unwrap();
        s.publish(true);
        assert!(s.compatibility().is_none());
    }
    #[test]
    fn protected_data_does_not_block_independent_lighting() {
        let mut s = Studio::new();
        s.load_temple(true).unwrap();
        *s.doc
            .project
            .scene
            .extension_mut("vendor.notes", 7)
            .unwrap() = json!({"private":"hidden marker"});
        s.extensions_reset();
        s.check_compatibility().unwrap();
        let rows = &s.compatibility().unwrap().rows;
        assert!(
            rows.iter()
                .any(|(text, tone)| *tone == GOLD && text.contains("vendor.notes v7"))
        );
        assert!(
            rows.iter()
                .any(|(text, tone)| *tone == MINT && text.contains("Lighting export ready"))
        );
        assert!(!rows.iter().any(|(text, _)| text.contains("hidden marker")));
    }
}
