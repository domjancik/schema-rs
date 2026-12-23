use schema_rs::{
    model::Project,
    output_patch::Destination,
    project_folder::{uuid, Folder, Overrides},
    runtime::EngineSession,
};
use serde_json::json;
fn example() -> Folder {
    let mut bundle = EngineSession::new(Project::demo()).unwrap().bundle();
    bundle.project.authoring = Some(
        serde_json::from_value(json!({"version":1,"show":{"cues":[]},"led":{},"future":true}))
            .unwrap(),
    );
    bundle.project.output.destinations.insert(
        "left".into(),
        Destination {
            target: "127.0.0.2:6454".into(),
            channels_per_universe: 510,
        },
    );
    bundle.assets.stacks.insert(
        "Wash".into(),
        schema_rs::scenic::parse("name: Wash\nstack: Create.Color").unwrap(),
    );
    bundle
        .resources
        .insert("images/pixel.bin".into(), vec![0, 255, 8]);
    Folder {
        id: uuid([42; 16]),
        bundle,
        extras: [("editor.json".into(), b"{}".to_vec())].into(),
    }
}
#[test]
fn portable_roundtrip_disarms_and_scopes_changes() {
    let mut f = example();
    f.bundle.project.output.enabled = true;
    let a = f.files().unwrap();
    let loaded = Folder::from_files(&a).unwrap();
    assert!(!loaded.bundle.project.output.enabled);
    f.bundle.project.output.enabled = false;
    assert_eq!(json!(loaded.bundle), json!(f.bundle));
    assert_eq!(loaded.files().unwrap(), a);
    assert_eq!(a["studio/editor.json"], b"{}");
    assert!(a.contains_key("stacks/Wash.json"));
    f.bundle.project.fixtures[0].position[0] += 1.;
    let b = f.files().unwrap();
    assert_eq!(
        a.keys().filter(|k| a[*k] != b[*k]).collect::<Vec<_>>(),
        vec!["layouts/main.json"]
    );
}
#[test]
fn machine_endpoint_never_changes_authored_topology() {
    let f = example();
    let mut o = Overrides::new(&f.id);
    o.destinations
        .insert("left".into(), "127.0.0.3:6454".into());
    let v = f.effective_output(&o).unwrap();
    assert_eq!(v.destinations["left"].channels_per_universe, 510);
    assert_eq!(v.destinations["left"].target, "127.0.0.3:6454");
    assert_eq!(
        f.bundle.project.output.destinations["left"].target,
        "127.0.0.2:6454"
    );
    o.target = Some("127.0.0.3:6454".into());
    assert!(f.effective_output(&o).is_err());
    assert!(f.effective_output(&Overrides::new(&uuid([0; 16]))).is_err());
}
#[test]
fn disk_is_portable_and_saves_are_scoped() {
    let root = std::env::temp_dir().join(format!("schema-folder-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let mut f = example();
    let p = root.join("project");
    let machine = root.join("machine");
    f.save(&p).unwrap();
    let mut o = Overrides::load(&machine, &f.id).unwrap();
    o.fps = Some(22);
    o.save(&machine).unwrap();
    assert_eq!(Overrides::load(&machine, &f.id).unwrap(), o);
    f.bundle.project.name = "Revised".into();
    f.save(&p).unwrap();
    assert_eq!(
        Folder::load(&p).unwrap().files().unwrap(),
        f.files().unwrap()
    );
    f.id = uuid([1; 16]);
    assert!(f.save(&p).is_err());
    std::fs::remove_dir_all(root).unwrap();
}
#[test]
fn unsafe_paths_and_unknown_versions_are_rejected() {
    let mut f = example();
    let mut a = f.files().unwrap();
    a.insert("schema.json".into(), br#"{"version":999}"#.to_vec());
    assert!(Folder::from_files(&a).is_err());
    for name in [
        "../config/outputs.json",
        "a:stream",
        "x/CON.txt",
        "editor.JSON",
        "a\\b",
    ] {
        f.extras.insert(name.into(), vec![]);
        assert!(f.files().is_err(), "{name}");
        f.extras.remove(name);
    }
}

#[cfg(feature = "native")]
#[test]
fn legacy_migration_preserves_assets_identity_and_scoped_edits() {
    use schema_rs::{agent_interface::migrate_project, project};
    let root = std::env::temp_dir().join(format!("schema-migrate-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let old = root.join("old");
    let new = root.join("new");
    let mut p = Project::demo();
    p.output.enabled = true;
    project::save(&old, &p, "init").unwrap();
    std::fs::write(old.join("resources/asset.bin"), [1, 2, 3]).unwrap();
    let old_output = std::fs::read(old.join("registry/config/output.json")).unwrap();
    let id = migrate_project(&old, &new, None).unwrap();
    assert_eq!(
        old_output,
        std::fs::read(old.join("registry/config/output.json")).unwrap()
    );
    assert!(migrate_project(&old, &new, None).is_err());
    let folder = Folder::load(&new).unwrap();
    assert!(!folder.bundle.assets.stacks.is_empty());
    assert_eq!(folder.bundle.resources["asset.bin"], [1, 2, 3]);
    assert!(!folder.bundle.project.output.enabled);
    let bundle = root.join("bundle.json");
    std::fs::write(
        &bundle,
        serde_json::to_vec(&folder.into_bundle().unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        migrate_project(&bundle, &root.join("transfer"), None).unwrap(),
        id
    );
    p.fixtures[0].position[0] += 2.;
    let old_content = std::fs::read(new.join("content/init.json")).unwrap();
    project::save_layout(&new, &p, "init").unwrap();
    assert_eq!(
        project::load(&new, "init").unwrap().fixtures[0].position,
        p.fixtures[0].position
    );
    assert_eq!(
        old_content,
        std::fs::read(new.join("content/init.json")).unwrap()
    );
    let mut entries = project::read_content(&new, "init").unwrap();
    let target = entries.iter_mut().find(|e| e.stack.is_some()).unwrap();
    target.stack = None;
    project::save_content(&new, &entries, "init").unwrap();
    assert_ne!(
        old_content,
        std::fs::read(new.join("content/init.json")).unwrap()
    );
    assert!(!new.join("registry").exists());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn interrupted_update_reads_and_restores_last_good_files() {
    use std::fs;
    let root = std::env::temp_dir().join(format!("schema-recovery-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let f = example();
    f.save(&root).unwrap();
    fs::create_dir_all(root.join(".schema/recovery/config")).unwrap();
    fs::copy(
        root.join("config/outputs.json"),
        root.join(".schema/recovery/config/outputs.json"),
    )
    .unwrap();
    fs::write(
        root.join(".schema/pending.json"),
        br#"["config/outputs.json"]"#,
    )
    .unwrap();
    fs::write(root.join("config/outputs.json"), b"interrupted").unwrap();
    assert_eq!(
        Folder::load(&root).unwrap().files().unwrap(),
        f.files().unwrap()
    );
    f.save(&root).unwrap();
    assert!(!root.join(".schema/pending.json").exists());
    assert_eq!(
        Folder::load(&root).unwrap().files().unwrap(),
        f.files().unwrap()
    );
    fs::remove_dir_all(root).unwrap();
}

#[cfg(feature = "native")]
#[test]
fn session_restore_retains_identity_and_disarms_history() {
    let root = std::env::temp_dir().join(format!("schema-folder-session-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let src = root.join("old.json");
    let dest = root.join("copy");
    let mut engine = example().into_engine().unwrap();
    let mut config = engine.project().output.clone();
    config.enabled = true;
    engine
        .apply(schema_rs::engine::Command::SetOutput { config })
        .unwrap();
    let mut session = engine.checkpoint();
    for p in std::iter::once(&mut session.project).chain(&mut session.undo) {
        let p = std::sync::Arc::make_mut(p);
        p.authoring
            .as_mut()
            .unwrap()
            .extra
            .remove("schema_project_id");
        p.output.enabled = true;
    }
    std::fs::write(&src, serde_json::to_vec(&session).unwrap()).unwrap();
    let id = schema_rs::agent_interface::migrate_project(&src, &dest, None).unwrap();
    let recovered = schema_rs::session::load(&dest.join(".schema/legacy-session.json")).unwrap();
    assert_eq!(recovered.undo.len(), 1);
    for p in std::iter::once(&recovered.project).chain(&recovered.undo) {
        assert_eq!(schema_rs::project_folder::project_id(p), Some(id.as_str()));
        assert!(!p.output.enabled);
    }
    std::fs::remove_dir_all(root).unwrap();
}
