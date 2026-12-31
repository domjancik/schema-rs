//! Hosted handoff. Link capabilities live in browser memory only.
#[test]
fn share_only_committed_stacks_and_round_trip_attachments_separately() {
    let mut s = Studio::new();
    s.action("savecontent");
    let original = s.authored_bundle().unwrap();
    assert_eq!(original.assets.stacks.len(), 1);
    s.stagehand_submit("Make all lights pulse blue").unwrap();
    assert_ne!(
        s.stagehand_preview_doc().unwrap().project.content,
        original.project.content
    );
    let request = s.hosted_document("create", true).unwrap();
    assert_eq!(
        request["document"]["bundle"]["assets"]["stacks"],
        json!(original.assets.stacks)
    );
    assert_eq!(
        request["document"]["bundle"]["project"]["content"],
        json!(original.project.content)
    );
    assert!(!request.to_string().contains("Make all lights pulse blue"));
    let mut b = original.clone();
    let name = "vendor/file.bin".to_string();
    b.resources.insert(name.clone(), vec![9, 7]);
    let extras = Files::from([(name.clone(), vec![1, 0, 255]), ("empty".into(), vec![])]);
    let mut req = json!({});
    pack_files(&mut b, &extras, &mut req).unwrap();
    assert_eq!(unpack_files(&mut b, &req).unwrap(), extras);
    assert_eq!(b.resources[&name], [9, 7]);
    let empty = Files::from([("zero".into(), vec![])]);
    b.resources.clear();
    pack_files(&mut b, &empty, &mut req).unwrap();
    assert_eq!(unpack_files(&mut b, &req).unwrap(), empty);
    for path in ["EDITOR.JSON", "editor.json/prompt", "../bad", "a//b"] {
        assert!(pack_files(&mut b, &Files::from([(path.to_string(), vec![])]), &mut req).is_err());
        assert!(unpack_files(&mut b, &json!({"files":[["studio",path,0]],"parts":[]})).is_err());
    }
}
#[test]
fn hosted_resources_round_trip_at_the_bundle_limit() {
    let mut b = Studio::new().doc.engine_bundle().unwrap();
    b.resources = BTreeMap::from([
        ("scene/a".into(), vec![77; PART - 1]),
        ("scene/b".into(), vec![80; PART * 3 + 1]),
    ]);
    let expected = b.resources.clone();
    let mut request = json!({});
    pack_files(&mut b, &Files::new(), &mut request).unwrap();
    assert!(b.resources.is_empty());
    assert_eq!(request["parts"].as_array().unwrap().len(), 4);
    unpack_files(&mut b, &request).unwrap();
    assert_eq!(expected, b.resources);
    b.resources.clear();
    request["parts"].as_array_mut().unwrap().pop();
    assert!(unpack_files(&mut b, &request).is_err());
}
use crate::*;
#[cfg(not(target_arch = "wasm32"))]
mod review;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use schema_rs::project_folder::{Files, validate_paths};

