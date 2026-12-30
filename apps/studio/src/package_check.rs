//! Exercise the installed native binary without a display or a sender.
use crate::Studio;

fn mesh(s: &Studio) -> Result<(usize, usize), String> {
    let model = s.scenery.model.as_ref().ok_or("Missing Stage geometry")?;
    Ok((model.indices.len() / 3, model.images.len()))
}

pub fn check_workspace() -> Result<(), String> {
    if let Some(revision) = crate::CAPTURE_REVISION {
        let mut pilot = Studio::new();
        for action in ["output:review", "output:quick"] {
            if pilot.transport_action(action).err().as_deref() != Some(crate::CAPTURE_NOTICE)
                || pilot.output_state().busy()
            {
                return Err("Desktop preview must reject local output".into());
            }
            pilot.transport_action("output:cancel")?;
        }
        println!("Capture preview OK: {revision}");
    }
    if let Some(path) = std::env::var_os("STUDIO_TEST_BROWSER_INPUT") {
        let raw = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        let edited = browser_pair(&raw)?;
        if let Some(path) = std::env::var_os("STUDIO_TEST_BROWSER_RETURN") {
            use std::io::Write;
            std::fs::File::create_new(path)
                .and_then(|mut file| file.write_all(edited.as_bytes()))
                .map_err(|e| e.to_string())?;
        }
        println!(
            "Browser transfer OK: two lights followed the door, undo and redo verified, output disabled"
        );
        return Ok(());
    }
    if let Some(path) = std::env::var_os("STUDIO_TEST_HANDOFF_INPUT") {
        return receive_transfer(&std::fs::read_to_string(path).map_err(|e| e.to_string())?);
    }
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
    check_assembly()
}

// Consume a Chrome download, never a project rebuilt from native defaults.
// Exercise the same hierarchy field, history and exporter as the panel.
fn browser_pair(raw: &str) -> Result<String, String> {
    use schema_rs::project_folder::Folder;
    let incoming = Folder::from_archive(raw, None)?.0;
    let mut s = Studio::new();
    s.open_portable(raw)?;
    s.extensions_tick();
    let before = s.doc.project.clone();
    let doors: Vec<_> = before
        .scene
        .nodes
        .iter()
        .filter(|(_, n)| n.kind == "door")
        .collect();
    let [(id, door)] = doors.as_slice() else {
        return Err("Expected one browser door".into());
    };
    let lights: Vec<_> = before
        .fixtures
        .iter()
        .filter(|lamp| {
            before
                .scene
                .fixture_node(&lamp.id)
                .is_some_and(|key| before.scene.nodes[key].parent.as_ref() == Some(*id))
        })
        .collect();
    let geometry = mesh(&s)?;
    if before.output.enabled
        || before.scene.extensions.contains_key("schema.stagehand")
        || geometry.0 == 0
        || geometry.1 != 3
        || s.doc.temple_pack.is_none()
        || lights.len() != 2
        || lights[0].position == lights[1].position
        || lights
            .iter()
            .any(|lamp| lamp.output != crate::map_add::NO_OUTPUT)
    {
        return Err("Expected a private textured door and two independent unpatched lights".into());
    }
    s.action("open:Hierarchy");
    s.action(&format!("hierarchy:pick:object:{id}"));
    if s.doc.project != before {
        return Err("Selecting the browser door changed the project".into());
    }
    let depth = s.undo.len();
    s.write(
        "hierarchy:p:0",
        serde_json::json!(door.local.position[0] + 2.),
    )?;
    let moved = s.doc.project.clone();
    // The synthetic spots each have one static aim block. Assert the full
    // stack diff independently of the editor's aim synchronization code.
    let mut stacks = serde_json::to_value(&before.content).map_err(|e| e.to_string())?;
    for lamp in &lights {
        let position = stacks[&lamp.id]
            .pointer_mut("/0/root/children/0/children/0/children/0/children/0/properties/Position")
            .ok_or("Missing managed browser aim")?;
        if *position != serde_json::json!(lamp.position) {
            return Err("Unexpected original browser aim".into());
        }
        position[0] = serde_json::json!(lamp.position[0] + 2.);
    }
    if serde_json::to_value(&moved.content).map_err(|e| e.to_string())? != stacks {
        return Err("Expected exactly two managed aim position updates".into());
    }
    if s.undo.len() != depth + 1
        || moved.output.enabled
        || moved.fixtures.len() != before.fixtures.len()
    {
        return Err(format!(
            "Door move: history {depth} -> {}, output {}, fixtures {} -> {}",
            s.undo.len(),
            moved.output.enabled,
            before.fixtures.len(),
            moved.fixtures.len()
        ));
    }
    for original in &before.fixtures {
        let mut expected = original.clone();
        if lights.iter().any(|lamp| lamp.id == original.id) {
            expected.position[0] += 2.;
        }
        if !moved.fixtures.contains(&expected) {
            return Err(format!(
                "Unexpected change to browser fixture {}",
                original.id
            ));
        }
    }
    s.history_step(false);
    if s.doc.project != before {
        return Err("Native undo did not restore the browser project".into());
    }
    s.history_step(true);
    if s.doc.project != moved {
        return Err("Native redo did not restore the moved pair".into());
    }
    let edited = s.portable_copy(false)?;
    let saved = Folder::from_archive(&edited, None)?.0;
    let mut reopened = Studio::new();
    reopened.open_portable(&edited)?;
    reopened.extensions_tick();
    if saved.bundle.resources != incoming.bundle.resources
        || saved.extras != incoming.extras
        || reopened.doc.project.scene != moved.scene
        || reopened.doc.project.content != moved.content
        || reopened.doc.project.fixtures != moved.fixtures
        || reopened.doc.project.output.enabled
        || mesh(&reopened)? != geometry
    {
        return Err("Native save changed the browser project or its resources".into());
    }
    Ok(edited)
}

