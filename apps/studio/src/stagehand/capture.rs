//! Cached measurements for a single selection on an unchanged revision.
use super::*;
pub(super) struct Capture {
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
        if let Some(v) = &mut self.stagehand.capture {
            v.index = i;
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
