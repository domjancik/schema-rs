//! Content-addressed Builder meshes travel in bundle resources. Only historical
//! meshes missing from the current bundle need their own editor payload.
use super::*;

#[test]
fn previous_editor_snapshots_migrate_resources_without_dropping_other_data() {
    let mut s = Studio::new();
    let mesh = include_bytes!("../../../Examples/Steps.glb");
    let key = format!("schema.builder/{}.glb", digest(mesh));
    let mut old = s.doc.engine_bundle().unwrap();
    old.resources.insert(key.clone(), mesh.to_vec());
    old.resources.insert("vendor/opaque".into(), vec![1, 2, 3]);
    s.doc.extras = Some(serde_json::to_string(&old).unwrap());
    s.edit("Rename", |d| {
        d.project.name = "Moved".into();
        Ok(())
    })
    .unwrap();
    let folder = s
        .snapshot_save()
        .folder(new_id().unwrap(), Default::default())
        .unwrap();
    let restored = Save::from_folder(folder).unwrap();
    let previous = &restored.undo[0].0;
    assert!(Arc::ptr_eq(
        &restored.doc.modules[&key],
        &previous.modules[&key]
    ));
    assert_eq!(previous.engine_bundle().unwrap().resources, old.resources);
    let new_folder = restored
        .folder(new_id().unwrap(), Default::default())
        .unwrap();
    let again = Save::from_folder(new_folder).unwrap();
    assert_eq!(
        again.undo[0].0.engine_bundle().unwrap().resources,
        old.resources
    );
}

#[test]
fn project_history_shares_bytes_even_when_an_import_is_undone_before_save() {
    let mut s = Studio::new();
    let bytes = vec![173u8; 512 * 1024];
    let key = format!("schema.builder/{}.glb", digest(&bytes));
    s.edit("Add resource", |d| {
        d.modules.insert(key.clone(), bytes.clone().into());
        d.project.name = "Imported".into();
        Ok(())
    })
    .unwrap();
    s.checkpoint_local("Imported").unwrap();
    for i in 0..12 {
        s.edit("Edit", |d| {
            d.project.name = format!("Edit {i}");
            Ok(())
        })
        .unwrap();
    }
    let folder = s
        .snapshot_save()
        .folder(new_id().unwrap(), Default::default())
        .unwrap();
    let size = folder.extras[EDITOR].len();
    println!("12 edits, 512 KiB module, {size} editor bytes");
    assert!(size < bytes.len());
    assert_eq!(folder.bundle.resources[&key].len(), bytes.len());
    let mut t = Studio::new();
    t.install_save(Save::from_folder(folder).unwrap()).unwrap();
    let current = t.doc.modules[&key].clone();
    for _ in 0..12 {
        t.history_step(false);
        assert!(Arc::ptr_eq(&current, &t.doc.modules[&key]));
    }
    t.history_step(false);
    assert!(t.doc.modules.is_empty());
    let folder = t
        .snapshot_save()
        .folder(new_id().unwrap(), Default::default())
        .unwrap();
    assert!(!folder.bundle.resources.contains_key(&key));
    let mut u = Studio::new();
    u.install_save(Save::from_folder(folder).unwrap()).unwrap();
    u.history_step(true);
    assert_eq!(u.doc.engine_bundle().unwrap().resources[&key], bytes);
    let restored = u.doc.modules[&key].clone();
    u.restore_local(0).unwrap();
    assert!(Arc::ptr_eq(&restored, &u.doc.modules[&key]));
}
use base64::{Engine as _, engine::general_purpose::STANDARD};
use schema_rs::{
    bundle::{Bundle, validate_resources},
    project_folder::archive::digest,
};

fn matches_resource(key: &str, bytes: &[u8]) -> bool {
    key.starts_with("schema.builder/")
        && key.ends_with(".glb")
        && key == format!("schema.builder/{}.glb", digest(bytes))
}

impl Doc {
    pub(super) fn extract_modules(&mut self, b: &mut Bundle) -> Result<(), String> {
        validate_resources(&b.resources)?;
        for (key, bytes) in std::mem::take(&mut b.resources) {
            if matches_resource(&key, &bytes) {
                if self.modules.insert(key, bytes.into()).is_some() {
                    return Err("Duplicate embedded module".into());
                }
            } else {
                // Preserve unrelated, newer and damaged payloads for recovery.
                b.resources.insert(key, bytes);
            }
        }
        Ok(())
    }
}
fn documents(save: &mut Save) -> impl Iterator<Item = &mut Doc> {
    save.undo
        .iter_mut()
        .map(|e| &mut e.0)
        .chain(save.redo.iter_mut().map(|e| &mut e.0))
        .chain(save.history.iter_mut().map(|e| &mut e.1))
}

#[derive(Serialize, Deserialize)]
pub(super) struct History {
    slots: Vec<Vec<String>>,
    older: BTreeMap<String, String>,
}

impl History {
    pub(super) fn capture(save: &mut Save) -> Option<Self> {
        let mut seen: BTreeSet<String> = save.doc.modules.keys().cloned().collect();
        let mut older = BTreeMap::new();
        let mut slots = Vec::new();
        for doc in documents(save) {
            let mut keys = vec![];
            for (key, data) in std::mem::take(&mut doc.modules) {
                if seen.insert(key.clone()) {
                    older.insert(key.clone(), STANDARD.encode(&data));
                }
                keys.push(key);
            }
            slots.push(keys);
        }
        slots
            .iter()
            .any(|v| !v.is_empty())
            .then_some(Self { slots, older })
    }
    pub(super) fn restore(self, save: &mut Save) -> Result<(), String> {
        if self.slots.len() != documents(save).count() {
            return Err("Module history length mismatch".into());
        }
        let mut pool = save.doc.modules.clone();
        for (key, encoded) in self.older {
            let bytes = STANDARD.decode(encoded).map_err(err)?;
            if bytes.len() > 8 * 1024 * 1024
                || !matches_resource(&key, &bytes)
                || pool.insert(key, bytes.into()).is_some()
            {
                return Err("Damaged module in local project history".into());
            }
        }
        for (doc, keys) in documents(save).zip(self.slots) {
            if !doc.modules.is_empty() || keys.len() > 256 {
                return Err("Invalid module history".into());
            }
            let mut total = 0usize;
            for key in keys {
                let bytes = pool
                    .get(&key)
                    .ok_or("Missing module in local project history")?;
                total = total
                    .checked_add(bytes.len())
                    .ok_or("Invalid module size")?;
                if total > 8 * 1024 * 1024 || doc.modules.insert(key, bytes.clone()).is_some() {
                    return Err("Invalid historical module set".into());
                }
            }
        }
        Ok(())
    }
}

pub(super) fn upgrade_history(save: &mut Save) -> Result<(), String> {
    let mut pool = save.doc.modules.clone();
    for doc in documents(save) {
        let Some(raw) = doc
            .extras
            .as_ref()
            .filter(|s| s.contains("schema.builder/"))
        else {
            continue;
        };
        let mut b: Bundle = serde_json::from_str(raw).map_err(err)?;
        doc.extract_modules(&mut b)?;
        for (key, data) in &mut doc.modules {
            *data = pool
                .entry(key.clone())
                .or_insert_with(|| data.clone())
                .clone();
        }
        doc.extras = Some(serde_json::to_string(&b).map_err(err)?);
    }
    Ok(())
}
