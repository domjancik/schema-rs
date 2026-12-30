//! Commands have stable action IDs. Adapters supply discrete triggers, never
//! executable action strings. Editor and Perform intentionally reuse Space.
use crate::*;
pub const EDIT: u8 = 1;
pub const SHOW: u8 = 2;
pub const LIVE: u8 = 4;
pub(crate) const STAGE: u8 = 8;
const DESK: u8 = SHOW | LIVE;
const ALL: u8 = EDIT | DESK;
const PREF: &str = "bindings-v1";
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Trigger {
    Key(String),
    Signal { source: String, address: String },
}
impl Trigger {
    pub fn chord(key: &str, primary: bool, shift: bool, alt: bool) -> Option<Self> {
        let name = match key {
            " " | "space" => "Space".into(),
            "arrowleft" => "ArrowLeft".into(),
            "arrowright" => "ArrowRight".into(),
            "delete" => "Delete".into(),
            "insert" => "Insert".into(),
            "backspace" => "Backspace".into(),
            "home" => "Home".into(),
            "end" => "End".into(),
            "pageup" => "PageUp".into(),
            "pagedown" => "PageDown".into(),
            k if k.chars().count() == 1 && !k.chars().next()?.is_control() => k.to_uppercase(),
            k if k
                .strip_prefix('f')
                .and_then(|n| n.parse::<u8>().ok())
                .is_some_and(|n| (1..=24).contains(&n)) =>
            {
                k.to_uppercase()
            }
            _ => return None,
        };
        Some(Self::Key(format!(
            "{}{}{}{}",
            if primary { "Ctrl+" } else { "" },
            if alt { "Alt+" } else { "" },
            if shift { "Shift+" } else { "" },
            name
        )))
    }
    pub fn label(&self) -> String {
        match self {
            Self::Key(k) if crate::host::apple_keyboard() => {
                k.replace("Ctrl+", "Cmd+").replace("Alt+", "Option+")
            }
            Self::Key(k) => k.clone(),
            Self::Signal { source, address } => format!("{source} {address}"),
        }
    }
    pub fn valid(&self) -> bool {
        match self {
            Self::Signal { source, address } => !source.is_empty() && !address.is_empty(),
            Self::Key(k) => {
                if matches!(
                    k.as_str(),
                    "Alt+F4"
                        | "Ctrl+W"
                        | "Ctrl+T"
                        | "Ctrl+N"
                        | "Ctrl+L"
                        | "Ctrl+R"
                        | "Ctrl+Shift+T"
                        | "Ctrl+Shift+W"
                        | "Ctrl+Shift+N"
                        | "Ctrl+Shift+R"
                        | "Ctrl+Shift+I"
                        | "Ctrl+Shift+J"
                        | "Ctrl+Shift+C"
                        | "F5"
                        | "F6"
                        | "F11"
                        | "F12"
                        | "PageUp"
                        | "PageDown"
                ) {
                    return false;
                }
                let mut rest = k.as_str();
                let mut strip = |s: &str| {
                    if let Some(v) = rest.strip_prefix(s) {
                        rest = v;
                        true
                    } else {
                        false
                    }
                };
                let (primary, alt, shift) = (strip("Ctrl+"), strip("Alt+"), strip("Shift+"));
                Self::chord(&rest.to_lowercase(), primary, shift, alt).as_ref() == Some(self)
            }
        }
    }
}
pub struct Entry {
    pub id: String,
    pub name: String,
    pub group: &'static str,
    pub scope: u8,
    pub defaults: Vec<Trigger>,
    pub keywords: String,
}
impl Entry {
    pub(crate) fn panel(name: &str) -> Self {
        Self {
            id: format!("open:{name}"),
            name: format!("Open {name}"),
            group: "Widgets",
            scope: EDIT,
            defaults: Vec::new(),
            keywords: format!("open {} widgets panel extension", name.to_lowercase()),
        }
    }
    pub fn context(&self) -> &'static str {
        match self.scope {
            STAGE => "Stage",
            3 => "Editor + Show",
            EDIT => "Editor",
            LIVE => "Perform",
            DESK => "Show",
            _ => "Global",
        }
    }
    // The established Stage defaults intentionally share W/E/R and Shift+H
    // with editor commands. New assignments still require conflict review.
    fn overlaps(&self, other: &Self, key: &Trigger) -> bool {
        self.scope & other.scope != 0
            || ((self.scope | other.scope) & (EDIT | STAGE) == EDIT | STAGE
                && (self.scope == STAGE || other.scope == STAGE)
                && !(self.defaults.contains(key) && other.defaults.contains(key)))
    }
}
pub fn catalog() -> &'static [Entry] {
    static INDEX: std::sync::OnceLock<Vec<Entry>> = std::sync::OnceLock::new();
    INDEX.get_or_init(|| {
        let mut entries = vec![];
        let mut add =
            |id: &str, name: &str, group: &'static str, scope: u8, keys: &str, more: &str| {
                entries.push(Entry {
                    id: id.into(),
                    name: name.into(),
                    group,
                    scope,
                    keywords: format!("{name} {group} {more}").to_lowercase(),
                    defaults: keys
                        .split_whitespace()
                        .map(|k| Trigger::Key(k.into()))
                        .collect(),
                })
            };
        for (id, name, group, scope, keys, more) in [
            (
                "bindings",
                "Keyboard shortcuts",
                "Settings",
                ALL,
                "Ctrl+,",
                "preferences mapping bindings hotkeys settings remap",
            ),
            (
                "extensions",
                "Manage extensions",
                "Settings",
                ALL,
                "",
                "enable disable widgets plugins builder stagehand sharing",
            ),
            (
                "display",
                "UI scale & quality",
                "Settings",
                ALL,
                "",
                "display performance font size resolution economy mobile",
            ),
            (
                "display:up",
                "Increase UI scale",
                "Settings",
                ALL,
                "Ctrl+Alt+=",
                "larger interface",
            ),
            (
                "display:down",
                "Decrease UI scale",
                "Settings",
                ALL,
                "Ctrl+Alt+-",
                "smaller interface",
            ),
            (
                "display:100",
                "Reset UI scale",
                "Settings",
                ALL,
                "Ctrl+Alt+0",
                "size default",
            ),
            (
                "display:0",
                "Fit desktop",
                "Settings",
                ALL,
                "",
                "full layout mobile interface",
            ),
            (
                "field:query",
                "Find a Block",
                "Stack",
                EDIT,
                "/",
                "search library",
            ),
            (
                "save",
                "Save project",
                "Project",
                ALL,
                "Ctrl+S",
                "snapshot backup",
            ),
            (
                "op:open",
                "Open Show",
                "Workspace",
                EDIT,
                "",
                "operator console",
            ),
            (
                "op:graph",
                "Return to Stack",
                "Show",
                DESK,
                "",
                "editor graph",
            ),
            (
                "op:go",
                "GO · Next cue",
                "Perform",
                LIVE,
                "Space",
                "advance",
            ),
            ("op:back", "Previous cue", "Perform", LIVE, "", "back"),
            ("op:hold", "Hold follow", "Perform", LIVE, "", "stop"),
            (
                "field:op:Search",
                "Find fixtures",
                "Show",
                DESK,
                "/",
                "selection filter search",
            ),
            (
                "op:release",
                "Release selection",
                "Show",
                DESK,
                "",
                "manual override",
            ),
            ("fit", "Fit Stack", "Stack", EDIT, "F", "center reset zoom"),
            ("home", "Fit scene", "Stage", ALL, "", "camera fit"),
            (
                "tx:output:stop",
                "Stop local output",
                "Playback",
                ALL,
                "",
                "stop sending hardware Art-Net Open DMX",
            ),
            ("quick", "Quick edit", "Block", EDIT, "E", "parameters"),
            (
                "exchange",
                "Exchange Block",
                "Block",
                EDIT,
                "Shift+E",
                "replace swap change type",
            ),
            (
                "guide",
                "Contextual Block help",
                "Block",
                EDIT,
                "F1 Ctrl+/",
                "reference options parameters examples",
            ),
            (
                "contextedit",
                "Edit selected Block",
                "Block",
                EDIT,
                "Alt+E",
                "inline inspector smart",
            ),
            (
                "keystack",
                "Focus selected Block",
                "Stack",
                EDIT,
                "Alt+B",
                "keyboard navigate",
            ),
            (
                "keymove",
                "Move selected Block or branch",
                "Stack",
                EDIT,
                "Alt+M",
                "keyboard drag drop",
            ),
            (
                "keyinsert",
                "Add input to selected Block",
                "Stack",
                EDIT,
                "Insert I",
                "connector insert",
            ),
            (
                "keywrap",
                "Wrap selected Block",
                "Stack",
                EDIT,
                "Shift+Insert Shift+I",
                "below connector",
            ),
            (
                "nextpane",
                "Focus next panel",
                "Workspace",
                ALL,
                "F2 ]",
                "keyboard navigation",
            ),
            (
                "prevpane",
                "Focus previous panel",
                "Workspace",
                ALL,
                "Shift+F2 [",
                "keyboard navigation",
            ),
            (
                "arrange",
                "Arrange focused panel",
                "Workspace",
                EDIT,
                "Alt+P",
                "move resize split detach dock keyboard",
            ),
            ("drivers", "Toggle inline drivers", "Stack", EDIT, "D", ""),
            (
                "inlinelayers",
                "Toggle inline layers",
                "Stack",
                EDIT,
                "",
                "",
            ),
            (
                "blockshape",
                "Toggle Wide / Square Blocks",
                "Stack",
                EDIT,
                "",
                "layout size aspect ratio",
            ),
            (
                "inline",
                "Toggle inline editing",
                "Stack",
                EDIT,
                "",
                "parameters",
            ),
            (
                "pause",
                "Pause or resume",
                "Playback",
                EDIT | SHOW,
                "Space",
                "engine",
            ),
            (
                "black",
                "Toggle blackout",
                "Playback",
                ALL,
                "",
                "release output",
            ),
            (
                "palette",
                "Command palette",
                "Workspace",
                ALL,
                "Ctrl+K",
                "actions commands",
            ),
            ("undo", "Undo", "Edit", ALL, "Ctrl+Z", ""),
            ("redo", "Redo", "Edit", ALL, "Ctrl+Y Ctrl+Shift+Z", ""),
            (
                "load",
                "Reopen saved project",
                "Project",
                ALL,
                "Ctrl+O",
                "open load",
            ),
            (
                "checkpoint",
                "Name a checkpoint",
                "Project",
                EDIT,
                "",
                "history",
            ),
            (
                "nav:back",
                "Go back",
                "Workspace",
                EDIT,
                "Alt+ArrowLeft Ctrl+[",
                "previous",
            ),
            (
                "nav:forward",
                "Go forward",
                "Workspace",
                EDIT,
                "Alt+ArrowRight Ctrl+]",
                "next",
            ),
            ("layoutsave", "Save layout", "Workspace", EDIT, "", ""),
            ("layoutload", "Restore layout", "Workspace", EDIT, "", ""),
            (
                "help",
                "Help",
                "Workspace",
                ALL,
                "",
                "guide selected block input output show stack",
            ),
            ("reset", "Reset layout", "Workspace", EDIT, "", "default"),
            (
                "reduce",
                "Toggle reduced motion",
                "Settings",
                ALL,
                "R",
                "animation accessibility",
            ),
            ("widgets", "Add widget", "Workspace", EDIT, "", "panel"),
            (
                "maximize",
                "Maximize or restore panel",
                "Workspace",
                EDIT,
                "Shift+Space",
                "widget expand solo fullscreen zoom",
            ),
            ("zoom:in", "Zoom in", "Stack", EDIT, "", ""),
            ("zoom:out", "Zoom out", "Stack", EDIT, "", ""),
            (
                "one",
                "Toggle Block or branch",
                "Stack",
                EDIT,
                "B",
                "move single",
            ),
            ("copy", "Copy branch", "Block", EDIT, "Ctrl+C", ""),
            ("copy:one", "Copy Block", "Block", EDIT, "", "single"),
            ("cut", "Cut branch", "Block", EDIT, "Ctrl+X", ""),
            ("paste", "Paste input", "Block", EDIT, "Ctrl+V", "clipboard"),
            (
                "duplicate",
                "Duplicate branch",
                "Block",
                EDIT,
                "Ctrl+D",
                "clone",
            ),
            (
                "bypass",
                "Bypass or enable Block",
                "Block",
                EDIT,
                "",
                "disable",
            ),
            (
                "blockmenu",
                "Block actions",
                "Block",
                EDIT,
                "Shift+F10 Shift+M",
                "context menu",
            ),
            (
                "remove",
                "Remove branch",
                "Block",
                EDIT,
                "Delete Backspace",
                "delete",
            ),
            (
                "remove:one",
                "Remove Block",
                "Block",
                EDIT,
                "",
                "delete single",
            ),
            ("addlayer", "Add layer", "Layers", EDIT, "", "new"),
            (
                "applygroups",
                "Apply stack to groups",
                "Layers",
                EDIT | SHOW,
                "",
                "copy layer fixtures selection",
            ),
            (
                "removelayer",
                "Remove or clear layer",
                "Layers",
                EDIT,
                "",
                "delete stack slot",
            ),
            (
                "enable",
                "Toggle layer",
                "Layers",
                EDIT,
                "",
                "enable disable",
            ),
            ("maphome", "Fit fixture map", "Rig", EDIT, "", ""),
            (
                "scene:menu",
                "Scenery options",
                "Stage",
                ALL,
                "",
                "glb geometry",
            ),
            (
                "scene:load",
                "Load scenery",
                "Stage",
                ALL,
                "",
                "glb replace import model",
            ),
            (
                "scene:clear",
                "Clear scenery",
                "Stage",
                ALL,
                "",
                "glb remove model",
            ),
            (
                "scene:handles",
                "Toggle setup handles",
                "Stage",
                ALL,
                "",
                "",
            ),
            (
                "scene:views",
                "Stage views",
                "Stage",
                ALL,
                "",
                "camera cube",
            ),
            (
                "scene:iso",
                "Isometric view",
                "Stage",
                ALL,
                "",
                "camera iso",
            ),
            (
                "scene:ortho",
                "Orthographic projection",
                "Stage",
                ALL,
                "",
                "camera parallel",
            ),
            (
                "scene:perspective",
                "Perspective projection",
                "Stage",
                ALL,
                "",
                "camera",
            ),
            (
                "scene:diagram",
                "Diagram view",
                "Stage",
                ALL | STAGE,
                "Alt+7",
                "geometry wireframe edges",
            ),
            (
                "scene:solid",
                "Solid view",
                "Stage",
                ALL | STAGE,
                "Alt+8",
                "geometry clay",
            ),
            (
                "scene:lighting",
                "Lighting view",
                "Stage",
                ALL | STAGE,
                "Alt+9",
                "materials shadows",
            ),
            (
                "scene:presentation",
                "Presentation view",
                "Stage",
                ALL | STAGE,
                "Alt+0",
                "clean monitor",
            ),
            ("scene:back", "Back view", "Stage", ALL, "", "camera rear"),
            ("scene:left", "Left view", "Stage", ALL, "", "camera"),
            ("scene:right", "Right view", "Stage", ALL, "", "camera"),
            ("scene:bottom", "Bottom view", "Stage", ALL, "", "camera"),
            ("scene:front", "Front view", "Stage", ALL, "", "camera"),
            ("scene:plan", "Top view", "Stage", ALL, "", "camera plan"),
            (
                "scene:angle",
                "Reset perspective view",
                "Stage",
                ALL,
                "",
                "camera",
            ),
            (
                "reference",
                "Toggle light study",
                "Stage",
                ALL,
                "",
                "reference",
            ),
        ] {
            add(id, name, group, scope, keys, more);
        }
        for (id, name, key) in [
            ("builder:tool:m", "Move tool", "W"),
            ("builder:tool:r", "Rotate tool", "E"),
            ("builder:tool:s", "Scale or stretch tool", "R"),
            ("builder:direct", "Toggle drag to move", ""),
            ("scene:clean", "Toggle clean view", "Shift+H"),
            ("scene:grid", "Toggle grid", "Alt+1"),
            ("scene:lamps", "Toggle light markers", "Alt+2"),
            ("scene:helpers", "Toggle virtual fixtures", "Alt+3"),
            ("scene:labels", "Toggle labels", "Alt+4"),
            ("scene:guides", "Toggle light guides", "Alt+5"),
            ("scene:gizmos", "Toggle gizmos", "Alt+6"),
        ] {
            let more = if id.starts_with("builder:") {
                "builder transform gizmo"
            } else {
                "view layer visibility"
            };
            add(id, name, "Stage", STAGE, key, more);
        }
        #[cfg(not(target_arch = "wasm32"))]
        add(
            "share:settings",
            "Remote access",
            "Settings",
            EDIT,
            "",
            "phone tablet share lan network host node pin qr",
        );
        #[cfg(target_arch = "wasm32")]
        if !crate::host::studioInstalled() {
            add(
                "install",
                "Install Studio",
                "Settings",
                ALL,
                "",
                "pwa web app home screen desktop",
            );
        }
        for (id, name, keys) in [
            ("wheel", "Precision wheel", "W"),
            ("hand", "Handheld mode", "Shift+H"),
            ("driver", "Enter driver or return to owner", ""),
            ("parent", "Parent Block", ""),
            ("child", "Child Block", ""),
            ("left", "Previous Block in row", ""),
            ("right", "Next Block in row", ""),
            ("prev-fixture", "Previous fixture", "Shift+J"),
            ("next-fixture", "Next fixture", "Shift+K"),
            ("prev-layer", "Previous layer", "Shift+U"),
            ("next-layer", "Next layer", "Shift+O"),
            ("prev", "Previous parameter", "Shift+,"),
            ("next", "Next parameter", "Shift+."),
            ("minus", "Decrease parameter", ""),
            ("plus", "Increase parameter", ""),
            ("exact", "Enter precise value", ""),
            ("fine", "Toggle fine adjustment", ""),
            ("close", "Dismiss precision controls", ""),
        ] {
            add(
                &format!("dial:{id}"),
                name,
                "Navigation",
                EDIT,
                keys,
                "handheld wheel precision",
            );
        }
        for (i, name) in ["Patch", "Program", "Spatial", "Looks", "Perform"]
            .iter()
            .enumerate()
        {
            add(
                &format!("showtab:{i}"),
                &format!("Show · {name}"),
                "Operator",
                ALL,
                "",
                "open",
            )
        }
        add(
            "led",
            "LED shapes",
            "Fixtures",
            EDIT,
            "",
            "pixel map strip matrix grid ring arc frame helix chain extend",
        );
        for k in KINDS {
            add(
                &format!("open:{k}"),
                &format!("Open {k}"),
                "Widgets",
                EDIT,
                "",
                if k == "Node" {
                    "panel connect remote address host server sync"
                } else {
                    "panel"
                },
            )
        }
        entries
    })
}
#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Bindings(BTreeMap<String, Vec<Trigger>>);
impl Bindings {
    pub fn load() -> Self {
        if cfg!(test) {
            return Self::default();
        }
        store(PREF, None)
            .and_then(|s| serde_json::from_str::<Self>(&s).ok())
            .map(Self::preserve_shortcuts)
            .filter(|b| b.valid())
            .unwrap_or_default()
    }
    fn preserve_shortcuts(mut self) -> Self {
        // A pre-existing custom shortcut takes priority over a new default.
        // Keep any other keys for the command, including the original defaults.
        for e in catalog() {
            if self.0.contains_key(&e.id) || e.defaults.is_empty() {
                continue;
            }
            let available = e
                .defaults
                .iter()
                .filter(|key| {
                    !catalog().iter().any(|other| {
                        other.overlaps(e, key)
                            && self.0.get(&other.id).is_some_and(|keys| keys.contains(key))
                    })
                })
                .cloned()
                .collect();
            self.put(e, available);
        }
        self
    }
    pub fn save(&self) -> bool {
        if cfg!(test) {
            return true;
        }
        let raw = serde_json::to_string(self).unwrap();
        store(PREF, Some(&raw));
        store(PREF, None).as_deref() == Some(&raw)
    }
    pub fn triggers<'a>(&'a self, e: &'a Entry) -> &'a [Trigger] {
        self.0.get(&e.id).unwrap_or(&e.defaults)
    }
    pub fn hint(&self, id: &str) -> String {
        catalog()
            .iter()
            .find(|e| e.id == id)
            .and_then(|e| {
                let keys = self.triggers(e);
                if crate::host::apple_keyboard() && keys == e.defaults && keys.len() == 2 {
                    return keys.last();
                }
                keys.iter().find(|t| matches!(t, Trigger::Key(_)))
            })
            .map(Trigger::label)
            .unwrap_or_default()
    }
    pub fn tooltip(&self, id: &str, title: &str) -> String {
        let key = self.hint(id);
        if key.is_empty() {
            title.into()
        } else {
            format!("{title}  ·  {key}")
        }
    }
    pub fn resolve(&self, t: &Trigger, context: u8) -> Option<&'static str> {
        catalog()
            .iter()
            .find(|e| e.scope & context != 0 && self.triggers(e).contains(t))
            .map(|e| e.id.as_str())
    }
    fn valid(&self) -> bool {
        let mut used = BTreeMap::new();
        for e in catalog() {
            for t in self.triggers(e) {
                let mask = used.entry(t).or_insert(0u8);
                if !t.valid() || *mask & e.scope != 0 {
                    return false;
                }
                *mask |= e.scope;
            }
        }
        true
    }
    pub fn conflicts(&self, e: &Entry, next: &[Trigger]) -> Vec<&'static Entry> {
        catalog()
            .iter()
            .filter(|a| {
                a.id != e.id
                    && self
                        .triggers(a)
                        .iter()
                        .any(|t| next.contains(t) && a.overlaps(e, t))
            })
            .collect()
    }
    fn put(&mut self, e: &Entry, keys: Vec<Trigger>) {
        if keys == e.defaults {
            self.0.remove(&e.id);
        } else {
            self.0.insert(e.id.clone(), keys);
        }
    }
    pub fn changed(&self, e: &Entry, next: Vec<Trigger>, reassign: bool) -> Option<Self> {
        let mut result = self.clone();
        for other in self.conflicts(e, &next) {
            if !reassign {
                return None;
            }
            let mut old = self.triggers(other).to_vec();
            old.retain(|t| !next.contains(t) || !other.overlaps(e, t));
            result.put(other, old);
        }
        result.put(e, next);
        result.valid().then_some(result)
    }
}
impl Studio {
    pub fn context(&self) -> u8 {
        if !self.desk.open {
            EDIT
        } else if self.desk.tab == 4 {
            LIVE
        } else {
            SHOW
        }
    }
    pub fn trigger(&mut self, t: Trigger, repeat: bool) {
        if self.palette.is_some()
            || self.drag.is_some()
            || self.field.is_some()
            || self.selector.is_some()
            || self.picker.is_some()
            || self.popup.is_some()
            || self.browser.editing
            || self.stagehand.composing
        {
            return;
        }
        if let Some(id) = self.bindings.resolve(&t, self.context()) {
            // Default mode keys belong to the hovered Stage. Explicit global
            // remaps for these pre-existing commands still work elsewhere.
            if catalog()
                .iter()
                .any(|e| e.id == id && e.scope & STAGE != 0 && e.defaults.contains(&t))
            {
                return;
            }
            if !repeat || matches!(id, "zoom:in" | "zoom:out" | "dial:plus" | "dial:minus") {
                self.action(id)
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn entry(id: &str) -> &'static Entry {
        catalog().iter().find(|e| e.id == id).unwrap()
    }
    #[test]
    fn additional_panel_commands_are_local_to_the_palette() {
        let mut s = Studio::new();
        s.open_palette(false);
        s.palette
            .as_mut()
            .unwrap()
            .extra
            .push(Entry::panel("Notes"));
        s.filter_commands("open notes");
        let m = s.palette.as_ref().unwrap();
        assert_eq!(m.selected().unwrap().id, "open:Notes");
        assert!(!catalog().iter().any(|e| e.id == "open:Notes"));
        s.palette_action("settings");
        assert!(
            s.palette
                .as_ref()
                .unwrap()
                .rows
                .iter()
                .all(|&i| i < catalog().len())
        );
    }
    #[test]
    fn extension_commands_follow_active_panels_and_keep_manager_discoverable() {
        let mut s = Studio::new();
        for enabled in [false, true] {
            s.set_extension_enabled("schema.builder", enabled).unwrap();
            for settings in [false, true] {
                s.open_palette(settings);
                let visible = |key: &str| {
                    s.palette
                        .as_ref()
                        .unwrap()
                        .rows
                        .iter()
                        .any(|&i| catalog()[i].id == key)
                };
                assert_eq!(visible("open:Builder"), enabled);
                assert!(visible("open:Stagehand"));
                assert!(visible("extensions"));
                s.close_palette();
            }
        }
    }
    fn key(k: &str) -> Trigger {
        Trigger::Key(k.into())
    }
    #[test]
    fn stage_shortcuts_follow_settings_and_keep_the_editor_independent() {
        let mut s = Studio::new();
        s.build_layout();
        s.action("builder:add:box");
        s.frame(p(1540., 960.));
        let before = s.doc.project.clone();
        let depth = s.undo.len();
        s.at = s.stage.center();
        s.open_palette(true);
        s.filter_commands("rotate tool");
        assert_eq!(
            s.palette.as_ref().unwrap().selected().unwrap().id,
            "builder:tool:r"
        );
        s.key("enter", false);
        s.key_event("g", true, true, false, false);
        s.key("enter", false);
        s.close_palette();
        s.bindings = serde_json::from_str::<Bindings>(&serde_json::to_string(&s.bindings).unwrap())
            .unwrap()
            .preserve_shortcuts();
        assert!(s.bindings.valid());
        assert_eq!(s.bindings.resolve(&key("E"), EDIT), Some("quick"));
        assert_eq!(s.bindings.resolve(&key("E"), STAGE), None);
        assert_eq!(s.bindings.resolve(&key("Ctrl+Shift+G"), EDIT), None);
        s.key_event("g", true, true, false, false);
        assert_eq!(s.builder_transform_tool(), "r");
        s.frame(p(1540., 960.));
        let mut hits = 0;
        for h in s.canvas.hits.iter().filter(|h| h.key == "builder:tool:r") {
            assert!(
                h.label.contains(&key("Ctrl+Shift+G").label()),
                "{}",
                h.label
            );
            hits += 1;
        }
        assert!(hits >= 2);
        assert_eq!(s.doc.project, before);
        assert_eq!(s.undo.len(), depth);
        s.set_extension_enabled("schema.builder", false).unwrap();
        s.open_palette(true);
        let m = s.palette.as_ref().unwrap();
        assert!(
            m.rows
                .iter()
                .all(|&i| !m.entry(i).id.starts_with("builder:"))
        );
        assert!(m.rows.iter().any(|&i| m.entry(i).id == "scene:grid"));
    }
    #[test]
    fn stage_bindings_respect_existing_custom_keys_and_require_conflict_review() {
        let mut old = Bindings::default();
        old.put(entry("fit"), vec![key("Alt+1")]);
        let old = old.preserve_shortcuts();
        assert!(old.valid());
        assert_eq!(old.resolve(&key("Alt+1"), EDIT), Some("fit"));
        assert_eq!(old.resolve(&key("Alt+1"), STAGE), None);
        assert!(
            old.changed(entry("scene:grid"), vec![key("Ctrl+S")], false)
                .is_none()
        );
        assert!(
            old.changed(entry("scene:grid"), vec![key("W")], false)
                .is_none()
        );
        assert!(
            old.changed(entry("builder:tool:m"), vec![key("W")], false)
                .is_some()
        );
        let restored = old
            .changed(entry("scene:grid"), vec![key("Alt+1")], true)
            .unwrap();
        assert_eq!(restored.resolve(&key("Alt+1"), STAGE), Some("scene:grid"));
        assert_eq!(restored.resolve(&key("Alt+1"), EDIT), None);
    }
    #[test]
    fn defaults_are_unique_per_context_and_do_not_leak() {
        let b = Bindings::default();
        assert!(b.valid());
        assert_eq!(
            catalog()
                .iter()
                .map(|e| &e.id)
                .collect::<BTreeSet<_>>()
                .len(),
            catalog().len()
        );
        assert_eq!(b.resolve(&key("Space"), EDIT), Some("pause"));
        assert_eq!(b.resolve(&key("Space"), LIVE), Some("op:go"));
        assert_eq!(b.resolve(&key("/"), SHOW), Some("field:op:Search"));
        assert_eq!(b.resolve(&key("Ctrl+Shift+Z"), EDIT), Some("redo"));
        assert_eq!(b.resolve(&key("F"), LIVE), None);
        assert_eq!(b.resolve(&key("Ctrl+F"), EDIT), None);
        assert!(!key("Ctrl+W").valid());
    }
    #[test]
    fn compact_keyboard_aliases_respect_context_and_user_keys() {
        let mut b = Bindings::default();
        for (first, alt, id) in [
            ("Delete", "Backspace", "remove"),
            ("Insert", "I", "keyinsert"),
            ("Shift+Insert", "Shift+I", "keywrap"),
            ("F1", "Ctrl+/", "guide"),
            ("F2", "]", "nextpane"),
            ("Shift+F2", "[", "prevpane"),
            ("Shift+F10", "Shift+M", "blockmenu"),
            ("Alt+ArrowLeft", "Ctrl+[", "nav:back"),
            ("Alt+ArrowRight", "Ctrl+]", "nav:forward"),
        ] {
            assert_eq!(b.resolve(&key(alt), EDIT), Some(id));
            for scope in [EDIT, SHOW, LIVE] {
                assert_eq!(b.resolve(&key(first), scope), b.resolve(&key(alt), scope));
            }
        }
        b.put(entry("fit"), vec![key("I"), key("Ctrl+[")]);
        b.put(entry("remove"), vec![]);
        let b = b.preserve_shortcuts();
        assert!(b.valid());
        assert_eq!(b.resolve(&key("I"), EDIT), Some("fit"));
        assert_eq!(b.resolve(&key("Insert"), EDIT), Some("keyinsert"));
        assert_eq!(b.resolve(&key("Alt+ArrowLeft"), EDIT), Some("nav:back"));
        assert_eq!(b.resolve(&key("Backspace"), EDIT), None);
    }
    #[test]
    fn backspace_removes_one_branch_and_never_leaks_from_text_or_show() {
        let mut s = Studio::new();
        s.frame(p(1600., 960.));
        let before = s.doc.project.clone();
        s.key("backspace", false);
        assert_ne!(s.doc.project, before);
        let deleted = s.doc.project.clone();
        s.key_event("backspace", false, false, false, true);
        assert_eq!(s.doc.project, deleted);
        assert_eq!(s.undo.len(), 1);
        s.key("z", true);
        assert_eq!(s.doc.project, before);
        s.key("delete", false);
        assert_eq!(s.doc.project, deleted);
        s.key("z", true);
        s.action("field:name");
        s.key("x", false);
        s.key("backspace", false);
        assert!(s.field.as_ref().unwrap().text.is_empty());
        s.key("escape", false);
        s.key("/", false);
        s.key("i", false);
        assert_eq!(s.browser.filter.query, "i");
        s.key("backspace", false);
        assert_eq!(s.browser.filter.query, "");
        s.key("escape", false);
        s.key("k", true);
        s.palette_insert("a");
        s.key("backspace", false);
        assert_eq!(s.palette.as_ref().unwrap().query, "");
        s.key("escape", false);
        s.action("op:open");
        s.key("backspace", false);
        assert_eq!(s.doc.project, before);
        assert!(s.undo.is_empty());
    }
    #[test]
    fn maximize_default_respects_existing_user_shortcuts() {
        let default = Bindings::default();
        let trigger = key("Shift+Space");
        assert_eq!(default.resolve(&trigger, EDIT), Some("maximize"));
        assert_eq!(default.resolve(&trigger, LIVE), None);
        let mut old = Bindings::default();
        old.put(entry("fit"), vec![trigger.clone()]);
        let migrated = old.preserve_shortcuts();
        assert!(migrated.valid());
        assert_eq!(migrated.resolve(&trigger, EDIT), Some("fit"));
        assert!(migrated.hint("maximize").is_empty());
    }
    #[test]
    fn reassignment_is_explicit_and_preserves_secondary_shortcuts() {
        let b = Bindings::default();
        let e = entry("fit");
        assert!(b.changed(e, vec![key("Ctrl+Y")], false).is_none());
        let b = b.changed(e, vec![key("Ctrl+Y")], true).unwrap();
        assert_eq!(b.resolve(&key("Ctrl+Y"), EDIT), Some("fit"));
        assert_eq!(b.resolve(&key("Ctrl+Shift+Z"), EDIT), Some("redo"));
        assert!(b.resolve(&key("F"), EDIT).is_none());
        assert!(
            !serde_json::from_str::<Bindings>(r#"{"fit":[{"key":"Ctrl+S"}]}"#)
                .unwrap()
                .valid()
        );
    }
    #[test]
    fn keyboard_and_named_signals_share_one_routing_path() {
        let mut s = Studio::new();
        let t = Trigger::Signal {
            source: "test".into(),
            address: "pad/8".into(),
        };
        let b = s
            .bindings
            .changed(entry("drivers"), vec![t.clone(), key("D")], false)
            .unwrap();
        s.bindings = serde_json::from_str(&serde_json::to_string(&b).unwrap()).unwrap();
        let before = s.inline_drivers;
        s.trigger(t.clone(), false);
        assert_ne!(s.inline_drivers, before);
        s.trigger(t.clone(), true);
        assert_ne!(s.inline_drivers, before);
        s.key("d", false);
        assert_eq!(s.inline_drivers, before);
        s.action("field:name");
        s.trigger(t, false);
        s.key("d", false);
        assert_eq!(s.inline_drivers, before);
        assert_eq!(s.field.as_ref().unwrap().text, "d");
    }
    #[test]
    fn palette_is_modal_and_settings_leave_show_and_history_untouched() {
        let mut s = Studio::new();
        let before = s.doc.project.clone();
        s.frame(p(1440., 900.));
        s.key("k", true);
        s.palette_insert("stge");
        s.key("arrowleft", false);
        s.key("arrowleft", false);
        s.palette_insert("a");
        assert_eq!(s.palette.as_ref().unwrap().query, "stage");
        s.key("tab", false);
        assert!(s.palette.as_ref().unwrap().settings);
        s.filter_commands("fit stack");
        s.key("enter", false);
        s.key("s", true);
        assert_eq!(s.bindings.hint("save"), key("Ctrl+S").label());
        s.key("escape", false);
        assert_eq!(s.bindings.hint("fit"), "F");
        s.key("enter", false);
        s.key("tab", false);
        s.key_event("g", true, true, false, false);
        s.key("enter", false);
        assert_eq!(
            s.bindings.triggers(entry("fit")),
            &[key("F"), key("Ctrl+Shift+G")]
        );
        s.filter_commands("modified");
        assert_eq!(s.palette.as_ref().unwrap().selected().unwrap().id, "fit");
        s.palette_action("resetall");
        s.key("enter", false);
        assert_eq!(s.bindings.triggers(entry("fit")), &[key("F")]);
        for dim in [p(320., 568.), p(700., 320.), p(1440., 900.)] {
            s.frame(dim);
            assert!(s.canvas.hits.iter().all(|h| h.key.starts_with("cmd:")
                && h.r.at().min_element() >= 0.
                && (h.r.end() - dim).max_element() <= 0.1));
        }
        s.key("escape", false);
        assert!(s.palette.is_none());
        assert_eq!(s.doc.project, before);
        assert!(s.undo.is_empty());
    }
}
