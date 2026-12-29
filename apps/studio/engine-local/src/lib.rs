//! Studio integration with the upstream engine and native output drivers.
#[cfg(not(target_arch = "wasm32"))]
#[path = "../../../../src/artnet.rs"]
pub mod artnet;
#[path = "../../../../src/bundle.rs"]
pub mod bundle;
#[path = "../../../../src/project_folder.rs"]
pub mod project_folder;
#[cfg(any(windows, target_os = "macos"))]
#[allow(dead_code, unused_imports)]
#[path = "../../../../src"]
mod usb_host {
    pub mod open_dmx;
}
#[cfg(any(windows, target_os = "macos"))]
pub use usb_host::open_dmx::devices as open_dmx_devices;
#[cfg(any(windows, target_os = "macos"))]
pub use usb_host::open_dmx::Sender as OpenDmxSender;
#[path = "../../../../src/clock.rs"]
mod clock;
#[path = "../../../../src/dimming_clock.rs"]
pub mod dimming_clock;
#[path = "../../../../src/dmx_test.rs"]
pub mod dmx_test;
#[path = "../../../../src/history.rs"]
pub mod history;
#[path = "../../../../src/inputs.rs"]
pub mod inputs;

// Expose session names to the UI without copying asset data or internal handles.
impl runtime::Published {
    pub fn reference_names(&self) -> std::collections::BTreeMap<String, Vec<String>> {
        let mut names = std::collections::BTreeMap::new();
        macro_rules! collect {
            ($key:literal,$map:expr) => {
                if !$map.is_empty() {
                    names.insert($key.into(), $map.keys().cloned().collect());
                }
            };
        }
        collect!("Sequence", self.host.sequences);
        collect!("Stack", self.host.stacks);
        collect!("Content", self.host.content);
        collect!("Resource", self.resources);
        collect!("OSC", self.host.osc);
        collect!("Remote", self.host.remote);
        collect!("Global", self.host.values);
        collect!("File", self.host.files);
        if let Some(component) = self
            .plugins
            .state
            .packages
            .get("wled")
            .and_then(|p| p.manifest.components.iter().find(|c| c.name == "WLED"))
        {
            collect!("Effect", component.effect_modes);
        }
        names
    }
}
#[path = "../../../../src/inspection.rs"]
pub mod inspection;
#[path = "../../../../src/instrument_package.rs"]
pub mod instrument_package;
#[path = "../../../../src/library.rs"]
pub mod library;
#[path = "../../../../src/lighting.rs"]
pub mod lighting;
pub mod live;
#[path = "../../../../src/logs.rs"]
pub mod logs;
pub mod map_images;
#[path = "../../../../src/migrations.rs"]
pub mod migrations;
pub mod model {
    include!(concat!(env!("OUT_DIR"), "/model.rs"));
}
#[cfg(feature = "remote")]
#[path = "../../../../src/installation_preview.rs"]
mod installation_preview;
#[path = "../../../../src/motion.rs"]
mod motion;
#[path = "../../../../src/native/mod.rs"]
mod native;
#[path = "../../../../src/output_design.rs"]
pub mod output_design;
#[path = "../../../../src/parameters.rs"]
pub mod parameters;
#[path = "../../../../src/performance.rs"]
pub mod performance;
#[path = "../../../../src/pixel_extension.rs"]
pub mod pixel_extension;
#[path = "../../../../src/plugins.rs"]
pub mod plugins;
#[path = "../../../../src/position_takeover.rs"]
pub mod position_takeover;
#[path = "../../../../src/recipes.rs"]
pub mod recipes;
#[cfg(feature = "remote")]
#[path = "../../../../src/remote.rs"]
pub mod remote;
#[path = "../../../../src/show.rs"]
pub mod show;
#[path = "../../../../src/usage.rs"]
pub mod usage;
#[path = "../../../../src/wire.rs"]
pub mod wire;
pub mod runtime {
    include!(concat!(env!("OUT_DIR"), "/runtime.rs"));
    impl EngineSession {
        pub fn studio_revision(&self) -> u64 {
            self.engine.revision()
        }
        pub fn driven_property(
            &self,
            fixture: &str,
            layer: usize,
            node: u64,
            key: &str,
        ) -> Option<&serde_json::Value> {
            self.engine.driven_property(fixture, layer, node, key)
        }
        pub fn trims(&self) -> &crate::live::Trims {
            &self.engine.trims
        }
        pub fn adjust_live(&mut self, request: serde_json::Value) -> Result<()> {
            crate::live::adjust(&mut self.engine.trims, request)
        }
        // The playback worker is a projection. Its edits never create a second undo stack.
        pub fn playback_edit(&mut self, command: Command, expected: u64) -> Result<u64> {
            if self.engine.revision() != expected {
                return Err("Playback changed".into());
            }
            let edit = crate::scenic::with_plugins(self.engine.plugins(), || {
                Engine::prepare_internal(self.engine.project().clone(), command)
            })?;
            self.engine.install(edit)?;
            Ok(self.engine.revision())
        }
    }
}
#[path = "../../../../src/scene.rs"]
pub mod scene;
#[path = "../../../../src/scenic.rs"]
pub mod scenic;
#[path = "../../../../src/session.rs"]
pub mod session;
#[path = "../../../../src/spatial/mod.rs"]
pub mod spatial;
pub mod storage_formats {
    include!(concat!(env!("OUT_DIR"), "/storage_formats.rs"));
}

