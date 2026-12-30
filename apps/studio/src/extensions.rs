//! Registered, trusted editor modules. These functions are shared by native and WASM.
use crate::*;
use schema_studio_extensions::{BOTH, Manifest, Platform, Registry};
mod compatibility;
mod objects;
mod references;
use objects::ObjectRule;
pub(crate) use references::{Links, Record};
pub const BUILDER: &str = "Builder";
pub const STAGEHAND: &str = "Stagehand";
pub const SHARE: &str = "Share";
/// An extension can lend its existing panel actions to the phone Stage.
/// Studio owns the available space, paging and full-panel navigation.
#[derive(Clone, Copy)]
pub(crate) struct StageWidget {
    pub title: &'static str,
    pub actions: &'static [(&'static str, &'static str)],
    pub draw: fn(&Studio, &mut Canvas, Box2, &str, &str),
}
#[derive(Clone, Copy)]
struct Extension {
    stage: Option<StageWidget>,
    companion: bool,
    version: &'static str,
    platforms: &'static [Platform],
    api: (u16, u16),
    schema: u32,
    records: &'static [Record],
    objects: &'static [ObjectRule],
    requires: &'static [&'static str],
    id: &'static str,
    title: &'static str,
    command: &'static str,
    panel: fn(&Studio, &mut Canvas, Box2, f32) -> f32,
    execute: fn(&mut Studio, &str) -> Result<(), String>,
}
impl Extension {
    fn manifest(&self) -> Manifest {
        Manifest {
            id: self.id,
            title: self.title,
            command: self.command,
            version: self.version,
            platforms: self.platforms,
            api: self.api,
            schema: self.schema,
            requires: self.requires,
        }
    }
}
const BASE: Extension = Extension {
    stage: None,
    companion: false,
    id: "",
    title: "",
    command: "",
    version: env!("CARGO_PKG_VERSION"),
    platforms: BOTH,
    api: (1, 1),
    schema: 1,
    records: &[],
    objects: &[],
    requires: &[],
    panel: |_, _, _, _| 0.,
    execute: |_, _| Err("No command handler registered".into()),
};

