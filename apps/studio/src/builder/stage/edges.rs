//! Face alignment is an editing aid. It never adds a constraint or parent.
use super::*;

fn supported(kind: &str) -> bool {
    crate::construction::temple_mesh(kind) || matches!(kind, "box" | "open-box" | "glb")
}

struct Footprint {
    center: V,
    axes: [V; 2],
    half: [f32; 2],
}
impl Footprint {
    fn new(pose: Transform, extent: V) -> Option<Self> {
        let rot = crate::capture::rotation(f3(pose.rotation));
        // A tilted base does not have horizontal sockets. Leave it unchanged.
        if (rot * V::Y - V::Y).length_squared() > 1e-8 {
            return None;
        }
        let half = extent * f3(pose.scale) * 0.5;
        Some(Self {
            center: f3(pose.position),
            axes: [rot * V::X, rot * V::Z],
            half: [half.x, half.z],
        })
    }
}

pub(super) struct Contact {
    pub position: [f64; 3],
    pub point: V,
}

impl Studio {
    pub(super) fn edge_contact(
        &self,
        kind: &str,
        pose: Transform,
        extent: V,
        moving: Option<&str>,
    ) -> Option<Contact> {
        if self.builder.snap != Snap::Edges || !supported(kind) {
            return None;
        }
        let a = Footprint::new(pose, extent)?;
        let scene = &self
            .stagehand_preview_doc()
            .unwrap_or(&self.doc)
            .project
            .scene;
        let mut best = 0.20_f32.powi(2);
        let mut contact = None;
        for (id, node) in &scene.nodes {
            if !supported(&node.kind) || node.data["hidden"] == true {
                continue;
            }
            if let Some(moving) = moving {
                // The entire moving branch shares the same translation.
                let mut cursor = Some(id.as_str());
                for _ in 0..scene.nodes.len() {
                    let Some(key) = cursor else { break };
                    if key == moving {
                        break;
                    }
                    cursor = scene.nodes.get(key).and_then(|n| n.parent.as_deref());
                }
                if cursor.is_some() {
                    continue;
                }
            }
            let Ok(other) = self.stage_world(scene, id) else {
                continue;
            };
            if (other.position[1] - pose.position[1]).abs() > 0.002 {
                continue;
            }
            let Some(b) = Footprint::new(other, dims(node)) else {
                continue;
            };
            for i in 0..2 {
                let normal = a.axes[i];
                let along = a.axes[1 - i];
                let diff = a.center - b.center;
                let side = diff.dot(normal).signum();
                for j in 0..2 {
                    if normal.dot(b.axes[j]).abs() < 0.999999 {
                        continue;
                    }
                    let edge = b.center + normal * (side * b.half[j]);
                    let center = edge + normal * (side * a.half[i]);
                    let gap = b.half[1 - j] - a.half[1 - i];
                    // Prefer centered joins on ties. The other two candidates
                    // align either end of faces with unequal lengths.
                    for offset in [0., gap, -gap] {
                        let candidate = center + along * offset;
                        let cost = candidate.distance_squared(a.center);
                        if cost < best {
                            best = cost;
                            let mut position = d3(candidate);
                            position[1] = pose.position[1];
                            contact = Some(Contact {
                                position,
                                point: edge + along * offset.clamp(-b.half[1 - j], b.half[1 - j]),
                            });
                        }
                    }
                }
            }
        }
        contact
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edges_fit_door_to_off_grid_scaled_column_and_ignore_its_branch() {
        let mut s = Studio::new();
        s.build_layout();
        s.action("builder:add:column");
        let id = s.hierarchy.selected.clone().unwrap();
        let column = &mut s.doc.project.scene.nodes.get_mut(&id).unwrap().local;
        column.position = [0.17, 0., 0.29];
        column.scale = [2., 1., 1.];
        column.rotation = [0., 0.25, 0.];
        let near = Transform {
            position: [1.28, 0., 0.32],
            ..Default::default()
        };
        let door = |s: &Studio, t| s.edge_contact("door", t, size("door"), None);
        assert!(door(&s, near).is_none());
        s.action("builder:snap:edges");
        let aligned = door(&s, near).unwrap();
        assert!(f3(aligned.position).distance(v(1.37, 0., 0.29)) < 1e-5);
        assert!(
            door(
                &s,
                Transform {
                    position: [1.28, 0.3, 0.32],
                    ..near
                }
            )
            .is_none()
        );
        assert!(
            door(
                &s,
                Transform {
                    position: [2., 0., 0.32],
                    ..near
                }
            )
            .is_none()
        );
        assert!(
            s.edge_contact("fixture", near, size("fixture"), None)
                .is_none()
        );
        assert!(
            s.edge_contact("door", near, size("door"), Some(&id))
                .is_none()
        );
        s.action("builder:add:group");
        let group = s.hierarchy.selected.clone().unwrap();
        s.doc
            .project
            .scene
            .reparent(&id, Some(&group), true)
            .unwrap();
        assert!(
            s.edge_contact("door", near, size("door"), Some(&group))
                .is_none()
        );
        s.doc.project.scene.nodes.get_mut(&id).unwrap().data["hidden"] = json!(true);
        assert!(door(&s, near).is_none());
    }
}
