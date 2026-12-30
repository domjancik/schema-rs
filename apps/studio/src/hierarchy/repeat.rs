use super::*;

pub(super) struct Repeat {
    open: bool,
    axis: usize,
    total: usize,
    tenths: i32,
}
impl Default for Repeat {
    fn default() -> Self {
        Self {
            open: false,
            axis: 0,
            total: 4,
            tenths: 12,
        }
    }
}

impl Studio {
    pub(super) fn repeat_action(&mut self, arg: &str) -> Result<(), String> {
        let a = &mut self.hierarchy.repeat;
        match arg {
            "" => a.open = !a.open,
            "x" => a.axis = 0,
            "y" => a.axis = 1,
            "z" => a.axis = 2,
            "ring" => a.axis = 3,
            "more" => a.total = (a.total + 1).min(64),
            "less" => a.total = (a.total - 1).max(2),
            "wider" => a.tenths = a.tenths.signum() * (a.tenths.abs() + 1).min(1000),
            "closer" => a.tenths = a.tenths.signum() * (a.tenths.abs() - 1).max(1),
            "reverse" => a.tenths = -a.tenths,
            "apply" => {
                let (axis, total, step) = (a.axis, a.total, a.tenths as f64 / 10.);
                let target = self.scene_target().ok_or("Select a scene object")?;
                let mut d = self.doc.clone();
                let source = target.ensure(&mut d.project)?;
                let start = d.project.scene.world(&source)?;
                if axis == 3 && start.position[0].hypot(start.position[2]) < 1e-6 {
                    return Err("Move the object away from the stage centre to form a ring".into());
                }
                for i in 1..total {
                    let mut pose = start;
                    if axis == 3 {
                        // Express the original in an oppositely rotated frame about world Y.
                        // This rotates the full pose even for tilted and parented objects.
                        let frame = Transform {
                            rotation: [0., -(i as f64) / total as f64, 0.],
                            ..Default::default()
                        };
                        pose = frame.child_local(start, false)?;
                    } else {
                        pose.position[axis] += step * i as f64;
                    }
                    branches::copy_at(&mut d, &source, pose, false, &self.providers)?;
                }
                self.commit(
                    d,
                    if axis == 3 {
                        "Repeated in a ring"
                    } else {
                        "Repeated in a row"
                    },
                )?;
                self.hierarchy.repeat.open = false;
            }
            _ => return Err("Unknown repeat action".into()),
        }
        Ok(())
    }
    pub(crate) fn repeat_panel(&self, c: &mut Canvas, r: Box2, mut y: f32) -> f32 {
        let a = &self.hierarchy.repeat;
        c.btn(
            r.part(0., y, r.w, 25.),
            "hierarchy:repeat",
            if a.open { "Cancel repeat" } else { "Repeat…" },
            a.open,
        );
        y += 29.;
        if !a.open {
            return y;
        }
        let pitch = (r.w + 4.) / 4.;
        for (i, key) in ["x", "y", "z", "ring"].iter().enumerate() {
            c.btn(
                r.part(i as f32 * pitch, y, pitch - 4., 26.),
                format!("hierarchy:repeat:{key}"),
                ["X", "Y", "Z", "Ring"][i],
                a.axis == i,
            );
        }
        y += 30.;
        for (title, minus, plus) in [
            (format!("{} total", a.total), "less", "more"),
            (
                format!("{:.1} m apart", a.tenths.abs() as f64 / 10.),
                "closer",
                "wider",
            ),
        ] {
            if a.axis == 3 && plus == "wider" {
                break;
            }
            c.btn(
                r.part(0., y, 29., 26.),
                format!("hierarchy:repeat:{minus}"),
                "−",
                false,
            );
            c.label(r.part(36., y, r.w - 70., 26.), &title, 12., WHITE);
            c.btn(
                r.part(r.w - 29., y, 29., 26.),
                format!("hierarchy:repeat:{plus}"),
                "+",
                false,
            );
            y += 30.;
        }
        if a.axis == 3 {
            c.label(r.part(0., y, r.w, 26.), "Around stage centre", 12., DIM);
        } else {
            c.btn(
                r.part(0., y, r.w, 26.),
                "hierarchy:repeat:reverse",
                if a.tenths < 0 {
                    "Negative direction"
                } else {
                    "Positive direction"
                },
                a.tenths < 0,
            );
        }
        y += 30.;
        c.label(
            r.part(0., y, r.w, 21.),
            "Copied lights stay unpatched",
            11.,
            DIM,
        );
        y += 23.;
        c.btn(
            r.part(0., y, r.w, 27.),
            "hierarchy:repeat:apply",
            &if a.total == 2 {
                "Add 1 copy".into()
            } else {
                format!("Add {} copies", a.total - 1)
            },
            true,
        );
        y + 31.
    }
}
