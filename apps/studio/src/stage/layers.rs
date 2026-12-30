use super::*;

/// View preferences only. Clean view masks the current choices and never
/// modifies the project, capture, selection, camera or undo stack.
#[derive(Default, Clone, Copy)]
pub(crate) struct Layers {
    pub clean: bool,
    mode: Shading,
    presenting: bool,
    lamps_off: bool,
    helpers_off: bool,
    labels_off: bool,
    guides_off: bool,
    gizmos_off: bool,
    pub grid_off: bool,
    resolution: Resolution,
}

#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Shading {
    Diagram,
    Solid,
    #[default]
    Lighting,
}

impl Layers {
    pub fn shading(&self) -> Shading {
        if self.clean && self.presenting {
            Shading::Lighting
        } else {
            self.mode
        }
    }
    pub fn lit(&self) -> bool {
        self.shading() == Shading::Lighting
    }
    pub fn mode_name(&self) -> &'static str {
        if self.clean && self.presenting {
            return "Presentation";
        }
        match self.mode {
            Shading::Diagram => "Diagram",
            Shading::Solid => "Solid",
            Shading::Lighting => "Lighting",
        }
    }
}

#[derive(Default, Clone, Copy)]
enum Resolution {
    #[default]
    Automatic,
    Full,
    Economy,
}

