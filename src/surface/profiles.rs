//! Studio only owns the selection UI. Profile data, matching, validation and
//! project persistence all come from the shared engine registry.
use super::*;
use schema_rs::bindings::{self, Profile, ProfileEdit};

fn action(op: &str) -> String {
    format!("event:surface:profile:{op}")
}

impl Studio {
    pub(super) fn profile_bar(&self, c: &mut Canvas, row: Box2) {
        let name = bindings::active_profile(self.doc.source.as_deref())
            .map(|p| p.label)
            .unwrap_or_else(|_| "Choose profile".into());
        let manage = if row.w < 310. { 36. } else { 96. };
        let width = (row.w - manage - 6.).max(20.);
        c.action(
            row.part(0., 0., width, row.h),
            action("pick"),
            "chevron-down",
            &panel_kit::fit(&name, width - 36., 14.),
            MINT,
        );
        c.action(
            row.part(width + 6., 0., manage, row.h),
            action("manage"),
            "settings-2",
            "Manage",
            WHITE,
        );
    }

    pub(super) fn profile_action(&mut self, op: &str) -> Result<(), String> {
        let a = self.doc.source.as_deref();
        let current = bindings::active_profile(a)?;
        if let Some(id) = op.strip_prefix("select:") {
            return self.apply_profile(ProfileEdit::Select(id.into()), "Selected controller");
        }
        if let Some(id) = op.strip_prefix("delete:") {
            if current.id != id {
                return Err("Controller changed".into());
            }
            return self
                .apply_profile(ProfileEdit::Delete(id.into()), "Removed controller profile");
        }
        let mut rows = Vec::new();
        let (op, arg) = op.split_once(':').unwrap_or((op, ""));
        match op {
            "pick" => {
                let list = bindings::profiles(a)?;
                let step = 6;
                let pages = list.len().div_ceil(step);
                let page = arg
                    .parse::<usize>()
                    .unwrap_or_else(|_| {
                        list.iter()
                            .position(|p| p.id == current.id)
                            .unwrap_or_default()
                            / step
                    })
                    .min(pages.saturating_sub(1));
                if page > 0 {
                    rows.push((
                        action(&format!("pick:{}", page - 1)),
                        "Previous profiles".into(),
                    ));
                }
                for profile in list.iter().skip(page * step).take(step) {
                    let count = profile.controls.len();
                    let unit = if count == 1 { "control" } else { "controls" };
                    rows.push((
                        action(&format!("select:{}", profile.id)),
                        format!("{} · {count} {unit}", profile.label),
                    ));
                }
                if page + 1 < pages {
                    rows.push((
                        action(&format!("pick:{}", page + 1)),
                        format!("More profiles · {} / {pages}", page + 1),
                    ));
                }
                rows.push((action("match"), "Match a device name…".into()));
                rows.push((action("auto"), "Reset to automatic".into()));
                rows.push((action("import"), "Import profile JSON…".into()));
            }
            "manage" => {
                let custom = !bindings::profiles(None)?.iter().any(|p| p.id == current.id);
                if custom {
                    rows.push((action("rename"), "Rename profile…".into()));
                    let selected = &self.tools.surface.pointer.control;
                    if let Some(c) = current.controls.iter().find(|c| c.id == *selected) {
                        rows.push((action("label"), format!("Rename {}…", c.label)));
                        rows.push((action("control"), format!("Edit {} JSON…", c.label)));
                    }
                    rows.push((action("edit"), "Edit profile JSON…".into()));
                }
                rows.push((action("copy"), "Make editable copy…".into()));
                rows.push((action("import"), "Import profile JSON…".into()));
                rows.push((action("export"), "Export profile JSON".into()));
                if custom {
                    rows.push((action("confirm"), "Remove profile…".into()));
                }
            }
            "confirm" => {
                rows.push((action("manage"), "Keep profile".into()));
                rows.push((
                    action(&format!("delete:{}", current.id)),
                    format!("Remove {}", current.label),
                ));
            }
            "export" => return self.export("controller-profile"),
            "auto" => {
                return self.apply_profile(
                    ProfileEdit::Automatic,
                    "Automatic matching · default simulation",
                );
            }
            "copy" => self.begin(
                "profile:copy",
                "New profile name",
                format!("{} copy", current.label),
            ),
            "match" => self.begin("profile:match", "Exact controller name", String::new()),
            "import" => self.begin(
                "profile:import",
                "Paste controller profile JSON",
                String::new(),
            ),
            "rename" => self.begin("profile:rename", "Profile name", current.label),
            "edit" => self.begin(
                "profile:edit",
                "Profile JSON · keep the same ID",
                serde_json::to_string_pretty(&current).map_err(|e| e.to_string())?,
            ),
            "label" | "control" => {
                let id = &self.tools.surface.pointer.control;
                let cell = current
                    .controls
                    .iter()
                    .find(|c| c.id == *id)
                    .ok_or("Select a control first")?;
                if op == "label" {
                    self.begin("profile:label", "Control label", cell.label.clone())
                } else {
                    self.begin(
                        "profile:control",
                        "Control JSON · keep the same ID",
                        serde_json::to_string_pretty(cell).map_err(|e| e.to_string())?,
                    )
                }
            }
            _ => return Err("Unknown profile action".into()),
        }
        if !rows.is_empty() {
            self.menu(rows)
        }
        Ok(())
    }

