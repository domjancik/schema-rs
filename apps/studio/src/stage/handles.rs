//! Local Stage gestures. The original document drives the entire drag; the
//! projected guides show the pending edit. Publish only once at pointer up.
use crate::hierarchy::Target;
use crate::*;
mod draw;
#[cfg(test)]
mod tests;

const POINT: [&str; 4] = ["P0", "P1", "P2", "P3"];
const TAG: [&str; 4] = ["p0", "p1", "p2", "p3"];
const STALE: &str = "The spatial target changed. Pick it again.";

// Match engine bank.position. A dynamic or compound position isn't a
// writable constant. Never replace a driver with a sampled coordinate.
#[derive(Clone, Copy)]
struct Path {
    points: [V; 4],
    curve: bool,
}
impl Path {
    fn read(root: &Node) -> Option<Self> {
        let [n] = root.children.as_slice() else {
            return None;
        };
        if n.bypassed || n.instrument.is_some() {
            return None;
        }
        let read = |k: &str| {
            if n.drivers.contains_key(k) {
                return None;
            }
            let xyz = schema_rs::scenic::vector(n.properties.get(k)?).ok()?;
            Some(V::from_array(xyz.map(|v| v as f32)))
        };
        let points = match n.behavior.as_str() {
            "Create.Position.Bezier" => [read("P0")?, read("P1")?, read("P2")?, read("P3")?],
            "Create.Position" => [read("Position")?; 4],
            "Create.Position.XYZ"
                if !["X", "Y", "Z"].iter().any(|&k| n.drivers.contains_key(k)) =>
            {
                let value = |k: &str| {
                    n.properties
                        .get(k)
                        .map_or(Some(0.), Value::as_f64)
                        .map(|x| x as f32)
                };
                [v(value("X")?, value("Y")?, value("Z")?); 4]
            }
            _ => return None,
        };
        Some(Self {
            points,
            curve: n.behavior == "Create.Position.Bezier",
        })
    }
    fn translate(&mut self, tag: &str, delta: V) -> Result<(), String> {
        if tag == "move" {
            for a in &mut self.points {
                *a += delta
            }
        } else if self.curve
            && let Some(i) = TAG.iter().position(|k| *k == tag)
        {
            self.points[i] += delta;
        } else {
            return Err(STALE.into());
        }
        Ok(())
    }
    fn write(&self, root: &mut Node) -> Result<(), String> {
        let old = Self::read(root).ok_or(STALE)?;
        let n = &mut root.children[0];
        for (i, pt) in self.points.iter().enumerate() {
            if *pt == old.points[i] {
                continue;
            }
            if !pt.is_finite() || pt.abs().max_element() > 1e6 {
                return Err("Outside Stage limits".into());
            }
            if self.curve || n.behavior == "Create.Position" {
                let key = if self.curve { POINT[i] } else { "Position" };
                let prior = schema_rs::scenic::vector(&n.properties[key])?;
                let xyz: [f64; 3] = std::array::from_fn(|j| {
                    if pt[j] == old.points[i][j] {
                        prior[j]
                    } else {
                        f64::from(pt[j])
                    }
                });
                n.properties.insert(key.into(), json!(xyz));
            } else {
                for (j, k) in ["X", "Y", "Z"].iter().enumerate() {
                    if pt[j] != old.points[i][j] {
                        n.properties.insert((*k).into(), json!(f64::from(pt[j])));
                    }
                }
            }
            if !self.curve {
                break;
            }
        }
        Ok(())
    }
    fn at(&self, t: f32) -> V {
        let [a, b, c, d] = self.points;
        let mid = b.lerp(c, t);
        a.lerp(b, t).lerp(mid, t).lerp(mid.lerp(c.lerp(d, t), t), t)
    }
}

// A mapped Range is the output endpoint, independent of the current phase.
fn radius(n: &Node) -> Option<f64> {
    if n.drivers.contains_key("Range") {
        Some(n.driver_ranges.get("Range")?[1])
    } else {
        n.properties.get("Range").map_or(Some(10.), Value::as_f64)
    }
    .filter(|v| v.is_finite() && *v >= 0. && *v <= 200.)
}
fn set_radius(n: &mut Node, r: f64) -> Result<(), String> {
    if radius(n).is_none() || !(0.001..=200.).contains(&r) {
        return Err(STALE.into());
    }
    if n.drivers.contains_key("Range") {
        n.driver_ranges.get_mut("Range").ok_or(STALE)?[1] = r;
    } else {
        n.properties.insert("Range".into(), json!(r));
    }
    Ok(())
}

fn offset(cam: Camera, r: Box2, origin: V, delta: P) -> Option<V> {
    let m = cam.frame(r.size()).1;
    let (right, up, _) = cam.axes();
    let scale = super::markers::pixels_per_m(m, origin, r);
    (scale > 0.001 && scale.is_finite()).then_some((right * delta.x - up * delta.y) / scale)
}

