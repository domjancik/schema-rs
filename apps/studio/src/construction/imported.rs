//! Share decoded materials and images across all instances of each embedded GLB.
use super::*;
use schema_rs::project_folder::archive::digest;

pub(super) fn append(
    out: &mut Model,
    nodes: &BTreeMap<String, Object>,
    cache: &mut BTreeMap<String, Model>,
    resources: &BTreeMap<String, Arc<[u8]>>,
) -> Option<String> {
    let mut groups = BTreeMap::<&str, Vec<&Object>>::new();
    for n in nodes
        .values()
        .filter(|n| n.kind == "glb" && n.data["hidden"] != true)
    {
        groups
            .entry(n.data["resource"].as_str().unwrap_or_default())
            .or_default()
            .push(n);
    }
    cache.retain(|key, _| groups.contains_key(key.as_str()));
    let mut pixels = 0u64;
    let mut issue = None;
    for (key, instances) in groups {
        if !cache.contains_key(key) {
            let read = || {
                let bytes = resources.get(key).ok_or("missing or damaged GLB")?;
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
                    issue = Some(format!("{} · {e}", instances[0].name));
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
            || model.vertices.len()
                > 1_500_000usize.saturating_sub(out.vertices.len()) / instances.len()
            || model.indices.len()
                > 4_500_000usize.saturating_sub(out.indices.len()) / instances.len()
            || model.parts.len() > 4096usize.saturating_sub(out.parts.len()) / instances.len()
        {
            cache.remove(key);
            issue = Some(format!(
                "{} exceeds the Stage preview budget",
                instances[0].name
            ));
            continue;
        }
        pixels += cost;
        let images = out.images.len();
        out.images.extend(model.images.iter().cloned());
        let mut pivot = (model.min + model.max) * 0.5;
        pivot.y = model.min.y;
        for n in instances {
            let matrix = mesh_matrix(n, n.local) * Mat4::from_translation(-pivot);
            let normal = matrix.inverse().transpose();
            let flip = matrix.determinant() < 0.;
            let base = out.vertices.len() as u32;
            let first = out.indices.len() as u32;
            for mut a in model.vertices.iter().copied() {
                let pt = matrix.transform_point3(xyz(a));
                let dir = normal
                    .transform_vector3(v(a[3], a[4], a[5]))
                    .normalize_or_zero();
                a[..3].copy_from_slice(&pt.to_array());
                a[3..6].copy_from_slice(&dir.to_array());
                out.min = out.min.min(pt);
                out.max = out.max.max(pt);
                out.vertices.push(a);
            }
            for tri in model.indices.chunks_exact(3) {
                let (b, c) = if flip { (2, 1) } else { (1, 2) };
                out.indices
                    .extend([tri[0] + base, tri[b] + base, tri[c] + base]);
            }
            for p in &model.parts {
                let mut part = Part {
                    range: first + p.range.start..first + p.range.end,
                    textures: p.textures.map(|t| t.map(|i| images + i)),
                    ..p.clone()
                };
                crate::builder::finish::apply(
                    &mut part,
                    crate::builder::finish::current(n).unwrap_or_default(),
                    false,
                );
                out.parts.push(part);
            }
        }
    }
    if !cache.is_empty() {
        out.parts.sort_by_key(|p| p.factors[2][3] > 0.);
    }
    issue
}
