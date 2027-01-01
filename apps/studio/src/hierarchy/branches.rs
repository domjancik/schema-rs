//! Branch edits operate on a disposable document. Only the outer transaction
//! publishes, so a failure after allocating IDs cannot leave a partial copy.
use super::*;
use crate::{
    extensions::Host,
    operator::placement::{align_aim, align_stack},
};
use std::collections::BTreeMap;
#[cfg(test)]
mod import_tests;

pub(crate) fn branch(doc: &Doc, root: &str) -> Result<Vec<String>, String> {
    let scene = &doc.project.scene;
    scene.world(root)?;
    let mut children = BTreeMap::<&str, Vec<&str>>::new();
    for (id, node) in &scene.nodes {
        if let Some(parent) = node.parent.as_deref() {
            children.entry(parent).or_default().push(id)
        }
    }
    let mut result = vec![root.to_owned()];
    let mut i = 0;
    while i < result.len() {
        if let Some(ids) = children.remove(result[i].as_str()) {
            result.extend(ids.into_iter().map(str::to_owned));
        }
        i += 1;
    }
    Ok(result)
}

fn reflect(mut pose: Transform) -> Transform {
    pose.position[0] *= -1.;
    // S R S for S = diag(-1,1,1), with a positive frame for fixture optics.
    pose.rotation[1] *= -1.;
    pose.rotation[2] *= -1.;
    pose
}

pub(crate) fn duplicate(
    doc: &mut Doc,
    root: &str,
    mirror: bool,
    host: &Host,
) -> Result<String, String> {
    let mut pose = doc.project.scene.world(root)?;
    if mirror {
        pose = reflect(pose)
    } else {
        pose.position[0] += 1.2
    }
    copy_at(doc, root, pose, mirror, host)
}

pub(super) fn copy_at(
    doc: &mut Doc,
    root: &str,
    pose: Transform,
    mirror: bool,
    host: &Host,
) -> Result<String, String> {
    place_branch(doc, root, pose, mirror, false, host)
}

pub(crate) fn place_branch(
    doc: &mut Doc,
    root: &str,
    pose: Transform,
    mirror: bool,
    detach: bool,
    host: &Host,
) -> Result<String, String> {
    let order = branch(doc, root)?;
    let mut nodes = BTreeMap::<String, String>::new();
    let mut fixtures = BTreeMap::new();
    for source in &order {
        let mut node = doc.project.scene.nodes[source].clone();
        if source == root {
            if detach {
                node.parent = None;
            }
            node.name = format!("{} {}", node.name, if mirror { "mirror" } else { "copy" });
        } else {
            node.parent = Some(nodes[node.parent.as_ref().ok_or("Missing parent")?].clone());
            if mirror {
                node.local = reflect(node.local)
            }
        }
        let from = node.fixture.clone();
        let id = doc.project.scene.insert(node);
        if source == root {
            doc.project.scene.set_world(&id, pose)?
        }
        if let Some(from) = from {
            let world = doc.project.scene.world(&id)?;
            let (to, name) = copy_light(doc, &from, world, None)?;
            let child = doc.project.scene.nodes.get_mut(&id).unwrap();
            child.name = name;
            child.fixture = Some(to.clone());
            fixtures.insert(from, to);
        }
        nodes.insert(source.clone(), id);
    }
    host.remap_branch(doc, &nodes, &fixtures, mirror)?;
    crate::references::remap_branch(doc, &fixtures)?;
    Ok(nodes[root].clone())
}

