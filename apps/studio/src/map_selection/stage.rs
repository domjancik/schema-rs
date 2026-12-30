//! Stage and Map share winding, brush and rectangle tests. The Stage freezes
//! its own projected lamp positions and additive selection at pointer down.
use super::*;

impl Selection {
    pub(crate) fn stage_preview(&self, view: Box2) -> Option<&BTreeSet<String>> {
        self.stroke
            .as_ref()
            .filter(|s| s.view.at() == view.at())
            .map(|s| &s.preview)
    }
    pub(crate) fn stage_sample(&mut self, q: P) {
        if let Some(stroke) = &mut self.stroke {
            stroke.sample(q, &self.base, false);
        }
    }
}
impl Studio {
    pub(crate) fn stage_area_tool(&mut self, name: &str) -> Result<(), String> {
        let tool = match name {
            "box" => Tool::Rectangle,
            "circle" => Tool::Circle,
            "lasso" => Tool::Lasso,
            _ => return Err("Choose Box, Circle or Lasso".into()),
        };
        if self.stage_layers.area == tool {
            self.stage_layers.area = Tool::Move;
        } else {
            self.hierarchy_guard()?;
            if !self.stage_layers.lamps() {
                self.layer_command("lamps");
            }
            self.scenery.hide_handles = false;
            self.stage_layers.area = tool;
            self.say("Drag to select lights · Shift adds · Esc cancels");
        }
        Ok(())
    }
    pub(crate) fn stage_area_overlay(&self, c: &mut Canvas, r: Box2) {
        if !self.desk.open && self.stage_layers.area != Tool::Move {
            c.hit(r, "stagesweep", "Select lights · Shift adds · Esc cancels");
            self.selection_ui.area.overlay(c, r);
        }
    }
    fn stage_picks(&self) -> BTreeSet<String> {
        if self.hierarchy.selected.is_some() {
            return BTreeSet::new();
        }
        self.doc
            .project
            .fixtures
            .iter()
            .filter(|f| {
                !f.pixel_positions.is_empty()
                    && (if self.group.is_empty() {
                        f.id == self.doc.fixture
                    } else {
                        self.group.contains(&f.id)
                    })
            })
            .map(|f| f.id.clone())
            .collect()
    }
    fn use_stage_picks(&mut self, picks: BTreeSet<String>, primary: Option<&str>) {
        let Some(first) = picks.first() else {
            self.say("No lights found · Selection unchanged");
            return;
        };
        let id = primary
            .filter(|id| picks.contains(*id))
            .or_else(|| {
                picks
                    .contains(&self.doc.fixture)
                    .then_some(self.doc.fixture.as_str())
            })
            .unwrap_or(first)
            .to_owned();
        self.activate_view(0);
        self.clear_scene_selection();
        self.group = picks;
        if id != self.doc.fixture {
            self.doc.switch(id, 0);
            self.folded.clear();
            self.layer_pages.clear();
            self.pan = P::ZERO;
        }
        self.publish(false);
        self.say(format!("{} selected", self.group.len()));
    }
    pub(crate) fn toggle_stage_light(&mut self, id: &str) {
        if self.hierarchy_guard().is_err() {
            return;
        }
        if !self
            .doc
            .project
            .fixtures
            .iter()
            .any(|f| f.id == id && !f.pixel_positions.is_empty())
        {
            self.action(&format!("fixturepick:{id}"));
            return;
        }
        let mut picks = self.stage_picks();
        if !picks.insert(id.to_owned()) && picks.len() > 1 {
            picks.remove(id);
        }
        self.use_stage_picks(picks, Some(id));
    }
    pub(crate) fn start_stage_sweep(&mut self, view: Box2, q: P) {
        if self.hierarchy_guard().is_err() {
            return;
        }
        let (_, m) = self.camera.frame(view.size());
        let markers = (0..self.visible_count())
            .filter_map(|i| {
                let f = &self.doc.project.fixtures[i];
                if f.pixel_positions.is_empty()
                    || !self.stage_layers.lamps()
                    || self.scenery.hide_handles
                {
                    return None;
                }
                let pos = project(m, self.position(i), view.size())? + view.at();
                view.inset(14.).has(pos).then(|| Marker {
                    pos,
                    id: f.id.clone(),
                    winding: 0,
                    on_path: false,
                })
            })
            .collect();
        let mut stroke = Stroke {
            tool: self.stage_layers.area,
            combine: if self.multi {
                Combine::Add
            } else {
                Combine::Replace
            },
            view,
            path: vec![q],
            markers,
            hits: BTreeSet::new(),
            preview: BTreeSet::new(),
            revision: self.serial,
        };
        self.selection_ui.area.base = self.stage_picks();
        stroke.sample(q, &self.selection_ui.area.base, true);
        self.selection_ui.area.stroke = Some(stroke);
    }
    pub(crate) fn finish_stage_sweep(&mut self, q: P, tap: bool) {
        self.stage_layers.area = Tool::Move;
        let Some(mut stroke) = self.selection_ui.area.stroke.take() else {
            return;
        };
        if self.serial != stroke.revision || self.hierarchy_guard().is_err() {
            return;
        }
        stroke.sample(q, &self.selection_ui.area.base, tap);
        self.use_stage_picks(stroke.preview, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn temple_shapes_follow_projected_lamps_and_never_edit_the_scene() {
        let mut s = Studio::new();
        s.load_temple(true).unwrap();
        s.frame(p(1750., 980.));
        let before = s.doc.project.clone();
        let history = s.undo.len();
        let view = s.canvas.hits.iter().find(|h| h.key == "orbit").unwrap().r;
        let lamps: Vec<_> = s
            .canvas
            .hits
            .iter()
            .filter_map(|h| {
                let id = h.key.strip_prefix("builder:drag:light:")?;
                before
                    .fixtures
                    .iter()
                    .any(|f| f.id == id && !f.pixel_positions.is_empty())
                    .then(|| (id.to_owned(), h.r.center()))
            })
            .collect();
        assert!(lamps.len() >= 2);
        let a = &lamps[0];
        let b = lamps
            .iter()
            .max_by_key(|(_, q)| q.distance(a.1) as i32)
            .unwrap();
        s.group.clear();
        s.doc.switch(a.0.clone(), 0);
        s.toggle_stage_light(&b.0);
        assert!(s.group.contains(&a.0) && s.group.contains(&b.0));
        s.toggle_stage_light(&b.0);
        assert_eq!(s.doc.fixture, a.0);
        assert_eq!(s.group.len(), 1);
        let first = s.group.clone();
        s.stage_area_tool("box").unwrap();
        s.start_stage_sweep(view, view.end());
        s.selection_ui.area.stage_sample(view.at());
        assert_eq!(
            s.selection_ui.area.stage_preview(view).unwrap().len(),
            lamps.len()
        );
        s.abort_drag();
        assert_eq!(s.group, first);
        s.start_stage_sweep(view, view.end());
        s.finish_stage_sweep(view, view.at(), false);
        assert_eq!(s.group.len(), lamps.len());
        s.stage_area_tool("circle").unwrap();
        s.start_stage_sweep(view, a.1);
        s.finish_stage_sweep(a.1 + p(6., 0.), false);
        assert!(s.group.contains(&a.0) && !s.group.contains(&b.0));
        s.multi = true;
        s.stage_area_tool("lasso").unwrap();
        s.start_stage_sweep(view, b.1 - P::splat(7.));
        s.selection_ui.area.stage_sample(b.1 + p(7., -7.));
        s.selection_ui.area.stage_sample(b.1 + p(7., 7.));
        s.finish_stage_sweep(b.1 + p(-7., 7.), false);
        assert!(s.group.contains(&a.0) && s.group.contains(&b.0));
        assert!(s.stage_layers.area == Tool::Move);
        assert_eq!(s.doc.project, before);
        assert_eq!(s.undo.len(), history);
    }
}
