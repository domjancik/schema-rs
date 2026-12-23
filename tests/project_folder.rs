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
