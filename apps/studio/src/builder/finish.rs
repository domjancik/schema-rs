//! Builder owns this optional scene-node property. A missing property always
//! uses the asset's original materials, including any future kit revisions.
use super::*;
use crate::scenery::Part;

pub(crate) struct Finish {
    pub key: &'static str,
    pub label: &'static str,
    pub color: u32,
    metal: f32,
    rough: f32,
}

pub(crate) const FINISHES: [Finish; 5] = [
    Finish {
        key: "original",
        label: "Original",
        color: 0,
        metal: 0.,
        rough: 0.,
    },
    Finish {
        key: "chalk",
        label: "Chalk",
        color: 0xf4f0e5,
        metal: 0.,
        rough: 0.94,
    },
    Finish {
        key: "clay",
        label: "Clay",
        color: 0xd37452,
        metal: 0.,
        rough: 0.8,
    },
    Finish {
        key: "slate",
        label: "Slate",
        color: 0x546681,
        metal: 0.,
        rough: 0.68,
    },
    Finish {
        key: "brass",
        label: "Brass",
        color: 0xe1ad56,
        metal: 0.82,
        rough: 0.34,
    },
];
const FIELD: &str = "builderFinish";

pub(crate) fn supported(n: &SceneNode) -> bool {
    n.fixture.is_none()
        && (crate::construction::temple_mesh(&n.kind)
            || matches!(
                n.kind.as_str(),
                "dome" | "shell" | "box" | "open-box" | "glb"
            ))
}
pub(crate) fn current(n: &SceneNode) -> Option<usize> {
    if !supported(n) || !(n.data.is_null() || n.data.is_object()) {
        return None;
    }
    match n.data.get(FIELD) {
        None => Some(0),
        Some(v) => FINISHES.iter().position(|f| v == f.key),
    }
}
pub(crate) fn set(n: &mut SceneNode, key: &str) -> Result<(), String> {
    let old = current(n).ok_or("This object has no editable Builder finish.")?;
    let next = FINISHES
        .iter()
        .position(|f| f.key == key)
        .ok_or("Unknown Builder finish.")?;
    if old == next {
        return Ok(());
    }
    if next == 0 {
        let data = n.data.as_object_mut().unwrap();
        data.remove(FIELD);
        if data.is_empty() {
            n.data = Value::Null
        }
    } else {
        n.data[FIELD] = json!(key);
    }
    Ok(())
}
pub(crate) fn apply(p: &mut Part, index: usize, solid: bool) {
    if index == 0 {
        return;
    }
    let f = &FINISHES[index];
    // Preserve UV masks and opacity on authored meshes. Procedural shapes
    // have no source image of their own so these finishes are solid.
    if solid {
        p.textures = [None; 5];
        p.factors = [[1.; 4], [0.; 4], [0., 1., -1., 0.], [0., 0., 1., 0.]];
    }
    for (channel, shift) in [16, 8, 0].into_iter().enumerate() {
        p.factors[0][channel] = (((f.color >> shift) & 255) as f32 / 255.).powf(2.2);
    }
    p.factors[2][0] = f.metal;
    p.factors[2][1] = f.rough;
    p.textures[1] = None;
}
