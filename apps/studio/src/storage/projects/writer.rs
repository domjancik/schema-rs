//! Browser folder writes use origin-scoped exclusion in addition to the
//! revision check. Never hold a lock while waiting for the user or the network.
use super::*;

#[wasm_bindgen::prelude::wasm_bindgen]
extern "C" {
    fn studioFolderBegin(id: &str) -> bool;
    fn studioFolderState() -> String;
    fn studioFolderRelease();
}

#[derive(Clone)]
pub(super) struct Request {
    export: bool,
    serial: u64,
    revision: String,
}

impl Studio {
    pub(super) fn begin_folder_writer(&mut self, export: bool) -> Result<bool, String> {
        if self.projects.writer.is_some() {
            return Err("A local save is already in progress.".into());
        }
        // Newly allocated UUIDs cannot race an editor of an existing project.
        // Imports may still carry an authored ID even without a local binding.
        let id = if self.projects.id.is_empty() {
            let project = self.doc.authored()?;
            let Some(id) = project_folder::project_id(&project) else {
                return Ok(false);
            };
            id.to_owned()
        } else {
            self.projects.id.clone()
        };
        if !studioFolderBegin(&id) {
            // Older browsers retain the existing revision check.
            return Ok(false);
        }
        self.projects.writer = Some(Request {
            export,
            serial: self.serial,
            revision: self.revisions().1,
        });
        self.say("Saving project…");
        Ok(true)
    }

    pub(super) fn cancel_folder_writer(&mut self) {
        if self.projects.writer.take().is_some() {
            studioFolderRelease();
        }
    }

    pub(crate) fn poll_folder_writer(&mut self) {
        let Some(request) = &self.projects.writer else {
            return;
        };
        let result = match studioFolderState().as_str() {
            "waiting" => return,
            "busy" => Err("Another tab is saving this project · retry or save a copy".into()),
            "held" if request.serial == self.serial && request.revision == self.revisions().1 => {
                self.finish_local_save(request.export)
            }
            "held" => Err("Project changed while saving · save again".into()),
            _ => Err("Could not lock the project · retry or save a copy".into()),
        };
        self.cancel_folder_writer();
        if let Err(e) = result {
            self.say(e);
        }
    }
}
