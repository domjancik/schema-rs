//! Stage line indices reference the original vertices and use each draw's
//! existing instance range. Imported meshes can reuse a whole primitive.
use crate::scenery::Model;
use glam::Vec3;
use std::{collections::BTreeMap, ops::Range};

struct Triangle {
    ids: [u32; 3],
    points: [Vec3; 3],
}

impl Triangle {
    fn read(model: &Model, tri: &[u32]) -> Option<Self> {
        let ids = [tri[0], tri[1], tri[2]];
        let point = |id: u32| {
            let v = model.vertices.get(id as usize)?;
            Some(Vec3::new(v[0], v[1], v[2]))
        };
        let points = [point(ids[0])?, point(ids[1])?, point(ids[2])?];
        let [a, b, c] = points;
        ((b - a).cross(c - a).length_squared() > 0.).then_some(Self { ids, points })
    }

    // Temple and procedural quads use two consecutive triangles. Their
    // shared endpoints may have distinct indices, normals and texture UVs.
    // Return the opposite corner in each triangle, irrespective of winding.
    fn diagonal(&self, other: &Self) -> Option<(usize, usize)> {
        let i = self.points.iter().position(|p| !other.points.contains(p))?;
        let a = self.points[(i + 1) % 3];
        let b = self.points[(i + 2) % 3];
        if !other.points.contains(&a) || !other.points.contains(&b) {
            return None;
        }
        let j = other.points.iter().position(|&p| p != a && p != b)?;
        let edge = b - a;
        let left = edge.cross(self.points[i] - a).normalize_or_zero();
        let right = edge.cross(other.points[j] - a).normalize_or_zero();
        // A crease or an overlapping triangle needs its structural line.
        (left.dot(right) < -0.999999).then_some((i, j))
    }
}

type Edge = [[u32; 3]; 2];

// A fixed direct-mapped cache collapses nearby duplicates (e.g. the edges
// shared by box faces) without a mesh-sized adjacency table. A collision
// can only cause a repeated line, never suppress a different one.
fn emit(tri: &Triangle, tip: Option<usize>, recent: &mut [Option<Edge>], lines: &mut Vec<u32>) {
    let keys = tri
        .points
        .map(|p| p.to_array().map(|x| if x == 0. { 0 } else { x.to_bits() }));
    for i in 0..3 {
        if Some(i) == tip {
            continue;
        }
        let (a, b) = ((i + 1) % 3, (i + 2) % 3);
        let mut key = [keys[a], keys[b]];
        if key[0] > key[1] {
            key.swap(0, 1);
        }
        let hash = key.iter().flatten().fold(0u32, |h, &x| {
            (h ^ x).wrapping_mul(0x9e3779b1).rotate_left(13)
        });
        let index = hash as usize % recent.len();
        let slot = &mut recent[index];
        if *slot != Some(key) {
            *slot = Some(key);
            lines.extend([tri.ids[a], tri.ids[b]]);
        }
    }
}

pub(super) fn build(model: &Model) -> (Vec<u32>, Vec<Range<u32>>) {
    let mut lines = Vec::with_capacity(model.indices.len().saturating_mul(2));
    let mut ranges = Vec::with_capacity(model.parts.len());
    let mut built = BTreeMap::new();
    let mut recent = vec![None; 512];
    for part in &model.parts {
        let key = (part.range.start, part.range.end);
        let range = built.entry(key).or_insert_with(|| {
            recent.fill(None);
            let start = lines.len() as u32;
            let indices = model
                .indices
                .get(key.0 as usize..key.1 as usize)
                .unwrap_or_default();
            let mut triangles = indices
                .chunks_exact(3)
                .filter_map(|t| Triangle::read(model, t))
                .peekable();
            while let Some(tri) = triangles.next() {
                if let Some((i, j)) = triangles.peek().and_then(|next| tri.diagonal(next)) {
                    emit(&tri, Some(i), &mut recent, &mut lines);
                    emit(&triangles.next().unwrap(), Some(j), &mut recent, &mut lines);
                } else {
                    emit(&tri, None, &mut recent, &mut lines);
                }
            }
            start..lines.len() as u32
        });
        ranges.push(range.clone());
    }
    (lines, ranges)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenery::Part;

    fn quad() -> Model {
        let mut model = Model::default();
        for [x, y] in [[0., 0.], [1., 0.], [1., 1.], [0., 0.], [1., 1.], [0., 1.]] {
            let mut vertex = [0.; 12];
            vertex[0] = x;
            vertex[1] = y;
            vertex[6] = model.vertices.len() as f32;
            model.vertices.push(vertex);
        }
        model.indices = (0..6).collect();
        model.parts.push(Part {
            instances: 0..1,
            range: 0..6,
            factors: [[0.; 4]; 4],
            textures: [None; 5],
            wrap: [gltf::texture::WrappingMode::Repeat; 2],
        });
        model
    }

    #[test]
    fn split_quad_keeps_only_the_perimeter_in_either_winding() {
        let mut model = quad();
        for ids in [
            [0, 1, 2, 3, 4, 5],
            [0, 2, 1, 3, 5, 4],
            [0, 1, 2, 3, 5, 4],
            [0, 1, 2, 0, 2, 5],
        ] {
            model.indices = ids.to_vec();
            let (lines, ranges) = build(&model);
            assert_eq!(ranges, [0..8]);
            for pair in lines.chunks_exact(2) {
                let a = model.vertices[pair[0] as usize];
                let b = model.vertices[pair[1] as usize];
                assert_eq!((a[0] - b[0]).abs() + (a[1] - b[1]).abs(), 1.);
            }
        }
    }

    #[test]
    fn creases_remain_and_repeated_ranges_keep_the_original_draw_order() {
        let mut model = quad();
        model.vertices[5][2] = 1.;
        model.parts.push(Part {
            range: 3..6,
            ..model.parts[0].clone()
        });
        model.parts.push(Part {
            instances: 1..9,
            ..model.parts[0].clone()
        });
        let (lines, ranges) = build(&model);
        assert_eq!(ranges, [0..10, 10..16, 0..10]);
        assert_eq!(lines.len(), 16);
    }

    #[test]
    fn unrelated_triangles_and_a_trailing_face_are_not_discarded() {
        let mut model = quad();
        model.indices = vec![0, 1, 2, 0, 1, 5, 5, 5, 5, 0, 2, 5];
        model.parts[0].range = 0..12;
        let (lines, _) = build(&model);
        assert_eq!(lines.len(), 12);
    }
}