    pub(crate) fn write_profile(&mut self, op: &str, text: &str) -> Result<(), String> {
        let a = self.doc.source.as_deref();
        let mut profile = bindings::active_profile(a)?;
        let name = text.trim();
        let edit = match op {
            "match" => {
                let found = bindings::recognize(a, name)?
                    .ok_or("No exact match · choose a profile manually")?;
                ProfileEdit::Select(found.id)
            }
            "copy" => {
                profile.id = storage::new_id()?;
                profile.label = name.into();
                profile.matches.clear();
                ProfileEdit::Import(profile)
            }
            "import" => ProfileEdit::Import(Profile::from_json(text)?),
            "edit" => {
                let updated = Profile::from_json(text)?;
                if updated.id != profile.id {
                    return Err("Keep this ID or import as a new profile".into());
                }
                ProfileEdit::Replace(updated)
            }
            "rename" => {
                profile.label = name.into();
                ProfileEdit::Replace(profile)
            }
            "control" | "label" => {
                let id = &self.tools.surface.pointer.control;
                let cell = profile
                    .controls
                    .iter_mut()
                    .find(|c| c.id == *id)
                    .ok_or("Select a control first")?;
                if op == "label" {
                    cell.label = name.into()
                } else {
                    *cell = serde_json::from_str(text).map_err(|e| e.to_string())?;
                    if cell.id != *id {
                        return Err("Keep the control ID".into());
                    }
                }
                ProfileEdit::Replace(profile)
            }
            _ => return Err("Unknown profile field".into()),
        };
        self.apply_profile(edit, "Updated controller profile")
    }

    fn apply_profile(&mut self, edit: ProfileEdit, label: &str) -> Result<(), String> {
        self.check_controller_edit()?;
        let mut draft = self.doc.authored()?;
        // Validate both operations on a scratch project. A single undo removes
        // the import and restores the previously selected profile.
        let command = if let ProfileEdit::Import(p) = edit {
            let id = p.id.clone();
            let Command::SetAuthoring { authoring } =
                bindings::profile_edit(&draft, ProfileEdit::Import(p))?
            else {
                return Err("Expected profile metadata".into());
            };
            draft.authoring = authoring;
            bindings::profile_edit(&draft, ProfileEdit::Select(id))?
        } else {
            bindings::profile_edit(&draft, edit)?
        };
        self.cancel_instrument();
        self.save_instrument_metadata(command, label)?;
        Ok(())
    }

    fn reset_controller(&mut self) {
        let panel = &mut self.tools.surface;
        panel.pointer = Default::default();
        panel.replica = Default::default();
        panel.learn = None;
    }
    pub(crate) fn sync_controller_profile(&mut self) {
        let panel = &self.tools.surface;
        let next = bindings::active_profile(self.doc.source.as_deref()).ok();
        if panel.profile != next {
            if panel.profile.is_none() {
                self.tools.surface.profile = next;
                return;
            }
            let same = panel
                .profile
                .as_ref()
                .zip(next.as_ref())
                .is_some_and(|(a, b)| a.id == b.id);
            self.cancel_instrument();
            if same {
                let panel = &mut self.tools.surface;
                panel.learn = None;
                if !next
                    .as_ref()
                    .is_some_and(|p| p.controls.iter().any(|c| c.id == panel.pointer.control))
                {
                    panel.pointer = Default::default();
                }
            } else {
                self.reset_controller();
            }
            self.tools.surface.profile = next;
        }
    }
}
