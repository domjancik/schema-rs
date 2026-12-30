//! Project persistence. The engine owns the folder format, validation and identity.
use super::*;
use schema_rs::project_folder::{self, Folder};
use std::path::{Path, PathBuf};

const EDITOR: &str = "editor.json";
mod attachments;
mod modules;
mod portable;
#[cfg(target_arch = "wasm32")]
mod writer;

// The current graph, Show, images, LED data and resources live only in the bundle.
// Navigation and undo still belong to the Studio document.
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Editor {
    #[serde(skip_serializing_if = "Option::is_none")]
    modules: Option<modules::History>,
    #[serde(skip_serializing_if = "Option::is_none")]
    attachments: Option<attachments::History>,
    fixture: String,
    layer: usize,
    selection: u64,
    route: Vec<(u64, String)>,
    group: BTreeSet<String>,
    layout: Layout,
    stack_order: Vec<String>,
    #[serde(skip_serializing)]
    library: Vec<Stack>,
    undo: Vec<(Doc, String)>,
    redo: Vec<(Doc, String)>,
    history: Vec<(String, Doc)>,
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

// Keep the engine's keys intact. Studio's saved stack list is ordered and
// may contain several versions of a stack with the same display name.
fn include_stacks(bundle: &mut schema_rs::bundle::Bundle, library: &[Stack]) -> Vec<String> {
    let stacks = &mut bundle.assets.stacks;
    let mut used = BTreeSet::new();
    let mut order = Vec::new();
    for stack in library {
        let key = stacks
            .iter()
            .find(|(key, value)| !used.contains(*key) && *value == stack)
            .map(|(key, _)| key.clone())
            .unwrap_or_else(|| {
                let mut key = stack.name.trim().to_string();
                if key.is_empty() {
                    key = "Stack".into()
                }
                let mut i = 2;
                let base = key.clone();
                while stacks.contains_key(&key) {
                    key = format!("{base} {i}");
                    i += 1;
                }
                stacks.insert(key.clone(), stack.clone());
                key
            });
        used.insert(key.clone());
        order.push(key);
    }
    order
}

impl Save {
    fn folder(mut self, id: String) -> Result<Folder, String> {
        let mut bundle = self.doc.engine_bundle()?;
        // Attachments follow the authored revision, including Undo and Save a copy.
        // Never merge files from a different revision on disk into this snapshot.
        let mut extras = (*self.doc.portable_files).clone();
        #[cfg(not(target_arch = "wasm32"))]
        portable::pack(&mut bundle, &self.doc)?;
        let stack_order = include_stacks(&mut bundle, &self.library);
        // An external editor can change the current images. Pool history separately.
        self.images(false, false)?;
        let editor = Editor {
            modules: modules::History::capture(&mut self),
            attachments: attachments::History::capture(&self),
            fixture: self.doc.fixture,
            layer: self.doc.layer,
            selection: self.doc.selection,
            route: self.doc.route,
            group: self.group,
            layout: self.layout,
            stack_order,
            library: vec![],
            undo: self.undo,
            redo: self.redo,
            history: self.history,
        };
        extras.insert(EDITOR.into(), serde_json::to_vec(&editor).map_err(err)?);
        Ok(Folder { id, bundle, extras })
    }

    fn from_folder(mut folder: Folder) -> Result<Self, String> {
        let editor: Editor = folder
            .extras
            .get(EDITOR)
            .map(|raw| serde_json::from_slice(raw))
            .transpose()
            .map_err(err)?
            .unwrap_or_default();
        let mut b = folder.bundle;
        let mut library = editor.library;
        let mut seen = BTreeSet::new();
        for key in editor.stack_order.iter().chain(b.assets.stacks.keys()) {
            if seen.insert(key)
                && let Some(stack) = b.assets.stacks.get(key)
            {
                library.push(stack.clone());
            }
        }
        b.project.output.enabled = false;
        map_art::check_images(&b.project)?;
        let mut doc = Doc::new(std::mem::replace(&mut b.project, seed()));
        doc.temple_pack = portable::unpack(&mut b)?;
        doc.extract_modules(&mut b)?;
        folder.extras.remove(EDITOR);
        doc.portable_files = Arc::new(folder.extras);
        if b.plugins != Default::default()
            || !b.resources.is_empty()
            || json!(b.assets) != json!(schema_rs::bundle::Assets::default())
        {
            doc.extras = Some(serde_json::to_string(&b).map_err(err)?);
            crate::bridge::bundled(doc.project.clone(), doc.extras.as_deref())?;
        }
        if !editor.fixture.is_empty() {
            doc.fixture = editor.fixture;
            doc.layer = editor.layer;
            doc.selection = editor.selection;
            doc.route = editor.route;
        }
        let mut save = Self {
            revision: String::new(),
            group: editor.group,
            doc,
            layout: editor.layout,
            library,
            undo: editor.undo,
            redo: editor.redo,
            history: editor.history,
        };
        if let Some(attachments) = editor.attachments {
            attachments.restore(&mut save)?;
        } else if !save.doc.portable_files.is_empty() {
            // Older editors and folders enriched after the last Studio save
            // have no attachment history. All entries inherit the open set.
            for doc in save
                .undo
                .iter_mut()
                .map(|e| &mut e.0)
                .chain(save.redo.iter_mut().map(|e| &mut e.0))
                .chain(save.history.iter_mut().map(|e| &mut e.1))
            {
                doc.portable_files = save.doc.portable_files.clone();
            }
        }
        if let Some(history) = editor.modules {
            history.restore(&mut save)?;
        } else {
            modules::upgrade_history(&mut save)?;
        }
        save.images(true, false)?;
        save.validate()?;
        Ok(save)
    }
}

pub(crate) fn new_id() -> Result<String, String> {
    let mut bytes = [0; 16];
    #[cfg(not(target_arch = "wasm32"))]
    getrandom::fill(&mut bytes).map_err(err)?;
    #[cfg(target_arch = "wasm32")]
    web_sys::window()
        .and_then(|w| w.crypto().ok())
        .and_then(|c| c.get_random_values_with_u8_array(&mut bytes).ok())
        .ok_or("Browser random source unavailable")?;
    Ok(project_folder::uuid(bytes))
}

#[derive(Clone, Serialize, Deserialize, Default)]
struct Entry {
    id: String,
    name: String,
    path: PathBuf,
    #[serde(default)]
    recovery: bool,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Projects {
    #[cfg(target_arch = "wasm32")]
    #[serde(skip)]
    writer: Option<writer::Request>,
    #[serde(skip)]
    pub(crate) portable_chat: bool,
    pub(crate) id: String,
    pub(crate) path: PathBuf,
    pub(crate) root: PathBuf,
    entries: Vec<Entry>,
    warning: String,
    confirm: Option<(String, u64)>,
    baseline: Option<u64>,
}
impl Default for Projects {
    fn default() -> Self {
        Self {
            #[cfg(target_arch = "wasm32")]
            writer: None,
            portable_chat: false,
            #[cfg(not(test))]
            root: PathBuf::from("saves"),
            #[cfg(test)]
            root: std::env::temp_dir().join(new_id().unwrap()),
            entries: vec![],
            id: String::new(),
            path: PathBuf::new(),
            warning: String::new(),
            confirm: None,
            baseline: None,
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod backend {
    use super::*;
    use std::fs;
    // Hold the same inode across validation, recovery and publication. Removing
    // the lock file on release would allow two writers to lock different files.
    pub(super) fn writer(path: &Path) -> Result<fs::File, String> {
        let lock = path.join(".schema-studio.lock");
        match fs::symlink_metadata(&lock) {
            Ok(meta) => {
                if !meta.is_file() {
                    return Err("Invalid Studio project lock file".into());
                }
                #[cfg(windows)]
                {
                    use std::os::windows::fs::MetadataExt;
                    if meta.file_attributes() & 0x400 != 0 {
                        return Err("Invalid Studio project lock file".into());
                    }
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(e) => return Err(err(e)),
        }
        let file = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(lock)
            .map_err(err)?;
        file.try_lock().map_err(|e| match e {
            std::fs::TryLockError::WouldBlock => {
                "Another Studio is saving this project · retry or save a copy".to_string()
            }
            std::fs::TryLockError::Error(e) => err(e),
        })?;
        Ok(file)
    }
    pub(super) fn read(path: &Path) -> Result<Option<Folder>, String> {
        if !path.try_exists().map_err(err)? {
            return Ok(None);
        }
        Folder::load(path).map(Some)
    }
    pub(super) fn write(path: &Path, folder: &Folder) -> Result<(), String> {
        folder.save(path)
    }
    pub(super) fn list(root: &Path) -> Result<Vec<PathBuf>, String> {
        if !root.try_exists().map_err(err)? {
            return Ok(vec![]);
        }
        let mut paths = vec![];
        for item in fs::read_dir(root).map_err(err)? {
            let entry = item.map_err(err)?;
            if entry.file_type().map_err(err)?.is_dir()
                && entry.path().join("schema.json").is_file()
            {
                paths.push(entry.path());
            }
        }
        Ok(paths)
    }
    pub(super) fn legacy(root: &Path, key: &str) -> Result<Option<String>, String> {
        let path = root.join(format!("{key}.json"));
        if !path.try_exists().map_err(err)? {
            return Ok(None);
        }
        fs::read_to_string(path).map(Some).map_err(err)
    }
    pub(super) fn marker(root: &Path, key: &str, id: &str) -> Result<(), String> {
        fs::write(root.join(format!("{key}.json")), json!(id).to_string()).map_err(err)
    }
}

#[cfg(target_arch = "wasm32")]
mod backend {
    use super::*;
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    use wasm_bindgen::JsCast;
    const PACKED: &str = "schema-folder-zlib-v1:";
    const MAX_ROW: usize = 32 * 1024 * 1024;
    const FULL: &str = "Browser storage full · use Save portable or Share to keep this edit";
    fn storage() -> Result<web_sys::Storage, String> {
        web_sys::window()
            .and_then(|w| w.local_storage().ok().flatten())
            .ok_or("Browser storage unavailable".into())
    }
    fn key(path: &Path) -> String {
        format!("schema-folder:{}", path.display())
    }
    pub(super) fn read(path: &Path) -> Result<Option<Folder>, String> {
        let Some(raw) = storage()?
            .get_item(&key(path))
            .map_err(|_| "Cannot read browser project")?
        else {
            return Ok(None);
        };
        let raw = if let Some(encoded) = raw.strip_prefix(PACKED) {
            let bytes = STANDARD.decode(encoded).map_err(err)?;
            let json = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(&bytes, MAX_ROW)
                .map_err(|_| "Damaged or oversized compressed browser project")?;
            String::from_utf8(json).map_err(err)?
        } else {
            raw
        };
        let data: BTreeMap<String, String> = serde_json::from_str(&raw).map_err(err)?;
        let files = data
            .into_iter()
            .map(|(k, v)| Ok((k, STANDARD.decode(v).map_err(err)?)))
            .collect::<Result<_, String>>()?;
        Folder::from_files(&files).map(Some)
    }
    pub(super) fn write(path: &Path, folder: &Folder) -> Result<(), String> {
        let files: BTreeMap<_, _> = folder
            .files()?
            .into_iter()
            .map(|(k, v)| (k, STANDARD.encode(v)))
            .collect();
        let st = storage()?;
        let key = key(path);
        let raw = serde_json::to_string(&files).map_err(err)?;
        // Preserve the original format whenever it fits. A failed setItem
        // leaves the old row intact, so no eviction or delete is needed.
        let quota = |error: &wasm_bindgen::JsValue| {
            error
                .dyn_ref::<web_sys::DomException>()
                .is_some_and(|e| e.name() == "QuotaExceededError")
        };
        match st.set_item(&key, &raw) {
            Ok(()) => return Ok(()),
            Err(e) if quota(&e) => (),
            Err(_) => return Err("Browser storage unavailable".into()),
        }
        if raw.len() > MAX_ROW {
            return Err(FULL.into());
        }
        let compressed = miniz_oxide::deflate::compress_to_vec_zlib(raw.as_bytes(), 1);
        let packed = format!("{PACKED}{}", STANDARD.encode(compressed));
        if packed.len() >= raw.len() {
            return Err(FULL.into());
        }
        st.set_item(&key, &packed).map_err(|e| {
            if quota(&e) {
                FULL
            } else {
                "Browser storage unavailable"
            }
            .into()
        })
    }
    pub(super) fn list(root: &Path) -> Result<Vec<PathBuf>, String> {
        let st = storage()?;
        let prefix = format!("{}/", key(root));
        let mut paths = vec![];
        for i in 0..st.length().map_err(|_| "Cannot list browser projects")? {
            if let Some(k) = st.key(i).ok().flatten()
                && let Some(id) = k.strip_prefix(&prefix)
            {
                paths.push(root.join(id))
            }
        }
        Ok(paths)
    }
    pub(super) fn legacy(_: &Path, key: &str) -> Result<Option<String>, String> {
        storage()?
            .get_item(&format!("atelier-{key}"))
            .map_err(|_| "Cannot read legacy project".into())
    }
    pub(super) fn marker(_: &Path, key: &str, id: &str) -> Result<(), String> {
        storage()?
            .set_item(&format!("atelier-{key}"), &json!(id).to_string())
            .map_err(|_| "Cannot record migration".into())
    }
}

// The comparison covers every authored partition. It is local to this process.
fn baseline(folder: &Folder) -> Result<u64, String> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut hash = DefaultHasher::new();
    serde_json::to_vec(&folder.bundle)
        .map_err(err)?
        .hash(&mut hash);
    folder.extras.hash(&mut hash);
    Ok(hash.finish())
}

impl Projects {
    fn library(&self) -> PathBuf {
        self.root.join("projects")
    }
    fn backup(&self, id: &str) -> PathBuf {
        self.root.join("recovery").join(id)
    }
    fn migrate(&self, index: usize) -> Result<(), String> {
        let key = format!("session-{index}");
        let marker = format!("{key}-converted");
        if backend::legacy(&self.root, &marker)?.is_some() {
            return Ok(());
        }
        let raw = backend::legacy(&self.root, &key)?;
        let old = backend::legacy(&self.root, &format!("{key}-previous"))?;
        if raw.is_none() && old.is_none() {
            return Ok(());
        }
        let id = new_id()?;
        let previous = old.as_deref().and_then(|text| Save::decode(text).ok());
        let current = match raw
            .as_deref()
            .ok_or_else(|| "Missing current save".to_string())
            .and_then(Save::decode)
        {
            Ok(s) => {
                if let Some(save) = previous {
                    backend::write(&self.backup(&id), &save.folder(id.clone())?)?;
                }
                s
            }
            Err(e) => previous.ok_or(e)?,
        };
        let path = self.library().join(&id);
        let folder = current.folder(id.clone())?;
        backend::write(&path, &folder)?;
        let check = backend::read(&path)?.ok_or("Conversion failed")?;
        Save::from_folder(check)?;
        backend::marker(&self.root, &marker, &id)
    }
    fn scan(&mut self) {
        self.warning.clear();
        for i in 1..=3 {
            if let Err(e) = self.migrate(i) {
                self.warning = format!("Legacy save {i} · {e}")
            }
        }
        let mut paths = match backend::list(&self.library()) {
            Ok(v) => v,
            Err(e) => {
                self.warning = e;
                return;
            }
        };
        if !self.path.as_os_str().is_empty() && !paths.contains(&self.path) {
            paths.push(self.path.clone())
        }
        self.entries.clear();
        for path in paths {
            match backend::read(&path) {
                Ok(Some(f)) => self.entries.push(Entry {
                    id: f.id,
                    name: f.bundle.project.name,
                    path,
                    recovery: false,
                }),
                Ok(None) => (),
                Err(e) => self.warning = format!("Unreadable project · {e}"),
            }
        }
        // A damaged or missing current manifest must not hide an intact backup.
        // Check the identity in the backup itself before offering a read-only source.
        let known: BTreeSet<_> = self.entries.iter().map(|e| self.backup(&e.id)).collect();
        match backend::list(&self.root.join("recovery")) {
            Ok(backups) => {
                for path in backups {
                    if !known.contains(&path)
                        && let Ok(Some(f)) = backend::read(&path)
                        && path == self.backup(&f.id)
                    {
                        self.entries.push(Entry {
                            id: f.id,
                            name: format!("Recover copy · {}", f.bundle.project.name),
                            path,
                            recovery: true,
                        });
                    }
                }
            }
            Err(e) => self.warning = format!("Cannot list backups · {e}"),
        }
        self.entries
            .sort_by(|a, b| (&a.name, &a.id).cmp(&(&b.name, &b.id)));
    }
}

pub(crate) fn validate_portable_resources(doc: &Doc) -> Result<(), String> {
    let mut b = doc.engine_bundle()?;
    portable::pack(&mut b, doc)?;
    schema_rs::bundle::validate_resources(&b.resources)
}

impl Studio {
    pub fn refresh_names(&mut self) {
        self.projects.scan()
    }
    pub(crate) fn switch_project(&mut self, doc: &Doc) {
        self.detach_project();
        self.library = doc
            .extras
            .as_ref()
            .and_then(|raw| serde_json::from_str::<schema_rs::bundle::Bundle>(raw).ok())
            .map(|bundle| bundle.assets.stacks.into_values().collect())
            .unwrap_or_default();
    }
    fn detach_project(&mut self) {
        #[cfg(target_arch = "wasm32")]
        self.cancel_folder_writer();
        self.projects.portable_chat = false;
        self.projects.baseline = None;
        self.projects.id.clear();
        self.projects.path.clear();
        self.projects.confirm = None;
        self.revisions = Default::default();
        self.reset_machine();
    }
    fn bind_folder(&mut self, id: String, path: PathBuf, previous: bool) {
        let changed = self.projects.id != id || self.projects.path != path;
        self.projects.path = path;
        self.projects.id = id;
        self.projects.confirm = None;
        if changed {
            self.reset_machine()
        }
        self.revisions.saved = self.revisions().1;
        self.revisions.recovered = None;
        self.revisions.previous = previous;
        let projects = &mut self.projects;
        projects.entries.retain(|entry| entry.path != projects.path);
        projects.entries.push(Entry {
            id: projects.id.clone(),
            path: projects.path.clone(),
            name: self.doc.project.name.clone(),
            recovery: false,
        });
        projects
            .entries
            .sort_by(|a, b| (&a.name, &a.id).cmp(&(&b.name, &b.id)));
    }
    pub(crate) fn authored_bundle(&self) -> Result<schema_rs::bundle::Bundle, String> {
        let mut bundle = self.doc.engine_bundle()?;
        include_stacks(&mut bundle, &self.library);
        Ok(bundle)
    }
    pub(crate) fn lighting_bundle(&self) -> Result<Value, String> {
        let bundle = self.authored_bundle()?;
        Ok(json!(bundle.into_playback()?))
    }
    pub(crate) fn transfer_bundle(&self) -> Result<Value, String> {
        let bundle = self.authored_bundle()?;
        if self.projects.id.is_empty() {
            return Ok(json!(bundle));
        }
        let folder = Folder {
            id: self.projects.id.clone(),
            bundle,
            extras: Default::default(),
        };
        Ok(json!(folder.into_bundle()?))
    }
    pub fn save(&mut self) -> Result<(), String> {
        self.save_folder(false, None)
    }
    pub(crate) fn request_save(&mut self, export: bool) -> Result<(), String> {
        #[cfg(target_arch = "wasm32")]
        if self.begin_folder_writer(export)? {
            return Ok(());
        }
        self.finish_local_save(export)
    }
    fn finish_local_save(&mut self, export: bool) -> Result<(), String> {
        if export {
            self.save_export()
        } else {
            self.save()
        }
    }
    fn save_folder(&mut self, copy: bool, custom: Option<PathBuf>) -> Result<(), String> {
        let new = copy || self.projects.id.is_empty();
        let id = if copy {
            new_id()?
        } else if !new {
            self.projects.id.clone()
        } else if let Some(id) = project_folder::project_id(&self.doc.authored()?) {
            id.to_owned()
        } else {
            new_id()?
        };
        let path = custom.unwrap_or_else(|| {
            if new {
                self.projects.library().join(&id)
            } else {
                self.projects.path.clone()
            }
        });
        // Validate the transferred identity before using it in a path.
        let folder = self.snapshot_save().folder(id.clone())?;
        let files = folder.files()?;
        #[cfg(not(target_arch = "wasm32"))]
        let _writer = if new {
            // Claim a fresh destination atomically, including concurrent Save As.
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(err)?;
            }
            std::fs::create_dir(&path).map_err(|e| {
                if e.kind() == std::io::ErrorKind::AlreadyExists {
                    "Project already exists · open it or save a copy".to_string()
                } else {
                    err(e)
                }
            })?;
            None
        } else {
            Some(backend::writer(&path)?)
        };
        let old = if new {
            None
        } else {
            let prior = backend::read(&path)?.ok_or("Folder missing · save a copy instead")?;
            if prior.id != id {
                return Err("Project identity changed · reopen first".into());
            }
            if Some(baseline(&prior)?) != self.projects.baseline {
                return Err("Project changed outside Studio · reopen or save a copy".into());
            }
            Some(prior)
        };
        let mut previous = !new && self.revisions.previous;
        #[cfg(target_arch = "wasm32")]
        if new && backend::read(&path)?.is_some() {
            return Err("Project already exists · open it or save a copy".into());
        }
        if let Some(prior) = old
            && prior.files()? != files
        {
            backend::write(&self.projects.backup(&id), &prior)?;
            previous = true;
        }
        backend::write(&path, &folder)?;
        let check = backend::read(&path)?.ok_or("Project missing after save")?;
        if check.files()? != files {
            return Err("Project changed during save · reopen to check".into());
        }
        if copy {
            self.stop_output("Project copy created");
            // A fork must not be able to publish to the source link. Wait
            // for readback so a failed Save As retains the original grant.
            self.fork_sharing();
            self.stagehand_fork();
            self.clear_assembly();
            self.projects.portable_chat = false;
        }
        self.projects.baseline = Some(baseline(&check)?);
        self.bind_folder(id, path, previous);
        self.say(if self.node.edit_badge().is_some() {
            "Saved locally · no node commit"
        } else if copy {
            "Project saved as a local copy · Share to create a new link"
        } else {
            "Project saved"
        });
        Ok(())
    }
    pub fn load(&mut self) -> Result<(), String> {
        if self.projects.id.is_empty() {
            self.action("open:Projects");
            return Ok(());
        }
        self.restore_save(false)
    }
    pub fn restore_save(&mut self, previous: bool) -> Result<(), String> {
        if self.projects.id.is_empty() {
            return Err("Open a project first".into());
        }
        if previous {
            self.recover_copy(&self.projects.id.clone())
        } else {
            self.open_folder(self.projects.path.clone())
        }
    }
    pub(crate) fn request_recovery(&mut self) -> Result<(), String> {
        if !self.save_status().1 && self.projects.confirm != Some(("recover".into(), self.serial)) {
            self.projects.confirm = Some(("recover".into(), self.serial));
            self.say("Unsaved work · choose Recover again to replace");
            return Ok(());
        }
        self.restore_save(true)
    }
    fn recover_copy(&mut self, id: &str) -> Result<(), String> {
        if self.desk.open && self.desk.locked {
            return Err("Unlock editing to open projects".into());
        }
        let old = backend::read(&self.projects.backup(id))?.ok_or("No previous save")?;
        if old.id != id {
            return Err("Recovery belongs to a different project".into());
        }
        let mut save = Save::from_folder(old)?;
        // Editor history can contain the ID of an earlier imported bundle.
        // Undo before the first Save must not reattach that project.
        for doc in std::iter::once(&mut save.doc)
            .chain(save.undo.iter_mut().map(|e| &mut e.0))
            .chain(save.redo.iter_mut().map(|e| &mut e.0))
            .chain(save.history.iter_mut().map(|e| &mut e.1))
        {
            if let Some(source) = &mut doc.source {
                Arc::make_mut(source).extra.remove("schema_project_id");
            }
        }
        self.install_save(save)?;
        self.detach_project();
        self.revisions.recovered = Some(self.serial);
        self.say("Recovered copy · Save creates a new project");
        Ok(())
    }
    fn open_folder(&mut self, path: PathBuf) -> Result<(), String> {
        if self.desk.open && self.desk.locked {
            return Err("Unlock editing to open projects".into());
        }
        let folder = backend::read(&path)?.ok_or("Project folder missing")?;
        let id = folder.id.clone();
        let version = baseline(&folder)?;
        let name = folder.bundle.project.name.clone();
        let backup = backend::read(&self.projects.backup(&id));
        let has_backup = matches!(backup, Ok(Some(_)));
        let s = match Save::from_folder(folder) {
            Ok(save) => save,
            Err(e) => {
                if let Ok(Some(old)) = backup
                    && old.id == id
                {
                    let recovery = self.projects.backup(&id);
                    self.projects.entries.retain(|entry| entry.path != recovery);
                    self.projects.entries.insert(
                        0,
                        Entry {
                            id,
                            name: format!("Recover copy · {}", old.bundle.project.name),
                            path: recovery,
                            recovery: true,
                        },
                    );
                    self.projects.confirm = None;
                    return Err(format!("Open failed · Recover copy in Projects · {e}"));
                }
                return Err(e);
            }
        };
        self.install_save(s)?;
        self.detach_project();
        self.projects.baseline = Some(version);
        self.bind_folder(id, path, has_backup);
        if let Some(entry) = self
            .projects
            .entries
            .iter_mut()
            .find(|e| e.path == self.projects.path)
        {
            entry.name = name;
        }
        self.say("Project opened");
        Ok(())
    }
    pub(crate) fn project_action(&mut self, k: &str) -> Result<(), String> {
        match k {
            "check" => self.check_compatibility(),
            _ if k.starts_with("classic:") => self.resolve_classic(&k[8..]),
            "copy" => {
                #[cfg(target_arch = "wasm32")]
                self.cancel_folder_writer();
                self.save_folder(true, None)
            }
            "refresh" => {
                self.refresh_names();
                Ok(())
            }
            #[cfg(not(target_arch = "wasm32"))]
            "open" | "as" => {
                self.begin(
                    &format!("folder:{k}"),
                    if k == "open" {
                        "Open project folder · path"
                    } else {
                        "Save copy · new folder path"
                    },
                    String::new(),
                );
                Ok(())
            }
            _ => {
                let index = k.parse::<usize>().map_err(|_| "Unknown project")?;
                let entry = self
                    .projects
                    .entries
                    .get(index)
                    .ok_or("Refresh projects")?
                    .clone();
                let target = entry.path.to_string_lossy().into_owned();
                if !self.save_status().1
                    && self.projects.confirm.as_ref() != Some(&(target.clone(), self.serial))
                {
                    self.projects.confirm = Some((target, self.serial));
                    self.say("Unsaved work · select again to replace");
                    return Ok(());
                }
                if entry.recovery {
                    self.recover_copy(&entry.id)
                } else {
                    self.open_folder(entry.path)
                }
            }
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn folder_path(&mut self, key: &str, path: &str) -> Result<(), String> {
        let path = PathBuf::from(path.trim().trim_matches('"'));
        if !path.is_absolute() {
            return Err("Enter an absolute folder path".into());
        }
        match key {
            "open" => self.open_folder(path),
            "as" if !path.try_exists().map_err(err)? => self.save_folder(true, Some(path)),
            _ => Err("Choose a new folder".into()),
        }
    }
    pub(crate) fn project_rows(&self, c: &mut Canvas, mut take: impl FnMut(f32) -> Box2) {
        let q = take(32.);
        c.section(
            q.part(0., 0., q.w - 34., 30.),
            "folder-open",
            "Projects",
            &self.projects.entries.len().to_string(),
        );
        c.action(
            q.part(q.w - 30., 0., 30., 30.),
            "projects:refresh",
            "rotate-ccw",
            "",
            DIM,
        );
        if !self.projects.warning.is_empty() {
            c.caption(take(26.), &self.projects.warning, 12., ROSE);
        }
        for (i, item) in self.projects.entries.iter().enumerate() {
            let row = take(38.);
            let active = item.path == self.projects.path;
            let confirm =
                self.projects.confirm.as_ref().is_some_and(|(path, s)| {
                    path == &item.path.to_string_lossy() && *s == self.serial
                });
            let name = if confirm {
                "Open and discard changes?"
            } else {
                &item.name
            };
            let tone = if confirm {
                GOLD
            } else if active {
                MINT
            } else {
                WHITE
            };
            c.row(
                row,
                format!("projects:{i}"),
                active,
                &format!(
                    "{}{} · {}",
                    if item.recovery { "" } else { "Open " },
                    item.name,
                    item.path.display()
                ),
            );
            c.caption(row.part(9., 0., row.w - 85., row.h), name, 13., tone);
            c.right(
                row.part(row.w - 74., 0., 68., row.h),
                item.id.get(..8).unwrap_or(""),
                11.,
                DIM,
            );
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn migrated_family_history_and_reusable_stacks_keep_identity_and_playback() {
        let mut s = Studio::new();
        s.doc.switch("fixture-1".into(), 0);
        s.doc.navigate(3);
        s.action("pin:Minimum");
        s.pin_view(4, false).unwrap();
        let mut data = json!({"doc":s.doc, "layout":s.layout, "library":[s.doc.stack().unwrap()],
            "undo":[[s.doc,"Edit"]], "redo":[[s.doc,"Redo"]], "history":[["First",s.doc]]});
        let raw = data
            .to_string()
            .replace("\"Modify.Value.Map\"", "\"Modify.Value.MapTo\"");
        let save = Save::decode(&raw).unwrap();
        let folder = save.folder(project_folder::uuid([22; 16])).unwrap();
        let loaded =
            Save::from_folder(Folder::from_files(&folder.files().unwrap()).unwrap()).unwrap();
        let pin = loaded.layout.pins.values().next().unwrap();
        assert_eq!(pin.behavior, "Modify.Value.Map");
        for doc in [
            &loaded.doc,
            &loaded.undo[0].0,
            &loaded.redo[0].0,
            &loaded.history[0].1,
        ] {
            assert_eq!(pin.target(doc).unwrap().id, 3);
            assert_eq!(
                doc.node().unwrap().properties["Source Max"].as_f64(),
                Some(1.)
            );
            assert!(!doc.project.output.enabled);
        }
        assert_eq!(
            loaded.library[0].root.find(3).unwrap().behavior,
            "Modify.Value.Map"
        );
        let mut original = crate::engine::Mixer::new(s.doc.project.clone());
        let mut restored = crate::engine::Mixer::new(loaded.doc.project.clone());
        let mut changes = BTreeSet::new();
        for _ in 0..45 {
            let out = restored.frame(None, 0.04);
            assert_eq!(out.channels, original.frame(None, 0.04).channels);
            changes.insert(out.channels[0]);
        }
        assert!(changes.len() > 3);

        // Rename only the Expression owner property, including nested pinned routes.
        let old = json!({"id":1,"behavior":"Create.Value.Expression","properties":{"Expression":"s"},
            "drivers":{"Expression":{"id":2,"behavior":"Create.Value","properties":{"Value":0.4}}},
            "driver_ranges":{"Expression":[0.2,0.7]}});
        data["doc"]["project"]["content"]["fixture-1"][0]["root"] = old;
        data["doc"]["route"] = json!([[1, "Expression"]]);
        data["doc"]["selection"] = json!(2);
        data["layout"]["views"]["4"]["route"] = json!([[1, "Expression"]]);
        for pin in data["layout"]["pins"].as_object_mut().unwrap().values_mut() {
            pin["behavior"] = json!("Create.Value.Expression");
            pin["id"] = json!(1);
            pin["key"] = json!("Expression");
        }
        // The typed migration preserves even an invalid legacy driver. Project
        // validation still rejects drivers on text properties, so check the
        // reference upgrade separately and never bypass validation on open.
        let mut save: Save = serde_json::from_value(data.clone()).unwrap();
        save.layout.upgrade_bindings(&save.doc.project);
        save.doc.upgrade_route();
        assert_eq!(save.doc.route[0].1, "Code");
        assert_eq!(json!(save.layout.views)["4"]["route"][0][1], "Code");
        let pin = save.layout.pins.values().next().unwrap();
        assert_eq!(pin.key, "Code");
        assert_eq!(
            pin.target(&save.doc).unwrap().driver_ranges["Code"],
            [0.2, 0.7]
        );
        assert!(Save::decode(&data.to_string()).is_err());
        let root = &mut data["doc"]["project"]["content"]["fixture-1"][0]["root"];
        root["drivers"] = json!({});
        root["driver_ranges"] = json!({});
        data["doc"]["selection"] = json!(1);
        data["doc"]["route"] = json!([]);
        data["layout"]["views"]["4"]["route"] = json!([]);
        let valid = Save::decode(&data.to_string()).unwrap();
        let pin = valid.layout.pins.values().next().unwrap();
        assert_eq!(pin.target(&valid.doc).unwrap().properties["Code"], "s");
    }

    #[test]
    fn transfer_keeps_id_and_named_stacks_without_overwriting_an_existing_project() {
        let mut s = Studio::new();
        s.action("savecontent");
        s.action("savecontent");
        assert_eq!(s.library.len(), 2);
        s.save().unwrap();
        assert!(s.save_status().1);
        let id = s.projects.id.clone();
        let path = s.projects.path.clone();
        let f = Folder::load(&path).unwrap();
        assert_eq!(f.bundle.assets.stacks.len(), 2);
        assert!(project_folder::project_id(&f.bundle.project).is_none());
        let raw: Value = serde_json::from_slice(&f.extras[EDITOR]).unwrap();
        assert!(raw.get("library").is_none());
        let bundle = s.transfer_bundle().unwrap();
        s.action("savecontent");
        assert!(!s.save_status().1);
        s.action("new");
        assert!(s.library.is_empty());
        let mut imported = Studio::new();
        imported.write("bundle", bundle.clone()).unwrap();
        imported.save().unwrap();
        assert_eq!(imported.projects.id, id);
        imported.load().unwrap();
        assert_eq!(imported.library.len(), 2);
        imported.write("name", json!("After transfer")).unwrap();
        imported.action("undo");
        imported.action("redo");
        assert_eq!(
            imported.transfer_bundle().unwrap()["project"]["authoring"]["schema_project_id"],
            id
        );
        s.write("bundle", bundle).unwrap();
        assert_eq!(s.library.len(), 2);
        assert!(s.save().is_err());
        s.project_action("copy").unwrap();
        assert_ne!(s.projects.id, id);
        assert_eq!(
            s.transfer_bundle().unwrap()["project"]["authoring"]["schema_project_id"],
            s.projects.id
        );
        assert_eq!(
            Folder::load(&s.projects.path)
                .unwrap()
                .bundle
                .assets
                .stacks
                .len(),
            2
        );
    }

    #[test]
    fn identical_new_projects_get_independent_folders() {
        let mut s = Studio::new();
        s.action("new");
        s.save().unwrap();
        let first = s.projects.id.clone();
        s.action("new");
        assert!(s.projects.id.is_empty());
        s.save().unwrap();
        assert_ne!(first, s.projects.id);
        assert_eq!(s.projects.entries.len(), 2);
    }
    #[test]
    fn attachment_conflicts_and_copy_use_the_open_revision() {
        let mut first = Studio::new();
        let mut second = Studio::new();
        let original = BTreeMap::from([("vendor/state.bin".into(), vec![1, 2, 3])]);
        first.doc.portable_files = Arc::new(original.clone());
        first.save().unwrap();
        let path = first.projects.path.clone();
        second.open_folder(path.clone()).unwrap();
        second.write("name", json!("Local draft")).unwrap();
        let writer = backend::writer(&path).unwrap();
        assert!(second.save().unwrap_err().contains("Another Studio"));
        drop(writer);
        // An external editor changes only an attachment and adds another.
        let mut changed = Folder::load(&path).unwrap();
        changed.extras.insert("vendor/state.bin".into(), vec![4]);
        changed.extras.insert("vendor/remote.bin".into(), vec![5]);
        changed.save(&path).unwrap();
        assert!(second.save().unwrap_err().contains("changed outside"));
        assert_eq!(second.doc.project.name, "Local draft");
        assert!(!second.save_status().1);
        second.project_action("copy").unwrap();
        let mut copy = Folder::load(&second.projects.path).unwrap();
        assert_ne!(copy.id, changed.id);
        copy.extras.remove(EDITOR);
        assert_eq!(copy.extras, original);
        assert_eq!(Folder::load(&path).unwrap().extras, changed.extras);
        // A deleted attachment cannot be resurrected by a normal save.
        second.doc.portable_files = Default::default();
        second.save().unwrap();
        let clean = Folder::load(&second.projects.path).unwrap();
        assert_eq!(clean.extras.len(), 1);
        assert!(clean.extras.contains_key(EDITOR));
        second.restore_save(true).unwrap();
        assert_eq!(*second.doc.portable_files, original);
    }

    #[test]
    fn two_editors_cannot_publish_over_the_same_baseline() {
        let mut a = Studio::new();
        a.save().unwrap();
        let path = a.projects.path.clone();
        let mut b = Studio::new();
        b.open_folder(path.clone()).unwrap();
        a.write("name", json!("First edit")).unwrap();
        b.write("name", json!("Second edit")).unwrap();
        a.save().unwrap();
        assert!(b.save().unwrap_err().contains("changed outside"));
        b.project_action("copy").unwrap();
        assert_eq!(
            Folder::load(&path).unwrap().bundle.project.name,
            "First edit"
        );
        assert_eq!(
            Folder::load(&b.projects.path).unwrap().bundle.project.name,
            "Second edit"
        );
    }

    #[test]
    fn external_edit_prevents_overwrite_without_losing_local_draft() {
        let mut s = Studio::new();
        s.save().unwrap();
        let path = s.projects.path.clone();
        let mut f = Folder::load(&path).unwrap();
        f.bundle.project.name = "External edit".into();
        f.save(&path).unwrap();
        s.write("name", json!("Local edit")).unwrap();
        assert!(s.save().is_err());
        s.project_action("copy").unwrap();
        assert_eq!(s.doc.project.name, "Local edit");
        assert_eq!(
            Folder::load(&path).unwrap().bundle.project.name,
            "External edit"
        );
    }
    #[test]
    fn migrate_once_keep_original_recovery_history_and_duplicate_names() {
        let mut s = Studio::new();
        let root = s.projects.root.clone();
        fs::create_dir_all(&root).unwrap();
        let previous = s.snapshot_save().encode().unwrap();
        s.write("name", json!("Matinee")).unwrap();
        s.write("checkpoint", json!("Focus")).unwrap();
        let current = s.snapshot_save().encode().unwrap();
        for n in [1, 3] {
            fs::write(root.join(format!("session-{n}.json")), &current).unwrap();
        }
        fs::write(root.join("session-1-previous.json"), &previous).unwrap();
        s.refresh_names();
        s.refresh_names();
        assert_eq!(s.projects.entries.len(), 2, "{}", s.projects.warning);
        let ids: Vec<_> = s.projects.entries.iter().map(|e| e.id.clone()).collect();
        assert_ne!(ids[0], ids[1]);
        let entry = s
            .projects
            .entries
            .iter()
            .find(|e| s.projects.backup(&e.id).is_dir())
            .unwrap()
            .clone();
        s.open_folder(entry.path).unwrap();
        assert_eq!(s.doc.project.name, "Matinee");
        assert_eq!(s.marks()[0].0, "Focus");
        assert!(s.revisions.previous);
        s.action("undo");
        assert_eq!(s.doc.project.name, "Afterglow");
        s.action("redo");
        assert_eq!(s.doc.project.name, "Matinee");
        s.restore_save(true).unwrap();
        assert_eq!(s.doc.project.name, "Afterglow");
        assert!(!s.save_status().1);
        assert_eq!(
            fs::read_to_string(root.join("session-1.json")).unwrap(),
            current
        );
        assert_eq!(
            fs::read_to_string(root.join("session-1-previous.json")).unwrap(),
            previous
        );
        assert!(!s.output_state().busy());
    }

    #[test]
    fn authoring_has_one_current_copy_and_reopens_with_redo() {
        let mut s = Studio::new();
        s.desk_action("capture").unwrap();
        s.write("name", json!("Blue room")).unwrap();
        s.write("name", json!("Amber room")).unwrap();
        s.action("undo");
        let project = s.doc.authored().unwrap();
        s.save().unwrap();
        let path = s.projects.path.clone();
        let id = s.projects.id.clone();
        assert!(path.join("schema.json").is_file());
        let mut folder = Folder::load(&path).unwrap();
        assert_eq!(folder.bundle.project, project);
        let data: Value = serde_json::from_slice(&folder.extras[EDITOR]).unwrap();
        assert!(
            data.get("doc").is_none()
                && data.get("project").is_none()
                && data.get("show").is_none()
        );
        folder
            .extras
            .insert("other.txt".into(), b"preserve".to_vec());
        folder.save(&path).unwrap();
        s.load().unwrap();
        assert_eq!(s.doc.authored().unwrap(), project);
        s.action("redo");
        assert_eq!(s.doc.project.name, "Amber room");
        assert_eq!(s.doc.portable_files["other.txt"], b"preserve");
        s.save().unwrap();
        assert_eq!(s.projects.id, id);
        assert_eq!(
            Folder::load(&path).unwrap().extras["other.txt"],
            b"preserve"
        );
        s.restore_save(true).unwrap();
        assert_eq!(s.doc.project.name, "Blue room");
        s.project_action("copy").unwrap();
        assert_ne!(s.projects.id, id);
        assert_eq!(s.projects.entries.len(), 2);
        assert_eq!(
            Folder::load(&path).unwrap().bundle.project.name,
            "Amber room"
        );
        s.action("new");
        assert!(s.projects.id.is_empty());
    }

    #[test]
    fn recovery_forks_on_plain_save_and_keeps_both_revisions() {
        let mut s = Studio::new();
        s.write("name", json!("First")).unwrap();
        s.save().unwrap();
        let path = s.projects.path.clone();
        let id = s.projects.id.clone();
        s.write("name", json!("Latest")).unwrap();
        s.save().unwrap();
        let backup = s.projects.backup(&id);
        let bytes = Folder::load(&backup).unwrap().files().unwrap();
        s.write("name", json!("Work in progress")).unwrap();
        s.request_recovery().unwrap();
        assert_eq!(s.doc.project.name, "Work in progress");
        s.request_recovery().unwrap();
        assert_eq!(s.doc.project.name, "First");
        assert!(s.projects.path.as_os_str().is_empty());
        assert!(!s.output_state().busy());
        s.save().unwrap();
        assert_ne!(s.projects.id, id);
        assert_eq!(Folder::load(&path).unwrap().bundle.project.name, "Latest");
        assert_eq!(Folder::load(&backup).unwrap().files().unwrap(), bytes);
        assert_eq!(
            Folder::load(&s.projects.path).unwrap().bundle.project.name,
            "First"
        );
    }
    #[test]
    fn recovery_survives_damaged_current_manifest_or_editor() {
        let mut s = Studio::new();
        s.save().unwrap();
        s.write("name", json!("Later")).unwrap();
        s.save().unwrap();
        let path = s.projects.path.clone();
        let mut f = Folder::load(&path).unwrap();
        f.extras.insert(EDITOR.into(), b"bad".to_vec());
        f.save(&path).unwrap();
        assert!(
            s.open_folder(path.clone())
                .unwrap_err()
                .contains("Recover copy")
        );
        assert!(s.projects.entries[0].recovery);
        fs::write(path.join("schema.json"), b"broken").unwrap();
        let mut restarted = Studio::new();
        restarted.projects.root = s.projects.root.clone();
        restarted.refresh_names();
        assert_eq!(restarted.projects.entries.len(), 1);
        assert!(restarted.projects.entries[0].recovery);
        restarted.project_action("0").unwrap();
        if restarted.projects.confirm.is_some() {
            restarted.project_action("0").unwrap();
        }
        assert!(restarted.revisions.recovered.is_some());
        restarted.save().unwrap();
        assert_ne!(restarted.projects.id, f.id);
        assert_eq!(fs::read(path.join("schema.json")).unwrap(), b"broken");
    }
    #[test]
    fn engine_only_folder_and_invalid_editor_do_not_replace_active_work() {
        let mut s = Studio::new();
        let mut f = Folder {
            id: new_id().unwrap(),
            bundle: s.doc.engine_bundle().unwrap(),
            extras: Default::default(),
        };
        let path = s.projects.root.join("external");
        f.bundle.project.name = "External".into();
        f.save(&path).unwrap();
        s.open_folder(path.clone()).unwrap();
        assert_eq!(s.doc.project.name, "External");
        s.write("name", json!("Do not discard")).unwrap();
        f.extras.insert(EDITOR.into(), b"bad".to_vec());
        f.save(&path).unwrap();
        assert!(s.open_folder(path).is_err());
        assert_eq!(s.doc.project.name, "Do not discard");
    }
}
