//! One-way reader for Classic Temple Builder JSON. The source file is never
//! rewritten. Only the bundle, modeled scene fields and conversation are read.
use super::*;
use glam::{DQuat, EulerRot};
use schema_rs::bundle::Bundle;
use std::f64::consts::TAU;

const REPORT: &str = "schema_classic_import";
mod review;
pub(crate) use review::Review;

#[derive(Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct PartRecord {
    source: Value,
    #[serde(default)]
    original: bool,
    position: [f64; 3],
    scale: [f64; 3],
    #[serde(default)]
    pitch: f64,
    yaw: f64,
    #[serde(default)]
    roll: f64,
}
impl PartRecord {
    fn object(&self, kit: &Kit, index: usize, visible: bool) -> Result<Object, String> {
        let (kind, name, size) = if let Some(i) = self.source.as_u64() {
            let piece = kit
                .original
                .get(usize::try_from(i).map_err(|_| "Invalid mesh index")?)
                .ok_or_else(|| format!("Unknown Classic mesh at part {index}"))?;
            let name = if piece.faces.contains_key(&2) {
                "Door"
            } else {
                "Temple section"
            };
            (
                "temple-original".to_owned(),
                name,
                Some(piece.size.to_array()),
            )
        } else {
            let name = self.source.as_str().ok_or("Missing Classic template")?;
            let kind = name.trim().to_ascii_lowercase().replace(' ', "-");
            if !kit.parts.contains_key(kind.as_str())
                && !matches!(kind.as_str(), "box" | "open-box" | "dome" | "shell")
            {
                return Err(format!("Unknown Classic template at part {index}"));
            }
            (kind, name, None)
        };
        if [self.pitch, self.yaw, self.roll]
            .iter()
            .any(|r| r.abs() >= 100_000.)
            || self.scale.iter().any(|v| *v <= 0. || *v >= 100_000.)
            || self.position.iter().any(|v| v.abs() >= 100_000.)
        {
            return Err(format!("Invalid Classic transform at part {index}"));
        }
        // Three.js meshes use intrinsic XYZ radians. Studio stores ZYX turns.
        // Fixture rotations are already Studio turns and never pass through here.
        let (z, y, x) = DQuat::from_euler(EulerRot::XYZ, self.pitch, self.yaw, self.roll)
            .to_euler(EulerRot::ZYX);
        let mut n = Object::new(
            format!("{name} {index}"),
            kind,
            Transform {
                position: self.position,
                rotation: [x / TAU, y / TAU, z / TAU],
                scale: self.scale,
            },
        );
        n.data = json!({"source":self.source});
        if let Some(size) = size {
            n.data["size"] = json!(size);
        }
        if self.original && !visible {
            n.data["hidden"] = json!(true);
        }
        Ok(n)
    }
}
fn parts(raw: &Value) -> Result<Vec<PartRecord>, String> {
    if raw.as_array().is_none_or(|a| a.len() > 1500) {
        return Err("Expected up to 1500 Classic Temple parts".into());
    }
    serde_json::from_value(raw.clone()).map_err(|e| format!("Invalid Classic layout · {e}"))
}
fn camera(scene: &Value) -> Option<Camera> {
    let point = |key: &str| {
        serde_json::from_value::<[f32; 3]>(scene[key].clone())
            .ok()
            .map(V::from_array)
            .filter(|p| p.is_finite() && p.abs().max_element() < 100_000.)
    };
    let target = point("target")?;
    let direction = point("eye")? - target;
    let distance = direction.length();
    if !(0.01..100_000.).contains(&distance) {
        return None;
    }
    Some(Camera {
        target,
        distance,
        yaw: direction.x.atan2(direction.z),
        pitch: (direction.y / distance).clamp(-1., 1.).asin(),
        ..Default::default()
    })
}

