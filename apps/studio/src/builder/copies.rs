use super::*;
use crate::operator::placement::{align_aim, align_stack};
use std::collections::BTreeMap;

/// Copy one branch on a candidate document. Keep the original parent and move
/// the entire copy one kit bay sideways, regardless of its parent's transform.
pub(crate) fn duplicate(doc: &mut Doc, root: &str) -> Result<String, String> {
    let mut pose = doc.project.scene.world(root)?;
    pose.position[0] += 1.2;
    let mut children = BTreeMap::<String, Vec<String>>::new();
    for (id, node) in &doc.project.scene.nodes {
        if let Some(parent) = &node.parent {
            children.entry(parent.clone()).or_default().push(id.clone());
        }
    }
    let mut queue = vec![(
        root.to_owned(),
        doc.project.scene.nodes[root].parent.clone(),
    )];
    let mut result = String::new();
    while let Some((source, parent)) = queue.pop() {
        let mut node = doc.project.scene.nodes[&source].clone();
        node.parent = parent;
        let fixture = node.fixture.take();
        if source == root {
            node.name = format!("{} copy", node.name);
        }
        let id = doc.project.scene.insert(node);
        if source == root {
            doc.project.scene.set_world(&id, pose)?;
            result = id.clone();
        }
        if let Some(from) = fixture {
            let world = doc.project.scene.world(&id)?;
            let (to, name) = copy_light(doc, &from, world)?;
            let node = doc.project.scene.nodes.get_mut(&id).ok_or("Copy missing")?;
            node.name = name;
            node.fixture = Some(to);
        }
        for child in children.remove(&source).unwrap_or_default() {
            queue.push((child, Some(id.clone())));
        }
    }
    Ok(result)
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
    if let Some(ext) = p
        .scene
        .extensions
        .get_mut("schema.effects")
        .and_then(Value::as_object_mut)
        && let Some(metadata) = ext.get(from).cloned()
    {
        ext.insert(to.clone(), metadata);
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