/// Import onto a disposable destination. References are resolved against the
/// source document even if the destination happens to use the same IDs.
pub(crate) fn import_branch(
    source: &Doc,
    dest: &mut Doc,
    root: &str,
    host: &Host,
) -> Result<String, String> {
    let scene = &source.project.scene;
    let order = branch(source, root)?;
    if dest.project.scene.nodes.len() + order.len() > 16_384 {
        return Err("Too many scene objects".into());
    }
    let mut labels: BTreeSet<_> = dest
        .project
        .scene
        .nodes
        .values()
        .map(|n| n.name.to_lowercase())
        .chain(
            dest.project
                .fixtures
                .iter()
                .flat_map(|f| [f.name.to_lowercase(), f.id.to_lowercase()]),
        )
        .collect();
    let groups: BTreeSet<_> = dest
        .project
        .fixtures
        .iter()
        .flat_map(|f| f.groups.iter().cloned())
        .collect();
    let mut nodes = BTreeMap::<String, String>::new();
    let mut fixtures = BTreeMap::new();
    let mut suffixes = BTreeMap::new();
    let mut glbs = BTreeSet::new();
    let mut needs_kit = false;
    for key in order {
        let mut node = scene.nodes[&key].clone();
        if key == root {
            node.parent = None;
            node.local = scene.world(root)?;
        } else {
            let parent = node.parent.as_ref().ok_or("Missing parent")?;
            node.parent = Some(nodes.get(parent).ok_or("Missing imported parent")?.clone());
        }
        if let Some(from) = &node.fixture {
            let light = source
                .project
                .fixtures
                .iter()
                .find(|f| f.id == *from)
                .ok_or("Missing light")?;
            if let Some(group) = light.groups.iter().find(|g| groups.contains(*g)) {
                return Err(format!(
                    "Group {group} already exists · rename it before importing"
                ));
            }
            if let Some(model) = &light.dmx_model {
                let definition = source
                    .project
                    .dmx_models
                    .get(model)
                    .ok_or("Missing fixture model")?;
                let current = dest
                    .project
                    .dmx_models
                    .entry(model.clone())
                    .or_insert_with(|| definition.clone());
                if current != definition {
                    return Err(format!("Conflicting DMX model {model}"));
                }
            }
            let (id, name) = copy_light(dest, from, scene.world(&key)?, Some((source, &labels)))?;
            if fixtures.insert(from.clone(), id.clone()).is_some() {
                return Err("Duplicate fixture in assembly".into());
            }
            labels.insert(id.clone());
            labels.insert(name.to_lowercase());
            node.fixture = Some(id);
            node.name = name;
        } else {
            if !labels.insert(node.name.to_lowercase()) {
                let i = suffixes.entry(node.name.to_lowercase()).or_insert(1);
                loop {
                    *i += 1;
                    let name = with_suffix(&node.name, &format!(" {i}"), 512);
                    if labels.insert(name.to_lowercase()) {
                        node.name = name;
                        break;
                    }
                }
            }
            needs_kit |= crate::construction::temple_mesh(&node.kind);
            if node.kind == "glb" {
                let resource = node.data["resource"]
                    .as_str()
                    .ok_or("Missing GLB reference")?;
                glbs.insert(resource.to_owned());
            }
        }
        nodes.insert(key, dest.project.scene.insert(node));
    }
    host.import_branch(source, dest, &nodes, &fixtures)?;
    crate::references::import_branch(source, dest, &fixtures)?;
    import_resources(source, dest, glbs, needs_kit)?;
    dest.project.validate()?;
    Ok(nodes[root].clone())
}

fn import_resources(
    source: &Doc,
    dest: &mut Doc,
    glbs: BTreeSet<String>,
    needs_kit: bool,
) -> Result<(), String> {
    use crate::construction::{INSTALLED, NEED_KIT, verified_kit};
    use schema_rs::project_folder::archive::digest;
    for key in glbs {
        let bytes = source
            .modules
            .get(&key)
            .ok_or_else(|| format!("Missing module {key}"))?;
        if key != format!("schema.builder/{}.glb", digest(bytes)) {
            return Err("GLB checksum mismatch".into());
        }
        let existing = dest.modules.entry(key).or_insert_with(|| bytes.clone());
        if existing != bytes {
            return Err("Conflicting embedded module".into());
        }
        crate::scenery::Model::read(bytes)?;
    }
    if needs_kit {
        let kit = source
            .temple_pack
            .as_deref()
            .or(INSTALLED)
            .ok_or(NEED_KIT)?;
        if !verified_kit(kit)
            || dest
                .temple_pack
                .as_deref()
                .is_some_and(|prior| prior != kit)
        {
            return Err("Conflicting Temple resource".into());
        }
        if dest.temple_pack.is_none() {
            dest.temple_pack = source.temple_pack.clone();
        }
    }
    // Include the built-in kit in the portable budget even on a full build.
    crate::storage::validate_portable_resources(dest)
}

fn with_suffix(label: &str, suffix: &str, limit: usize) -> String {
    let end = label.floor_char_boundary(limit - suffix.len());
    format!("{}{suffix}", &label[..end])
}