// Keep large byte arrays out of serde_json::Value on the WASM heap.
const PART: usize = 2 * 1024 * 1024;
#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum Entry {
    Resource(String, usize),
    Attachment(Partition, String, usize),
}
#[derive(Serialize, Deserialize)]
enum Partition {
    #[serde(rename = "studio")]
    Studio,
}
fn validate_inventory(resources: &Files, attachments: &Files) -> Result<(), String> {
    schema_rs::bundle::validate_resources(resources)?;
    if resources.len() + attachments.len() > 256
        || resources
            .values()
            .chain(attachments.values())
            .map(Vec::len)
            .sum::<usize>()
            > 4 * PART
    {
        return Err(
            "Sharing supports 256 files and 8 MiB total · save a portable file instead".into(),
        );
    }
    let mut paths = Files::new();
    for name in resources.keys() {
        paths.insert(format!("resources/{name}"), vec![]);
    }
    for name in attachments.keys() {
        if name
            .split('/')
            .next()
            .is_some_and(|s| s.eq_ignore_ascii_case("editor.json"))
        {
            return Err("Editor history cannot be shared as an attachment".into());
        }
        paths.insert(format!("studio/{name}"), vec![]);
    }
    validate_paths(&paths)
}
fn pack_files(
    b: &mut schema_rs::bundle::Bundle,
    attachments: &Files,
    request: &mut Value,
) -> Result<(), String> {
    validate_inventory(&b.resources, attachments)?;
    if attachments.is_empty() && b.resources.values().map(Vec::len).sum::<usize>() <= 256 * 1024 {
        return Ok(());
    }
    let mut bytes = Vec::new();
    let mut files = vec![];
    for (name, data) in std::mem::take(&mut b.resources) {
        files.push(Entry::Resource(name, data.len()));
        bytes.extend(data);
    }
    for (name, data) in attachments {
        files.push(Entry::Attachment(
            Partition::Studio,
            name.clone(),
            data.len(),
        ));
        bytes.extend_from_slice(data);
    }
    request["files"] = json!(files);
    request["parts"] = json!(
        bytes
            .chunks(PART)
            .map(|chunk| STANDARD.encode(chunk))
            .collect::<Vec<_>>()
    );
    Ok(())
}
#[cfg(any(test, target_arch = "wasm32"))]
fn import_hosted_bundle(raw: &Value, reply: &Value) -> Result<schema_rs::bundle::Bundle, String> {
    let mut bundle: schema_rs::bundle::Bundle =
        serde_json::from_value(raw.clone()).map_err(|e| e.to_string())?;
    // Early hosted writers stored extension records next to the bundle.
    // Fold them into the candidate before any validation or editor activation.
    // Never resolve two different copies of an authored record by guessing.
    if let Some(records) = reply.get("legacyExtensions") {
        let records = records.as_object().ok_or("Invalid hosted extension data")?;
        let scene = &mut bundle.project.scene;
        for (id, value) in records {
            if let Some(inner) = scene.extensions.get(id) {
                if inner != value {
                    return Err(format!(
                        "Conflicting copies of {} · original link unchanged",
                        short(id, 64)
                    ));
                }
            } else {
                scene.extensions.insert(id.clone(), value.clone());
            }
        }
        scene.validate(&bundle.project.fixtures)?;
    }
    Ok(bundle)
}
#[cfg(any(test, target_arch = "wasm32"))]
fn unpack_files(b: &mut schema_rs::bundle::Bundle, r: &Value) -> Result<Files, String> {
    let error = "Incomplete project resources. Reopen the project.";
    if r.get("files").is_none() && r.get("parts").is_none() {
        return Ok(Files::new());
    }
    let files: Vec<Entry> = serde_json::from_value(r["files"].clone()).map_err(|_| error)?;
    let parts = r["parts"].as_array().ok_or(error)?;
    if !b.resources.is_empty()
        || files.is_empty()
        || files.len() > 256
        || (parts.is_empty() && !files.iter().any(|e| matches!(e, Entry::Attachment(..))))
        || parts.len() > 4
    {
        return Err(error.into());
    }
    let mut bytes = Vec::new();
    for (i, p) in parts.iter().enumerate() {
        let data = STANDARD
            .decode(p.as_str().ok_or(error)?)
            .map_err(|_| error)?;
        if data.is_empty() || data.len() > PART || i + 1 < parts.len() && data.len() != PART {
            return Err(error.into());
        }
        bytes.extend(data);
    }
    let mut rest = bytes.as_slice();
    let mut attachments = Files::new();
    for entry in files {
        let (dest, name, n) = match entry {
            Entry::Resource(name, n) => (&mut b.resources, name, n),
            Entry::Attachment(Partition::Studio, name, n) => (&mut attachments, name, n),
        };
        let (file, tail) = rest.split_at_checked(n).ok_or(error)?;
        if dest.insert(name, file.to_vec()).is_some() {
            return Err(error.into());
        }
        rest = tail;
    }
    if !rest.is_empty() {
        return Err(error.into());
    }
    validate_inventory(&b.resources, &attachments)?;
    Ok(attachments)
}
#[derive(Default)]
pub(crate) struct Cloud {
    #[cfg(not(target_arch = "wasm32"))]
    review: Option<review::Review>,
    pub pending: bool,
    linked: bool,
    write: bool,
    include_chat: bool,
    chat_in_history: bool,
    saved_chat: bool,
    snapshot: bool,
    newer_version: bool,
    versions: Vec<String>,
    // Only display labels cross the browser boundary. Source capabilities
    // stay in the transport and are never part of a Studio project.
    classic_versions: Vec<String>,
    message: String,
    revision: u64,
    // Local authored state when the upload started. The server base and
    // the local folder save point have separate lifetimes.
    uploading: Option<u64>,
    shared: Option<u64>,
}
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
extern "C" {
    fn studioCloud(request: &str);
    fn studioCloudTake() -> String;
    fn studioCloudStart() -> bool;
    fn studioCloudReset();
    fn studioCloudCloseInvite();
}
impl Studio {
    fn unshared_changes(&self) -> bool {
        self.cloud
            .shared
            .is_some_and(|code| code != self.revision_codes().1)
    }
    #[cfg(any(test, target_arch = "wasm32"))]
    fn finish_cloud_save(&mut self, saved: bool) {
        if let Some(code) = self.cloud.uploading.take().filter(|_| saved) {
            self.cloud.shared = Some(code);
        }
    }
    pub(crate) fn dismiss_ai_invite(&self) {
        #[cfg(target_arch = "wasm32")]
        studioCloudCloseInvite();
    }
    pub(crate) fn dismiss_chat_review(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.cloud.review = None;
        }
    }
    pub(crate) fn reset_cloud(&mut self) {
        #[cfg(target_arch = "wasm32")]
        if self.extension_enabled("schema.sharing") || self.cloud.linked || self.cloud.pending {
            studioCloudReset();
        }
        self.cloud = Default::default();
    }
    pub(crate) fn fork_sharing(&mut self) {
        // Ordinary project installation can be the middle of accepting
        // a hosted link. An explicit local copy must also drop that handoff.
        #[cfg(target_arch = "wasm32")]
        if self.cloud.pending {
            studioCloud("{\"action\":\"discard\"}");
        }
        self.reset_cloud();
    }
    pub(crate) fn cloud_start(&mut self) {
        #[cfg(target_arch = "wasm32")]
        if studioCloudStart() {
            self.cloud.pending = true;
            self.cloud.revision = self.serial;
            self.say("Opening shared project…");
        }
    }
    pub(crate) fn cloud_panel(&self, c: &mut Canvas, r: Box2, offset: f32) -> f32 {
        let r = r.inset(11.);
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(review) = &self.cloud.review {
            return review.panel(c, r, offset);
        }
        let mut y = -offset;
        let mut row = || {
            let q = r.part(0., y, r.w, 32.);
            y += 38.;
            q
        };
        c.label(row(), "Project sharing", 15., WHITE);
        if !cfg!(target_arch = "wasm32") {
            c.label(row(), "Send the file from the saves folder", 12., DIM);
            let chat = self.projects.portable_chat;
            c.btn(
                row(),
                "portablechat",
                if chat {
                    "Include chat once"
                } else {
                    "Omit chat"
                },
                chat,
            );
            c.btn(row(), "export:portable", "Save portable file", false);
            if self.extension_enabled("schema.stagehand") && !self.review_turns().is_empty() {
                c.btn(row(), "cloud:review", "Share chat only…", false);
            }
            c.btn(row(), "open:Projects", "Open Projects", false);
            return y;
        }
        let h = &self.cloud;
        if !h.classic_versions.is_empty() {
            c.label(row(), "Classic Temple versions", 14., WHITE);
            c.label(row(), "Open a copy in a new tab.", 12., MINT);
            c.label(row(), "The original stays unchanged.", 11., DIM);
            for (i, label) in h.classic_versions.iter().enumerate() {
                let prefix = if i == 0 { "Latest" } else { "Open" };
                c.btn(
                    row(),
                    &format!("cloud:classicVersion:{i}"),
                    &format!("{prefix} · {label}"),
                    false,
                );
            }
            c.btn(row(), "cloud:cancelClassic", "Cancel", false);
            return y;
        }
        if self.extension_enabled("schema.stagehand") && !self.review_turns().is_empty() {
            c.btn(row(), "cloud:review", "Share chat only…", false);
        }
        if !self.doc.portable_files.is_empty() {
            c.label(
                row(),
                &format!(
                    "Shares all {} attached files",
                    self.doc.portable_files.len()
                ),
                12.,
                GOLD,
            );
        }
        if self.stagehand_preview_doc().is_some() {
            c.label(row(), "Saves the project before Preview", 12., GOLD);
        }
        c.label(
            row(),
            if h.snapshot {
                "Saved snapshot · read only"
            } else if h.newer_version {
                "Newer version online · local work kept"
            } else if h.write && self.unshared_changes() {
                "Local changes not shared"
            } else if h.write {
                "Editing a shared project"
            } else if h.linked {
                "Viewing a shared project"
            } else {
                "Local project"
            },
            12.,
            MINT,
        );
        c.btn(
            row(),
            "cloud:chat",
            if h.include_chat {
                "Next save  ·  With chat"
            } else {
                "Next save  ·  No chat"
            },
            h.include_chat,
        );
        c.btn(
            row(),
            "cloud:create",
            if h.linked && !h.include_chat && h.chat_in_history {
                "Create copy without chat"
            } else if h.snapshot {
                "Restore as separate copy"
            } else if h.linked {
                "Create separate copy"
            } else {
                "Create shared project"
            },
            false,
        );
        c.btn(
            row(),
            "cloud:backup",
            if h.include_chat {
                "Download backup with chat"
            } else {
                "Download backup without chat"
            },
            false,
        );
        if h.newer_version {
            c.btn(row(), "cloud:latest", "View latest in a new tab", true);
        } else if h.write {
            c.btn(
                row(),
                "cloud:save",
                if self.unshared_changes() {
                    "Save local changes"
                } else {
                    "Save new version"
                },
                true,
            );
        }
        if h.write {
            c.btn(
                row(),
                "cloud:edit",
                if h.chat_in_history {
                    "Copy edit link · includes chat"
                } else {
                    "Copy edit link"
                },
                false,
            );
            if !h.newer_version {
                c.btn(row(), "cloud:rotate", "Replace edit link", false);
            }
        }
        if h.linked {
            c.btn(
                row(),
                "cloud:view",
                if h.chat_in_history {
                    "Copy view link · includes chat"
                } else {
                    "Copy view link"
                },
                false,
            );
        }
        c.label(
            row(),
            if h.newer_version && h.write {
                "Edit link opens the newer version."
            } else {
                "Anyone with the edit link can save."
            },
            11.,
            DIM,
        );
        if h.write && self.extension_enabled("schema.stagehand") {
            if h.saved_chat {
                c.btn(row(), "cloud:report", "Review development report…", false);
            }
            c.btn(row(), "cloud:removeReport", "Delete report by ID…", false);
        }
        if !h.versions.is_empty() {
            c.btn(row(), "cloud:refresh", "Refresh saved versions", false);
        }
        if h.linked {
            c.label(
                row(),
                if h.chat_in_history {
                    "Older chats stay visible on this link."
                } else {
                    "Links include the last 5 versions."
                },
                11.,
                DIM,
            );
        }
        if h.pending {
            c.label(row(), "Working…", 12., MINT)
        } else {
            c.label(row(), &h.message, 12., MINT)
        }
        if !h.versions.is_empty() {
            c.label(row(), "Last 5 saves · open in new tab", 13., WHITE);
            for (i, date) in h.versions.iter().enumerate() {
                let prefix = if i == 0 { "Latest" } else { "Open" };
                c.btn(
                    row(),
                    &format!("cloud:version:{i}"),
                    &format!("{prefix} · {date}"),
                    false,
                );
            }
        }
        c.btn(row(), "cloud:importClassic", "Import Classic link…", false);
        if self.extension_enabled("schema.stagehand") {
            c.label(row(), "Stagehand access", 14., WHITE);
            c.btn(row(), "cloud:invite", "Create AI invite…", false);
            c.label(row(), "Admin only · 7 days · billed to host", 11., DIM);
        }
        y
    }
    fn hosted_document(&self, op: &str, include_chat: bool) -> Result<Value, String> {
        let mut request = json!({"action":op,"includeChat":include_chat});
        let mut b = self.hosted_bundle()?;
        b.project.output.enabled = false;
        if include_chat {
            self.include_session_chat(&mut b.project)?;
        } else {
            crate::stagehand::omit_conversation(&mut b.project);
        }
        pack_files(&mut b, &self.doc.portable_files, &mut request)?;
        request["document"] = json!({"name":b.project.name,"bundle":b});
        Ok(request)
    }
    pub(crate) fn cloud_action(&mut self, op: &str) -> Result<(), String> {
        #[cfg(not(target_arch = "wasm32"))]
        if op == "review" || op.starts_with("review:") {
            return self.desktop_chat_review(op);
        }
        #[cfg(target_arch = "wasm32")]
        if op == "review" {
            if !self.extension_enabled("schema.stagehand") {
                return Err("Enable Stagehand first".into());
            }
            let rows = self.review_turns();
            if rows.is_empty() {
                return Err("No completed exchanges to share".into());
            }
            studioCloud(&json!({"action":"review","rows":rows}).to_string());
            return Ok(());
        }
        if op == "backup" {
            let previous = self.projects.portable_chat;
            self.projects.portable_chat = self.cloud.include_chat;
            let result = self.export("portable");
            self.projects.portable_chat = previous;
            return result;
        }
        if self.cloud.pending {
            return Err("Another sharing request is in progress".into());
        }
        if op == "chat" {
            self.cloud.include_chat ^= true;
            return Ok(());
        }
        if !cfg!(target_arch = "wasm32") {
            return Err("Use the browser to share online".into());
        }
        if op == "invite" {
            if !self.extension_enabled("schema.stagehand") {
                return Err("Enable Stagehand first".into());
            }
            #[cfg(target_arch = "wasm32")]
            studioCloud("{\"action\":\"invite\"}");
            return Ok(());
        }
        let _request = if op == "latest" && self.cloud.newer_version {
            json!({"action":"version","index":0})
        } else if let Some(index) = op.strip_prefix("classicVersion:") {
            let index = index
                .parse::<usize>()
                .ok()
                .filter(|&i| i < self.cloud.classic_versions.len())
                .ok_or("Choose a Classic link again")?;
            json!({"action":"classicVersion","index":index})
        } else if let Some(index) = op.strip_prefix("version:") {
            let index = index
                .parse::<usize>()
                .ok()
                .filter(|&i| i < self.cloud.versions.len())
                .ok_or("Version unavailable")?;
            json!({"action":"version","index":index})
        } else if op == "create" || op == "save" {
            self.sync_view();
            let request = self.hosted_document(op, self.cloud.include_chat)?;
            self.cloud.uploading = Some(self.revision_codes().1);
            request
        } else {
            json!({"action":op})
        };
        #[cfg(target_arch = "wasm32")]
        studioCloud(&_request.to_string());
        self.cloud.pending = true;
        self.cloud.revision = self.serial;
        Ok(())
    }
    pub(crate) fn cloud_poll(&mut self) {
        #[cfg(target_arch = "wasm32")]
        if self.cloud.pending {
            let raw = studioCloudTake();
            if raw.is_empty() {
                return;
            }
            self.cloud.pending = false;
            let r: Value = serde_json::from_str(&raw).unwrap_or_default();
            self.finish_cloud_save(r["saved"] == true);
            self.cloud.classic_versions =
                serde_json::from_value(r["classicVersions"].clone()).unwrap_or_default();
            if !self.cloud.classic_versions.is_empty() {
                for (id, kind) in &self.layout.items {
                    if kind == "Share" {
                        self.scroll.remove(id);
                    }
                }
            }
            if let Some(classic) = r.get("classic") {
                if self.serial != self.cloud.revision
                    || self.drag.is_some()
                    || self.preview
                    || self.stagehand_preview_doc().is_some()
                    || self.repatch.is_some()
                    || self.desk.open && self.desk.locked
                    || self.output_state().busy()
                {
                    self.say("Local work kept · import the Classic link again");
                } else if let Err(error) = self.open_classic(classic.clone()) {
                    self.cloud.message = error.clone();
                    self.say(error);
                } else if self.classic_review.is_some() {
                    self.cloud.message = "Compare the Classic layouts in Projects".into();
                } else {
                    self.cloud.message = "Classic copy · create a new link to share".into();
                }
                return;
            }
            if let Some(b) = r.get("bundle") {
                if self.serial != self.cloud.revision
                    || self.drag.is_some()
                    || self.preview
                    || self.stagehand_preview_doc().is_some()
                    || self.repatch.is_some()
                    || self.desk.open && self.desk.locked
                    || self.output_state().busy()
                {
                    studioCloud("{\"action\":\"discard\"}");
                    self.say("Local changes kept. Reopen the shared link in a new tab.");
                    return;
                }
                let opened = (|| -> Result<(), String> {
                    let mut bundle = import_hosted_bundle(b, &r)?;
                    let attachments = unpack_files(&mut bundle, &r)?;
                    self.open_engine_bundle(bundle, attachments, false, false)
                })();
                if let Err(e) = opened {
                    studioCloud("{\"action\":\"discard\"}");
                    self.say(e);
                    return;
                }
                // A patch review has only staged the import. Granting the
                // link here would attach it to the previous document.
                if self.repatch.is_some() {
                    studioCloud("{\"action\":\"discard\"}");
                    self.say("Review channels · import as a local copy");
                    return;
                }
                self.build_layout();
                self.camera = Camera {
                    yaw: 0.58,
                    pitch: 0.49,
                    target: v(0., 1.3, 0.),
                    distance: 17.,
                    ..Default::default()
                };
                studioCloud("{\"action\":\"accept\"}");
                self.cloud.shared = Some(self.revision_codes().1);
            }
            self.cloud.linked = r["linked"] == true;
            self.cloud.write = r["write"] == true;
            self.cloud.snapshot = r["snapshot"] == true;
            self.cloud.newer_version = r["newerVersion"] == true;
            self.cloud.saved_chat = r["savedChat"] == true;
            self.cloud.chat_in_history = r["chatInHistory"] == true;
            if r["saved"] == true || r.get("bundle").is_some() {
                self.cloud.include_chat = false;
            }
            self.cloud.versions = serde_json::from_value(r["versions"].clone()).unwrap_or_default();
            self.cloud.message = r["message"]
                .as_str()
                .unwrap_or("Sharing unavailable")
                .into();
            if r["saved"] == true && self.unshared_changes() {
                self.say("Saved · newer edits still local");
            } else {
                self.say(self.cloud.message.clone());
            }
        }
    }
}

