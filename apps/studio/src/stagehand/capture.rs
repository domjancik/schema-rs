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
        let usage = "Enter seconds and sample count, for example /sample 4 17.";
        let mut fields = args.split_whitespace();
        let samples = if let Some(duration) = fields.next() {
            let duration = duration.parse().map_err(|_| usage)?;
            let count = fields.next().unwrap_or("9").parse().map_err(|_| usage)?;
            if fields.next().is_some() {
                return Err(usage.into());
            }
            sampling::sample_window(
                &doc.project,
                &doc.fixture,
                doc.layer,
                focus,
                duration,
                count,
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