pub(crate) fn remove_branch(doc: &mut Doc, root: &str) -> Result<(), String> {
    let ids = branch(doc, root)?;
    let lamps: BTreeSet<_> = ids
        .iter()
        .filter_map(|id| doc.project.scene.nodes[id].fixture.clone())
        .collect();
    crate::references::check_branch_removal(doc, &lamps)?;
    for key in ids.iter().rev() {
        doc.project.scene.nodes.remove(key);
    }
    for id in lamps {
        remove_lamp(doc, &id)?;
    }
    Ok(())
}

pub(crate) fn remove_lamp(d: &mut Doc, id: &str) -> Result<(), String> {
    let f = d
        .project
        .fixtures
        .iter()
        .find(|f| f.id == id)
        .ok_or("Missing fixture")?;
    if f.pixel_positions.is_empty() {
        return Err("Remove virtual sources through their effect".into());
    }
    forget_fixture(d, id);
    Ok(())
}

// Selection has a valid destination even in a project with no fixtures.
// Callers check scope and dependencies before changing a disposable document.
pub(crate) fn forget_fixture(d: &mut Doc, id: &str) {
    d.project.fixtures.retain(|f| f.id != id);
    d.project.content.remove(id);
    d.show.original.remove(id);
    d.show.keep.remove(id);
    d.show.managed.remove(id);
    d.show.manual.remove(id);
    d.show.gains.remove(id);
    operator::controls::Control::without(&mut d.show.controls, id);
    for cue in &mut d.show.cues {
        operator::controls::Control::without(&mut cue.controls, id);
        cue.items.remove(id);
    }
    d.led.remove(id);
    if d.fixture == id {
        let other = d
            .project
            .fixtures
            .iter()
            .find(|f| !f.pixel_positions.is_empty())
            .or_else(|| d.project.fixtures.first())
            .map(|f| f.id.clone())
            .unwrap_or_else(|| DIR.into());
        d.switch(other, 0)
    }
}

fn copy_light(
    doc: &mut Doc,
    from: &str,
    world: Transform,
    import: Option<(&Doc, &BTreeSet<String>)>,
) -> Result<(String, String), String> {
    let src = import.map_or(&*doc, |(source, _)| source);
    let mut f = src
        .project
        .fixtures
        .iter()
        .find(|f| f.id == from)
        .ok_or("Missing light")?
        .clone();
    if f.pixel_positions.is_empty() {
        return Err("Duplicate virtual sources through their effect".into());
    }
    if doc.project.fixtures.len() >= 512 {
        return Err("Limit of 512 fixtures".into());
    }
    let mut n = doc.project.fixtures.len() + 1;
    let (to, name) = loop {
        let id = format!("spot-{n}");
        if let Some((_, labels)) = import {
            let name = with_suffix(&f.name, &format!(" copy {n}"), 200);
            if id != from && !labels.contains(&id) && !labels.contains(&name.to_lowercase()) {
                break (id, name);
            }
            n += 1;
            continue;
        }
        let name = format!("{} copy {n}", f.name);
        if !doc
            .project
            .fixtures
            .iter()
            .any(|other| other.id == id || other.name == name)
        {
            break (id, name);
        }
        n += 1;
    };
    let mut layers = src
        .project
        .content
        .get(from)
        .cloned()
        .unwrap_or_else(|| vec![None; 3]);
    let mut manual = src.show.manual.get(from).cloned();
    let led = src.led.get(from).copied();
    if src.show.managed.contains(from) {
        doc.show.managed.insert(to.clone());
        align_aim(&mut layers, f.position, world.position);
        if let Some(stack) = &mut manual {
            align_stack(stack, f.position, world.position);
        }
    }
    if let Some(stack) = manual {
        doc.show.manual.insert(to.clone(), stack);
    }
    if let Some(rec) = led {
        doc.led.insert(to.clone(), rec);
    }
    let p = &mut doc.project;
    p.content.insert(to.clone(), layers);
    f.id = to.clone();
    f.name = name.clone();
    f.position = world.position;
    f.rotation = world.rotation;
    f.output = crate::map_add::NO_OUTPUT.to_owned();
    f.universe = 0;
    f.address = 1;
    p.fixtures.push(f);
    Ok((to, name))
}