#[test]
fn hosted_records_merge_once_or_leave_the_source_untouched() {
    let s = Studio::new();
    let mut raw = s.hosted_document("create", false).unwrap()["document"]["bundle"].clone();
    let outer = json!({"legacyExtensions":{"vendor.notes":{"items":[2,5]}}});
    let merged = import_hosted_bundle(&raw, &outer).unwrap();
    assert_eq!(
        merged.project.scene.extensions["vendor.notes"]["items"],
        json!([2, 5])
    );
    raw = json!(merged);
    assert!(import_hosted_bundle(&raw, &outer).is_ok());
    let conflict = json!({"legacyExtensions":{"vendor.notes":{"items":[9]}}});
    assert!(
        import_hosted_bundle(&raw, &conflict)
            .err()
            .unwrap()
            .contains("Conflicting copies")
    );
    assert!(import_hosted_bundle(&raw, &json!({"legacyExtensions":{"../wrong":{}}})).is_err());
    assert_eq!(
        raw["project"]["scene"]["extensions"]["vendor.notes"]["items"],
        json!([2, 5])
    );
}

#[test]
#[cfg(not(target_arch = "wasm32"))]
fn local_copy_forgets_write_authority_only_after_success() {
    let mut s = Studio::new();
    s.cloud = Cloud {
        linked: true,
        write: true,
        include_chat: true,
        versions: vec!["original".into()],
        ..Default::default()
    };
    s.projects.portable_chat = true;
    s.save().unwrap();
    assert!(s.cloud.linked && s.cloud.write);
    s.doc.portable_files = std::sync::Arc::new(Files::from([("../outside".into(), vec![1])]));
    assert!(s.project_action("copy").is_err());
    assert!(s.cloud.linked && s.cloud.write && s.cloud.include_chat && s.projects.portable_chat);
    s.doc.portable_files = Default::default();
    s.cloud.pending = true;
    s.cloud.uploading = Some(s.revision_codes().1);
    let before = s.doc.project.clone();
    s.project_action("copy").unwrap();
    assert_eq!(s.doc.project, before);
    assert!(!s.cloud.pending && !s.cloud.linked && !s.cloud.write);
    assert!(!s.cloud.include_chat && !s.projects.portable_chat);
    assert!(s.cloud.versions.is_empty());
    s.finish_cloud_save(true);
    assert!(s.cloud.shared.is_none());
}

