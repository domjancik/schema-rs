//! Registered, trusted editor modules. These functions are shared by native and WASM.
use crate::*;
pub const BUILDER: &str = "Builder";
pub const STAGEHAND: &str = "Stagehand";
pub const SHARE: &str = "Share";
struct Extension {
    id: &'static str,
    title: &'static str,
    command: &'static str,
    panel: fn(&Studio, &mut Canvas, Box2, f32) -> f32,
    execute: fn(&mut Studio, &str) -> Result<(), String>,
}
const MODULES: &[Extension] = &[
    Extension {
        id: "schema.builder",
        title: BUILDER,
        command: "builder",
        panel: Studio::builder_panel,
        execute: |s, x| {
            s.builder_action(x);
            Ok(())
        },
    },
    Extension {
        id: "schema.stagehand",
        title: STAGEHAND,
        command: "stagehand",
        panel: Studio::stagehand_panel,
        execute: |s, x| {
            if x == "prompt" {
                s.begin(
                    "stagehand:prompt",
                    "Message Stagehand",
                    s.stagehand.prompt.clone(),
                );
                Ok(())
            } else {
                s.stagehand_action(x)
            }
        },
    },
    Extension {
        id: "schema.sharing",
        title: SHARE,
        command: "cloud",
        panel: Studio::cloud_panel,
        execute: Studio::cloud_action,
    },
];
impl Studio {
    pub(crate) fn extension_panel(
        &self,
        kind: &str,
        c: &mut Canvas,
        r: Box2,
        offset: f32,
    ) -> Option<f32> {
        let module = MODULES.iter().find(|m| m.title == kind)?;
        Some((module.panel)(self, c, r, offset))
    }
    pub(crate) fn extension_command(&mut self, op: &str, arg: &str) -> Result<(), String> {
        if self.desk.open && self.desk.locked {
            return Err("Unlock Perform to edit the project".into());
        }
        if op == "native" && arg == "temple" {
            return self.load_temple(false);
        }
        let module = MODULES
            .iter()
            .find(|m| m.command == op)
            .ok_or("Unknown extension command")?;
        (module.execute)(self, arg)
    }
    pub(crate) fn extensions_tick(&mut self) {
        self.cloud_poll();
        self.stagehand_poll();
        if let Err(e) = self.refresh_geometry() {
            self.say(e)
        }
    }
    pub(crate) fn extensions_reset(&mut self) {
        self.builder.clear_selection();
        self.stagehand_restore();
        self.reset_cloud();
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
            items: [BUILDER, "Stage", "Stack", "Inspector", STAGEHAND]
                .into_iter()
                .enumerate()
                .map(|(i, title)| (i as u32 + 1, title.into()))
                .collect(),
            next: 6,
            ..Default::default()
        };
        self.scroll.clear();
    }
    pub(crate) fn load_temple(&mut self, initial: bool) -> Result<(), String> {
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
        debug_assert!(MODULES.iter().all(|m| {
            MODULES
                .iter()
                .filter(|b| m.id == b.id || m.title == b.title || m.command == b.command)
                .count()
                == 1
        }));
        let workspace = setting("workspace");
        let preview = option_env!("SCHEMA_PREVIEW").is_some()
            && cfg!(target_arch = "wasm32")
            && setting("inspect").is_none();
        match workspace.as_deref() {
            Some("build") => self.build_layout(),
            Some("temple") | None if workspace.is_some() || preview => {
                if let Err(e) = self.load_temple(true) {
                    self.say(e)
                }
            }
            _ => {}
        }
        self.cloud_start();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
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
