//! Stagehand is a Studio editing client. Proposals never alter the committed
//! document until Apply and never invoke transport or arbitrary UI actions.
use crate::*;
#[cfg(test)]
mod acceptance;
mod blocks;
pub(crate) use blocks::graph as draft_graph;
mod capture;
mod classic;
#[cfg(test)]
mod signal_gates;
#[cfg(test)]
mod spatial_gates;
pub(crate) use classic::import_classic;
mod compare;
mod composer;
mod context_chips;
mod control_preview;
mod controls;
#[cfg(test)]
mod coverage_tests;
pub(crate) mod crew;
mod cue;
mod deck;
mod edits;
mod history;
mod inline;
#[cfg(test)]
mod lifecycle_tests;
mod local;
mod managed;
mod panel;
mod proposal;
mod workspace;
pub(crate) use proposal::DraftChange;
mod surfaces;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use privacy::mask_text;
use schema_stagehand::{Turn, privacy};
mod provider;
mod recipes;
mod registry;
mod rendered;
mod repair;
mod sampling;
mod saved_stacks;
mod slash;
mod spatial;
mod studio_commands;
#[cfg(test)]
mod tests;
mod traces;
mod transcript;
use cue::Cue;
use edits::Scope;
const KEY: &str = schema_stagehand::MANIFEST.id;

/// Omit the entire conversation partition from an outgoing copy even when
/// the local reader cannot interpret its version. Never touch the source.
pub(crate) fn omit_conversation(copy: &mut Project) {
    copy.scene.extensions.remove(KEY);
    copy.scene.extension_versions.remove(KEY);
}

pub(crate) const RECORDS: &[crate::extensions::Record] = &[
    crate::extensions::Record {
        id: KEY,
        version: schema_stagehand::MANIFEST.schema,
        links: |data| {
            schema_stagehand::readable(data).then_some(crate::extensions::Links::Independent)
        },
    },
    crate::extensions::Record {
        id: "schema.effects",
        version: 1,
        links: |data| managed::readable(data).then_some(crate::extensions::Links::FixtureRows),
    },
];
const BUILDER_ID: &str = schema_builder::MANIFEST.id;
const BUILDER_REQUIRED: &str = "Enable Builder to edit geometry.";

