//! A single-target slider uses its public descriptor to pick the editor.
//! Shared controls preserve their definition or explicit target list.
use super::*;
use schema_rs::parameters::Descriptor;
pub(super) fn label(d: &Descriptor) -> &'static str {
    match d.kind.as_str() {
        "bool" => "Toggle",
        "enum" => "Selector",
        "color" => "Color",
        "float" | "integer" => "Slider",
        _ => "Reset",
    }
}
pub(super) fn supported(d: &Descriptor) -> bool {
    typed::numeric(d) || matches!(d.kind.as_str(), "bool" | "enum" | "color")
}
pub(super) fn accepts(n: &Node, d: &Descriptor) -> bool {
    n.behavior == "Button" || typed::numeric(d) || (n.behavior == "Slider" && supported(d))
}
pub(super) fn spec(n: &Node, items: &[Descriptor]) -> Option<surface::Shared> {
    if n.behavior != "Slider" {
        return None;
    }
    let d = surface::descriptor(items, n.properties.get("Target")?)?;
    if typed::numeric(d) || !supported(d) {
        return None;
    }
    if n.properties.contains_key("Shared") {
        return surface::Shared::from_node(n).ok();
    }
    Some(surface::Shared {
        definition: None,
        name: d.label.clone(),
        targets: vec![d.reference.clone()],
        states: None,
    })
}

impl Studio {
    fn surface_value_target(&self, key: &str) -> Result<(surface::Shared, Descriptor), String> {
        self.check_controller_edit()?;
        if !self.tools.surface.open
            || self.stagehand_preview_doc().is_some()
            || self.desk.play_requested
            || self.rig.performance["show"]["active"] == true
            || self.node.connected_or_connecting()
            || self.rig.remote_preview
        {
            return Err("Use an unlocked local project outside preview or playback".into());
        }
        let (serial, id) = key.split_once(':').ok_or("Select a control")?;
        if serial.parse::<u64>().ok() != Some(self.serial) {
            return Err("Surface changed. Select this control again".into());
        }
        let s = self.surface_stack()?.ok_or("Surface closed")?;
        let n = s
            .root
            .find(id.parse().map_err(|_| "Invalid widget")?)
            .ok_or("Control removed")?;
        let items = catalogue(&self.doc.project);
        let binding = spec(n, &items).ok_or("Control unavailable")?;
        let d = binding.resolve(&items)?[0].clone();
        Ok((binding, d))
    }

    pub(crate) fn set_surface_value(&mut self, key: &str, value: Value) -> Result<(), String> {
        let (spec, d) = self.surface_value_target(key)?;
        if !matches!(d.kind.as_str(), "bool" | "enum" | "color") {
            return Err("Choose a typed control".into());
        }
        if self.doc.shared_typed_current(&spec)? == value {
            return Ok(());
        }
        let next = self.doc.adjust_shared_typed(&spec, value)?;
        self.commit(next, &format!("Set {}", spec.name))
    }

    pub(super) fn activate_surface_value(&mut self, id: u64) -> Result<(), String> {
        let key = format!("{}:{id}", self.serial);
        let (spec, d) = self.surface_value_target(&key)?;
        let v = self.doc.shared_typed_current(&spec)?;
        match d.kind.as_str() {
            "bool" => return self.set_surface_value(&key, json!(v.as_bool() != Some(true))),
            "enum" => self.menu(
                d.options
                    .iter()
                    .enumerate()
                    .map(|(i, name)| (format!("event:surface:choice:{key}:{i}"), name.clone()))
                    .collect(),
            ),
            "color" => self.begin(
                &format!("publiccolor:widget:{key}"),
                &spec.name,
                v.as_str()
                    .or_else(|| d.typed_value.as_ref()?.as_str())
                    .unwrap_or("#ffffff")
                    .into(),
            ),
            _ => return Err("Unsupported control".into()),
        }
        Ok(())
    }
}