struct Import {
    bundle: Bundle,
    camera: Option<Camera>,
    selected: Option<String>,
    summary: String,
}
fn convert(mut input: Value) -> Result<Import, String> {
    let wrapped = input.get("bundle").is_some();
    let raw = if wrapped {
        input["bundle"].take()
    } else {
        input.take()
    };
    let mut bundle: Bundle =
        serde_json::from_value(raw).map_err(|e| format!("Invalid Classic bundle · {e}"))?;
    let p = &mut bundle.project;
    if !p.scene.is_empty() {
        return Err("File contains both a Studio scene and a Classic layout. Keep both and reconcile before import.".into());
    }
    p.output.enabled = false;
    let scene = &input["scene"];
    let extra = &mut p
        .authoring
        .get_or_insert_with(|| serde_json::from_value(json!({"version":1})).unwrap())
        .extra;
    if extra.contains_key(REPORT) {
        return Err("Already migrated from Classic".into());
    }
    extra.remove("schema_project_id");
    let committed = extra
        .remove("templeParts")
        .as_ref()
        .map(parts)
        .transpose()?;
    let saved = scene.get("parts").map(parts).transpose()?;
    let (layout, origin) =
        match (committed, saved) {
            (Some(a), Some(b)) if a != b => return Err(
                "Classic layouts disagree. Reconcile templeParts and scene.parts in a copy first."
                    .into(),
            ),
            (Some(a), _) => (a, "templeParts"),
            (_, Some(b)) => (b, "scene.parts"),
            _ => return Err("Missing Classic layout".into()),
        };
    let visible = scene
        .get("visible")
        .map(|v| v.as_bool().ok_or("Invalid Temple visibility"))
        .transpose()?
        .unwrap_or(true);
    let cues = extra.remove("templeCues");
    let mut angles: BTreeMap<String, f64> =
        serde_json::from_value(extra.remove("templeAngles").unwrap_or(json!({})))
            .map_err(|_| "Invalid Classic cone angles")?;
    let mut notes = Vec::new();
    let kit = Kit::read(INSTALLED.ok_or(NEED_KIT)?)?;
    p.scene
        .extensions
        .insert("schema.builder".into(), json!({"floor":-1.25}));
    for (i, part) in layout.iter().enumerate() {
        let id = p.scene.insert(part.object(&kit, i + 1, visible)?);
        // A duplicate gets its own ID and stays independent of the original set.
        if part.original {
            p.scene.nodes.get_mut(&id).unwrap().data["classicOriginal"] = json!(id);
        }
    }
    // Check the renderer budget before replacing the current document.
    render(&kit, &p.scene.nodes, None)?;
    let lamps: Vec<_> = p
        .fixtures
        .iter()
        .filter(|f| !f.pixel_positions.is_empty())
        .map(|f| f.id.clone())
        .collect();
    for id in &lamps {
        let angle = angles.remove(id).unwrap_or(0.94 * 720. / TAU);
        if !(1.0..=170.).contains(&angle) {
            return Err("Classic cone must be 1–170 degrees".into());
        }
        let key = p.ensure_fixture_node(id)?;
        p.scene.nodes.get_mut(&key).unwrap().data = json!({"angle":angle});
    }
    if !angles.is_empty() {
        p.authoring
            .as_mut()
            .unwrap()
            .extra
            .insert("templeAngles".into(), json!(angles));
        notes.push("Unmatched cone angles retained as metadata.".to_string());
    }
    crate::stagehand::import_classic(p, cues.as_ref(), input.get("commander"), &mut notes)?;
    let selected = input["selected"]
        .as_str()
        .filter(|id| p.fixtures.iter().any(|f| f.id == *id))
        .map(String::from);
    let camera = camera(scene);
    if camera.is_none() && (scene.get("eye").is_some() || scene.get("target").is_some()) {
        notes.push("Invalid saved camera. Using the default view.".into());
    }
    let summary = format!(
        "Classic copy · {} parts · {} lights",
        layout.len(),
        lamps.len()
    );
    let report =
        json!({"version":1,"catalog":"temple-v1","source":origin,"summary":summary,"notes":notes});
    p.authoring
        .as_mut()
        .unwrap()
        .extra
        .insert(REPORT.into(), report);
    if let Some(name) = input["name"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= 128 && !s.chars().any(char::is_control))
    {
        p.name = name.to_string();
    }
    p.scene.validate(&p.fixtures)?;
    Ok(Import {
        bundle,
        camera,
        selected,
        summary,
    })
}

