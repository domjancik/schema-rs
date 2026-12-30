use schema_rs::{
    model::Project,
    project_folder::{uuid, Folder},
    runtime::EngineSession,
};
use serde_json::json;

fn project() -> Project {
    let mut p = json!(Project::demo());
    p["map_images"] = json!({"top":{"name":"floor.png","center":[1.5,-3.0],"width_m":8.0,"opacity":0.4,"visible":true,
    "data":"iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII="}});
    serde_json::from_value(p).unwrap()
}
fn folder(p: Project) -> Folder {
    Folder {
        id: uuid([8; 16]),
        bundle: EngineSession::new(p).unwrap().bundle(),
        extras: Default::default(),
    }
}
#[test]
fn editable_map_planes_round_trip_and_lighting_export_omits_the_image() {
    let p = project();
    let f = folder(p.clone());
    let mut files = f.files().unwrap();
    let raw = f.archive().unwrap();
    let (copy, repair) = Folder::from_archive(&raw, None).unwrap();
    assert!(!repair);
    assert_eq!(copy.bundle.project, p);
    assert_eq!(copy.archive().unwrap(), raw);
    files.remove("layouts/map-images.json").unwrap();
    assert!(Folder::from_files(&files).is_err());
    let playback = folder(p).bundle.into_playback().unwrap();
    assert_eq!(playback.project, Project::demo());
    assert!(!serde_json::to_string(&playback)
        .unwrap()
        .contains("floor.png"));
    let old = folder(Project::demo()).files().unwrap();
    assert!(!old.contains_key("layouts/map-images.json"));
    assert_eq!(
        Folder::from_files(&old).unwrap().bundle.project,
        Project::demo()
    );
}

#[test]
fn reject_external_or_misaligned_images() {
    for (field, value) in [
        ("name", json!("../plan.png")),
        ("width_m", json!(0)),
        ("data", json!("file:///plan.png")),
        ("opacity", json!(1.1)),
    ] {
        let mut p = json!(project());
        p["map_images"]["top"][field] = value;
        let p: Project = serde_json::from_value(p).unwrap();
        assert!(p.validate().is_err());
    }
}

#[cfg(feature = "native")]
#[test]
fn split_layout_and_folder_keep_the_same_alignment() {
    use schema_rs::project::{load, save, save_layout};
    let root = std::env::temp_dir().join(format!(
        "schema-map-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&root).unwrap();
    let p = project();
    save(&root, &p, "design").unwrap();
    assert_eq!(load(&root, "design").unwrap().map_images, p.map_images);
    let current = root.join("current");
    folder(p.clone()).save(&current).unwrap();
    let mut moved = p.clone();
    moved.map_images.get_mut("top").unwrap().center = [5., -2.];
    for (path, name) in [(&root, "design"), (&current, "init")] {
        save_layout(path, &moved, name).unwrap();
        let copy = load(path, name).unwrap();
        assert_eq!(copy.map_images, moved.map_images);
        assert!(!copy.output.enabled);
        save_layout(path, &Project::demo(), name).unwrap();
        assert!(load(path, name).unwrap().map_images.is_empty());
    }
    std::fs::remove_dir_all(root).unwrap();
}