enum Change {
    Angle(f64),
    Radius(f64),
    Points(Path),
}
impl Change {
    fn apply(self, doc: &mut Doc, id: &str, layer: usize) -> Result<(), String> {
        if let Self::Angle(a) = self {
            return crate::builder::set_angle(doc, &Target::Light(id.into()), a);
        }
        let root = &mut doc
            .project
            .content
            .get_mut(id)
            .and_then(|layers| layers.get_mut(layer))
            .and_then(Option::as_mut)
            .filter(|s| s.root.behavior == "Light.Emitter")
            .ok_or(STALE)?
            .root;
        match self {
            Self::Radius(r) => set_radius(root, r),
            Self::Points(p) => p.write(root),
            _ => Err(STALE.into()),
        }
    }
}

struct Subject<'a> {
    doc: &'a Doc,
    id: &'a str,
    layer: usize,
    version: Option<u64>,
    serial: u64,
}
impl Subject<'_> {
    fn key(&self, tag: &str) -> String {
        format!(
            "spatial:{tag}:{}:{:?}:{}:{}",
            self.serial, self.version, self.layer, self.id
        )
    }
    fn root(&self) -> Option<&Node> {
        let n = &self
            .doc
            .project
            .content
            .get(self.id)?
            .get(self.layer)?
            .as_ref()?
            .root;
        (n.behavior == "Light.Emitter" && !n.bypassed && n.instrument.is_none()).then_some(n)
    }
    fn change(&self, d: &Drag, q: P, r: Box2) -> Option<Change> {
        let tag = d.key.split(':').nth(1)?;
        if d.key != self.key(tag) {
            return None;
        }
        let delta = q - d.start;
        if tag == "angle" {
            let start = crate::builder::angle(&self.doc.project, self.id);
            return Some(Change::Angle(f64::from(
                (start + delta.x * 0.5).clamp(1., 179.),
            )));
        }
        let n = self.root()?;
        if tag == "range" {
            let start = radius(n)?;
            return Some(Change::Radius(
                (start + f64::from(delta.x) * start.max(1.) / 100.).clamp(0.001, 200.),
            ));
        }
        let mut path = Path::read(n)?;
        let a = if tag == "move" {
            path.at(0.5)
        } else {
            path.points[TAG.iter().position(|k| *k == tag)?]
        };
        path.translate(tag, offset(d.cam, r, a, delta)?).ok()?;
        Some(Change::Points(path))
    }
}

impl Studio {
    fn spatial_enabled(&self) -> bool {
        self.stage_layers.guides()
            && self.stage_layers.gizmos()
            && !self.stage_layers.clean
            && self.stage_layers.area == crate::map_selection::Tool::Move
            && !self.scenery.hide_handles
            && self.hierarchy.selected.is_none()
            && self.hierarchy.parent_for.is_none()
            && !self.desk.open
            && !self.preview
            && !self.trace_mode
            && !self.live_armed()
            && !self.doc.project.output.enabled
            && !self.node.connected_or_connecting()
            && !self.rig.remote_preview
    }
    fn spatial_subject(&self) -> Option<Subject<'_>> {
        if !self.spatial_enabled() {
            return None;
        }
        let (doc, version) = if self.stagehand_busy() {
            (
                self.stagehand_preview_doc()?,
                Some(self.stagehand_draft_version()?),
            )
        } else {
            (&self.doc, None)
        };
        let target = Subject {
            doc,
            id: &doc.fixture,
            layer: doc.layer,
            version,
            serial: self.serial,
        };
        if version.is_some() && target.root().is_none() {
            // A newly proposed emitter has no selectable marker in the
            // committed workspace. Resolve a single new source unambiguously.
            let mut sources = doc.project.fixtures.iter().filter(|f| {
                f.pixel_positions.is_empty()
                    && !self.doc.project.content.contains_key(&f.id)
                    && doc
                        .project
                        .content
                        .get(&f.id)
                        .and_then(|ls| ls.first()?.as_ref())
                        .is_some_and(|s| s.root.behavior == "Light.Emitter")
            });
            if let Some(source) = sources.next()
                && sources.next().is_none()
                && self.stagehand_draft_can_move(&Target::Light(source.id.clone()))
            {
                return Some(Subject {
                    id: &source.id,
                    layer: 0,
                    ..target
                });
            }
        }
        if version.is_some() && !self.stagehand_draft_can_move(&Target::Light(target.id.into())) {
            return None;
        }
        Some(target)
    }
    pub(crate) fn release_spatial(&mut self, d: &Drag, q: P) -> Result<(), String> {
        self.camera_for(d.pane);
        let r = self
            .canvas
            .hits
            .iter()
            .find(|h| h.pane == d.pane && h.key == "orbit" && h.r.has(d.start))
            .ok_or(STALE)?
            .r;
        if d.cam != self.camera || !q.is_finite() {
            return Err(STALE.into());
        }
        let target = self.spatial_subject().ok_or(STALE)?;
        let change = target.change(d, q, r).ok_or(STALE)?;
        let id = target.id.to_owned();
        let layer = target.layer;
        let title = match change {
            Change::Points(_) => "Move emitter path",
            Change::Radius(_) => "Set emitter radius",
            Change::Angle(_) => "Set spotlight angle",
        };
        let apply = move |doc: &mut Doc| change.apply(doc, &id, layer);
        if let Some(version) = target.version {
            self.stagehand_edit_draft(version, title, apply)
        } else {
            self.edit(title, apply)
        }
    }
}