pub(crate) struct Host {
    check: Option<compatibility::Report>,
    modules: Vec<Extension>,
    registry: Registry,
    protected: Vec<String>,
}
impl Default for Host {
    fn default() -> Self {
        Self::discover(MODULES)
    }
}
impl Host {
    fn discover(modules: &[Extension]) -> Self {
        let platform = if cfg!(target_arch = "wasm32") {
            Platform::Browser
        } else {
            Platform::Desktop
        };
        let manifests = |ms: &[Extension]| ms.iter().map(Extension::manifest).collect::<Vec<_>>();
        let registry =
            Registry::discover(&manifests(modules), platform, &KINDS, &manifests(MODULES));
        Self {
            check: None,
            modules: modules.to_vec(),
            registry,
            protected: vec![],
        }
    }
    fn registered(&self) -> impl Iterator<Item = &Extension> {
        self.modules
            .iter()
            .filter(|m| self.registry.registered(m.id))
    }
    fn enabled(&self, id: &str) -> bool {
        self.registry.enabled(id)
    }
    fn issue(&self, id: &str) -> Option<&String> {
        self.registry.issue(id)
    }
}
const MODULES: &[Extension] = &[
    Extension {
        id: "schema.builder",
        objects: &[ObjectRule {
            kinds: &[
                "temple-original",
                "glb",
                "column",
                "short",
                "tall",
                "door",
                "panel",
                "corner",
                "lintel",
                "canopy",
                "box",
                "open-box",
                "dome",
                "shell",
            ],
            node_fields: &[],
            fixture_fields: &[],
            reflect_mesh: true,
        }],
        records: &[Record {
            id: "schema.builder",
            version: 1,
            links: |v| {
                let obj = v.as_object()?;
                obj.iter()
                    .all(|(k, x)| k == "floor" && x.is_number())
                    .then_some(Links::Independent)
            },
        }],
        title: BUILDER,
        companion: true,
        stage: Some(crate::builder::STAGE_WIDGET),
        command: "builder",
        panel: Studio::builder_panel,
        execute: |s, x| {
            s.builder_action(x);
            Ok(())
        },
        ..BASE
    },
    Extension {
        id: "schema.stagehand",
        records: crate::stagehand::RECORDS,
        title: STAGEHAND,
        companion: true,
        command: "stagehand",
        panel: Studio::stagehand_panel,
        execute: Studio::stagehand_action,
        ..BASE
    },
    Extension {
        id: "schema.sharing",
        title: SHARE,
        command: "cloud",
        panel: Studio::cloud_panel,
        execute: Studio::cloud_action,
        ..BASE
    },
];
impl Studio {
    pub(crate) fn stage_widgets(&self) -> impl Iterator<Item = (&'static str, StageWidget)> + '_ {
        self.providers
            .modules
            .iter()
            .filter(|m| self.extension_enabled(m.id))
            .filter_map(|m| {
                m.stage
                    .filter(|w| !w.actions.is_empty())
                    .map(|w| (m.title, w))
            })
    }
    /// Offer a matching object editor without enabling a disabled provider
    /// or changing the saved workspace when a project opens.
    pub(crate) fn suggested_stage_editor(&self) -> Option<&'static str> {
        let scene = &self.doc.project.scene;
        self.providers.registered().find_map(|m| {
            (m.companion
                && !m.objects.is_empty()
                && self.extension_enabled(m.id)
                && !self.layout.items.values().any(|name| name == m.title)
                && scene.nodes.values().any(|node| {
                    node.fixture.is_none()
                        && m.objects
                            .iter()
                            .any(|rule| rule.kinds.contains(&node.kind.as_str()))
                }))
            .then_some(m.title)
        })
    }
    pub(crate) fn stage_companion(&self, panel: &str) -> bool {
        self.providers
            .modules
            .iter()
            .any(|m| m.title == panel && m.companion && self.extension_enabled(m.id))
    }
    pub(crate) fn extension_enabled(&self, id: &str) -> bool {
        self.providers.enabled(id)
    }
    pub(crate) fn additional_panels(&self) -> Vec<&'static str> {
        self.providers
            .modules
            .iter()
            .filter(|m| !KINDS.contains(&m.title) && self.extension_enabled(m.id))
            .map(|m| m.title)
            .collect()
    }
    pub(crate) fn panel_available(&self, kind: &str) -> bool {
        self.providers
            .registered()
            .find(|m| m.title == kind)
            .map_or_else(
                || !MODULES.iter().any(|m| m.title == kind),
                |m| self.extension_enabled(m.id),
            )
    }
    pub(crate) fn has_extension_command(&self, op: &str) -> bool {
        self.providers.registered().any(|m| m.command == op)
    }
    fn configure_extensions(&mut self, list: &str) {
        let mut active = BTreeSet::new();
        for token in list.split(',').map(str::trim) {
            if let Some(m) = self
                .providers
                .modules
                .iter()
                .find(|m| m.id == token || m.id.strip_prefix("schema.") == Some(token))
            {
                if self.providers.registry.registered(m.id) {
                    active.insert(m.id);
                }
            } else if token != "none" && !token.is_empty() {
                self.say("Unknown extension · Check Manage extensions");
            }
        }
        self.providers.registry.select(active);
        self.providers.check = None;
        self.stagehand_extensions_changed();
    }
    pub(crate) fn set_extension_enabled(&mut self, id: &str, on: bool) -> Result<(), String> {
        let m = *self
            .providers
            .modules
            .iter()
            .find(|m| m.id == id)
            .ok_or("Unknown extension")?;
        if let Some(error) = self.providers.issue(id) {
            return Err(error.clone());
        }
        if self.extension_enabled(id) == on {
            return Ok(());
        }
        if self.drag.is_some()
            || self.preview
            || self.cloud.pending
            || self.desk.locked && self.desk.open
        {
            return Err(
                "Finish the current action and unlock Perform before switching extensions".into(),
            );
        }
        // Capture availability before deregistration. Only tear down the
        // shared invite editor if the requested switch actually succeeds.
        let close_invite = !on
            && matches!(id, "schema.sharing" | "schema.stagehand")
            && self.extension_enabled("schema.sharing");
        self.providers.registry.set(id, on)?;
        self.clear_assembly();
        if !on {
            if close_invite {
                self.dismiss_ai_invite();
                self.dismiss_chat_review();
            }
            if self.layout.phone.stage_widget.as_deref() == Some(m.title) {
                self.layout.phone.stage_widget = None;
            }
        }
        self.popup = None;
        self.providers.check = None;
        self.close_palette();
        self.focus.clear();
        if matches!(id, "schema.builder" | "schema.stagehand") {
            self.stagehand_extensions_changed();
        }
        if id == "schema.builder" && !on {
            self.builder = Default::default();
            self.hierarchy.parent_for = None;
            if !self.layout.items.values().any(|v| v == "Hierarchy") {
                self.clear_scene_selection();
            }
            self.release_builder_geometry();
        }
        self.say(format!(
            "{} · {}",
            m.title,
            if on { "On" } else { "Off for this session" }
        ));
        Ok(())
    }
    pub(crate) fn manage_extensions(&mut self, id: &str) -> Result<(), String> {
        if !id.is_empty() {
            return self.set_extension_enabled(id, !self.extension_enabled(id));
        }
        self.menu(
            self.providers
                .modules
                .iter()
                .map(|m| {
                    let status = self
                        .providers
                        .issue(m.id)
                        .map(String::as_str)
                        .unwrap_or_else(|| {
                            if self.extension_enabled(m.id) {
                                "On"
                            } else {
                                "Off"
                            }
                        });
                    (
                        format!("extensions:{}", m.id),
                        format!("{}   ·   {}", m.title, status),
                    )
                })
                .collect(),
        );
        Ok(())
    }
    pub(crate) fn extension_panel(
        &self,
        kind: &str,
        c: &mut Canvas,
        r: Box2,
        offset: f32,
    ) -> Option<f32> {
        let module = self.providers.registered().find(|m| m.title == kind)?;
        if !self.extension_enabled(module.id) {
            let r = r.inset(10.);
            c.label(
                r.part(0., 8., r.w, 28.),
                &format!("{kind} is off"),
                14.,
                DIM,
            );
            if let Some(msg) = self.providers.issue(module.id) {
                c.label(r.part(0., 40., r.w, 28.), msg, 12., GOLD);
            } else {
                c.btn(
                    r.part(0., 40., r.w, 30.),
                    &format!("extensions:{}", module.id),
                    &format!("Enable {kind}"),
                    false,
                );
            }
            if kind == BUILDER {
                c.btn(
                    r.part(0., 78., r.w, 30.),
                    "open:Hierarchy",
                    "Open hierarchy",
                    false,
                );
                return Some(118.);
            }
            return Some(80.);
        }
        Some((module.panel)(self, c, r, offset))
    }
    pub(crate) fn extension_command(&mut self, op: &str, arg: &str) -> Result<(), String> {
        if self.desk.open && self.desk.locked {
            return Err("Unlock Perform to edit the project".into());
        }
        if op == "native" && arg == "temple" {
            return self.load_temple(false);
        }
        let module = self
            .providers
            .registered()
            .find(|m| m.command == op)
            .copied()
            .ok_or("Unknown extension command")?;
        if !self.extension_enabled(module.id) {
            return Err(format!("Enable {} in Manage extensions", module.title));
        }
        (module.execute)(self, arg)
    }
    pub(crate) fn extensions_tick(&mut self) {
        #[cfg(target_arch = "wasm32")]
        self.poll_module();
        #[cfg(target_arch = "wasm32")]
        self.poll_portable();
        if self.extension_enabled("schema.sharing") {
            self.cloud_poll();
        }
        if self.extension_enabled("schema.stagehand") {
            self.stagehand_poll();
        }
        if self.extension_enabled("schema.builder")
            && let Err(e) = self.refresh_geometry()
        {
            self.say(e)
        }
    }
    pub(crate) fn extensions_reset(&mut self) {
        self.clear_assembly();
        if self.doc.temple_pack.is_some() || !self.construction.imports.is_empty() {
            self.release_builder_geometry();
        }
        self.mount_extension_data();
        self.clear_scene_selection();
        self.hierarchy.marked.clear();
        self.stagehand_restore();
        self.reset_cloud();
    }
    pub(crate) fn protected_records(&self) -> &[String] {
        &self.providers.protected
    }
    pub(crate) fn mount_extension_data(&mut self) {
        let host = &mut self.providers;
        host.check = None;
        let mut incompatible = BTreeMap::new();
        host.protected.clear();
        let scene = &self.doc.project.scene;
        for m in host.registered() {
            if let Err(msg) = scene.extension(m.id, m.schema) {
                incompatible.insert(m.id, msg);
            }
            // A module may own additional namespaces with independent schemas.
            for record in m.records {
                let issue = match scene.extension(record.id, record.version) {
                    Err(msg) => Some(msg),
                    Ok(Some(v)) if (record.links)(v).is_none() => {
                        Some(format!("Unreadable {} data · preserved", record.id))
                    }
                    _ => None,
                };
                if let Some(msg) = issue {
                    incompatible.entry(m.id).or_insert(msg);
                }
            }
        }
        host.registry.mount(incompatible);
        for id in scene.extensions.keys() {
            let version = scene.extension_versions.get(id).copied().unwrap_or(1);
            let owners = host
                .modules
                .iter()
                .filter(|m| {
                    m.records.iter().any(|r| r.id == id && r.version == version)
                        && host.issue(m.id).is_none()
                })
                .count();
            if owners != 1 {
                host.protected.push(format!("{id} v{version}"));
            }
        }
        if !self.extension_enabled("schema.builder") {
            self.release_builder_geometry()
        }
    }
    pub(crate) fn build_layout(&mut self) {
        use Pane::*;
        let split = |h, ratio, a, b| Pair(h, ratio, Box::new(a), Box::new(b));
        self.activate_view(0);
        self.layout = Layout {
            root: split(
                true,
                0.217,
                Leaf(1),
                split(
                    true,
                    0.685,
                    split(false, 0.705, Leaf(2), split(true, 0.52, Leaf(3), Leaf(4))),
                    Leaf(5),
                ),
            ),
            items: [
                if self.panel_available(BUILDER) {
                    BUILDER
                } else {
                    "Fixtures"
                },
                "Stage",
                "Stack",
                "Inspector",
                if self.panel_available(STAGEHAND) {
                    STAGEHAND
                } else {
                    "Layers"
                },
            ]
            .into_iter()
            .enumerate()
            .map(|(i, title)| (i as u32 + 1, title.into()))
            .collect(),
            next: 6,
            ..Default::default()
        };
        self.layout.phone.panel = "Stage".into();
        if self.panel_available(BUILDER) {
            self.layout.phone.stage_widget = Some(BUILDER.into());
        }
        self.scroll.clear();
    }
    pub(crate) fn load_temple(&mut self, initial: bool) -> Result<(), String> {
        if !self.extension_enabled("schema.builder") {
            return Err("Enable Builder to open Temple".into());
        }
        if self.output_state().busy() {
            return Err("Stop output before opening Temple".into());
        }
        let doc = self.temple_doc()?;
        crate::bridge::bundled(doc.project.clone(), doc.extras.as_deref())?;
        if initial {
            self.doc = doc;
            self.extensions_reset();
            self.publish(true);
        } else {
            self.commit(doc, "Bundle loaded")?;
        }
        self.build_layout();
        self.camera = Camera {
            yaw: 0.58,
            pitch: 0.49,
            target: v(0., 1.3, 0.),
            distance: 17.,
            ..Default::default()
        };
        self.refresh_geometry()?;
        self.say("Temple · Capture only");
        Ok(())
    }
    pub(crate) fn init_extensions(&mut self) {
        if let Some(list) = setting("extensions") {
            self.configure_extensions(&list.replace("%2C", ",").replace("%2c", ","));
        }
        self.mount_extension_data();
        let workspace = setting("workspace");
        #[cfg(not(target_arch = "wasm32"))]
        let workspace = std::env::args_os()
            .skip(1)
            .find_map(|arg| match arg.to_str()? {
                "--workspace=temple" => Some("temple".to_owned()),
                "--workspace=build" => Some("build".to_owned()),
                _ => None,
            })
            .or(workspace);
        let temple_default = option_env!("SCHEMA_TEMPLE_DEFAULT") == Some("1")
            && option_env!("SCHEMA_PREVIEW").is_some()
            && cfg!(target_arch = "wasm32")
            && setting("inspect").is_none();
        match workspace.as_deref() {
            Some("build") => self.build_layout(),
            Some("temple") | None
                if workspace.is_some()
                    || (temple_default && self.extension_enabled("schema.builder")) =>
            {
                if let Err(e) = self.load_temple(true) {
                    self.say(e)
                }
            }
            _ => {}
        }
        if self.extension_enabled("schema.sharing") {
            self.cloud_start();
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn remount_retains_scene_and_layout_and_rejects_stale_controls() {
        let mut s = Studio::new();
        s.build_layout();
        s.action("builder:add:box");
        s.refresh_geometry().unwrap();
        let original = s.doc.project.clone();
        let slots = s.layout.items.clone();
        let rev = s.serial;
        s.set_extension_enabled("schema.builder", false).unwrap();
        assert!(!s.builder_object_selected());
        assert!(!s.panel_available("Builder"));
        assert!(s.panel_available("Stagehand"));
        assert!(s.extension_command("builder", "add:door").is_err());
        assert!(s.write("builder:level", json!(5)).is_err());
        assert!(s.scenery.model.is_none());
        let mut c = Canvas::default();
        s.extension_panel(BUILDER, &mut c, rect(0., 0., 330., 600.), 0.)
            .unwrap();
        assert!(c.hits.iter().any(|h| h.key == "extensions:schema.builder"));
        s.action("extensions:schema.builder");
        s.extensions_tick();
        assert!(s.scenery.model.is_some());
        assert_eq!(s.layout.items, slots);
        assert_eq!(s.doc.project, original);
        assert_eq!(s.serial, rev);
    }
    #[test]
    fn core_and_single_provider_launch_do_not_depend_on_temple() {
        for (list, b, h) in [
            ("none", false, false),
            ("builder", true, false),
            ("stagehand", false, true),
            ("builder,stagehand", true, true),
        ] {
            let mut s = Studio::new();
            let doc = s.doc.project.clone();
            s.configure_extensions(list);
            s.extensions_tick();
            assert_eq!(s.panel_available(BUILDER), b);
            assert_eq!(s.panel_available(STAGEHAND), h);
            assert!(!s.panel_available(SHARE));
            assert!(s.extension_command("cloud", "chat").is_err());
            assert_eq!(s.doc.project, doc);
            if !h {
                assert!(s.write("stagehand:prompt", json!("hello")).is_err());
            }
        }
    }

    #[test]
    fn test_provider_can_register_dispatch_and_remount() {
        static NOTE: Extension = Extension {
            id: "test.note",
            title: "Notes",
            command: "test.note",
            execute: |s, x| {
                s.say(x);
                Ok(())
            },
            panel: |_, c, r, _| {
                c.btn(r, "test.note:hello", "Hello", false);
                28.
            },
            ..BASE
        };
        let mut s = Studio::new();
        s.providers = Host::discover(&[NOTE]);
        assert!(!s.panel_available(BUILDER));
        assert!(s.panel_available("Stack"));
        assert!(
            s.enabled_widget_rows()
                .iter()
                .any(|item| item.0 == "open:Notes")
        );
        s.action("open:Notes");
        assert!(s.layout.items.values().any(|k| k == "Notes"));
        s.action("test.note:hello");
        assert_eq!(s.info, "hello");
        s.set_extension_enabled("test.note", false).unwrap();
        assert!(
            !s.enabled_widget_rows()
                .iter()
                .any(|item| item.0 == "open:Notes")
        );
        assert!(s.extension_command("test.note", "stale").is_err());
        s.set_extension_enabled("test.note", true).unwrap();
        s.action("test.note:again");
        assert_eq!(s.info, "again");
    }
    #[test]
    fn rejected_provider_cannot_capture_core_controls_or_shadow_a_valid_provider() {
        let mut s = Studio::new();
        let invalid = Extension {
            id: "example.hijack",
            title: "Stack",
            command: "undo",
            ..BASE
        };
        let impostor = Extension {
            id: "example.copy",
            title: "Builder",
            command: "builder",
            ..BASE
        };
        s.providers = Host::discover(&[invalid, impostor, MODULES[0]]);
        assert!(s.panel_available("Stack") && s.panel_available("Builder"));
        assert!(!s.has_extension_command("undo"));
        assert!(
            s.extension_panel(
                "Stack",
                &mut Canvas::default(),
                rect(0., 0., 300., 300.),
                0.
            )
            .is_none()
        );
        let before = s.doc.project.clone();
        s.action("builder:add:box");
        assert_ne!(s.doc.project, before);
        s.action("undo");
        assert_eq!(s.doc.project, before);
    }
    #[test]
    fn remounting_a_dependent_cannot_bypass_a_disabled_dependency() {
        let mut s = Studio::new();
        let dep = Extension {
            id: "vendor.notes",
            title: "Notes",
            command: "vendor.notes",
            requires: &["schema.builder"],
            ..BASE
        };
        s.providers = Host::discover(&[dep, MODULES[0]]);
        assert!(s.set_extension_enabled("schema.builder", false).is_err());
        *s.doc
            .project
            .scene
            .extension_mut("vendor.notes", 8)
            .unwrap() = json!({});
        s.extensions_reset();
        assert!(!s.panel_available("Notes"));
        s.set_extension_enabled("schema.builder", false).unwrap();
        s.doc
            .project
            .scene
            .remove_extension("vendor.notes", 8)
            .unwrap();
        s.extensions_reset();
        assert!(!s.panel_available("Notes"));
        assert!(
            s.set_extension_enabled("vendor.notes", true)
                .unwrap_err()
                .contains("schema.builder")
        );
        s.set_extension_enabled("schema.builder", true).unwrap();
        s.set_extension_enabled("vendor.notes", true).unwrap();
        assert!(s.panel_available("Notes"));
    }
    #[test]
    fn broken_modules_are_isolated_before_dispatch() {
        let h = Host::discover(&[
            MODULES[0],
            MODULES[1],
            Extension {
                id: "vendor.bad",
                api: (2, 3),
                command: "vendor.bad",
                title: "Bad",
                ..BASE
            },
            Extension {
                id: "cycle.a",
                requires: &["cycle.b"],
                command: "cycle.a",
                title: "A",
                ..BASE
            },
            Extension {
                id: "cycle.b",
                requires: &["cycle.a"],
                command: "cycle.b",
                title: "B",
                ..BASE
            },
            Extension {
                id: "vendor.duplicate",
                title: "Other",
                command: "builder",
                ..BASE
            },
            Extension {
                id: "vendor.missing",
                title: "Missing",
                command: "vendor.missing",
                requires: &["absent"],
                ..BASE
            },
        ]);
        assert!(h.enabled("schema.stagehand"));
        assert!(h.enabled("schema.builder"));
        for id in [
            "cycle.a",
            "cycle.b",
            "vendor.bad",
            "vendor.duplicate",
            "vendor.missing",
        ] {
            assert!(h.issue(id).is_some(), "{id}");
        }
    }
    #[test]
    fn newer_project_data_suspends_just_its_editor_until_compatible_project_opens() {
        let mut s = Studio::new();
        let scene = &mut s.doc.project.scene;
        *scene.extension_mut("schema.builder", 7).unwrap() = json!({"future":true,"floor":-55});
        let original = s.doc.project.clone();
        s.extensions_reset();
        assert!(!s.extension_enabled("schema.builder"));
        assert!(s.extension_enabled("schema.stagehand"));
        assert_ne!(s.floor_y(), -55.025);
        assert!(
            s.set_extension_enabled("schema.builder", true)
                .unwrap_err()
                .contains("schema 7")
        );
        assert_eq!(s.doc.project, original);
        s.doc
            .project
            .scene
            .remove_extension("schema.builder", 7)
            .unwrap();
        s.extensions_reset();
        assert!(s.extension_enabled("schema.builder"));
    }
    #[test]
    fn stage_offers_a_compatible_editor_without_changing_the_project() {
        let mut s = Studio::new();
        s.build_layout();
        s.action("close:1");
        assert_eq!(s.suggested_stage_editor(), None);
        s.build_layout();
        s.action("builder:add:box");
        assert_eq!(s.suggested_stage_editor(), None);
        s.action("close:1");
        let before = s.doc.project.clone();
        let serial = s.serial;
        let size = p(1550., 960.);
        let offer = |s: &mut Studio| {
            s.frame(size);
            s.canvas
                .hits
                .iter()
                .find(|h| h.key == "open:Builder")
                .map(|h| h.r.center())
        };
        s.set_extension_enabled("schema.builder", false).unwrap();
        assert!(offer(&mut s).is_none());
        s.set_extension_enabled("schema.builder", true).unwrap();
        let button = offer(&mut s).unwrap();
        s.down(button, false);
        s.up(button);
        assert!(offer(&mut s).is_none());
        assert!(s.layout.items.values().any(|k| k == BUILDER));
        assert_eq!(s.doc.project, before);
        assert_eq!(s.serial, serial);
    }
    #[test]
    fn native_panels_registered_and_reopenable() {
        let mut s = Studio::new();
        s.build_layout();
        for module in MODULES {
            assert!(KINDS.contains(&module.title));
            s.action(&format!("open:{}", module.title));
            assert!(s.layout.items.values().any(|p| p == module.title));
        }
        assert!(!s.doc.project.output.enabled);
    }
}
