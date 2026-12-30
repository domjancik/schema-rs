use super::*;
use crate::construction::{INSTALLED, NEED_KIT, temple_mesh, verified_kit};
use schema_rs::{
    bundle::Bundle,
    project_folder::{Files, archive::MAX_ARCHIVE},
};

const KIT: &str = "schema.builder/temple-v1.glb";
fn requires_kit(b: &Bundle) -> bool {
    b.project.scene.nodes.values().any(|n| temple_mesh(&n.kind))
}
pub(super) fn pack(b: &mut Bundle, doc: &Doc) -> Result<(), String> {
    if let Some(bytes) = b.resources.get(KIT) {
        if !verified_kit(bytes) {
            return Err("Conflicting Temple resource".into());
        }
    } else if requires_kit(b) || doc.temple_pack.is_some() {
        b.resources.insert(
            KIT.into(),
            doc.temple_pack
                .as_deref()
                .or(INSTALLED)
                .ok_or(NEED_KIT)?
                .to_vec(),
        );
    }
    Ok(())
}
pub(super) fn unpack(b: &mut Bundle) -> Result<Option<Arc<[u8]>>, String> {
    match b.resources.remove(KIT) {
        None => Ok(None),
        Some(bytes) if verified_kit(&bytes) => Ok(Some(bytes.into())),
        Some(_) => Err("Unrecognized Temple kit revision".into()),
    }
}

impl Studio {
    pub(crate) fn hosted_bundle(&self) -> Result<Bundle, String> {
        let mut bundle = self.authored_bundle()?;
        // Full Studio ships the verified kit. Project-only hosts must carry
        // the loaded copy across an independent link handoff.
        if INSTALLED.is_none() {
            pack(&mut bundle, &self.doc)?;
        }
        Ok(bundle)
    }
    pub(crate) fn portable_project(&self) -> Result<String, String> {
        self.portable_copy(self.projects.portable_chat)
    }
    pub(crate) fn portable_copy(&self, include_chat: bool) -> Result<String, String> {
        let mut bundle = self.authored_bundle()?;
        if include_chat {
            self.include_session_chat(&mut bundle.project)?;
        } else {
            crate::stagehand::omit_conversation(&mut bundle.project);
        }
        pack(&mut bundle, &self.doc)?;
        let id = if !self.projects.id.is_empty() {
            self.projects.id.clone()
        } else if let Some(id) = project_folder::project_id(&bundle.project) {
            id.to_owned()
        } else {
            new_id()?
        };
        Folder {
            id,
            bundle,
            extras: (*self.doc.portable_files).clone(),
        }
        .archive()
    }
    pub(crate) fn open_portable(&mut self, raw: &str) -> Result<(), String> {
        self.classic_review = None;
        if raw.len() > MAX_ARCHIVE {
            return Err("Project exceeds 32 MiB".into());
        }
        if self.output_state().busy()
            || self.drag.is_some()
            || self.preview
            || self.stagehand_preview_doc().is_some()
            || self.cloud.pending
            || self.desk.open && self.desk.locked
        {
            return Err("Finish editing, unlock Perform and stop output before opening".into());
        }
        #[derive(Deserialize)]
        struct Header {
            format: Option<String>,
        }
        if serde_json::from_str::<Header>(raw)
            .map_err(err)?
            .format
            .is_none()
        {
            let value: Value = serde_json::from_str(raw).map_err(err)?;
            if value.get("bundle").is_some()
                || value["project"]["authoring"].get("templeParts").is_some()
            {
                return self.open_classic(value);
            }
            return self.write("bundle", value);
        }
        let (d, repaired) = Self::unpack_portable(raw)?;
        self.install_import(d, repaired)
    }
    // Inspect an archive without installing it, changing the active link or
    // publishing any source content to the evaluator.
    pub(crate) fn decode_portable(raw: &str) -> Result<(Doc, bool), String> {
        let (d, repaired) = Self::unpack_portable(raw)?;
        crate::bridge::bundled(d.project.clone(), d.extras.as_deref())?;
        Ok((d, repaired))
    }
    fn unpack_portable(raw: &str) -> Result<(Doc, bool), String> {
        if raw.len() > MAX_ARCHIVE {
            return Err("Project exceeds 32 MiB".into());
        }
        let (mut folder, repaired) = Folder::from_archive(
            raw,
            INSTALLED.map(|pack| ("resources/schema.builder/temple-v1.glb", pack)),
        )?;
        let extras = std::mem::take(&mut folder.extras);
        let d = Self::decode_bundle(folder.into_bundle()?, extras, true)?;
        Ok((d, repaired))
    }
    pub(crate) fn open_engine_bundle(
        &mut self,
        b: Bundle,
        files: Files,
        portable: bool,
        repaired: bool,
    ) -> Result<(), String> {
        self.install_import(Self::decode_bundle(b, files, portable)?, repaired)
    }
    fn decode_bundle(mut b: Bundle, files: Files, portable: bool) -> Result<Doc, String> {
        b.project.output.enabled = false;
        map_art::check_images(&b.project)?;
        let kit = unpack(&mut b)?;
        if (portable || INSTALLED.is_none()) && kit.is_none() && requires_kit(&b) {
            return Err("Project is missing its Temple kit".into());
        }
        let mut d = Doc::new(std::mem::replace(&mut b.project, seed()));
        d.portable_files = Arc::new(files);
        d.temple_pack = kit;
        d.extract_modules(&mut b)?;
        d.extras = Some(serde_json::to_string(&b).map_err(err)?);
        Ok(d)
    }
    fn install_import(&mut self, d: Doc, repaired: bool) -> Result<(), String> {
        // A collision is repairable. Validate the full bundle on the resolved
        // draft (here or in repatch), never publish the unreviewed patch.
        if self.review_patch(&d, "Import bundle", true)? {
            return Ok(());
        }
        crate::bridge::bundled(d.project.clone(), d.extras.as_deref())?;
        self.commit(d, "Bundle loaded")?;
        if repaired {
            self.say("Recovered Temple geometry from a verified local copy · save a new file")
        }
        Ok(())
    }
}

#[test]
fn portable_temple_reopens_and_repairs_only_the_known_kit() {
    let mut s = Studio::new();
    s.load_temple(true).unwrap();
    s.action("builder:add:door");
    s.refresh_geometry().unwrap();
    let count = s.scenery.model.as_ref().unwrap().indices.len();
    let raw = s.portable_project().unwrap();
    let mut t = Studio::new();
    t.open_portable(&raw).unwrap();
    assert_eq!(t.doc.temple_pack.as_deref(), INSTALLED);
    t.refresh_geometry().unwrap();
    assert_eq!(t.scenery.model.as_ref().unwrap().indices.len(), count);
    let mut data: Value = serde_json::from_str(&raw).unwrap();
    let key = project_folder::archive::digest(INSTALLED.unwrap());
    let objects = data["objects"].as_array_mut().unwrap();
    objects.retain(|o| o[0] != key);
    let repaired = serde_json::to_string(&data).unwrap();
    t.open_portable(&repaired).unwrap();
    assert!(t.doc.temple_pack.is_some());
    let serial = t.serial;
    data["objects"][0][1] = json!("AA==");
    assert!(t.open_portable(&data.to_string()).is_err());
    assert_eq!(serial, t.serial);
}
