use super::*;

/// View preferences only. Clean view masks the current choices and never
/// modifies the project, capture, selection, camera or undo stack.
#[derive(Default)]
pub(crate) struct Layers {
    pub clean: bool,
    lamps_off: bool,
    helpers_off: bool,
    labels_off: bool,
    guides_off: bool,
    gizmos_off: bool,
    pub grid_off: bool,
}
impl Layers {
    pub fn lamps(&self) -> bool {
        !self.clean && !self.lamps_off
    }
    pub fn helpers(&self) -> bool {
        !self.clean && !self.helpers_off
    }
    pub fn labels(&self) -> bool {
        !self.clean && !self.labels_off
    }
    pub fn guides(&self) -> bool {
        !self.clean && !self.guides_off
    }
    pub fn gizmos(&self) -> bool {
        !self.clean && !self.gizmos_off
    }
}
impl Studio {
    pub(crate) fn layer_command(&mut self, key: &str) {
        if key == "clean" {
            self.stage_layers.clean = !self.stage_layers.clean;
            if self.stage_layers.clean {
                self.say("Clean Stage · Shift+H or Escape to restore")
            } else {
                self.say("Stage controls restored")
            }
            return;
        }
        self.stage_layers.clean = false;
        if key == "layers" {
            let l = &self.stage_layers;
            let grid = if self.builder_object_selected() {
                self.builder_grid_visible()
            } else {
                !l.grid_off
            };
            let mut rows = vec![];
            for (i, (name, label, on)) in [
                ("grid", "Grid", grid),
                ("lamps", "Lamps", l.lamps()),
                ("helpers", "Helpers", l.helpers()),
                ("labels", "Numbers", l.labels()),
                ("guides", "Guides", l.guides()),
                ("gizmos", "Gizmos", l.gizmos()),
            ]
            .into_iter()
            .enumerate()
            {
                rows.push((
                    format!("scene:{name}"),
                    format!(
                        "{} {label}    Alt+{}",
                        if on { "Hide" } else { "Show" },
                        i + 1
                    ),
                ));
            }
            rows.push(("scene:clean".into(), "Clean view    Shift+H".into()));
            self.menu(rows);
            return;
        }
        if key == "grid" && self.builder_object_selected() {
            self.builder_set_grid_visible(!self.builder_grid_visible());
            return;
        }
        let l = &mut self.stage_layers;
        let off = match key {
            "grid" => &mut l.grid_off,
            "lamps" => &mut l.lamps_off,
            "helpers" => &mut l.helpers_off,
            "labels" => &mut l.labels_off,
            "guides" => &mut l.guides_off,
            "gizmos" => &mut l.gizmos_off,
            _ => return,
        };
        *off = !*off;
        if !*off && key != "grid" {
            self.scenery.hide_handles = false
        }
    }
    pub(crate) fn layer_key(
        &mut self,
        k: &str,
        ctrl: bool,
        shift: bool,
        alt: bool,
        repeat: bool,
    ) -> bool {
        if self.desk.open || ctrl || self.popup.is_some() || self.stage.w < 1. || self.trace_mode {
            return false;
        }
        let over = self.stage.has(self.at)
            || self
                .layout
                .items
                .get(&self.nav.focus)
                .is_some_and(|x| matches!(x.as_str(), "Stage" | "Builder"))
            || self.focus.starts_with("builder:");
        if !over
            && !self.stage_layers.clean
            && !(self.builder_object_selected() && shift && k == "h")
        {
            return false;
        }
        let action = match (k, shift, alt) {
            ("h", true, false) => "scene:clean",
            ("1", false, true) => "scene:grid",
            ("2", false, true) => "scene:lamps",
            ("3", false, true) => "scene:helpers",
            ("4", false, true) => "scene:labels",
            ("5", false, true) => "scene:guides",
            ("6", false, true) => "scene:gizmos",
            ("w" | "e" | "r", false, false)
                if self.builder_object_selected() && !self.stage_layers.clean =>
            {
                match k {
                    "w" => "builder:tool:m",
                    "e" => "builder:tool:r",
                    _ => "builder:tool:s",
                }
            }
            _ => return false,
        };
        if !repeat {
            self.action(action)
        }
        true
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clean_view_restores_individual_choices() {
        let mut s = Studio::new();
        s.load_temple(true).unwrap();
        s.stage = rect(0., 0., 700., 500.);
        s.at = p(200., 200.);
        let before = s.doc.project.clone();
        s.key_event("4", false, false, true, false);
        assert!(!s.stage_layers.labels());
        s.key_event("h", false, true, false, false);
        assert!(s.stage_layers.clean && !s.stage_layers.lamps());
        s.key("escape", false);
        assert!(!s.stage_layers.clean && s.stage_layers.lamps() && !s.stage_layers.labels());
        assert_eq!(s.doc.project, before);
    }
}