// Run in the extracted archive on all three desktop platforms. Neither
// editor reads the user's project library or publishes to the transport.
fn check_assembly() -> Result<(), String> {
    let mut author = Studio::new();
    author.build_layout();
    author.builder_action("add:door");
    author.builder_action("toplight:parent");
    author.stagehand_action("example:1")?;
    author.stagehand_action("apply")?;
    let raw = author.portable_copy(true)?;
    let mut target = Studio::new();
    target.build_layout();
    target.builder_action("add:box");
    let before = target.doc.project.clone();
    let history = target.undo.len();
    target.load_assembly(&raw)?;
    target.builder_action("assembly:pick:0");
    if target.doc.project != before || target.undo.len() != history {
        return Err("Assembly review changed the destination".into());
    }
    target.builder_action("assembly:apply");
    let p = &target.doc.project;
    let lamp = p.fixtures.last().ok_or("Missing imported light")?;
    let child = p.scene.fixture_node(&lamp.id).ok_or("Missing light node")?;
    let parent = p.scene.nodes[child]
        .parent
        .as_ref()
        .ok_or("Missing door parent")?;
    if p.output.enabled
        || p.fixtures.len() != before.fixtures.len() + 1
        || p.scene.nodes[parent].kind != "door"
        || lamp.output != crate::map_add::NO_OUTPUT
        || p.scene.extensions.contains_key("schema.stagehand")
        || target.undo.len() != history + 1
    {
        return Err("Assembly lost parent, isolation or unpatched routing".into());
    }
    target.history_step(false);
    if target.doc.project != before {
        return Err("Assembly undo changed the destination".into());
    }
    println!("Assembly OK: door and unpatched light, no source chat, one undo");
    Ok(())
}

#[cfg(all(test, feature = "bundled-temple"))]
#[test]
fn installed_assembly_path() {
    check_assembly().unwrap()
}

// Exercise the extracted executable with the same synthetic Windows export
// used by the browser. Keep the entire edit in memory, away from user storage.
fn test_plan() -> schema_rs::map_images::Graphic {
    schema_rs::map_images::Graphic {
        name: "synthetic.png".into(),
        data: "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=".into(),
        center: [1.5, -3.],
        width_m: 8.,
        opacity: 0.4,
        visible: true,
    }
}

// Simulate a project from a studio with an editor that neither machine has.
const LABEL_FILE: &str = "vendor.labels/palette.bin";
const PALETTE: &[u8] = &[0, 255, 1, 128, 0, 13, 10];

