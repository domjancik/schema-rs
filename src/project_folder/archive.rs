//! Portable file inventory. Decoding never writes to the filesystem or fetches URLs.
use super::*;
use base64::{engine::general_purpose::STANDARD, Engine as _};
use sha2::{Digest, Sha256};

pub const MAX_ARCHIVE: usize = 32 * 1024 * 1024;
const EXPANDED: usize = 24 * 1024 * 1024;
const FORMAT: &str = "schema.project";
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Archive {
    format: String,
    version: u32,
    // Arrays keep duplicate entries observable during validation.
    files: Vec<(String, String)>,
    objects: Vec<(String, String)>,
}

pub fn digest(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}

impl Folder {
    /// Produce a transfer copy, leaving the machine's routing and editor history behind.
    pub fn archive(mut self) -> Result<String> {
        let out = &mut self.bundle.project.output;
        out.enabled = false;
        out.target = "127.0.0.1:6454".into();
        out.device = if out.transport == crate::model::OutputTransport::OpenDmx {
            "UNASSIGNED".into()
        } else {
            String::new()
        };
        for (i, d) in out.destinations.values_mut().enumerate() {
            d.target = format!("127.0.0.{}:6454", i + 2);
        }
        self.extras.remove("editor.json");
        let source = self.files()?;
        if source.values().map(Vec::len).sum::<usize>() > EXPANDED {
            return Err("Portable project exceeds 24 MiB".into());
        }
        let mut files = Vec::new();
        let mut objects = BTreeMap::new();
        for (path, bytes) in source {
            let key = digest(&bytes);
            objects
                .entry(key.clone())
                .or_insert_with(|| STANDARD.encode(bytes));
            files.push((path, key));
        }
        let data = serde_json::to_string(&Archive {
            format: FORMAT.into(),
            version: 1,
            files,
            objects: objects.into_iter().collect(),
        })
        .map_err(|e| e.to_string())?;
        if data.len() > MAX_ARCHIVE {
            return Err("Encoded project exceeds 32 MiB".into());
        }
        Ok(data)
    }

    /// The optional repair is restricted to a single trusted, byte-identical
    /// asset shipped with the reader. Report its use to the user.
    pub fn from_archive(raw: &str, repair: Option<(&str, &[u8])>) -> Result<(Self, bool)> {
        if raw.len() > MAX_ARCHIVE {
            return Err("Encoded project exceeds 32 MiB".into());
        }
        let a: Archive =
            serde_json::from_str(raw).map_err(|e| format!("Invalid portable project: {e}"))?;
        if a.format != FORMAT || a.version != 1 {
            return Err("Unsupported portable project version".into());
        }
        if a.files.len() > 8192 || a.objects.len() > a.files.len() {
            return Err("Invalid archive inventory".into());
        }
        let mut inventory = BTreeMap::new();
        for (path, key) in a.files {
            if path == "studio/editor.json"
                || key.len() != 64
                || !key.bytes().all(|x| x.is_ascii_hexdigit())
                || inventory.insert(path, key).is_some()
            {
                return Err("Invalid or duplicate archive entry".into());
            }
        }
        validate_paths(&inventory.keys().map(|p| (p.clone(), vec![])).collect())?;
        let mut objects = BTreeMap::new();
        for (key, data) in a.objects {
            if objects.insert(key, data).is_some() {
                return Err("Duplicate archive object".into());
            }
        }
        let required: BTreeSet<_> = inventory.values().collect();
        if objects.keys().any(|k| !required.contains(k)) {
            return Err("Unlisted archive object".into());
        }
        let mut files = Files::new();
        let mut remaining = EXPANDED;
        let mut repaired = false;
        let mut decoded = BTreeMap::<String, String>::new();
        for (path, key) in inventory {
            let bytes = if let Some(previous) = decoded.get(&key) {
                if files[previous].len() > remaining {
                    return Err("Expanded project exceeds 24 MiB".into());
                }
                files[previous].clone()
            } else {
                decoded.insert(key.clone(), path.clone());
                match objects
                    .remove(&key)
                    .and_then(|text| STANDARD.decode(text).ok())
                    .filter(|data| digest(data) == key)
                {
                    Some(data) => data,
                    None => match repair {
                        Some((name, bytes)) if name == path && digest(bytes) == key => {
                            repaired = true;
                            bytes.to_vec()
                        }
                        _ => return Err(format!("Missing or corrupt project file: {path}")),
                    },
                }
            };
            remaining = remaining
                .checked_sub(bytes.len())
                .ok_or("Expanded project exceeds 24 MiB")?;
            files.insert(path, bytes);
        }
        Ok((Self::from_files(&files)?, repaired))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{model::Project, runtime::EngineSession};
    fn sample() -> Folder {
        let mut bundle = EngineSession::new(Project::demo()).unwrap().bundle();
        bundle.project.output.target = "192.168.0.5:6454".into();
        bundle.resources.insert("a.dat".into(), vec![3, 4]);
        bundle.resources.insert("b.dat".into(), vec![3, 4]);
        bundle
            .project
            .scene
            .extensions
            .insert("future.rig".into(), json!({"schema":70}));
        Folder {
            id: uuid([1; 16]),
            bundle,
            extras: Files::from([
                ("editor.json".into(), vec![55]),
                ("opaque.bin".into(), vec![6]),
            ]),
        }
    }
    #[test]
    fn archive_deduplicates_and_checks_inventory_before_open() {
        let raw = sample().archive().unwrap();
        let (folder, repair) = Folder::from_archive(&raw, None).unwrap();
        assert!(!repair);
        assert_eq!(folder.bundle.project.output.target, "127.0.0.1:6454");
        assert_eq!(folder.extras.len(), 1);
        assert_eq!(folder.extras["opaque.bin"], vec![6]);
        assert_eq!(
            folder.bundle.project.scene.extensions["future.rig"]["schema"],
            70
        );
        assert_eq!(folder.bundle.resources, sample().bundle.resources);
        assert_eq!(folder.archive().unwrap(), raw);
        let mut a: Archive = serde_json::from_str(&raw).unwrap();
        let key = digest(&[3, 4]);
        assert_eq!(a.objects.iter().filter(|o| o.0 == key).count(), 1);
        a.objects.retain(|o| o.0 != key);
        let damaged = serde_json::to_string(&a).unwrap();
        assert!(Folder::from_archive(&damaged, None).is_err());
        assert!(Folder::from_archive(&damaged, Some(("resources/a.dat", &[1]))).is_err());
        assert!(
            Folder::from_archive(&damaged, Some(("resources/a.dat", &[3, 4])))
                .unwrap()
                .1
        );
        for kind in 0..5 {
            let mut a: Archive = serde_json::from_str(&raw).unwrap();
            match kind {
                0 => a.version += 1,
                1 => a.files.push(a.files[0].clone()),
                2 => a.objects.push(a.objects[0].clone()),
                3 => a.files[0].0 = "../escape".into(),
                _ => a.objects[0].1 = "AAAA".into(),
            }
            assert!(Folder::from_archive(&serde_json::to_string(&a).unwrap(), None).is_err());
        }
    }
}
