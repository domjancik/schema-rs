//! Read-only inspection and playback projection for editor clients.
use super::*;

// Expose session names to the UI without copying asset data or internal handles.
impl Published {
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

impl EngineSession {
    pub fn revision(&self) -> u64 {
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
    /// Update a playback projection at an exact revision without adding a second
    /// history entry. Use `command` for edits on the authoritative session.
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
