//! A conflict stays outside the project and all save and history paths.
use super::*;

impl PartRecord {
    fn axes(&self) -> [[f64; 3]; 3] {
        [
            self.position,
            [self.pitch, self.yaw, self.roll].map(f64::to_degrees),
            self.scale,
        ]
    }
}

pub(crate) struct Review {
    input: Value,
    serial: u64,
    layouts: [Vec<PartRecord>; 2],
    differences: Vec<usize>,
    cursor: usize,
}

impl Review {
    pub(super) fn prepare(input: &Value, serial: u64) -> Result<Option<Self>, String> {
        let (Some(a), Some(b)) = (
            input.pointer("/bundle/project/authoring/templeParts"),
            input.pointer("/scene/parts"),
        ) else {
            return Ok(None);
        };
        let layouts = [parts(a)?, parts(b)?];
        let differences: Vec<_> = (0..layouts[0].len().max(layouts[1].len()))
            .filter(|&i| layouts[0].get(i) != layouts[1].get(i))
            .collect();
        if differences.is_empty() {
            return Ok(None);
        }
        let mut copy = Value::Object(Default::default());
        for key in ["bundle", "scene", "name", "selected", "commander"] {
            if let Some(value) = input.get(key) {
                copy[key] = value.clone();
            }
        }
        Ok(Some(Self {
            input: copy,
            serial,
            layouts,
            differences,
            cursor: 0,
        }))
    }

    fn selected(&self, scene: bool) -> Result<Import, String> {
        let mut input = self.input.clone();
        let (path, field, label) = if scene {
            ("/bundle/project/authoring", "templeParts", "Scene")
        } else {
            ("/scene", "parts", "Project")
        };
        input
            .pointer_mut(path)
            .and_then(Value::as_object_mut)
            .and_then(|o| o.remove(field))
            .ok_or("Missing Classic layout")?;
        let mut import = convert(input)?;
        let report = import
            .bundle
            .project
            .authoring
            .as_mut()
            .unwrap()
            .extra
            .get_mut(REPORT)
            .unwrap();
        report["notes"].as_array_mut().unwrap().insert(
            0,
            json!(format!(
                "{label} layout chosen · {} differences · original unchanged",
                self.differences.len()
            )),
        );
        Ok(import)
    }

    pub(crate) fn draw(&self, c: &mut Canvas, r: Box2) -> f32 {
        let mut y = 0.;
        let mut row = |h: f32| {
            let q = r.part(0., y, r.w, h);
            y += h;
            q
        };
        c.caption(row(26.), "Two Classic layouts differ", 14., GOLD);
        c.caption(
            row(22.),
            "Choose one complete layout for the copy.",
            12.,
            WHITE,
        );
        let i = self.differences[self.cursor];
        c.caption(
            row(26.),
            &format!(
                "Difference {} of {}   ·   Part {}",
                self.cursor + 1,
                self.differences.len(),
                i + 1
            ),
            12.,
            MINT,
        );
        if self.differences.len() > 1 {
            let q = row(36.);
            let half = (q.w - 6.) / 2.;
            c.btn(
                q.part(0., 0., half, 30.),
                "projects:classic:prev",
                "Previous",
                false,
            );
            c.btn(
                q.part(half + 6., 0., half, 30.),
                "projects:classic:next",
                "Next",
                false,
            );
        }
        for (side, label, key) in [(0, "Project", "project"), (1, "Scene", "scene")] {
            let layout = &self.layouts[side];
            let other = self.layouts[1 - side].get(i);
            c.caption(
                row(24.),
                &format!("{label}   ·   {} parts", layout.len()),
                13.,
                WHITE,
            );
            if let Some(part) = layout.get(i) {
                let name = match &part.source {
                    Value::String(s) => short(s, 48),
                    Value::Number(n) => format!("Temple mesh {n}"),
                    _ => "Unknown part".to_string(),
                };
                let kind = if part.original { "original" } else { "added" };
                let changed =
                    other.is_none_or(|p| p.source != part.source || p.original != part.original);
                c.caption(
                    row(20.),
                    &format!("{name} · {kind}"),
                    12.,
                    if changed { GOLD } else { WHITE },
                );
                for (index, label) in ["Position (m)", "Rotation (°)", "Scale"]
                    .into_iter()
                    .enumerate()
                {
                    let values = part.axes()[index];
                    let compare = other.map(|p| p.axes()[index]);
                    let changed = compare != Some(values);
                    let [x, y, z] = [0, 1, 2].map(|axis| {
                        let value = values[axis];
                        let short = crate::hierarchy::number(value);
                        if compare.is_some_and(|v| {
                            v[axis] != value && crate::hierarchy::number(v[axis]) == short
                        }) {
                            value.to_string()
                        } else {
                            short
                        }
                    });
                    let text = format!("{label}   {x}   {y}   {z}");
                    for line in ui_core::interaction::wrap(&text, (r.w - 6.).max(32.), |s| {
                        panel_kit::width(s, 12.)
                    }) {
                        c.caption(row(19.), &line, 12., if changed { GOLD } else { DIM });
                    }
                }
            } else {
                c.caption(row(24.), "Part absent", 12., DIM);
            }
            c.btn(
                row(36.).part(0., 0., r.w, 30.),
                &format!("projects:classic:{key}"),
                &format!("Use {label} layout"),
                false,
            );
        }
        c.btn(
            row(36.).part(0., 0., r.w, 30.),
            "projects:classic:cancel",
            "Cancel import",
            false,
        );
        y
    }
}
impl Studio {
    pub(crate) fn resolve_classic(&mut self, choice: &str) -> Result<(), String> {
        if choice == "cancel" {
            self.classic_review = None;
            self.say("Import cancelled");
            return Ok(());
        }
        let review = self
            .classic_review
            .as_mut()
            .filter(|r| r.serial == self.serial)
            .ok_or("Project changed · open the Classic source again")?;
        let n = review.differences.len();
        match choice {
            "prev" => review.cursor = (review.cursor + n - 1) % n,
            "next" => review.cursor = (review.cursor + 1) % n,
            "project" | "scene" => {
                if self.drag.is_some()
                    || self.preview
                    || self.cloud.pending
                    || self.desk.open && self.desk.locked
                    || self.stagehand_preview_doc().is_some()
                    || self.output_state().busy()
                {
                    return Err(
                        "Finish editing, unlock Perform and stop output before importing".into(),
                    );
                }
                let import = self
                    .classic_review
                    .as_ref()
                    .unwrap()
                    .selected(choice == "scene")?;
                return self.apply_classic(import);
            }
            _ => return Err("Unknown layout choice".into()),
        }
        Ok(())
    }
}
