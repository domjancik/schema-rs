//! Transient workspace presentation. Both routes reuse Studio's single draft.
use super::*;
impl Studio {
    pub(crate) fn workspace_review(&self, c: &mut Canvas) {
        let Some(draft) = self.stagehand.draft.as_ref() else {
            return;
        };
        if draft.awaiting
            || self.stagehand.pending.is_some()
            || self.desk.open
            || self.node.previewing()
        {
            return;
        }
        let phone = crate::phone::compact(self.size);
        if phone && self.output_state().busy() {
            return;
        }
        let w = self.size.x.min(446.);
        let y = if phone { 2. } else { self.size.y - 84. };
        let strip = rect((self.size.x - w) * 0.5, y, w, 52.);
        c.outline(strip, 10., BASE, EDGE);
        let button = |x: f32, width: f32| strip.part(x, 4., width, 44.);
        let text = format!("{} edits", draft.impact.len());
        let compare = self.stagehand_preview_doc().is_some();
        let slot = (w - 8.) / 4.;
        c.action(
            button(4., slot - 2.),
            if phone {
                "phoneassistant"
            } else {
                "open:Stagehand"
            },
            "crew-cap",
            &text,
            MINT,
        );
        c.action(
            button(4. + slot, slot - 2.),
            if compare {
                "stagehand:original"
            } else {
                "stagehand:preview"
            },
            "eye",
            if compare { "Original" } else { "Preview" },
            WHITE,
        );
        c.action(
            button(4. + 2. * slot, slot - 2.),
            "stagehand:cancel",
            "x",
            "Discard",
            ROSE,
        );
        c.action(
            button(4. + 3. * slot, slot - 2.),
            "stagehand:apply",
            "check",
            "Apply",
            MINT,
        );
    }
}
