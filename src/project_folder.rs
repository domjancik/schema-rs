//! A project is the same relative file set in a browser, on disk or in transit.
//! The normalized in-memory model remains Bundle. No sender state is persisted.
use crate::{
    bundle::Bundle,
    model::{OutputConfig, Result},
    plugins, scenic,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

pub type Files = BTreeMap<String, Vec<u8>>;
#[path = "project_folder/archive.rs"]
pub mod archive;
const VERSION: u32 = 1;
const MAX_BYTES: usize = 256 * 1024 * 1024;
#[derive(Clone)]
pub struct Folder {
    pub id: String,
    pub bundle: Bundle,
    pub extras: Files,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    version: u32,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    map_images: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    scene: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    extensions: Vec<String>,
    id: String,
    name: String,
    project_version: u32,
    bundle_version: u32,
    resources: Vec<String>,
    studio: Vec<String>,
    stacks: BTreeMap<String, String>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Overrides {
    pub project_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fps: Option<u32>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub destinations: BTreeMap<String, String>,
}
impl Overrides {
    pub fn new(id: &str) -> Self {
        Self {
            project_id: id.into(),
            target: None,
            device: None,
            fps: None,
            destinations: BTreeMap::new(),
        }
    }
    pub fn resolve(&self, id: &str, authored: &OutputConfig) -> Result<OutputConfig> {
        validate_id(id)?;
        if self.project_id != id {
            return Err("Machine settings belong to a different project".into());
        }
        let mut out = authored.clone();
        out.enabled = false;
        if let Some(v) = &self.target {
            out.target.clone_from(v)
        }
        if let Some(v) = &self.device {
            out.device.clone_from(v)
        }
        if let Some(v) = self.fps {
            out.fps = v
        }
        for (key, target) in &self.destinations {
            out.destinations
                .get_mut(key)
                .ok_or_else(|| format!("Unknown destination override: {key}"))?
                .target
                .clone_from(target);
        }
        crate::output_patch::validate_outputs(&out)?;
        Ok(out)
    }
}
fn validate_id(id: &str) -> Result<()> {
    if id.len() != 36
        || !id.bytes().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => b == b'-',
            14 => b == b'4',
            19 => matches!(b, b'8' | b'9' | b'a' | b'b'),
            _ => b.is_ascii_digit() || matches!(b, b'a'..=b'f'),
        })
    {
        return Err("Expected lowercase project UUID v4".into());
    }
    Ok(())
}
pub fn uuid(mut bytes: [u8; 16]) -> String {
    bytes[6] = (bytes[6] & 15) | 64;
    bytes[8] = (bytes[8] & 63) | 128;
    let h = format!("{:032x}", u128::from_be_bytes(bytes));
    format!(
        "{}-{}-{}-{}-{}",
        &h[..8],
        &h[8..12],
        &h[12..16],
        &h[16..20],
        &h[20..]
    )
}
#[cfg(feature = "native")]
pub fn new_id() -> Result<String> {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes).map_err(|e| e.to_string())?;
    Ok(uuid(bytes))
}
fn path_ok(path: &str) -> bool {
    path.len() <= 512
        && path.split('/').count() <= 24
        && path.split('/').all(|p| {
            let stem = p
                .split('.')
                .next()
                .unwrap_or("")
                .trim_end()
                .to_ascii_uppercase();
            !p.is_empty()
                && p.len() <= 255
                && !p.ends_with(['.', ' '])
                && !p
                    .chars()
                    .any(|c| c.is_control() || "\\:*?\"<>|".contains(c))
                && !matches!(
                    stem.as_str(),
                    "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
                )
                && !((stem.starts_with("COM") || stem.starts_with("LPT"))
                    && stem.len() == 4
                    && stem.as_bytes()[3].is_ascii_digit())
        })
}
/// Check a proposed folder inventory, including paths supplied by editor history.
pub fn validate_paths(files: &Files) -> Result<()> {
    let mut names = BTreeSet::new();
    if files.len() > 8192 || files.values().map(Vec::len).sum::<usize>() > MAX_BYTES {
        return Err("Project file budget exceeded".into());
    }
    for path in files.keys() {
        if !path_ok(path) || !names.insert(path.to_lowercase()) {
            return Err(format!("Unsafe or duplicate project file: {path}"));
        }
    }
    for name in &names {
        if name
            .match_indices('/')
            .any(|(i, _)| names.contains(&name[..i]))
        {
            return Err("Project file conflicts with a directory".into());
        }
    }
    Ok(())
}
fn encode<T: Serialize>(v: &T) -> Result<Vec<u8>> {
    serde_json::to_vec_pretty(v).map_err(|e| e.to_string())
}
fn parse<T: serde::de::DeserializeOwned>(files: &Files, name: &str) -> Result<T> {
    serde_json::from_slice(files.get(name).ok_or_else(|| format!("Missing {name}"))?)
        .map_err(|e| format!("{name}: {e}"))
}
const PARTS: [(&str, &str); 8] = [
    ("fixtures", "layouts/main.json"),
    ("content", "content/init.json"),
    ("director", "content/director.json"),
    ("output", "config/outputs.json"),
    ("dmx_models", "models/dmx.json"),
    ("dimming", "config/dimming.json"),
    ("authoring", "config/authoring.json"),
    ("show", "shows/main.json"),
];
const ASSETS: [(&str, &str); 4] = [
    ("samples", "resources-data/audio.json"),
    ("textures", "resources-data/textures.json"),
    ("content", "content/presets.json"),
    ("sequences", "content/sequences.json"),
];
impl Manifest {
    fn paths(&self) -> Result<Vec<String>> {
        if self.version != VERSION {
            return Err(format!("Unsupported folder version {}", self.version));
        }
        validate_id(&self.id)?;
        let mut paths = vec!["schema.json".into(), "plugins/packages.json".into()];
        if self.map_images {
            paths.push("layouts/map-images.json".into());
        }
        if self.scene {
            paths.push("config/scene.json".into());
        }
        for id in &self.extensions {
            if !self.scene || !crate::scene::valid_namespace(id) {
                return Err("Invalid extension inventory".into());
            }
            paths.push(format!("extensions/{id}/state.json"));
        }
        paths.extend(PARTS.iter().chain(&ASSETS).map(|(_, p)| p.to_string()));
        paths.extend(self.resources.iter().map(|p| format!("resources/{p}")));
        paths.extend(self.studio.iter().map(|p| format!("studio/{p}")));
        paths.extend(self.stacks.values().map(|p| format!("stacks/{p}")));
        let skeleton: Files = paths.iter().map(|p| (p.clone(), vec![])).collect();
        if skeleton.len() != paths.len() {
            return Err("Duplicate manifest entries".into());
        }
        validate_paths(&skeleton)?;
        Ok(paths)
    }
}
impl Folder {
    pub fn effective_output(&self, overrides: &Overrides) -> Result<OutputConfig> {
        overrides.resolve(&self.id, &self.bundle.project.output)
    }
    fn validate(&self) -> Result<()> {
        validate_id(&self.id)?;
        if self.bundle.version != crate::migrations::BUNDLE_VERSION {
            return Err("Unsupported bundle version".into());
        }
        crate::bundle::validate_resources(&self.bundle.resources)?;
        let registry = Arc::new(plugins::Registry::compile(self.bundle.plugins.clone())?);
        scenic::with_plugins(registry, || {
            self.bundle.project.validate()?;
            crate::bundle::merge_assets(&mut Default::default(), &self.bundle.assets)
        })
    }
    pub fn files(&self) -> Result<Files> {
        self.validate()?;
        let b = &self.bundle;
        let mut files = Files::new();
        let mut project = serde_json::to_value(&b.project).map_err(|e| e.to_string())?;
        project["output"]["enabled"] = json!(false);
        if let Some(a) = project.get_mut("authoring").and_then(Value::as_object_mut) {
            a.remove("schema_project_id");
        }
        let show = project
            .get_mut("authoring")
            .and_then(Value::as_object_mut)
            .and_then(|a| a.remove("show"))
            .unwrap_or_default();
        project["show"] = show;
        for (key, path) in PARTS {
            files.insert(path.into(), encode(&project[key])?);
        }
        let assets = serde_json::to_value(&b.assets).map_err(|e| e.to_string())?;
        for (key, path) in ASSETS {
            files.insert(path.into(), encode(&assets[key])?);
        }
        files.insert("plugins/packages.json".into(), encode(&b.plugins)?);
        if !b.project.scene.is_empty() {
            let scene = project
                .get_mut("scene")
                .and_then(Value::as_object_mut)
                .ok_or("Missing scene")?;
            scene.remove("extensions");
            files.insert("config/scene.json".into(), encode(&scene)?);
            for (id, state) in &b.project.scene.extensions {
                files.insert(format!("extensions/{id}/state.json"), encode(state)?);
            }
        }
        if !b.project.map_images.is_empty() {
            files.insert(
                "layouts/map-images.json".into(),
                encode(&project["map_images"])?,
            );
        }
        let mut m = Manifest {
            map_images: !b.project.map_images.is_empty(),
            scene: !b.project.scene.is_empty(),
            extensions: b.project.scene.extensions.keys().cloned().collect(),
            version: VERSION,
            id: self.id.clone(),
            name: b.project.name.clone(),
            project_version: b.project.version,
            bundle_version: b.version,
            resources: b.resources.keys().cloned().collect(),
            studio: self.extras.keys().cloned().collect(),
            stacks: Default::default(),
        };
        let mut used = BTreeSet::new();
        for (name, stack) in &b.assets.stacks {
            let mut file = format!("{name}.json");
            if !path_ok(&file) || !used.insert(file.to_lowercase()) {
                let mut n = used.len();
                loop {
                    file = format!("stack-{n}.json");
                    if used.insert(file.clone()) {
                        break;
                    }
                    n += 1
                }
            }
            files.insert(format!("stacks/{file}"), encode(stack)?);
            m.stacks.insert(name.clone(), file);
        }
        for (name, data) in &b.resources {
            files.insert(format!("resources/{name}"), data.clone());
        }
        for (name, data) in &self.extras {
            files.insert(format!("studio/{name}"), data.clone());
        }
        files.insert("schema.json".into(), encode(&m)?);
        validate_paths(&files)?;
        Ok(files)
    }
    pub fn from_files(files: &Files) -> Result<Self> {
        validate_paths(files)?;
        let m: Manifest = parse(files, "schema.json")?;
        let paths = m.paths()?;
        for p in &paths {
            if !files.contains_key(p) {
                return Err(format!("Missing {p}"));
            }
        }
        if paths.len() != files.len() {
            return Err("Unlisted project file".into());
        }
        let mut project = json!({"version":m.project_version,"name":m.name});
        if m.scene {
            project["scene"] = parse(files, "config/scene.json")?;
            let scene = project["scene"]
                .as_object_mut()
                .ok_or("Invalid scene document")?;
            if scene.contains_key("extensions") {
                return Err("Use the extension inventory to store provider documents".into());
            }
            if !m.extensions.is_empty() {
                let mut extensions = serde_json::Map::new();
                for id in m.extensions {
                    let state = parse(files, &format!("extensions/{id}/state.json"))?;
                    extensions.insert(id, state);
                }
                scene.insert("extensions".into(), Value::Object(extensions));
            }
        }
        if m.map_images {
            project["map_images"] = parse(files, "layouts/map-images.json")?;
        }
        for (key, path) in PARTS {
            project[key] = parse(files, path)?;
        }
        let show = project.as_object_mut().unwrap().remove("show").unwrap();
        if !show.is_null() {
            let authoring = project["authoring"]
                .as_object_mut()
                .ok_or("Show requires authoring metadata")?;
            authoring.insert("show".into(), show);
        }
        let mut assets = crate::bundle::Assets::default();
        for (name, path) in m.stacks {
            assets
                .stacks
                .insert(name, parse(files, &format!("stacks/{path}"))?);
        }
        assets.samples = parse(files, ASSETS[0].1)?;
        assets.textures = parse(files, ASSETS[1].1)?;
        assets.content = parse(files, ASSETS[2].1)?;
        assets.sequences = parse(files, ASSETS[3].1)?;
        let mut project: crate::model::Project =
            serde_json::from_value(project).map_err(|e| e.to_string())?;
        project.output.enabled = false;
        let folder = Self {
            id: m.id,
            bundle: Bundle {
                version: m.bundle_version,
                project,
                assets,
                plugins: parse(files, "plugins/packages.json")?,
                resources: m
                    .resources
                    .into_iter()
                    .map(|n| (n.clone(), files[&format!("resources/{n}")].clone()))
                    .collect(),
            },
            extras: m
                .studio
                .into_iter()
                .map(|n| (n.clone(), files[&format!("studio/{n}")].clone()))
                .collect(),
        };
        folder.validate()?;
        Ok(folder)
    }
}

