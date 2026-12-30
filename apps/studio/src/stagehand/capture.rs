//! Cached measurements for a single selection on an unchanged revision.
use super::*;
pub(super) struct Capture {
    pub(super) image: Option<rendered::Preview>,
    pub(super) view: compare::View,
    pub(super) width: usize,
    camera: Camera,
    pub(super) index: usize,
    pub(super) revision: u64,
    pub(super) fixture: String,
    pub(super) layer: usize,
    selection: u64,
    pub(super) draft: bool,
    pub(super) samples: Vec<sampling::Sample>,
    pub(super) traces: Option<Vec<traces::Series>>,
}
impl Capture {
    pub(super) fn current(&self, s: &Studio) -> bool {
        let draft = s.stagehand_preview_doc();
        let doc = draft.unwrap_or(&s.doc);
        self.revision == s.serial
            && self.draft == draft.is_some()
            && doc.fixture == self.fixture
            && doc.layer == self.layer
            && doc.selection == self.selection
    }
}
impl Studio {
    pub(super) fn capture_window(&mut self, args: &str, trace: bool) -> Result<(), String> {
        let doc = self.stagehand_preview_doc().unwrap_or(&self.doc);
        let focus = if trace {
            Some(doc.node().ok_or("Select a block to trace.")?.id)
        } else {
            None
        };
        let usage =
            "Enter duration, count and optional start in seconds, for example /trace 0.2 17 35.";
        let mut fields = args.split_whitespace();
        let samples = if let Some(duration) = fields.next() {
            let duration = duration.parse().map_err(|_| usage)?;
            let count = fields.next().unwrap_or("9").parse().map_err(|_| usage)?;
            let start = fields.next().unwrap_or("0").parse().map_err(|_| usage)?;
            if fields.next().is_some() {
                return Err(usage.into());
            }
            sampling::at(
                &doc.project,
                &doc.fixture,
                doc.layer,
                focus,
                duration,
                count,
                start,
            )?
        } else {
            sampling::sample(&doc.project, &doc.fixture, doc.layer, focus)?
        };
        let traces = trace.then(|| traces::series(&samples));
        self.stagehand.capture = Some(Capture {
            image: None,
            view: compare::View::Camera,
            width: 224,
            camera: self.camera,
            index: 0,
            revision: self.serial,
            fixture: doc.fixture.clone(),
            layer: doc.layer,
            selection: doc.selection,
            draft: self.stagehand_preview_doc().is_some(),
            samples,
            traces,
        });
        self.stagehand.comparison = None;
        self.stagehand.parameters_open = false;
        self.stagehand_reveal();
        Ok(())
    }
    pub(super) fn scrub_sample(&mut self, key: &str) -> Result<(), String> {
        if key == "close" {
            self.stagehand.capture = None;
            return Ok(());
        }
        let i: usize = key.parse().map_err(|_| "Invalid frame.")?;
        if !self
            .stagehand
            .capture
            .as_ref()
            .is_some_and(|v| v.current(self) && i < v.samples.len())
        {
            return Err("Frame unavailable. Run /sample or /trace again.".into());
        }
        if self
            .stagehand
            .capture
            .as_ref()
            .is_some_and(|v| v.image.is_some())
        {
            return self.render_sample("frame", Some(i));
        }
        if let Some(v) = &mut self.stagehand.capture {
            v.index = i;
        }
        Ok(())
    }
}

pub(super) fn allowed(doc: &Doc, scope: &Scope) -> bool {
    scope.lighting
        && (!scope.selected_only || scope.fixtures.contains(&doc.fixture))
        && doc.node().is_some()
}
pub(super) fn measure(doc: &Doc, scope: &Scope, op: &Value) -> Result<Value, String> {
    let bad = "Invalid animation window.";
    if !allowed(doc, scope)
        || op["op"] != "inspectAnimation"
        || op.as_object().is_none_or(|m| m.len() != 4)
    {
        return Err(bad.into());
    }
    let start = op["start"].as_f64().ok_or(bad)?;
    let duration = op["duration"].as_f64().ok_or(bad)?;
    let count = op["count"]
        .as_u64()
        .and_then(|n| usize::try_from(n).ok())
        .ok_or(bad)?;
    let samples = sampling::at(
        &doc.project,
        &doc.fixture,
        doc.layer,
        Some(doc.selection),
        duration,
        count,
        start,
    )?;
    let levels = |v: &sampling::Level| json!([v.value, v.rgb]);
    let rows = traces::series(&samples)
        .into_iter()
        .filter(|s| {
            s.label.starts_with("Driver ·")
                || s.label.starts_with("In ·")
                || s.label.starts_with("Out ·")
        })
        .map(|s| json!([s.label, s.values]))
        .collect::<Vec<_>>();
    Ok(
        json!({"window":op,"time":samples.iter().map(|v|v.seconds).collect::<Vec<_>>(),
       "layer":samples.iter().map(|v|levels(&v.layer)).collect::<Vec<_>>(),
       "combined":samples.iter().map(|v|levels(&v.output)).collect::<Vec<_>>(),
       "block":rows}),
    )
}

