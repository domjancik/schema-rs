use super::*;
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
extern "C" {
    fn chooseBuilderModule(serial: &str);
    fn builderModuleInfo() -> String;
    fn takeBuilderModule() -> Vec<u8>;
}

impl Studio {
    pub(super) fn choose_module(&mut self) -> Result<(), String> {
        self.hierarchy_guard()?;
        #[cfg(target_arch = "wasm32")]
        chooseBuilderModule(&self.serial.to_string());
        #[cfg(target_os = "windows")]
        if let Some(path) =
            crate::stage::dialog("Builder module (*.glb)\0*.glb\0\0", "Import 3D module\0")?
        {
            self.import_module_path(path, self.serial)?;
        }
        #[cfg(not(any(target_os = "windows", target_arch = "wasm32")))]
        {
            self.builder.dropping = if self.builder.dropping.is_some() {
                None
            } else {
                Some(self.serial)
            };
            self.say(if self.builder.dropping.is_some() {
                "Drop a GLB into Studio · click + GLB again to cancel"
            } else {
                "Import cancelled"
            });
        }
        Ok(())
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn import_module_path(
        &mut self,
        path: std::path::PathBuf,
        serial: u64,
    ) -> Result<(), String> {
        use std::io::Read;
        let file = std::fs::File::open(&path).map_err(|_| "Cannot open GLB")?;
        if !file.metadata().is_ok_and(|m| m.is_file()) {
            return Err("Select a local GLB file".into());
        }
        let mut bytes = vec![];
        file.take(8 * 1024 * 1024 + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| "Cannot read GLB")?;
        self.import_module(
            path.file_name()
                .and_then(|v| v.to_str())
                .unwrap_or("Module.glb"),
            bytes,
            serial,
        )
    }
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn poll_module(&mut self) {
        let info = builderModuleInfo();
        if info.is_empty() {
            return;
        }
        let bytes = takeBuilderModule();
        if let Ok((serial, name, error)) = serde_json::from_str::<(String, String, String)>(&info) {
            if !error.is_empty() {
                self.say(error)
            } else if let Err(e) =
                self.import_module(&name, bytes, serial.parse().unwrap_or(u64::MAX))
            {
                self.say(e)
            }
        }
    }
    pub(super) fn import_module(
        &mut self,
        name: &str,
        bytes: Vec<u8>,
        serial: u64,
    ) -> Result<(), String> {
        self.hierarchy_guard()?;
        if serial != self.serial
            || !self.extension_enabled("schema.builder")
            || self.stagehand_busy()
            || self.drag.is_some()
        {
            return Err("Builder or project changed · import the module again".into());
        }
        if bytes.len() > 8 * 1024 * 1024 {
            return Err("Project resources must fit within 8 MiB".into());
        }
        let name = name.rsplit(['/', '\\']).next().unwrap_or("");
        if !name.to_ascii_lowercase().ends_with(".glb") {
            return Err("Choose a self-contained .glb file".into());
        }
        let model = crate::scenery::Model::read(&bytes)?;
        let extent = model.max - model.min;
        if !extent.is_finite() || extent.max_element() > 100_000. || extent.max_element() <= 0. {
            return Err("Invalid GLB dimensions".into());
        }
        let key = format!(
            "schema.builder/{}.glb",
            schema_rs::project_folder::archive::digest(&bytes)
        );
        let mut d = self.doc.clone();
        let mut bundle = d.engine_bundle()?;
        // Only the exact original bytes can satisfy a missing content address.
        // Keep all placements (including hidden and parented ones) intact.
        let repair = !d.modules.contains_key(&key)
            && d.project
                .scene
                .nodes
                .values()
                .any(|n| n.kind == "glb" && n.data["resource"].as_str() == Some(key.as_str()));
        if repair && let Some(raw) = &mut d.extras {
            // A damaged payload stays opaque on open. Remove only this key in
            // the draft. The pre-repair document retains its bytes for undo.
            let mut extra: schema_rs::bundle::Bundle =
                serde_json::from_str(raw).map_err(|e| e.to_string())?;
            if extra.resources.remove(&key).is_some() {
                *raw = serde_json::to_string(&extra).map_err(|e| e.to_string())?;
            }
        }
        if !repair && bundle.resources.get(&key).is_some_and(|old| old != &bytes) {
            return Err("Conflicting GLB resource".into());
        }
        bundle.resources.insert(key.clone(), bytes.clone());
        schema_rs::bundle::validate_resources(&bundle.resources)?;
        d.modules.entry(key.clone()).or_insert_with(|| bytes.into());
        if let Some(kit) = d.temple_pack.as_deref().or(crate::construction::INSTALLED)
            && (d.temple_pack.is_some()
                || d.project
                    .scene
                    .nodes
                    .values()
                    .any(|n| crate::construction::temple_mesh(&n.kind)))
        {
            bundle
                .resources
                .entry("schema.builder/temple-v1.glb".into())
                .or_insert_with(|| kit.to_vec());
            schema_rs::bundle::validate_resources(&bundle.resources)?;
        }
        if repair {
            return self.commit(d, "Restored GLB · kept existing placements");
        }
        let title: String = name[..name.len() - 4]
            .trim()
            .chars()
            .filter(|c| !c.is_control())
            .take(60)
            .collect();
        let mut node = SceneNode::new(
            if title.is_empty() { "Module" } else { &title },
            "glb",
            Transform {
                position: self.default_position("glb"),
                ..Default::default()
            },
        );
        node.data = json!({"resource":key,"size":extent.to_array()});
        let id = d.project.scene.insert(node);
        self.commit(d, "Imported GLB module")?;
        self.choose_target(Target::Object(id));
        self.builder.library.action("clear");
        self.builder.library.action("project");
        Ok(())
    }
}