impl Studio {
    pub(crate) fn open_classic(&mut self, input: Value) -> Result<(), String> {
        self.classic_review = None;
        if let Some(review) = Review::prepare(&input, self.serial)? {
            self.classic_review = Some(review);
            self.action("open:Projects");
            for (id, kind) in &self.layout.items {
                if kind == "Projects" {
                    self.scroll.remove(id);
                }
            }
            self.say("Classic layouts disagree · compare in Projects");
            return Ok(());
        }
        self.apply_classic(convert(input)?)
    }
    fn apply_classic(&mut self, import: Import) -> Result<(), String> {
        let serial = self.serial;
        self.open_engine_bundle(import.bundle, Default::default(), false, false)?;
        let restore = move |studio: &mut Studio| {
            if studio.extension_enabled("schema.builder") {
                studio.build_layout();
                if let Some(camera) = import.camera {
                    studio.camera = camera;
                }
            }
            if let Some(id) = import.selected {
                studio.choose_target(crate::hierarchy::Target::Light(id));
            }
        };
        if self.serial == serial {
            let review = self
                .repatch
                .as_mut()
                .ok_or("Classic import was not staged")?;
            review.after_import = Some(Box::new(restore));
            return Ok(());
        }
        restore(self);
        self.say(import.summary);
        Ok(())
    }
    pub(crate) fn classic_report(&self) -> Option<&Value> {
        self.doc.source.as_ref()?.extra.get(REPORT)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn example() -> Value {
        let mut bundle: Value =
            serde_json::from_str(include_str!("../../assets/temple/temple.json")).unwrap();
        let layout = json!([
          {"source":0,"original":true,"position":[0,0,0],"scale":[1,1,1],"yaw":0},
          {"source":"Open box","position":[3,-1.25,2],"scale":[2,1.5,3],"pitch":0.2,"yaw":-0.5,"roll":0.3}
        ]);
        bundle["project"]["authoring"] = json!({"version":1,"templeParts":layout,"templeAngles":{"l":50},
            "schema_project_id":"legacy-identity"});
        let mut value = json!({"name":"A Classic copy","selected":"l-002","bundle":bundle,
            "scene":{"parts":layout,"visible":false,"eye":[-10,9,14],"target":[0,1.55,0]},
            "commander":{"messages":[{"role":"user","text":"legacy question"},{"role":"assistant","text":"legacy answer"}]},
            "invite":"never-save-this","token":"never-save-this"});
        value["scene"]["parts"][0]["pitch"] = json!(0);
        value
    }
    #[test]
    fn deterministic_conversion_preserves_banks_and_world_transforms() {
        let input = example();
        let first = convert(input.clone()).unwrap();
        let second = convert(input.clone()).unwrap();
        let p = first.bundle.project;
        assert_eq!(p, second.bundle.project);
        let original: Bundle = serde_json::from_value(input["bundle"].clone()).unwrap();
        assert_eq!(p.content, original.project.content);
        assert_eq!(p.fixtures, original.project.fixtures);
        assert!(!p.output.enabled);
        assert_eq!(p.scene.nodes.len(), 11);
        assert_eq!(crate::builder::angle(&p, "l"), 50.);
        let n = p
            .scene
            .nodes
            .values()
            .find(|n| n.kind == "open-box")
            .unwrap();
        assert_eq!(n.local.scale, [2., 1.5, 3.]);
        assert_eq!(n.local.position, [3., -1.25, 2.]);
        let q = crate::capture::rotation(V::from_array(n.local.rotation.map(|a| a as f32)));
        assert!(
            q.angle_between(glam::Quat::from_euler(EulerRot::XYZ, 0.2, -0.5, 0.3))
                .abs()
                < 0.001
        );
        assert!(
            p.scene
                .nodes
                .values()
                .any(|n| n.data["source"] == 0 && n.data["hidden"] == true)
        );
        assert_eq!(first.selected.as_deref(), Some("l-002"));
        let eye = first.camera.unwrap().frame(P::ONE).0;
        assert!(eye.distance(v(-10., 9., 14.)) < 0.001);
        let json = serde_json::to_string(&p).unwrap();
        assert!(!json.contains("never-save-this") && !json.contains("legacy-identity"));
        assert!(json.contains("legacy question"));
    }
    #[test]
    fn classic_opening_view_follows_only_an_accepted_patch_review() {
        let mut input = example();
        let fixtures = input["bundle"]["project"]["fixtures"]
            .as_array_mut()
            .unwrap();
        fixtures.iter_mut().find(|f| f["id"] == "l-002").unwrap()["address"] = json!(1);
        for choice in ["cancel", "apply", "off"] {
            let mut s = Studio::new();
            let before = (s.serial, s.camera.frame(P::ONE).0, s.doc.fixture.clone());
            s.open_classic(input.clone()).unwrap();
            assert!(s.repatch.is_some());
            assert_eq!(
                (s.serial, s.camera.frame(P::ONE).0, s.doc.fixture.clone()),
                before
            );
            s.invoke(&format!("menu:repatch:{choice}"));
            assert!(s.repatch.is_none());
            if choice == "cancel" {
                assert_eq!(
                    (s.serial, s.camera.frame(P::ONE).0, s.doc.fixture.clone()),
                    before
                );
                continue;
            }
            assert_eq!(s.doc.project.name, "A Classic copy");
            assert_eq!(s.doc.fixture, "l-002");
            assert!(s.camera.frame(P::ONE).0.distance(v(-10., 9., 14.)) < 0.001);
            assert!(!s.doc.project.output.enabled);
        }
    }
    #[test]
    fn classic_file_is_an_independent_copy_with_a_portable_report() {
        let mut s = Studio::new();
        s.load_temple(true).unwrap();
        let raw = example().to_string();
        s.open_portable(&raw).unwrap();
        assert_eq!(s.doc.project.name, "A Classic copy");
        assert_eq!(s.doc.fixture, "l-002");
        assert!(s.classic_report().is_some());
        s.refresh_geometry().unwrap();
        let before = s.scenery.model.as_ref().unwrap().indices.len();
        s.builder_action("originals");
        s.refresh_geometry().unwrap();
        assert!(s.scenery.model.as_ref().unwrap().indices.len() > before);
        let file = s.portable_project().unwrap();
        let mut t = Studio::new();
        t.open_portable(&file).unwrap();
        assert!(t.classic_report().is_some());
        assert!(
            t.doc
                .project
                .scene
                .extension("schema.stagehand", 1)
                .unwrap()
                .is_none()
        );
        assert_eq!(s.doc.project.scene.nodes, t.doc.project.scene.nodes);
    }
    #[test]
    fn layout_choice_is_atomic_and_only_the_selected_copy_is_saved() {
        let mut input = example();
        input["scene"]["parts"][1]["position"][0] = json!(25.);
        input["scene"]["parts"][0]["yaw"] = json!(1.0);
        for (choice, x, source) in [
            ("project", 3., "templeParts"),
            ("scene", 25., "scene.parts"),
        ] {
            let mut s = Studio::new();
            let original = s.doc.project.clone();
            s.open_portable(&input.to_string()).unwrap();
            assert!(s.classic_review.is_some());
            s.resolve_classic("next").unwrap();
            s.resolve_classic("prev").unwrap();
            assert_eq!(original, s.doc.project);
            assert!(s.undo.is_empty());
            s.resolve_classic(choice).unwrap();
            assert!(s.classic_review.is_none());
            assert!(!s.doc.project.output.enabled);
            let mut t = Studio::new();
            t.open_portable(&s.portable_copy(false).unwrap()).unwrap();
            let report = t.classic_report().unwrap();
            assert_eq!(report["source"], source);
            assert!(
                report["notes"][0]
                    .as_str()
                    .unwrap()
                    .contains("2 differences")
            );
            let object = t
                .doc
                .project
                .scene
                .nodes
                .values()
                .find(|n| n.kind == "open-box")
                .unwrap();
            assert_eq!(object.local.position[0], x);
            assert_eq!(t.doc.project.scene.nodes.len(), 11);
            assert!(
                t.doc
                    .project
                    .scene
                    .extension("schema.stagehand", 1)
                    .unwrap()
                    .is_none()
            );
        }
    }
    #[test]
    fn layout_choice_rejects_unknown_mesh_and_stale_confirmation() {
        let mut s = Studio::new();
        let mut input = example();
        input["scene"]["parts"][0]["source"] = json!(99999);
        let before = s.doc.project.clone();
        s.open_classic(input).unwrap();
        assert!(
            s.resolve_classic("scene")
                .unwrap_err()
                .contains("Unknown Classic mesh")
        );
        assert_eq!(before, s.doc.project);
        assert!(s.classic_review.is_some());
        s.builder_action("add:box");
        assert!(s.classic_review.is_none());
        let edited = s.doc.project.clone();
        assert!(s.resolve_classic("project").is_err());
        assert_eq!(edited, s.doc.project);
    }
    #[test]
    fn conflicts_or_unknown_assets_leave_the_active_project_alone() {
        let mut s = Studio::new();
        let before = s.doc.project.clone();
        let history = s.undo.len();
        let mut input = example();
        input["scene"]["parts"][1]["yaw"] = json!(1.);
        s.open_portable(&input.to_string()).unwrap();
        assert!(s.classic_review.is_some());
        assert_eq!(s.doc.project, before);
        s.resolve_classic("cancel").unwrap();
        assert!(s.classic_review.is_none());
        input["bundle"]["project"]["authoring"]
            .as_object_mut()
            .unwrap()
            .remove("templeParts");
        assert!(convert(input.clone()).is_ok());
        input["scene"]["parts"][0]["source"] = json!(99999);
        assert!(s.open_portable(&input.to_string()).is_err());
        assert_eq!(s.doc.project, before);
        assert_eq!(s.undo.len(), history);
        let mut raw = example()["bundle"].take();
        raw["project"]["output"]["enabled"] = json!(true);
        s.open_portable(&raw.to_string()).unwrap();
        assert!(!s.doc.project.output.enabled);
        assert!(s.classic_report().is_some());
    }
}