impl Studio {
    pub(super) fn render_sample(
        &mut self,
        option: &str,
        index: Option<usize>,
    ) -> Result<(), String> {
        if self.drag.is_some() || self.stagehand.pending.is_some() {
            return Err("Finish the active gesture or request first.".into());
        }
        if self.extension_enabled(BUILDER_ID) {
            self.refresh_geometry()?
        }
        let v = self
            .stagehand
            .capture
            .as_ref()
            .filter(|v| v.current(self))
            .ok_or("Run /sample or /trace again.")?;
        let mut view = v.view;
        let mut width = v.width;
        let i = index.unwrap_or(v.index);
        use compare::View::*;
        match option {
            "camera" => view = Camera,
            "top" => view = Top,
            "front" => view = Front,
            "side" => view = Side,
            "96" => width = 96,
            "224" => width = 224,
            "320" => width = 320,
            "off" | "frame" => {}
            _ => return Err("Unknown frame option.".into()),
        }
        let doc = self.stagehand_preview_doc().unwrap_or(&self.doc);
        let sample = v.samples.get(i).ok_or("Frame unavailable.")?;
        let image = if option == "off" {
            None
        } else {
            let frame = sample
                .frame
                .as_ref()
                .ok_or("Choose a fixture with up to 32 pixels.")?;
            let model = if self.extension_enabled(BUILDER_ID) {
                self.scenery.model.as_ref()
            } else {
                None
            };
            Some(rendered::render(
                &doc.project,
                frame,
                v.layer,
                v.camera,
                view,
                width,
                model,
            )?)
        };
        let v = self.stagehand.capture.as_mut().unwrap();
        v.image = image;
        v.index = i;
        v.view = view;
        v.width = width;
        Ok(())
    }
}

impl Studio {
    // A driver is linked only if the engine evaluated the matching property.
    pub(super) fn trace_targets(&self) -> Vec<(u64, String)> {
        let mut targets = vec![];
        if self.stagehand_busy() {
            return targets;
        }
        let Some(v) = self
            .stagehand
            .capture
            .as_ref()
            .filter(|v| v.current(self) && v.traces.is_some())
        else {
            return targets;
        };
        let Some(node) = self.doc.node() else {
            return targets;
        };
        targets.push((node.id, format!("Show {} in Stack", node.behavior)));
        for (key, n) in &node.drivers {
            if v.samples
                .iter()
                .filter_map(|s| s.block.as_ref())
                .any(|b| b.driven_properties.contains_key(key))
            {
                targets.push((n.id, format!("Show {key} driver")));
            }
        }
        targets
    }
    pub(super) fn reveal_trace(&mut self, key: &str) -> Result<(), String> {
        let (id, revision): (u64, u64) =
            serde_json::from_str(key).map_err(|_| "Invalid trace link.")?;
        if self.serial != revision
            || !self.trace_targets().iter().any(|(target, _)| *target == id)
            || !self.panel_available("Stack")
            || (self.desk.open && self.desk.locked)
        {
            return Err(
                "This trace changed or Stack is unavailable. Select the block and trace again."
                    .into(),
            );
        }
        self.activate_view(0);
        self.doc.navigate(id);
        self.sync_view();
        self.publish(false);
        self.desk.open = false;
        if phone::compact(self.size) || !self.reuse_widget("Stack", 0) {
            self.show("Stack");
        }
        Ok(())
    }
}

#[cfg(test)]
mod window_tests {
    use super::*;
    #[test]
    fn zoom_is_scoped_bounded_and_read_only() {
        let mut s = Studio::new();
        s.doc.switch(s.doc.fixture.clone(), 0);
        s.doc.selection = s.doc.stack().unwrap().root.id;
        let scope = Scope::from_studio(&s);
        let make = |start: f64, duration: f64| json!({"op":"inspectAnimation","start":start,"duration":duration,"count":9});
        let original = s.doc.project.clone();
        let overview = measure(&s.doc, &scope, &make(0., 60.)).unwrap();
        assert_eq!(overview["time"][8], 60.);
        let window = measure(&s.doc, &scope, &make(41.5, 0.04)).unwrap();
        assert!((window["time"][8].as_f64().unwrap() - 41.54).abs() < 1e-8);
        assert_eq!(window["time"].as_array().unwrap().len(), 9);
        assert!(measure(&s.doc, &scope, &make(-1., 1.)).is_err());
        assert!(measure(&s.doc, &scope, &make(119., 2.)).is_err());
        let mut denied = scope;
        denied.selected_only = true;
        denied.fixtures.clear();
        assert!(measure(&s.doc, &denied, &make(0., 1.)).is_err());
        s.stagehand_submit("/trace 0.04 9 41.5").unwrap();
        assert_eq!(s.stagehand.capture.as_ref().unwrap().samples.len(), 9);
        assert_eq!(s.doc.project, original);
    }
}