fn label_record(parent: &str) -> serde_json::Value {
    serde_json::json!({"anchor":parent,"palette":LABEL_FILE,"labels":["Door","כניסה"]})
}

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
    // The archived Windows fixture predates map storage. Add a synthetic
    // floor plan to a disposable copy before transferring it to core Studio.
    let mut source = folder(&author.portable_copy(true)?)?;
    source
        .bundle
        .project
        .map_images
        .insert("top".into(), test_plan());
    *source
        .bundle
        .project
        .scene
        .extension_mut("vendor.labels", 7)? = label_record(&parent);
    source.extras.insert(LABEL_FILE.into(), PALETTE.to_vec());
    let enriched = source.clone().archive()?;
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
        || source.extras != saved.extras
        || source.bundle.project.scene.extension_versions
            != saved.bundle.project.scene.extension_versions
        || saved.bundle.project.map_images != source.bundle.project.map_images
        || source.bundle.project.content != saved.bundle.project.content
        || source.bundle.project.scene.extensions != saved.bundle.project.scene.extensions
    {
        return Err("Core edit changed resources, stacks, extension data or conversation".into());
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
    if let Some(path) = std::env::var_os("STUDIO_TEST_HANDOFF_FILE") {
        use std::io::Write;
        std::fs::File::create_new(path)
            .and_then(|mut file| file.write_all(edited.as_bytes()))
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

// Run in a fresh process without the installed kit. A successful local reopen
// in the exporting process cannot establish independence from its assets.
fn receive_transfer(raw: &str) -> Result<(), String> {
    use schema_rs::project_folder::Folder;
    if crate::construction::INSTALLED.is_some() {
        return Err("Run the handoff receiver without the bundled-temple feature".into());
    }
    let incoming = Folder::from_archive(raw, None)?.0;
    let mut recipient = Studio::new();
    recipient.open_portable(raw)?;
    recipient.extensions_tick();
    let project = recipient.doc.project.clone();
    let scene = &project.scene;
    let light = scene.fixture_node("l").ok_or("Missing child lamp")?;
    let parent = scene.nodes[light].parent.as_ref().ok_or("Missing parent")?;
    let world = scene.world(light)?.position;
    let expected = [1., 3.6491646759981977, -0.57];
    let lamp = project
        .fixtures
        .iter()
        .find(|f| f.id == "l")
        .ok_or("Missing fixture")?;
    // A recipient can share without chat and still preserve unrelated editor
    // records. Compare against the synthetic source, not just the imported copy.
    let detached = Folder::from_archive(&recipient.portable_copy(false)?, None)?.0;
    let mut without_chat = scene.clone();
    without_chat.extensions.remove("schema.stagehand");
    without_chat.extension_versions.remove("schema.stagehand");
    if scene.extension("vendor.labels", 7)? != Some(&label_record(parent))
        || incoming.extras.get(LABEL_FILE).map(Vec::as_slice) != Some(PALETTE)
        || detached.bundle.project.scene != without_chat
        || detached.extras != incoming.extras
        || detached.bundle.resources != incoming.bundle.resources
        || detached.bundle.project.content != project.content
    {
        return Err("Chat-free handoff changed protected labels, files or lighting".into());
    }
    if project.output.enabled
        || project.map_images.get("top") != Some(&test_plan())
        || recipient.lighting_bundle()?["project"]
            .get("map_images")
            .is_some()
        || project.fixtures.len() != 15
        || mesh(&recipient)? != (883, 3)
        || scene.nodes[parent].kind != "door"
        || [world, lamp.position]
            .iter()
            .any(|pos| pos.iter().zip(expected).any(|(a, b)| (a - b).abs() > 1e-6))
        || project.content != incoming.bundle.project.content
        || scene != &incoming.bundle.project.scene
        || !scene.extensions.contains_key("schema.stagehand")
    {
        return Err(
            "Cold handoff failed map separation or lost the door, lamp, geometry, stacks or conversation".into(),
        );
    }
    let links = scene
        .extensions
        .get("schema.effects")
        .and_then(|rows| rows.as_object())
        .filter(|rows| rows.len() == 9)
        .ok_or("Expected nine managed lights")?;
    let count = recipient.undo.len();
    recipient.stagehand_submit("Make it slower")?;
    if recipient.doc.project != project || recipient.undo.len() != count {
        return Err("Refinement changed the project before Apply".into());
    }
    recipient.stagehand_action("apply")?;
    let changed = &recipient.doc.project;
    let refined = changed
        .scene
        .extensions
        .get("schema.effects")
        .ok_or("Missing refined effect")?;
    if changed.output.enabled
        || recipient.undo.len() != count + 1
        || links.iter().any(|(id, row)| {
            let prior = &row["Stagehand pulse"];
            let next = &refined[id]["Stagehand pulse"];
            prior["cue"]["period"].as_f64() != Some(3.)
                || next["cue"]["period"].as_f64() != Some(4.5)
                || prior["root"] != next["root"]
                || changed.content.get(id) == project.content.get(id)
        })
    {
        return Err("Refinement did not update the nine linked stacks in one edit".into());
    }
    recipient.history_step(false);
    let roundtrip = Folder::from_archive(&recipient.portable_copy(true)?, None)?.0;
    if recipient.doc.project != project
        || roundtrip.bundle.resources != incoming.bundle.resources
        || roundtrip.bundle.project.scene != *scene
        || roundtrip.bundle.project.content != project.content
        || roundtrip.extras != incoming.extras
    {
        return Err("Undo or re-export changed the transferred project".into());
    }
    println!(
        "Offline handoff OK: 883 triangles, 3 textures, editable map excluded from playback, 9 linked lamps refined and undone, output disabled"
    );
    Ok(())
}
