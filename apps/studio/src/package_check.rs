//! Exercise the installed native binary without a display or a sender.
use crate::Studio;

fn mesh(s: &Studio) -> Result<(usize, usize), String> {
    let model = s.scenery.model.as_ref().ok_or("Missing Stage geometry")?;
    Ok((model.indices.len() / 3, model.images.len()))
}

pub fn check_workspace() -> Result<(), String> {
    let mut editor = Studio::new();
    editor.load_temple(true)?;
    let initial = mesh(&editor)?;
    let history = editor.undo.len();
    editor.builder_action("add:door");
    editor.refresh_geometry()?;
    let placed = mesh(&editor)?;
    if placed.0 <= initial.0 || placed.1 != 3 || editor.undo.len() != history + 1 {
        return Err("Builder did not place a textured door".into());
    }
    let before = editor.doc.project.content.clone();
    editor.stagehand_action("example:1")?;
    editor.stagehand_action("apply")?;
    let source = &editor.doc.project;
    if source.output.enabled || source.content == before || editor.undo.len() != history + 2 {
        return Err("Expected one capture-only Stagehand edit".into());
    }
    let raw = editor.portable_copy(true)?;
    let mut recipient = Studio::new();
    recipient.open_portable(&raw)?;
    recipient.refresh_geometry()?;
    let restored = &recipient.doc.project;
    if restored.output.enabled
        || restored.fixtures.len() != 15
        || restored.scene != source.scene
        || restored.content != source.content
        || recipient.doc.temple_pack.is_none()
        || mesh(&recipient)? != placed
    {
        return Err("Portable workspace did not round trip".into());
    }
    let lighting = recipient.lighting_bundle()?;
    if lighting["project"]["output"]["enabled"] != false
        || lighting["project"]["scene"].get("extensions").is_some()
    {
        return Err("Unexpected playback export".into());
    }
    println!(
        "Workspace OK: {} triangles, {} textures, 15 fixtures, output disabled",
        placed.0, placed.1
    );
    if let Some(path) = std::env::var_os("STUDIO_TEST_WINDOWS_COPY") {
        let raw = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        check_transfer(&raw)?;
    }
    Ok(())
}

// Exercise the extracted executable with the same synthetic Windows export
// used by the browser. Keep the entire edit in memory, away from user storage.
fn check_transfer(raw: &str) -> Result<(), String> {
    let folder = |data: &str| {
        schema_rs::project_folder::Folder::from_archive(data, None)
            .map(|pair| pair.0)
            .map_err(|e| e.to_string())
    };
    let incoming = folder(raw)?;
    let mut author = Studio::new();
    author.open_portable(raw)?;
    author.extensions_tick();
    let original = &author.doc.project;
    let light = original
        .scene
        .fixture_node("l")
        .ok_or("Missing transferred lamp")?
        .to_owned();
    let parent = original.scene.nodes[&light]
        .parent
        .clone()
        .ok_or("Missing transferred parent")?;
    let start = original.scene.world(&light)?.position;
    if original.output.enabled
        || mesh(&author)? != (883, 3)
        || original.scene.nodes[&parent].kind != "door"
        || !original.scene.extensions.contains_key("schema.stagehand")
        || incoming.bundle.resources.is_empty()
        || start
            .iter()
            .zip([-1., 2.6491646759981977, -0.57])
            .any(|(a, b)| (a - b).abs() > 1e-6)
    {
        return Err("Windows project lost geometry, parenting, lamp position or chat".into());
    }
    // Include a managed effect as well as the original authored stacks.
    author.stagehand_action("example:0")?;
    author.stagehand_action("apply")?;
    let enriched = author.portable_copy(true)?;
    let source = folder(&enriched)?;
    if !source
        .bundle
        .project
        .scene
        .extensions
        .contains_key("schema.effects")
    {
        return Err("Expected managed effect links".into());
    }
    drop(author);
    let mut core = Studio::new();
    for id in ["schema.builder", "schema.stagehand", "schema.sharing"] {
        core.set_extension_enabled(id, false)?;
    }
    core.action("open:Hierarchy");
    core.open_portable(&enriched)?;
    core.extensions_tick();
    if core.scenery.model.is_some() || core.extension_enabled("schema.stagehand") {
        return Err("Optional editors unexpectedly activated".into());
    }
    core.action(&format!("hierarchy:pick:object:{parent}"));
    let x = core
        .read("hierarchy:p:0")
        .as_f64()
        .ok_or("Missing parent X")?;
    core.write("hierarchy:p:0", serde_json::json!(x + 2.))?;
    core.action("hierarchy:pick:light:l");
    core.write("hierarchy:p:1", serde_json::json!(start[1] + 1.))?;
    let edited = core.portable_copy(true)?;
    let saved = folder(&edited)?;
    if incoming.bundle.resources != saved.bundle.resources
        || source.bundle.project.content != saved.bundle.project.content
        || source.bundle.project.scene.extensions != saved.bundle.project.scene.extensions
    {
        return Err("Core edit changed resources, stacks, effects or conversation".into());
    }
    let mut recipient = Studio::new();
    recipient.open_portable(&edited)?;
    recipient.extensions_tick();
    let restored = &recipient.doc.project;
    let lamp = restored
        .fixtures
        .iter()
        .find(|f| f.id == "l")
        .ok_or("Missing restored lamp")?;
    if restored.output.enabled
        || mesh(&recipient)? != (883, 3)
        || restored.scene != core.doc.project.scene
        || restored.content != core.doc.project.content
        || lamp
            .position
            .iter()
            .zip([start[0] + 2., start[1] + 1., start[2]])
            .any(|(a, b)| (a - b).abs() > 1e-6)
    {
        return Err("Restoring extensions changed the core edit".into());
    }
    println!(
        "Windows transfer OK: parent and lamp edits, resources, stacks, effect links and chat restored"
    );
    Ok(())
}