#[cfg(not(target_arch = "wasm32"))]
use std::{
    fs,
    path::{Path, PathBuf},
};
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn write(path: PathBuf, bytes: &[u8]) -> Result<()> {
    use std::{
        io::Write,
        sync::atomic::{AtomicU64, Ordering},
    };
    static SERIAL: AtomicU64 = AtomicU64::new(0);
    let parent = path.parent().ok_or("Project file has no parent")?;
    let temp = parent.join(format!(
        ".project-{}-{}-{}.tmp",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_nanos(),
        SERIAL.fetch_add(1, Ordering::Relaxed)
    ));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)
        .map_err(|e| e.to_string())?;
    let result = (|| {
        file.write_all(bytes).map_err(|e| e.to_string())?;
        file.sync_all().map_err(|e| e.to_string())?;
        drop(file);
        fs::rename(&temp, &path).map_err(|e| e.to_string())?;
        #[cfg(unix)]
        fs::File::open(parent)
            .and_then(|directory| directory.sync_all())
            .map_err(|e| e.to_string())?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

#[cfg(not(target_arch = "wasm32"))]
mod disk {
    use super::*;
    fn checked(root: &Path, name: &str) -> Result<PathBuf> {
        if !path_ok(name) {
            return Err("Invalid relative path".into());
        }
        let mut path = root.to_path_buf();
        for component in name.split('/') {
            path.push(component);
            match fs::symlink_metadata(&path) {
                Ok(meta) => {
                    #[cfg(windows)]
                    {
                        use std::os::windows::fs::MetadataExt;
                        if meta.file_attributes() & 0x400 != 0 {
                            return Err("Project path contains a reparse point".into());
                        }
                    }
                    if meta.is_symlink() {
                        return Err("Project path contains a link".into());
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
                Err(e) => return Err(e.to_string()),
            }
        }
        Ok(path)
    }
    fn read(path: &Path, limit: usize) -> Result<Vec<u8>> {
        use std::io::Read;
        let file = fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
        if !file.metadata().map_err(|e| e.to_string())?.is_file() {
            return Err("Expected regular file".into());
        }
        let mut b = vec![];
        file.take(limit as u64 + 1)
            .read_to_end(&mut b)
            .map_err(|e| e.to_string())?;
        if b.len() > limit {
            return Err("Project file exceeds size limit".into());
        }
        Ok(b)
    }
    fn put(root: &Path, name: &str, data: &[u8]) -> Result<()> {
        let dest = checked(root, name)?;
        fs::create_dir_all(dest.parent().unwrap()).map_err(|e| e.to_string())?;
        write(dest, data)
    }
    impl Overrides {
        pub fn load(root: &Path, id: &str) -> Result<Self> {
            validate_id(id)?;
            let path = checked(root, &format!("overrides/{id}.json"))?;
            if !path.try_exists().map_err(|e| e.to_string())? {
                return Ok(Self::new(id));
            }
            let settings: Self =
                serde_json::from_slice(&read(&path, 1024 * 1024)?).map_err(|e| e.to_string())?;
            if settings.project_id != id {
                return Err("Incorrect machine settings UUID".into());
            }
            Ok(settings)
        }
        pub fn save(&self, root: &Path) -> Result<()> {
            validate_id(&self.project_id)?;
            put(
                root,
                &format!("overrides/{}.json", self.project_id),
                &encode(self)?,
            )
        }
    }
    const PENDING: &str = ".schema/pending.json";
    fn disk_files(root: &Path) -> Result<Files> {
        let pending = checked(root, PENDING)?;
        let recovery: BTreeSet<String> = if pending.try_exists().map_err(|e| e.to_string())? {
            serde_json::from_slice(&read(&pending, 8 * 1024 * 1024)?).map_err(|e| e.to_string())?
        } else {
            Default::default()
        };
        let location = |name: &str| {
            if recovery.contains(name) {
                checked(root, &format!(".schema/recovery/{name}"))
            } else {
                checked(root, name)
            }
        };
        let manifest = read(&location("schema.json")?, 8 * 1024 * 1024)?;
        let m: Manifest = serde_json::from_slice(&manifest).map_err(|e| e.to_string())?;
        let mut remaining = MAX_BYTES - manifest.len();
        let mut files = Files::from([("schema.json".to_string(), manifest)]);
        for name in m.paths()?.into_iter().skip(1) {
            let bytes = read(&location(&name)?, remaining)?;
            remaining -= bytes.len();
            files.insert(name, bytes);
        }
        Ok(files)
    }
    impl Folder {
        pub fn load(root: &Path) -> Result<Self> {
            Self::from_files(&disk_files(root)?)
        }
        /// Single writer per project. Pending readers use the prior files until commit.
        pub fn save(&self, root: &Path) -> Result<()> {
            let files = self.files()?;
            let pending = checked(root, PENDING)?;
            let exists = checked(root, "schema.json")?
                .try_exists()
                .map_err(|e| e.to_string())?;
            let old = if exists {
                disk_files(root)?
            } else {
                Files::new()
            };
            if exists {
                let prior: Manifest = parse(&old, "schema.json")?;
                if prior.id != self.id {
                    return Err("Refusing to overwrite a different project".into());
                }
            }
            let recovering = pending.try_exists().map_err(|e| e.to_string())?;
            if recovering {
                for (name, bytes) in &old {
                    put(root, name, bytes)?;
                }
                fs::remove_file(&pending).map_err(|e| e.to_string())?;
            }
            let mut changed = Vec::new();
            for (name, bytes) in &files {
                if old.get(name) == Some(bytes) {
                    continue;
                }
                let path = checked(root, name)?;
                if path.exists() && !old.contains_key(name) && read(&path, MAX_BYTES)? != *bytes {
                    return Err(format!("Refusing to replace unrelated file {name}"));
                }
                changed.push(name.clone());
            }
            let mut backup = BTreeSet::new();
            for name in &changed {
                if let Some(data) = old.get(name) {
                    put(root, &format!(".schema/recovery/{name}"), data)?;
                    backup.insert(name.clone());
                }
            }
            if !backup.is_empty() {
                put(root, PENDING, &encode(&backup)?)?;
            }
            changed.sort_by_key(|p| p == "schema.json");
            for name in changed {
                put(root, &name, &files[&name])?;
            }
            if !backup.is_empty() {
                fs::remove_file(pending).map_err(|e| e.to_string())?;
            }
            // The manifest owns membership. Never delete unreferenced user files.
            Ok(())
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn machine_root() -> Result<PathBuf> {
    let env = |k| {
        std::env::var_os(k)
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
    };
    let root = if let Some(path) = env("SCHEMA_MACHINE_DIR") {
        path
    } else if cfg!(windows) {
        env("LOCALAPPDATA")
            .ok_or("Missing LOCALAPPDATA")?
            .join("Schema/machine")
    } else if cfg!(target_os = "macos") {
        env("HOME")
            .ok_or("Missing HOME")?
            .join("Library/Application Support/Schema/machine")
    } else {
        env("XDG_CONFIG_HOME")
            .or_else(|| env("HOME").map(|p| p.join(".config")))
            .ok_or("Missing configuration home")?
            .join("schema/machine")
    };
    if !root.is_absolute() {
        return Err("Machine configuration requires an absolute path".into());
    }
    Ok(root)
}

/// Runtime identity travels with undo, checkpoint and transfer data. On disk
/// schema.json is authoritative, including when a copy receives a fresh ID.
pub fn project_id(p: &crate::model::Project) -> Option<&str> {
    p.authoring
        .as_ref()?
        .extra
        .get("schema_project_id")?
        .as_str()
}
pub(crate) fn bind_id(project: &mut crate::model::Project, id: &str) {
    project
        .authoring
        .get_or_insert_with(|| crate::model::Authoring {
            version: 1,
            palette: None,
            show: None,
            led: None,
            extra: Default::default(),
        })
        .extra
        .insert("schema_project_id".into(), json!(id));
}
impl Folder {
    pub fn into_bundle(mut self) -> Result<Bundle> {
        validate_id(&self.id)?;
        let project = &mut self.bundle.project;
        project.output.enabled = false;
        bind_id(project, &self.id);
        Ok(self.bundle)
    }
    pub fn into_engine(self) -> Result<crate::engine::Engine> {
        let b = self.into_bundle()?;
        let plugins = Arc::new(plugins::Registry::compile(b.plugins)?);
        let engine = crate::engine::Engine::new_with_plugins(b.project, plugins.clone())?;
        let mut session = engine.checkpoint();
        scenic::with_plugins(plugins, || {
            crate::bundle::merge_assets(Arc::make_mut(&mut session.inputs), &b.assets)?;
            for name in b.resources.keys() {
                Arc::make_mut(&mut session.inputs)
                    .files
                    .insert(name.clone(), true);
            }
            session.resources = Arc::new(b.resources);
            crate::engine::Engine::from_session(session)
        })
    }
}
#[cfg(feature = "native")]
impl Folder {
    pub fn capture(frame: &crate::runtime::Published, root: &Path) -> Result<Self> {
        let mut bundle = Bundle {
            version: crate::migrations::BUNDLE_VERSION,
            project: frame.project.clone(),
            plugins: (*frame.plugins.state).clone(),
            assets: crate::bundle::Assets::from_inputs(&frame.host),
            resources: (*frame.resources).clone(),
        };
        bundle.project.output.enabled = false;
        let prior = if root.join("schema.json").exists() {
            Some(Self::load(root)?)
        } else {
            None
        };
        if prior.is_none() {
            bundle.collect(root)?;
        }
        let id = match project_id(&bundle.project) {
            Some(id) => id.to_owned(),
            None => new_id()?,
        };
        let extras = prior
            .filter(|p| p.id == id)
            .map(|p| p.extras)
            .unwrap_or_default();
        Ok(Self { id, bundle, extras })
    }
}

#[cfg(feature = "native")]
#[derive(Default)]
pub(crate) struct MachineOutput {
    cache: Option<(String, OutputConfig, Result<OutputConfig>)>,
}
#[cfg(feature = "native")]
impl MachineOutput {
    // Called only on the output thread. Read local settings once per arming or topology edit.
    pub(crate) fn resolve<'a>(
        &'a mut self,
        p: &'a crate::model::Project,
    ) -> Result<&'a OutputConfig> {
        let Some(id) = project_id(p).filter(|_| p.output.enabled) else {
            self.cache = None;
            return Ok(&p.output);
        };
        if !self
            .cache
            .as_ref()
            .is_some_and(|(key, config, _)| key == id && config == &p.output)
        {
            let effective = machine_root()
                .and_then(|root| Overrides::load(&root, id))
                .and_then(|o| o.resolve(id, &p.output))
                .map(|mut config| {
                    config.enabled = p.output.enabled;
                    config
                });
            self.cache = Some((id.into(), p.output.clone(), effective));
        }
        self.cache
            .as_ref()
            .unwrap()
            .2
            .as_ref()
            .map_err(Clone::clone)
    }
}