#[derive(Clone, Copy)]
pub(crate) struct StageView {
    camera: Camera,
    fitted: Option<(P, Camera)>,
    layers: Layers,
    ambient: f32,
    hide_handles: bool,
}
impl Default for StageView {
    fn default() -> Self {
        Self {
            camera: Camera::default(),
            fitted: None,
            layers: Layers::default(),
            ambient: 0.25,
            hide_handles: false,
        }
    }
}
impl Studio {
    pub(crate) fn can_split_monitor(&self) -> bool {
        !self.desk.open
            && !self.trace_mode
            && !crate::phone::compact(self.size)
            && self.layout.kind(self.selection_ui.camera) == Some("Stage")
    }
    pub(crate) fn split_monitor(&mut self) -> Result<(), String> {
        if !self.can_split_monitor() {
            return Err("Open a desktop Stage in live preview first".into());
        }
        let mut view = self.stage_view();
        view.layers.clean = true;
        view.layers.presenting = true;
        let source = self.selection_ui.camera;
        let side = if self.stage.w >= self.stage.h { 1 } else { 3 };
        let next = self
            .layout
            .split_registered_widget(source, side, "Stage", &[])?;
        self.nav.windows.keep(source);
        self.selection_ui.cameras.insert(next, view);
        self.say("Clean view added · Shift+H over that view restores controls");
        Ok(())
    }
    pub(crate) fn stage_view(&self) -> StageView {
        StageView {
            camera: self.camera,
            fitted: self.scenery.fitted,
            layers: self.stage_layers,
            ambient: self.ambient,
            hide_handles: self.scenery.hide_handles,
        }
    }
    pub(crate) fn use_stage_view(&mut self, view: StageView) {
        self.camera = view.camera;
        self.scenery.fitted = view.fitted;
        self.stage_layers = view.layers;
        self.ambient = view.ambient;
        self.scenery.hide_handles = view.hide_handles;
    }
    pub(crate) fn stage_scale(&self) -> f32 {
        match self.stage_layers.resolution {
            Resolution::Automatic => self.display.scene,
            Resolution::Full => 1.,
            Resolution::Economy => self.display.scene.min(0.5),
        }
    }
    pub(crate) fn stage_resolution(&mut self, key: &str) {
        use Resolution::*;
        self.stage_layers.resolution = match key {
            "res-auto" => Automatic,
            "res-full" => Full,
            "res-eco" => Economy,
            _ => {
                let current = self.stage_layers.resolution;
                self.menu(
                    [
                        (
                            "scene:res-auto",
                            "Follow display quality",
                            matches!(current, Automatic),
                        ),
                        ("scene:res-full", "Full resolution", matches!(current, Full)),
                        (
                            "scene:res-eco",
                            "Economy · up to 50%",
                            matches!(current, Economy),
                        ),
                    ]
                    .map(|(key, label, active)| {
                        (
                            key.into(),
                            if active {
                                format!("✓ {label}")
                            } else {
                                label.into()
                            },
                        )
                    })
                    .to_vec(),
                );
                return;
            }
        };
    }
    pub(crate) fn stage_mode(&mut self, key: &str) {
        if key == "mode" {
            let current = self.stage_layers.mode_name();
            let rows = [
                ("diagram", "Diagram", 7),
                ("solid", "Solid", 8),
                ("lighting", "Lighting", 9),
                ("presentation", "Presentation", 0),
            ]
            .map(|(k, label, n)| {
                (
                    format!("scene:{k}"),
                    format!(
                        "{}{label}    Alt+{n}",
                        if label == current { "✓ " } else { "" }
                    ),
                )
            });
            self.menu(rows.to_vec());
            return;
        }
        self.trace_mode = false;
        let l = &mut self.stage_layers;
        l.presenting = key == "presentation";
        l.clean = l.presenting;
        if l.presenting {
            self.say("Presentation · Escape or Shift+H to restore");
            return;
        }
        l.mode = match key {
            "diagram" => Shading::Diagram,
            "solid" => Shading::Solid,
            _ => Shading::Lighting,
        };
    }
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
            self.stage_layers.presenting = false;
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
        if ((shift && k == "h")
            || (alt && matches!(k, "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "0"))
            || matches!(k, "w" | "e" | "r"))
            && let Some(h) = self.canvas.find(self.at)
            && self.layout.kind(h.pane) == Some("Stage")
        {
            self.camera_for(h.pane);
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
            ("7", false, true) => "scene:diagram",
            ("8", false, true) => "scene:solid",
            ("9", false, true) => "scene:lighting",
            ("0", false, true) => "scene:presentation",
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
    fn editing_modes_are_per_pane_and_presentation_restores_the_editor() {
        let mut s = Studio::new();
        s.load_temple(true).unwrap();
        let size = p(1640., 900.);
        s.frame(size);
        let baseline = s.doc.project.clone();
        let undo = s.undo.len();
        let camera = s.camera;
        s.at = s.stage.center();
        s.stage_action("dark");
        s.stage_action("grid");
        let grid = s.stage_layers.grid_off;
        for (digit, label) in [
            ("7", "Diagram"),
            ("8", "Solid"),
            ("9", "Lighting"),
            ("7", "Diagram"),
            ("0", "Presentation"),
        ] {
            assert!(s.layer_key(digit, false, false, true, false));
            assert_eq!(s.stage_layers.mode_name(), label);
            assert_eq!(s.stage_layers.clean, digit == "0");
            assert!(s.camera == camera);
        }
        s.stage_action("clean");
        assert_eq!(s.stage_layers.mode_name(), "Diagram");
        s.stage_action("clean");
        assert!(!s.stage_layers.lit());
        s.stage_action("clean");
        s.action("scene:monitor");
        s.frame(size);
        assert_eq!(s.stage_layers.mode_name(), "Diagram");
        assert_eq!(s.mirrors[0].1.layers.mode_name(), "Presentation");
        assert!(s.mirrors[0].1.layers.lit());
        assert_eq!(s.stage_layers.grid_off, grid);
        assert_eq!(s.ambient, 0.);
        assert_eq!(s.undo.len(), undo);
        assert_eq!(s.doc.project, baseline);
    }
    #[test]
    fn split_monitor_copies_the_camera_without_replacing_the_editor() {
        let mut s = Studio::new();
        s.load_temple(true).unwrap();
        let size = p(1640., 900.);
        s.frame(size);
        let original = s.doc.project.clone();
        s.camera.yaw += 0.45;
        s.stage_action("day");
        let camera = s.camera;
        let id = s.layout.next;
        s.action("scene:monitor");
        s.frame(size);
        assert_eq!(s.layout.kind(id), Some("Stage"));
        assert!(!s.stage_layers.clean);
        assert_eq!(s.mirrors.len(), 1);
        let view = s.mirrors[0].1;
        assert!(view.layers.clean && view.camera == camera);
        assert_eq!(view.ambient, 1.);
        assert_eq!(s.doc.project, original);
    }
    #[test]
    fn clean_monitor_and_editing_stage_keep_independent_views() {
        let mut s = Studio::new();
        s.load_temple(true).unwrap();
        s.layout.items.insert(5, "Stage".into());
        let size = p(1750., 980.);
        s.frame(size);
        assert_eq!(s.selection_ui.camera, 2);
        let before = s.doc.project.clone();
        let original = s.camera;
        let hit = |s: &Studio, pane, key: &str| {
            s.canvas
                .hits
                .iter()
                .find(|h| h.pane == pane && h.key == key)
                .unwrap()
                .r
                .center()
        };
        let secondary = hit(&s, 5, "orbit");
        let primary = hit(&s, 2, "orbit");
        s.wheel(secondary, p(0., 100.), false);
        assert_eq!(s.selection_ui.camera, 5);
        assert!(s.stage.has(secondary));
        let second = s.camera;
        s.stage_action("grid");
        s.stage_action("dark");
        s.stage_action("res-eco");
        s.stage_action("clean");
        s.frame(size);
        assert!(s.stage_layers.clean && !s.builder_grid_visible());
        assert!(s.stage_scale() <= 0.5);
        assert!(
            s.canvas
                .hits
                .iter()
                .any(|h| h.pane == 2 && h.key == "scene:grid")
        );
        assert!(
            !s.canvas
                .hits
                .iter()
                .any(|h| h.pane == 5 && h.key == "scene:grid")
        );
        s.wheel(primary, p(0., -90.), false);
        assert_eq!(s.selection_ui.camera, 2);
        assert!(s.stage.has(primary));
        assert!(s.camera.distance > original.distance);
        assert!(s.builder_grid_visible() && !s.stage_layers.clean);
        assert_eq!(s.ambient, 0.25);
        s.stage_action("res-full");
        s.frame(size);
        assert_eq!(s.stage_scale(), 1.);
        assert_eq!(s.mirrors.len(), 1);
        let mirror = s.mirrors[0].1;
        assert!(mirror.layers.clean && mirror.layers.grid_off);
        assert_eq!(mirror.ambient, 0.);
        assert!(mirror.camera == second);
        s.camera_for(5);
        s.key("escape", false);
        assert!(!s.stage_layers.clean && !s.builder_grid_visible());
        assert_eq!(s.doc.project, before);
    }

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