#[test]
fn share_keeps_pending_proposals_private() {
    let mut s = Studio::new();
    let before = s.doc.project.clone();
    s.stagehand_submit("Make all lights pulse blue").unwrap();
    let request = s.hosted_document("create", true).unwrap();
    let p = &request["document"]["bundle"]["project"];
    let chat = &p["scene"]["extensions"]["schema.stagehand"];
    assert!(chat.is_null());
    assert_eq!(p["content"], json!(before.content));
    assert!(s.hosted_document("create", false).unwrap()["document"]["bundle"]["project"]["scene"]["extensions"]["schema.stagehand"].is_null());
    assert_eq!(s.doc.project, before);
    s.stagehand_action("apply").unwrap();
}

#[test]
fn saved_definition_remains_dirty_when_an_earlier_upload_finishes() {
    let mut s = Studio::new();
    s.cloud.uploading = Some(s.revision_codes().1);
    let mut d = s.doc.clone();
    d.saved_edit(
        &json!({"action":"save","name":"Reusable","targets":[{"fixture":"fixture-1","layer":0}]}),
    )
    .unwrap();
    s.commit(d, "Save stack").unwrap();
    s.finish_cloud_save(true);
    assert!(s.unshared_changes());
    s.action("undo");
    assert!(!s.unshared_changes());
}

#[test]
fn shared_save_point_follows_uploaded_content_across_edits_and_undo() {
    let mut s = Studio::new();
    let start = s.revision_codes().1;
    s.cloud.uploading = Some(start);
    s.desk_action("keep:0").unwrap();
    s.finish_cloud_save(true);
    assert!(s.unshared_changes());
    s.cloud.uploading = Some(s.revision_codes().1);
    s.finish_cloud_save(false);
    assert!(s.unshared_changes());
    s.action("undo");
    assert!(!s.unshared_changes());
    s.action("savecontent");
    assert!(s.unshared_changes());
    s.cloud.uploading = Some(s.revision_codes().1);
    s.finish_cloud_save(true);
    assert!(!s.unshared_changes());
}
