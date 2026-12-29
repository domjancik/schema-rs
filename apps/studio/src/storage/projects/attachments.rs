//! Editor-only attachment history. Slot zero points to the open folder's files.
//! Each distinct older file set occurs once, even across checkpoints and redo.
use super::*;
use project_folder::Files;

#[derive(Serialize, Deserialize)]
pub(super) struct History {
    slots: Vec<usize>,
    older: Vec<Arc<Files>>,
}
impl History {
    pub(super) fn capture(save: &Save) -> Option<Self> {
        let mut pool = vec![save.doc.portable_files.clone()];
        let mut slots = Vec::new();
        for d in save
            .undo
            .iter()
            .map(|e| &e.0)
            .chain(save.redo.iter().map(|e| &e.0))
            .chain(save.history.iter().map(|e| &e.1))
        {
            let files = &d.portable_files;
            let index = pool
                .iter()
                .position(|f| Arc::ptr_eq(f, files) || f == files)
                .unwrap_or_else(|| {
                    pool.push(files.clone());
                    pool.len() - 1
                });
            slots.push(index);
        }
        if pool.len() == 1 && pool[0].is_empty() {
            return None;
        }
        Some(Self {
            slots,
            older: pool.into_iter().skip(1).collect(),
        })
    }

    pub(super) fn restore(self, save: &mut Save) -> Result<(), String> {
        if self.slots.len() != save.undo.len() + save.redo.len() + save.history.len() {
            return Err("Project file history does not match editor history".into());
        }
        // Validate historical filenames before they can reach a future save or export.
        for files in &self.older {
            if files.contains_key(EDITOR) {
                return Err("Reserved editor file in history".into());
            }
            project_folder::validate_paths(
                &files
                    .keys()
                    .map(|k| (format!("studio/{k}"), vec![]))
                    .collect(),
            )?;
        }
        let pool: Vec<_> = std::iter::once(save.doc.portable_files.clone())
            .chain(self.older)
            .collect();
        for (d, i) in save
            .undo
            .iter_mut()
            .map(|e| &mut e.0)
            .chain(save.redo.iter_mut().map(|e| &mut e.0))
            .chain(save.history.iter_mut().map(|e| &mut e.1))
            .zip(self.slots)
        {
            d.portable_files = pool
                .get(i)
                .ok_or("Missing historical project files")?
                .clone();
        }
        Ok(())
    }
}

#[test]
fn attachments_survive_cross_project_undo_redo_and_reopen() {
    let mut s = Studio::new();
    let files = |n| Arc::new(Files::from([("vendor/data.bin".into(), vec![0, 255, n])]));
    s.doc.portable_files = files(1);
    s.checkpoint_local("original").unwrap();
    s.edit("Rename", |d| {
        d.project.name = "First".into();
        Ok(())
    })
    .unwrap();
    let mut second = s.doc.clone();
    second.portable_files = files(2);
    second.project.name = "Second".into();
    s.commit(second, "Bundle loaded").unwrap();
    s.history_step(false);
    assert_eq!(s.doc.portable_files, files(1));
    let folder = s
        .snapshot_save()
        .folder(new_id().unwrap(), Default::default())
        .unwrap();
    let mut t = Studio::new();
    t.install_save(Save::from_folder(folder).unwrap()).unwrap();
    t.history_step(true);
    assert_eq!(t.doc.portable_files, files(2));
    let raw = t.portable_project().unwrap();
    let (folder, _) = Folder::from_archive(&raw, None).unwrap();
    assert_eq!(folder.extras, *files(2));
    t.restore_local(0).unwrap();
    assert_eq!(t.doc.portable_files, files(1));
}
