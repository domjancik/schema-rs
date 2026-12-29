//! Branch edits operate on a disposable document. Only the outer transaction
//! publishes, so a failure after allocating IDs cannot leave a partial copy.
use super::*;
use crate::{
    extensions::Host,
    operator::placement::{align_aim, align_stack},
};
use std::collections::BTreeMap;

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
            let (to, name) = copy_light(doc, &from, world)?;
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
    let other = d
        .project
        .fixtures
        .iter()
        .find(|f| f.id != id && !f.pixel_positions.is_empty())
        .ok_or("Keep at least one spotlight")?
        .id
        .clone();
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
        d.switch(other, 0)
    }
    Ok(())
}

fn copy_light(doc: &mut Doc, from: &str, world: Transform) -> Result<(String, String), String> {
    let p = &mut doc.project;
    let mut f = p
        .fixtures
        .iter()
        .find(|f| f.id == from)
        .ok_or("Missing light")?
        .clone();
    if f.pixel_positions.is_empty() {
        return Err("Duplicate virtual sources through their effect".into());
    }
    if p.fixtures.len() >= 512 {
        return Err("Limit of 512 fixtures".into());
    }
    let mut n = p.fixtures.len() + 1;
    let (to, name) = loop {
        let id = format!("spot-{n}");
        let name = format!("{} copy {n}", f.name);
        if !p
            .fixtures
            .iter()
            .any(|other| other.id == id || other.name == name)
        {
            break (id, name);
        }
        n += 1;
    };
    let mut layers = p
        .content
        .get(from)
        .cloned()
        .unwrap_or_else(|| vec![None; 3]);
    let mut manual = doc.show.manual.get(from).cloned();
    if doc.show.managed.contains(from) {
        doc.show.managed.insert(to.clone());
        align_aim(&mut layers, f.position, world.position);
        if let Some(stack) = &mut manual {
            align_stack(stack, f.position, world.position);
        }
    }
    if let Some(stack) = manual {
        doc.show.manual.insert(to.clone(), stack);
    }
    if let Some(rec) = doc.led.get(from).copied() {
        doc.led.insert(to.clone(), rec);
    }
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
