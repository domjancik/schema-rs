//! A desktop review is a fixed text selection, independent of project export.
use super::*;
use std::{
    io::Write,
    path::{Path, PathBuf},
};

pub(super) struct Review {
    rows: Vec<String>,
    selected: Vec<bool>,
}

impl Review {
    fn snapshot(s: &Studio) -> Result<Self, String> {
        if !s.extension_enabled("schema.stagehand") || !s.extension_enabled("schema.sharing") {
            return Err("Enable Share and Stagehand first".into());
        }
        let rows: Vec<_> = s
            .review_turns()
            .into_iter()
            .map(|[prompt, reply, status]| {
                let mut text = format!("You\n{prompt}\n\nStagehand · {status}\n{reply}");
                crate::stagehand::mask_text(&mut text);
                text
            })
            .collect();
        let mut selected = vec![false; rows.len()];
        *selected
            .last_mut()
            .ok_or("No completed exchanges to share")? = true;
        Ok(Self { rows, selected })
    }

    fn text(&self) -> Result<String, String> {
        let text = self
            .rows
            .iter()
            .zip(&self.selected)
            .filter_map(|(text, on)| on.then_some(text.as_str()))
            .collect::<Vec<_>>()
            .join("\n\n");
        if text.is_empty() {
            return Err("Select at least one exchange".into());
        }
        Ok(text)
    }

    fn save(&self, folder: &Path) -> Result<PathBuf, String> {
        let text = self.text()?;
        let path = folder.join(format!("stagehand-{}.txt", crate::storage::new_id()?));
        std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
        let mut file = std::fs::File::create_new(&path).map_err(|e| e.to_string())?;
        if let Err(err) = file
            .write_all(text.as_bytes())
            .and_then(|_| file.sync_all())
        {
            drop(file);
            let _ = std::fs::remove_file(&path);
            return Err(err.to_string());
        }
        Ok(path)
    }

    pub(super) fn panel(&self, c: &mut Canvas, r: Box2, offset: f32) -> f32 {
        let mut y = -offset;
        let mut row = |h: f32| {
            let q = r.part(0., y, r.w, h);
            y += h + 4.;
            q
        };
        let count = self.selected.iter().filter(|&&v| v).count();
        c.btn(
            row(32.),
            "cloud:review:close",
            "Back to project sharing",
            false,
        );
        c.label(row(26.), "Share chat only", 15., WHITE);
        if count > 0 {
            c.btn(
                row(32.),
                "cloud:review:save",
                &format!("Save selected text ({count})"),
                true,
            );
        } else {
            c.label(row(32.), "Select an exchange to save", 12., DIM);
        }
        c.btn(
            row(32.),
            "cloud:review:all",
            if count == self.rows.len() {
                "Clear all"
            } else {
                "Select all"
            },
            false,
        );
        // The button opening this view sits here. A second click must
        // neither save the file nor expand the selection.
        c.label(row(22.), "Plain text in the saves folder", 12., DIM);
        c.label(
            row(22.),
            "Check for private details before saving.",
            12.,
            GOLD,
        );
        for (i, text) in self.rows.iter().enumerate().rev() {
            let on = self.selected[i];
            let state = if on { "Included" } else { "Include" };
            c.btn(
                row(32.),
                format!("cloud:review:{i}"),
                &format!("{state} · Exchange {}", i + 1),
                on,
            );
            for line in
                ui_core::interaction::wrap(text, (r.w - 6.).max(32.), |s| panel_kit::width(s, 12.))
            {
                // Already wrapped by glyph width. A label would shorten it
                // again by character count and hide part of the export.
                c.text(row(16.).at(), line, 12., if on { WHITE } else { DIM });
            }
        }
        y
    }
}