#[derive(Deserialize)]
struct Plan {
    actions: Vec<Value>,
    reply: String,
}
struct Draft {
    doc: Doc,
    scope: Scope,
    once: BTreeSet<&'static str>,
    awaiting: bool,
    revision: u64,
    impact: Vec<history::Change>,
    tools: Vec<(&'static str, &'static str)>,
    effect: Option<history::Effect>,
    title: String,
    visible: bool,
    expanded: bool,
}
struct Pending {
    scope: Scope,
    revision: u64,
    prompt: String,
    rx: provider::Response,
}
pub(crate) struct Stagehand {
    suspended: bool,
    windows: Vec<Value>,
    window_target: Option<(String, usize, u64)>,
    comparison: Option<compare::Card>,
    capture: Option<capture::Capture>,
    recipes: BTreeMap<String, recipes::Recipe>,
    pins: Vec<schema_rs::parameters::ParameterRef>,
    parameters_open: bool,
    hints: context_chips::Hints,
    next_card: u64,
    cards: Vec<Value>,
    control_command: Option<Value>,
    pub prompt: String,
    pub composing: bool,
    sent_at: Option<f32>,
    pub editor: crate::text_edit::Editor,
    history_count: usize,
    expanded_edit: Option<usize>,
    reveal_list: Option<String>,
    lighting: bool,
    emitters: bool,
    lights: bool,
    scene: bool,
    selected_only: bool,
    ai: bool,
    truncated: bool,
    transcript: Vec<Turn>,
    draft: Option<Draft>,
    pending: Option<Pending>,
    validation: Option<Value>,
    repair_hints: Vec<&'static str>,
    error: String,
}
impl Default for Stagehand {
    fn default() -> Self {
        Self {
            suspended: false,
            windows: Vec::new(),
            window_target: None,
            comparison: None,
            capture: None,
            recipes: BTreeMap::new(),
            pins: vec![],
            parameters_open: false,
            hints: Default::default(),
            next_card: 1,
            cards: Vec::new(),
            control_command: None,
            prompt: String::new(),
            composing: false,
            sent_at: None,
            editor: Default::default(),
            history_count: 4,
            expanded_edit: None,
            reveal_list: None,
            lighting: true,
            emitters: true,
            lights: false,
            scene: false,
            selected_only: false,
            ai: false,
            truncated: false,
            transcript: vec![],
            draft: None,
            pending: None,
            validation: None,
            repair_hints: Vec::new(),
            error: String::new(),
        }
    }
}
impl Studio {
    // The local evaluator also feeds remote viewers and output. Keep both
    // unavailable until the whole proposal is committed or discarded.
    pub(crate) fn stagehand_busy(&self) -> bool {
        self.stagehand.pending.is_some() || self.stagehand.draft.is_some()
    }
    fn stagehand_validate_context(&mut self) -> Result<(), String> {
        let current = self
            .stagehand
            .pending
            .as_ref()
            .map(|p| (p.revision, &p.scope))
            .or_else(|| {
                self.stagehand
                    .draft
                    .as_ref()
                    .map(|d| (d.revision, &d.scope))
            });
        let Some((revision, scope)) = current else {
            return Ok(());
        };
        let base = self
            .stagehand
            .draft
            .as_ref()
            .map(|d| &d.doc)
            .unwrap_or(&self.doc);
        let moved = self.stagehand.pending.is_some()
            && self
                .stagehand
                .window_target
                .as_ref()
                .is_some_and(|(fixture, layer, node)| {
                    fixture != &base.fixture || *layer != base.layer || *node != base.selection
                });
        let reason = if revision != self.serial {
            "The project changed. Draft discarded."
        } else if moved || scope != &Scope::from_studio(self) {
            "The selection or permissions changed. Draft discarded."
        } else {
            return Ok(());
        };
        self.stagehand_cancel();
        Err(reason.into())
    }
    pub(crate) fn stagehand_extensions_changed(&mut self) {
        if !self.extension_enabled(KEY) {
            // Republish the original if playback was showing a transient preview.
            self.stagehand_cancel();
            self.stagehand = Stagehand {
                suspended: true,
                ..Default::default()
            };
        } else if self.stagehand.suspended {
            self.stagehand_restore();
        } else {
            if self.stagehand.pending.is_some() || self.stagehand.draft.is_some() {
                self.stagehand_cancel();
                self.stagehand.error =
                    "Available tools changed. Review permissions and try again.".into();
            }
            // A grant for groups must not silently expand to kit geometry.
            self.stagehand.scene = false;
        }
    }
    pub(crate) fn stagehand_restore(&mut self) {
        self.stagehand = Stagehand::default();
        self.stagehand_restore_history();
    }
    pub(crate) fn stagehand_fork(&mut self) {
        // Save As retains the authored revision, so the revision check alone
        // cannot invalidate a preview, pending reply or one-time approval.
        self.stagehand_cancel();
        self.stagehand_restore();
    }
    // Export only the three text fields shown in the conversation. Never
    // serialize the applied action receipt or any project data for a review.
    pub(crate) fn review_turns(&self) -> Vec<[&str; 3]> {
        self.stagehand
            .transcript
            .iter()
            .filter(|t| t.publishable())
            .map(|t| [t.prompt.as_str(), t.reply.as_str(), t.status.as_str()])
            .collect()
    }
    // A reply can arrive after the last Apply. Capture it on explicit chat
    // exports without turning a conversation into a lighting history entry.
    pub(crate) fn include_session_chat(&self, project: &mut Project) -> Result<(), String> {
        self.copy_session_chat(project)?;
        // An imported chat may still be present when its panel is disabled.
        // Preserve opaque versions without interpreting or rewriting them.
        if let Ok(Some(record)) = project.scene.extension(KEY, 1)
            && record["version"] == 1
            && record.as_object().is_some_and(|o| o.len() == 2)
            && Vec::<Turn>::deserialize(&record["messages"]).is_ok()
        {
            privacy::mask(&mut project.scene.extension_mut(KEY, 1)?["messages"]);
        }
        Ok(())
    }
    fn copy_session_chat(&self, project: &mut Project) -> Result<(), String> {
        if !self.extension_enabled(KEY) || self.stagehand.transcript.is_empty() {
            return Ok(());
        }
        if let Some(record) = project.scene.extension(KEY, 1)?
            && (record["version"] != 1
                || record.as_object().is_none_or(|o| o.len() != 2)
                || Vec::<Turn>::deserialize(&record["messages"]).is_err())
        {
            return Err("Cannot replace a newer chat format.".into());
        }
        let messages: Vec<_> = self
            .stagehand
            .transcript
            .iter()
            .filter(|m| m.publishable())
            .collect();
        if messages.is_empty() {
            return Ok(());
        }
        *project.scene.extension_mut(KEY, 1)? = json!({"version":1,"messages":messages});
        Ok(())
    }
    pub(crate) fn full_export_label(&self) -> &'static str {
        if self.doc.project.scene.extensions.contains_key(KEY) {
            "Save + export bundle with chat"
        } else {
            "Save + export bundle"
        }
    }
    pub(crate) fn stagehand_restore_history(&mut self) {
        if !self.extension_enabled(KEY) {
            self.stagehand = Stagehand {
                suspended: true,
                ..Default::default()
            };
            return;
        }
        self.stagehand.draft = None;
        self.stagehand.pending = None;
        self.stagehand.comparison = None;
        self.stagehand.capture = None;
        self.stagehand.truncated = false;
        self.stagehand.transcript.clear();
        self.stagehand.expanded_edit = None;
        if let Ok(Some(state)) = self.doc.project.scene.extension(KEY, 1)
            && state["version"] == 1
            && let Ok(messages) = serde_json::from_value::<Vec<Turn>>(state["messages"].clone())
        {
            // Restored text never belongs to a future proposal.
            self.stagehand.transcript = messages.into_iter().filter(Turn::publishable).collect();
        }
    }
    pub(crate) fn stagehand_preview_doc(&self) -> Option<&Doc> {
        self.stagehand
            .draft
            .as_ref()
            .filter(|draft| !draft.awaiting && draft.visible && draft.revision == self.serial)
            .map(|x| &x.doc)
    }
    fn stagehand_check(&self) -> Result<(), String> {
        if !self.extension_enabled(KEY) {
            return Err("Enable Stagehand to edit.".into());
        }
        if self.preview
            || self.live_armed()
            || self.output_state().busy()
            || self.doc.project.output.enabled
            || self.node.connected_or_connecting()
            || self.rig.remote_preview
        {
            return Err("Return to local capture, stop output and finish any active gesture before editing.".into());
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self.sharing.busy() {
            return Err("Stop remote sharing before previewing Stagehand changes.".into());
        }
        if self.desk.open && self.desk.locked {
            return Err("Unlock Perform to edit.".into());
        }
        Ok(())
    }
    fn stagehand_render(&mut self, visible: bool) {
        if let Some(draft) = self.stagehand.draft.as_mut() {
            if visible && draft.awaiting {
                return;
            }
            self.serial += 1;
            self.spp = 0;
            let serial = self.serial;
            draft.visible = visible;
            draft.revision = serial;
            let doc = if visible { &draft.doc } else { &self.doc };
            self.link.send(Job {
                intent: None,
                ack: self.synced,
                scrub: None,
                extras: doc.extras.clone(),
                ops: vec![],
                performance: vec![],
                debug: self.debug,
                project: Some(doc.playback_project()),
                watch: doc.watch(),
                views: self.view_sources(),
                paused: self.paused,
                black: self.black,
                serial,
            });
        }
    }
    fn stagehand_cancel(&mut self) {
        self.stagehand.pending = None;
        self.stagehand.close_cards();
        if self.stagehand_preview_doc().is_some() {
            self.stagehand_render(false)
        }
        self.stagehand.draft = None;
        for t in self
            .stagehand
            .transcript
            .iter_mut()
            .rev()
            .filter(|t| t.pending())
        {
            t.status = "Discarded".into()
        }
    }
    fn stagehand_finish(&mut self, prompt: String, scope: Scope, plan: Plan) -> Result<(), String> {
        self.finish_checked(prompt, scope, plan, &mut None)
    }
    fn finish_checked(
        &mut self,
        prompt: String,
        scope: Scope,
        plan: Plan,
        issue: &mut Option<edits::ValidationIssue>,
    ) -> Result<(), String> {
        self.stagehand_check()?;
        if scope != Scope::from_studio(self) {
            return Err("Selection or permissions changed. Review the scope and try again.".into());
        }
        let mut editing = !plan.actions.is_empty();
        if editing {
            if plan.actions.iter().any(|a| a["op"] == "studio") {
                self.check_show_access()?;
            }
            self.stagehand.comparison = None;
            self.stagehand.capture = None;
            let base = self
                .stagehand
                .draft
                .as_ref()
                .map(|d| &d.doc)
                .unwrap_or(&self.doc);
            // Re-approve the entire replacement draft, including dependencies
            // of earlier steps which may not be apparent in the final diff.
            let inherited = self
                .stagehand
                .draft
                .as_ref()
                .map(|d| d.once.clone())
                .unwrap_or_default();
            let review = Scope {
                review: Some(inherited.into()),
                ..scope.clone()
            };
            let (mut doc, delta) =
                edits::candidate_checked(base, &plan.actions, &review, &self.providers).map_err(
                    |detail| {
                        let message = detail.message.clone();
                        *issue = Some(detail);
                        message
                    },
                )?;
            self.guard_extension_links(&mut doc)?;
            let cards = studio_commands::cards(&plan.actions, &doc);
            if delta.is_empty() && studio_commands::can_present(&plan.actions) {
                if let Some(missing) = review
                    .review
                    .as_ref()
                    .and_then(|r| r.borrow().iter().next().copied())
                {
                    return Err(format!("Enable {missing} to show this control."));
                }
                // A read-only request should not force a fake Apply or create
                // an undo step. Only the validated navigation state is copied.
                let target = self
                    .stagehand
                    .draft
                    .as_mut()
                    .map_or(&mut self.doc, |d| &mut d.doc);
                target.fixture = doc.fixture;
                target.layer = doc.layer;
                target.selection = doc.selection;
                target.route = doc.route;
                editing = false;
            } else {
                let impact = control_preview::impact(&self.doc, &doc, &review)?;
                if impact.is_empty() {
                    return Err(
                    "This refinement cancels out the draft. Choose Cancel to keep the original."
                        .into(),
                );
                }
                let title = short(&prompt, 70);
                let effect = history::changed(base, &doc);
                let once = review.review.unwrap().into_inner();
                let awaiting = !once.is_empty();
                if awaiting && self.stagehand_preview_doc().is_some() {
                    self.stagehand_render(false);
                }
                self.stagehand.draft = Some(Draft {
                    doc,
                    scope,
                    once,
                    awaiting,
                    revision: self.serial,
                    impact,
                    tools: panel::step_tools(&plan.actions),
                    effect,
                    title,
                    visible: false,
                    expanded: false,
                });
                if !awaiting {
                    self.stagehand_render(true)
                }
            }
            self.stagehand.present_cards(cards);
        }
        self.stagehand.expanded_edit = None;
        self.stagehand.transcript.push(Turn {
            applied: None,
            prompt,
            reply: short(&plan.reply, 1200),
            status: if editing {
                "Draft"
            } else if self.stagehand.draft.is_some() {
                "Draft answer"
            } else {
                "Answer"
            }
            .into(),
        });
        self.stagehand.set_prompt(String::new());
        self.stagehand.composing = false;
        self.stagehand_reveal();
        if self.stagehand.transcript.len() > 100 {
            self.stagehand.truncated = true;
            // An extended discussion must not evict the only message that
            // can receive the current draft's transaction receipt.
            let owner = self
                .stagehand
                .transcript
                .iter()
                .rposition(|t| t.status == "Draft");
            self.stagehand
                .transcript
                .remove(usize::from(owner == Some(0)));
        }
        Ok(())
    }
    pub(crate) fn stagehand_submit(&mut self, text: &str) -> Result<(), String> {
        if !self.extension_enabled(KEY) {
            return Err("Enable Stagehand to edit.".into());
        }
        let prompt = text.trim().to_owned();
        if self.stagehand.prompt != prompt {
            self.stagehand.set_prompt(prompt.clone());
        }
        self.stagehand_reveal();
        self.stagehand.error.clear();
        let result = if matches!(
            prompt.trim_end_matches('.').to_ascii_lowercase().as_str(),
            "create a control surface"
                | "generate a control surface"
                | "make a control surface"
                | "create a surface from this stack"
                | "create a control surface for this stack"
        ) {
            self.control_request(None)
                .map(|_| self.stagehand.set_prompt(String::new()))
        } else if let Some(command) = prompt.strip_prefix('/') {
            self.slash(command)
        } else {
            self.stagehand_request(prompt, false)
        };
        if let Err(e) = &result {
            self.stagehand.error = e.clone()
        } else {
            self.stagehand.sent_at = Some(self.time);
        }
        result
    }
    fn stagehand_request(&mut self, prompt: String, local_only: bool) -> Result<(), String> {
        self.stagehand_check()?;
        self.stagehand_validate_context()?;
        if self.stagehand.draft.as_ref().is_some_and(|d| d.awaiting) {
            return Err(
                "Allow this proposal once or cancel before sending another request.".into(),
            );
        }
        if self.stagehand.pending.is_some() {
            return Err("Wait for the current draft or cancel it.".into());
        }
        if prompt.is_empty() || prompt.chars().count() > 2000 {
            return Err("Enter a request up to 2,000 characters.".into());
        }
        let scope = Scope::from_studio(self);
        let base = self
            .stagehand
            .draft
            .as_ref()
            .map(|d| &d.doc)
            .unwrap_or(&self.doc);
        if self.stagehand.ai && !local_only {
            self.stagehand.hints.sent = self.focus_hints(base, &scope);
            self.stagehand.repair_hints.clear();
            self.stagehand.validation = None;
            self.stagehand.windows.clear();
            self.stagehand.window_target = Some((base.fixture.clone(), base.layer, base.selection));
            let rx = provider::start(
                self,
                base,
                &prompt,
                &scope,
                &self.stagehand.transcript,
                self.stagehand.draft.is_some(),
            )?;
            self.stagehand.pending = Some(Pending {
                prompt,
                scope,
                revision: self.serial,
                rx,
            });
            self.stagehand.composing = false;
            Ok(())
        } else {
            let recent = match &self.stagehand.draft {
                Some(d) => d.effect.as_ref(),
                None => self
                    .stagehand
                    .transcript
                    .iter()
                    .rev()
                    .find(|t| t.status == "Applied")
                    .and_then(|t| t.applied.as_ref()?.effect.as_ref()),
            };
            let plan = local::plan(&prompt, base, &scope, recent)?;
            self.stagehand_finish(prompt, scope, plan)
        }
    }
    pub(crate) fn stagehand_poll(&mut self) {
        if !self.extension_enabled(KEY) {
            return;
        }
        if let Err(reason) = self.stagehand_validate_context() {
            self.stagehand.error = reason;
            return;
        }
        let Some(p) = self.stagehand.pending.as_ref() else {
            return;
        };
        let result = match p.rx.try_recv() {
            Ok(response) => response,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(_) => Err("The Stagehand request stopped.".into()),
        };
        let Some(p) = self.stagehand.pending.take() else {
            return;
        };
        let result = result.and_then(|plan| self.finish_or_repair(p, plan, provider::start));
        if let Err(e) = result {
            self.stagehand.error = e
        }
    }
    pub(crate) fn stagehand_action(&mut self, key: &str) -> Result<(), String> {
        if !self.extension_enabled(KEY) {
            return Err("Enable Stagehand to edit.".into());
        }
        self.stagehand.error.clear();
        let result = self.stagehand_do(key);
        if let Err(e) = &result {
            self.stagehand.error = e.clone()
        }
        result
    }
    fn stagehand_do(&mut self, key: &str) -> Result<(), String> {
        if let Some(arg) = key.strip_prefix("deck:") {
            return self.deck_action(arg);
        }
        if let Some(arg) = key.strip_prefix("context:") {
            return self.context_action(arg);
        }
        if let Some(value) = key.strip_prefix("shared-typed:") {
            return self.stagehand_typed_set(value);
        }
        if let Some(value) = key.strip_prefix("typed:") {
            return self.set_control(value, true);
        }
        if let Some(arg) = key.strip_prefix("pin:") {
            return self.pin_control(arg);
        }
        if let Some(arg) = key.strip_prefix("fill:") {
            return self.fill_control(arg);
        }
        if let Some(k) = key.strip_prefix("trace-target:") {
            return self.reveal_trace(k);
        }
        if let Some(option) = key.strip_prefix("render:") {
            return self.render_sample(option, None);
        }
        if let Some(mode) = key.strip_prefix("compare:") {
            return self.compare_action(mode);
        }
        if let Some(i) = key.strip_prefix("sample:") {
            return self.scrub_sample(i);
        }
        if key.starts_with("adjust:")
            || matches!(
                key,
                "apply" | "discard" | "generate-controls" | "cancel" | "send"
            )
        {
            self.stagehand.comparison = None;
            self.stagehand.capture = None;
        }
        if let Some(arg) = key.strip_prefix("adjust:") {
            return self.control_request(Some(arg));
        }
        if key == "generate-controls" {
            return self.control_request(None);
        }
        if key == "copy-transcript" {
            return self.copy_conversation();
        }
        if let Some(index) = key.strip_prefix("card:") {
            return self.select_control_card(index.parse().map_err(|_| "Invalid control.")?);
        }
        if let Some(data) = key.strip_prefix("expose-property:") {
            return self.expose_inline(data);
        }
        if key == "close-parameters" {
            self.stagehand.cards.retain(|c| c["pin"] == true);
            self.stagehand.control_command = None;
            self.stagehand.parameters_open = !self.stagehand.cards.is_empty();
            return Ok(());
        }
        if let Some(name) = key.strip_prefix("slash:") {
            self.stagehand_reveal();
            return self.slash(name);
        }
        if key == "controls" {
            self.stagehand_controls_menu();
            return Ok(());
        }
        if key == "latest" {
            self.stagehand_reveal();
            return Ok(());
        }
        if let Some(i) = key
            .strip_prefix("changes:")
            .and_then(|n| n.parse::<usize>().ok())
        {
            let st = &mut self.stagehand;
            if !st.transcript.get(i).is_some_and(|t| t.applied.is_some()) {
                return Err("Change list unavailable".into());
            }
            st.expanded_edit = (st.expanded_edit != Some(i)).then_some(i);
            st.reveal_list = st.expanded_edit.map(|_| format!("stagehand:{key}"));
            return Ok(());
        }
        if key == "earlier" {
            self.stagehand.history_count = (self.stagehand.history_count + 8).min(100);
            return Ok(());
        }
        if key == "cancel" {
            self.stagehand_cancel();
            return Ok(());
        }
        // Scope controls must always work, including during an in-flight request.
        // Drop the response channel immediately so restoring the same toggle
        // later cannot revive a plan produced under an old grant.
        if matches!(
            key,
            "lighting" | "emitters" | "lights" | "scene" | "all" | "selected"
        ) {
            let st = &mut self.stagehand;
            let (on, value, name) = match key {
                "lighting" => (!st.lighting, &mut st.lighting, "Lighting"),
                "emitters" => (!st.emitters, &mut st.emitters, "Emitters"),
                "lights" => (!st.lights, &mut st.lights, "Lights"),
                "scene" => (!st.scene, &mut st.scene, "Scene"),
                _ => (key == "selected", &mut st.selected_only, "Selection"),
            };
            if *value != on {
                *value = on;
                if self.stagehand_busy() {
                    self.stagehand_cancel();
                    self.stagehand.error = format!(
                        "{name} changed. Draft discarded. Send the request again to review it."
                    );
                }
            }
            return Ok(());
        }
        self.stagehand_validate_context()?;
        if self.stagehand.pending.is_some() {
            return Err("Wait for the current request or cancel it.".into());
        }
        if key == "prompt" {
            self.stagehand_focus();
            return Ok(());
        }
        if let Some(index) = key
            .strip_prefix("reuse:")
            .and_then(|n| n.parse::<usize>().ok())
        {
            let prompt = self
                .stagehand
                .transcript
                .get(index)
                .ok_or("Message unavailable")?
                .prompt
                .clone();
            self.stagehand.set_prompt(prompt);
            self.stagehand_focus();
            return Ok(());
        }
        if key == "send" {
            let text = self.stagehand.prompt.clone();
            return self.stagehand_submit(&text);
        }
        if let Some(index) = key
            .strip_prefix("example:")
            .and_then(|n| n.parse::<usize>().ok())
        {
            let text = self
                .stagehand_examples()
                .nth(index)
                .ok_or("Unknown example")?
                .1;
            self.stagehand.ai = false;
            return self.stagehand_submit(text);
        }
        if key == "undo" || key == "redo" {
            self.stagehand_check()?;
            if self.stagehand_busy() {
                self.stagehand_cancel();
            }
            self.history_step(key == "redo");
            return Ok(());
        }
        if matches!(key, "local" | "ai") {
            self.stagehand.ai = key == "ai";
            return Ok(());
        }
        if key == "details" {
            let draft = self.stagehand.draft.as_mut().ok_or("No active draft")?;
            draft.expanded = !draft.expanded;
            self.stagehand.reveal_list = draft.expanded.then(|| "stagehand:details".into());
            return Ok(());
        }
        if matches!(key, "once" | "preview" | "original" | "apply") {
            self.stagehand_check()?;
            let draft = self.stagehand.draft.as_ref().ok_or("No active draft")?;
            if draft.awaiting != (key == "once") {
                return Err("Review the requested access first.".into());
            }
            if matches!(key, "preview" | "original") {
                self.stagehand_render(key == "preview");
                return Ok(());
            }
            let effective = draft.scope.approved(&draft.once);
            if self.doc.source != draft.doc.source
                || self.doc.show != draft.doc.show
                || self.doc.project.dimming != draft.doc.project.dimming
            {
                self.check_show_access()?;
            }
            let impact = control_preview::impact(&self.doc, &draft.doc, &effective)?;
            if impact != draft.impact {
                return Err("The draft changed. Review it again.".into());
            }
            if key == "once" {
                self.stagehand.draft.as_mut().unwrap().awaiting = false;
                self.stagehand_render(true);
                self.stagehand_reveal();
                return Ok(());
            }
            let mut doc = draft.doc.clone();
            let transaction = crate::storage::new_id()?;
            let title = format!("Stagehand · {} · {}", draft.title, &transaction[..8]);
            let mut turns = self.stagehand.transcript.clone();
            let mut group = turns.iter_mut().rev().filter(|t| t.status == "Draft");
            let last = group.next().ok_or("Draft message unavailable")?;
            last.status = "Applied".into();
            last.applied = Some(history::Applied {
                transaction,
                changes: impact,
                effect: draft.effect.clone(),
            });
            for t in group {
                t.status = "Refined".into();
            }
            for t in &mut turns {
                if t.status == "Draft answer" {
                    t.status = "Answer".into();
                }
            }
            if doc
                .project
                .scene
                .extension(KEY, 1)?
                .is_some_and(|v| v["version"] != 1)
            {
                return Err(
                    "Newer Stagehand history detected. Open in a compatible Studio.".into(),
                );
            }
            let saved = turns.iter().filter(|t| t.publishable()).collect::<Vec<_>>();
            *doc.project.scene.extension_mut(KEY, 1)? = json!({"version":1,"messages":saved});
            self.commit(doc, &title)?;
            self.stagehand.transcript = turns;
            self.stagehand.draft = None;
            self.stagehand_reveal();
            self.folded.clear();
            return Ok(());
        }
        Err("Unknown Stagehand action.".into())
    }
}
