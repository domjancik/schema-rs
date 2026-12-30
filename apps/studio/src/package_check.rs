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
    Ok(())
}
