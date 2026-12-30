//! Share each embedded GLB's local mesh. Only mirrored draws need a second winding.
use super::*;
use schema_rs::project_folder::archive::digest;

fn append_mesh(out: &mut Model, model: &Model, objects: &[(&str, &Object)]) {
    use crate::builder::finish;
    let images = out.images.len();
    out.images.extend(model.images.iter().cloned());
    let base = out.vertices.len() as u32;
    out.vertices.extend_from_slice(&model.vertices);
    let mut pivot = (model.min + model.max) * 0.5;
    pivot.y = model.min.y;
    let shift = Mat4::from_translation(-pivot);
    let mut batches = BTreeMap::<(usize, bool), Vec<(usize, Mat4)>>::new();
    for (ordinal, &(_, node)) in objects.iter().enumerate() {
        let matrix = mesh_matrix(node, node.local) * shift;
        let key = (
            finish::current(node).unwrap_or_default(),
            matrix.determinant() < 0.,
        );
        batches.entry(key).or_default().push((ordinal, matrix));
    }
    let split = model.parts.partition_point(|p| p.factors[2][3] <= 0.);
    let part = |p: &Part, first: u32, instances, finish| {
        let mut part = Part {
            range: first + p.range.start..first + p.range.end,
            instances,
            textures: p.textures.map(|t| t.map(|i| images + i)),
            ..p.clone()
        };
        finish::apply(&mut part, finish, false);
        part
    };
    let mut windings = [None; 2];
    let mut placements = vec![(0, 0, 0); objects.len()];
    for ((finish, flip), group) in batches {
        let first = *windings[usize::from(flip)].get_or_insert_with(|| {
            let first = out.indices.len() as u32;
            let (b, c) = if flip { (2, 1) } else { (1, 2) };
            for tri in model.indices.chunks_exact(3) {
                out.indices
                    .extend([tri[0] + base, tri[b] + base, tri[c] + base]);
            }
            first
        });
        let start = out.instances.len() as u32;
        for (ordinal, matrix) in group {
            placements[ordinal] = (first, out.instances.len() as u32, finish);
            out.motion.items.insert(
                objects[ordinal].0.into(),
                Placement {
                    slot: out.instances.len(),
                    lo: model.min,
                    hi: model.max,
                    shift: Some(shift),
                },
            );
            out.add_instance(matrix, model.min, model.max);
        }
        let end = out.instances.len() as u32;
        for p in &model.parts[..split] {
            out.parts.push(part(p, first, start..end, finish));
        }
    }
    // Blending depends on both object order and primitive order. Reuse the
    // same transforms as opaque draws, one placement at a time in source order.
    for (first, i, finish) in placements {
        for p in &model.parts[split..] {
            out.parts.push(part(p, first, i..i + 1, finish));
        }
    }
}

pub(super) fn append(
    out: &mut Model,
    nodes: &BTreeMap<String, Object>,
    cache: &mut BTreeMap<String, Model>,
    resources: &BTreeMap<String, Arc<[u8]>>,
) -> Option<String> {
    let mut groups = BTreeMap::<&str, Vec<(&str, &Object)>>::new();
    for (id, n) in nodes
        .iter()
        .filter(|(_, n)| n.kind == "glb" && n.data["hidden"] != true)
    {
        groups
            .entry(n.data["resource"].as_str().unwrap_or_default())
            .or_default()
            .push((id, n));
    }
    cache.retain(|key, _| groups.contains_key(key.as_str()));
    let mut pixels = 0u64;
    // The budget limits expanded render work, not just resident mesh storage.
    let mut indices = out.triangles() * 3;
    let mut vertices = out.vertices.len() + indices.saturating_sub(out.indices.len());
    let mut parts = out.parts.iter().map(|p| p.instances.len()).sum::<usize>();
    let mut issue = None;
    for (key, instances) in groups {
        if !cache.contains_key(key) {
            let read = || {
                let bytes = resources
                    .get(key)
                    .ok_or("missing or damaged GLB · use + GLB with the original file")?;
                if format!("schema.builder/{}.glb", digest(bytes)) != key {
                    return Err("GLB checksum mismatch".to_string());
                }
                Model::read(bytes)
            };
            match read() {
                Ok(model) => {
                    cache.insert(key.into(), model);
                }
                Err(e) => {
                    issue = Some(format!("{} · {e}", instances[0].1.name));
                    continue;
                }
            }
        }
        let model = &cache[key];
        let cost = model
            .images
            .iter()
            .map(|i| u64::from(i.width()) * u64::from(i.height()))
            .sum::<u64>();
        if pixels + cost > 32 * 1024 * 1024
            || model.vertices.len() > 1_500_000usize.saturating_sub(vertices) / instances.len()
            || model.indices.len() > 4_500_000usize.saturating_sub(indices) / instances.len()
            || model.parts.len() > 4096usize.saturating_sub(parts) / instances.len()
        {
            cache.remove(key);
            issue = Some(format!(
                "{} exceeds the Stage preview budget",
                instances[0].1.name
            ));
            continue;
        }
        pixels += cost;
        vertices += model.vertices.len() * instances.len();
        indices += model.indices.len() * instances.len();
        parts += model.parts.len() * instances.len();
        append_mesh(out, model, &instances);
    }
    if !cache.is_empty() {
        out.parts.sort_by_key(|p| p.factors[2][3] > 0.);
    }
    issue
}

#[cfg(test)]
#[test]
fn shared_glb_reverses_mirror_winding_and_keeps_blended_placement_order() {
    let mut mesh = Model::read(include_bytes!("../../Examples/Steps.glb")).unwrap();
    mesh.parts.last_mut().unwrap().factors[2][3] = 1.;
    let mut a = Object::new("A", "glb", Transform::default());
    a.data = json!({"mirrorX":true,"builderFinish":"clay"});
    let b = Object::new("B", "glb", Transform::default());
    let mut c = a.clone();
    c.local.position[0] = 5.;
    let mut out = Model {
        instances: vec![Mat4::IDENTITY.to_cols_array_2d()],
        ..Default::default()
    };
    append_mesh(&mut out, &mesh, &[("a", &a), ("b", &b), ("c", &c)]);
    assert_eq!(out.vertices, mesh.vertices);
    assert_eq!(out.instances.len(), 4);
    assert_eq!(out.triangles(), 3 * mesh.triangles());
    let (plain, reversed) = out.indices.split_at(mesh.indices.len());
    assert_eq!(plain, mesh.indices.as_slice());
    assert_eq!(plain.len(), reversed.len());
    for (p, r) in plain.chunks_exact(3).zip(reversed.chunks_exact(3)) {
        assert_eq!(r, &[p[0], p[2], p[1]]);
    }
    let (opaque, glass) = out.parts.split_at(out.parts.len() - 3);
    assert!(opaque.iter().any(|p| p.instances == (2..4)));
    assert_eq!(
        glass
            .iter()
            .map(|p| p.instances.clone())
            .collect::<Vec<_>>(),
        [2..3, 1..2, 3..4]
    );
    assert_ne!(glass[0].factors[0], glass[1].factors[0]);
    assert_eq!(glass[0].factors, glass[2].factors);
}