impl Studio {
    pub(super) fn desktop_chat_review(&mut self, op: &str) -> Result<(), String> {
        if op == "review:close" {
            self.dismiss_chat_review();
            return Ok(());
        }
        let current = Review::snapshot(self).inspect_err(|_| self.dismiss_chat_review())?;
        if op == "review" {
            self.cloud.review = Some(current);
            return Ok(());
        }
        let review = self
            .cloud
            .review
            .as_mut()
            .ok_or("Open Share chat only first")?;
        if review.rows != current.rows {
            self.dismiss_chat_review();
            return Err("Conversation changed. Review it again before saving.".into());
        }
        match op {
            "review:all" => {
                let select = !review.selected.iter().all(|&v| v);
                review.selected.fill(select);
            }
            "review:save" => {
                let path = review.save(Path::new("saves"))?;
                self.dismiss_chat_review();
                self.say(format!("Saved {}", path.display()));
            }
            _ => {
                let selected = op
                    .strip_prefix("review:")
                    .and_then(|s| s.parse::<usize>().ok())
                    .and_then(|i| review.selected.get_mut(i))
                    .ok_or("Choose an exchange")?;
                *selected = !*selected;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picker_shows_every_word_even_for_narrow_glyphs() {
        let text = "iii ".repeat(40);
        let mut canvas = Canvas::default();
        Review {
            rows: vec![text.clone()],
            selected: vec![true],
        }
        .panel(&mut canvas, rect(0., 0., 320., 800.), 0.);
        let shown = canvas
            .ops
            .iter()
            .filter_map(|op| match op {
                Shape::Text(_, line, _, _, _) if line.starts_with("iii") => Some(line.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join(" ");
        assert_eq!(shown, text.trim());
    }

    #[test]
    fn desktop_review_exports_only_the_visible_selection() {
        let mut s = Studio::new();
        assert!(s.cloud_action("review").is_err());
        for color in ["blue", "amber"] {
            s.stagehand_submit(&format!("Make all lights pulse {color}"))
                .unwrap();
            s.stagehand_action("apply").unwrap();
        }
        s.stagehand_submit("Place a column").unwrap();
        let before = s.doc.project.clone();
        let depth = s.undo.len();
        s.projects.portable_chat = true;
        let area = rect(0., 0., 320., 800.);
        let mut share = Canvas::default();
        s.cloud_panel(&mut share, area, 0.);
        let open = share
            .hits
            .iter()
            .find(|h| h.key == "cloud:review")
            .unwrap()
            .r;
        s.cloud_action("review").unwrap();
        let mut canvas = Canvas::default();
        s.cloud_panel(&mut canvas, area, 0.);
        assert!(
            canvas
                .hits
                .iter()
                .all(|h| h.r.y + h.r.h <= open.y || h.r.y >= open.y + open.h)
        );
        for key in ["cloud:review:0", "cloud:review:1", "cloud:review:save"] {
            assert!(canvas.hits.iter().any(|h| h.key == key));
        }
        let review = s.cloud.review.as_ref().unwrap();
        let folder = std::env::temp_dir().join(crate::storage::new_id().unwrap());
        let path = review.save(&folder).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(folder).unwrap();
        assert_eq!(text, review.rows[1]);
        assert!(text.contains("pulse amber"));
        assert!(!text.contains("pulse blue") && !text.contains("Place a column"));
        s.cloud_action("review:all").unwrap();
        let both = s.cloud.review.as_ref().unwrap().text().unwrap();
        assert!(both.find("pulse blue").unwrap() < both.find("pulse amber").unwrap());
        s.cloud_action("review:all").unwrap();
        assert!(s.cloud.review.as_ref().unwrap().text().is_err());
        s.cloud_action("review:0").unwrap();
        assert!(
            s.cloud
                .review
                .as_ref()
                .unwrap()
                .text()
                .unwrap()
                .contains("pulse blue")
        );
        assert_eq!(s.doc.project, before);
        assert_eq!(s.undo.len(), depth);
        assert!(s.projects.portable_chat);
        assert!(s.stagehand_action("apply").is_err());
        s.stagehand_action("once").unwrap();
        s.stagehand_action("apply").unwrap();
        assert!(s.cloud_action("review:0").is_err());
        assert!(s.cloud.review.is_none());
        s.cloud_action("review").unwrap();
        s.set_extension_enabled("schema.stagehand", false).unwrap();
        assert!(s.cloud.review.is_none());
        assert!(s.cloud_action("review").is_err());
    }
}
