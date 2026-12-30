//! Hosted handoff. Link capabilities live in browser memory only.
#[test]
fn hosted_resources_round_trip_at_the_bundle_limit() {
    let mut b = Studio::new().doc.engine_bundle().unwrap();
    b.resources = BTreeMap::from([
        ("scene/a".into(), vec![77; PART - 1]),
        ("scene/b".into(), vec![80; PART * 3 + 1]),
    ]);
    let expected = b.resources.clone();
    let mut request = json!({});
    pack_files(&mut b, &mut request).unwrap();
    assert!(b.resources.is_empty());
    assert_eq!(request["parts"].as_array().unwrap().len(), 4);
    unpack_files(&mut b, &request).unwrap();
    assert_eq!(expected, b.resources);
    b.resources.clear();
    request["parts"].as_array_mut().unwrap().pop();
    assert!(unpack_files(&mut b, &request).is_err());
}
use crate::*;
use base64::{Engine as _, engine::general_purpose::STANDARD};

// Keep large byte arrays out of serde_json::Value on the WASM heap.
const PART: usize = 2 * 1024 * 1024;
fn pack_files(b: &mut schema_rs::bundle::Bundle, request: &mut Value) -> Result<(), String> {
    schema_rs::bundle::validate_resources(&b.resources)?;
    if b.resources.values().map(Vec::len).sum::<usize>() <= 256 * 1024 {
        return Ok(());
    }
    let mut bytes = Vec::new();
    let mut files = vec![];
    for (name, data) in std::mem::take(&mut b.resources) {
        files.push((name, data.len()));
        bytes.extend(data);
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
fn unpack_files(b: &mut schema_rs::bundle::Bundle, r: &Value) -> Result<(), String> {
    let error = "Incomplete project resources. Reopen the project.";
    if r.get("files").is_none() && r.get("parts").is_none() {
        return Ok(());
    }
    let files: Vec<(String, usize)> =
        serde_json::from_value(r["files"].clone()).map_err(|_| error)?;
    let parts = r["parts"].as_array().ok_or(error)?;
    if !b.resources.is_empty()
        || files.is_empty()
        || files.len() > 256
        || parts.is_empty()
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
    for (name, n) in files {
        let (file, tail) = rest.split_at_checked(n).ok_or(error)?;
        if b.resources.insert(name, file.to_vec()).is_some() {
            return Err(error.into());
        }
        rest = tail;
    }
    if !rest.is_empty() {
        return Err(error.into());
    }
    schema_rs::bundle::validate_resources(&b.resources)
}
#[derive(Default)]
pub(crate) struct Cloud {
    pub pending: bool,
    linked: bool,
    write: bool,
    include_chat: bool,
    chat_in_history: bool,
    snapshot: bool,
    versions: Vec<String>,
    message: String,
    revision: u64,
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
    pub(crate) fn dismiss_ai_invite(&self) {
        #[cfg(target_arch = "wasm32")]
        if self.extension_enabled("schema.sharing") {
            studioCloudCloseInvite();
        }
    }
    pub(crate) fn reset_cloud(&mut self) {
        #[cfg(target_arch = "wasm32")]
        if self.extension_enabled("schema.sharing") || self.cloud.linked || self.cloud.pending {
            studioCloudReset();
        }
        self.cloud = Default::default();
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
            c.btn(row(), "open:Projects", "Open Projects", false);
            return y;
        }
        let h = &self.cloud;
        c.label(
            row(),
            if h.snapshot {
                "Saved snapshot · read only"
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
        if h.write {
            c.btn(row(), "cloud:save", "Save new version", true);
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
            c.btn(row(), "cloud:rotate", "Replace edit link", false);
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
        c.label(row(), "Anyone with the edit link can save.", 11., DIM);
        c.btn(row(), "cloud:importClassic", "Import Classic link…", false);
        if h.linked {
            c.label(
                row(),
                if h.chat_in_history {
                    "Older chats stay visible on this link."
                } else {
                    "Links include all saved versions."
                },
                11.,
                DIM,
            );
            c.label(row(), "A copy starts a new history.", 11., DIM);
        }
        if h.pending {
            c.label(row(), "Working…", 12., MINT)
        } else {
            c.label(row(), &h.message, 12., MINT)
        }
        if !h.versions.is_empty() {
            c.label(row(), "Saved versions · open in new tab", 13., WHITE);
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
        if self.extension_enabled("schema.stagehand") {
            c.label(row(), "Stagehand access", 14., WHITE);
            c.btn(row(), "cloud:invite", "Create AI invite…", false);
            c.label(row(), "Admin only · 7 days · billed to host", 11., DIM);
        }
        y
    }
    pub(crate) fn cloud_action(&mut self, op: &str) -> Result<(), String> {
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
        let mut request = json!({"action":op});
        if let Some(index) = op.strip_prefix("version:") {
            let index = index
                .parse::<usize>()
                .ok()
                .filter(|&i| i < self.cloud.versions.len())
                .ok_or("Version unavailable")?;
            request = json!({"action":"version","index":index});
        }
        if op == "create" || op == "save" {
            if !self.doc.portable_files.is_empty() {
                return Err(
                    "This project includes extra files · use Projects → Save portable to keep them"
                        .into(),
                );
            }
            self.sync_view();
            let mut b = self.doc.engine_bundle()?;
            b.project.output.enabled = false;
            if !self.cloud.include_chat {
                crate::stagehand::omit_conversation(&mut b.project);
            }
            pack_files(&mut b, &mut request)?;
            request["document"] = json!({"name":b.project.name,"bundle":b});
            request["includeChat"] = json!(self.cloud.include_chat);
        }
        #[cfg(target_arch = "wasm32")]
        studioCloud(&request.to_string());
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
            if let Some(classic) = r.get("classic") {
                if self.serial != self.cloud.revision
                    || self.drag.is_some()
                    || self.preview
                    || self.stagehand_preview_doc().is_some()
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
                if self.serial != self.cloud.revision {
                    self.say("Local changes kept. Reopen the shared link in a new tab.");
                    return;
                }
                let opened = (|| -> Result<(), String> {
                    let mut bundle =
                        serde_json::from_value(b.clone()).map_err(|e| e.to_string())?;
                    unpack_files(&mut bundle, &r)?;
                    self.open_engine_bundle(bundle, Default::default(), false, false)
                })();
                if let Err(e) = opened {
                    self.say(e);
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
            }
            self.cloud.linked = r["linked"] == true;
            self.cloud.write = r["write"] == true;
            self.cloud.snapshot = r["snapshot"] == true;
            self.cloud.chat_in_history = r["chatInHistory"] == true;
            if r["saved"] == true || r.get("bundle").is_some() {
                self.cloud.include_chat = false;
            }
            self.cloud.versions = serde_json::from_value(r["versions"].clone()).unwrap_or_default();
            self.cloud.message = r["message"]
                .as_str()
                .unwrap_or("Sharing unavailable")
                .into();
            self.say(self.cloud.message.clone());
        }
    }
}