pub mod engine {
    include!(concat!(env!("OUT_DIR"), "/engine.rs"));

    // Studio validates and publishes the complete draft as one edit, including
    // pending fallback values. Use the same property and driver commands here.
    pub fn edit_parameter(project: &mut Project, command: Command) -> Result<()> {
        match command {
            Command::SetDriver { .. }
            | Command::SetProperty { .. }
            | Command::SetDriverRange { .. } => edit(project, command, 0),
            _ => Err("Expected a parameter command".into()),
        }
    }
    impl Engine {
        pub fn previous(&self, index: usize, redo: bool) -> Option<&Project> {
            (if redo { &self.redo } else { &self.undo })
                .get(index)
                .map(|e| e.0.as_ref())
        }
        pub fn named(&self, name: &str) -> Option<&Project> {
            self.checkpoints.get(name).map(|p| p.as_ref())
        }
        pub fn undo_depth(&self) -> usize {
            self.undo.len()
        }
        // Reconcile a published runtime change without treating it as a gesture.
        pub fn reconcile_current(&mut self, project: Project) -> Result<()> {
            if self.project != project {
                let prepared = crate::scenic::with_plugins(self.plugins(), || {
                    Self::prepare_internal(
                        self.project.clone(),
                        Command::ReplaceProject {
                            project: Box::new(project),
                        },
                    )
                })?;
                self.install(prepared)?;
            }
            Ok(())
        }
    }
}

#[path = "../../../../src/output_patch.rs"]
mod upstream_patch;
pub mod output_patch {
    use crate::model::{Fixture, Project, Result};
    pub use crate::upstream_patch::*;

    // ':' is illegal in destination IDs. Older engines reject the project
    // instead of sending an unpatched fixture to the default destination.
    pub const NO_OUTPUT: &str = ":none";

    pub fn spans(project: &Project, fixture: &Fixture) -> Result<Vec<Span>> {
        if fixture.output != NO_OUTPUT {
            return crate::upstream_patch::spans(project, fixture);
        }
        if fixture.universe != 0 || fixture.address != 1 {
            return Err("Unpatched fixture must have neutral address U0/1".into());
        }
        Ok(Vec::new())
    }
}
#[path = "../../../../src/bindings/mod.rs"]
pub mod bindings;
#[path = "../../../../src/surface.rs"]
pub mod surface;
