//! Synchronous, I/O-free session host. Transports, scheduling, storage and sinks live outside it.
#[path = "runtime_authoring.rs"]
mod authoring;
use crate::{
    engine::{Command, Engine},
    model::{Project, Result, Snapshot},
};
use std::sync::Arc;
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Published {
    #[serde(skip)]
    pub(crate) host: Arc<crate::inputs::Inputs>,
    #[serde(skip)]
    pub plugins: Arc<crate::plugins::Registry>,
    #[serde(skip)]
    pub resources: Arc<std::collections::BTreeMap<String, Vec<u8>>>,
    #[serde(default)]
    pub dimming_clock: crate::dimming_clock::Status,
    pub project: Project,
    pub snapshot: Snapshot,
}
impl Published {
    pub fn usage(&self) -> crate::usage::Report {
        self.project.usage().with_inputs(&self.host)
    }

    pub fn compact(mut self) -> Self {
        for fixture in &mut self.snapshot.fixtures {
            fixture.nodes.clear();
        }
        self.snapshot.director_nodes.clear();
        self
    }

    pub fn capture(engine: &Engine) -> Self {
        Self {
            host: engine.host(),
            plugins: engine.plugins(),
            resources: engine.resources(),
            dimming_clock: engine.dimming_status(),
            project: engine.project().clone(),
            snapshot: engine.current_snapshot(),
        }
    }
}
pub struct EngineSession {
    pub(crate) engine: Engine,
    pub(crate) banks: crate::performance::banks::Banks,
    action_diagnostics: Vec<String>,
    logs: std::sync::Mutex<crate::logs::Journal>,
}
impl EngineSession {
    pub fn usage(&self) -> crate::usage::Report {
        self.engine
            .project()
            .usage()
            .with_inputs(&self.engine.host())
    }

    pub fn new(project: Project) -> Result<Self> {
        Ok(Self::from_engine(Engine::new(project)?))
    }
    pub fn from_engine(engine: Engine) -> Self {
        Self {
            engine,
            banks: Default::default(),
            action_diagnostics: Vec::new(),
            logs: std::sync::Mutex::new(crate::logs::Journal::new()),
        }
    }
    pub fn new_with_plugins(
        project: Project,
        plugins: Arc<crate::plugins::Registry>,
    ) -> Result<Self> {
        crate::scenic::with_plugins(plugins, || Self::new(project))
    }
    pub fn set_pixel_runtime(
        &mut self,
        runner: Option<std::sync::Arc<dyn crate::pixel_extension::Runtime>>,
    ) {
        self.engine.set_pixel_runtime(runner);
    }
    /// Attach a host-supplied component manifest without replacing projects or history.
    pub fn install_host_plugin(&mut self, id: &str, manifest: &str) -> Result<()> {
        let installed = self.engine.plugins();
        if installed.state.packages.contains_key(id) {
            return Ok(());
        }
        let next = installed.load_json(id, manifest)?;
        if !next.state.packages.contains_key(id) {
            return Err("Host plugin manifest identity differs".into());
        }
        let update =
            Engine::prepare_plugin_update(self.engine.checkpoint(), std::sync::Arc::new(next))?;
        self.engine.install_plugin_update(update)?;
        Ok(())
    }

    pub fn publication(&self) -> Published {
        let mut frame = Published::capture(&self.engine);
        frame
            .snapshot
            .diagnostics
            .extend(self.action_diagnostics.iter().cloned());
        self.logs
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .observe(&frame.snapshot);
        frame
    }
    pub fn logs(&self, query: crate::logs::Query) -> crate::logs::Page {
        self.logs
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .read(query)
    }
    pub fn set_dimming_clock(
        &mut self,
        control: crate::dimming_clock::Control,
    ) -> Result<crate::dimming_clock::Status> {
        self.engine.set_dimming_clock(control)
    }
    pub fn inspection(
        &mut self,
        targets: Vec<crate::model::DebugFocus>,
    ) -> Result<crate::inspection::Frame> {
        self.engine.request_inspection(targets)
    }
    pub fn command(&mut self, command: Command, expected: Option<u64>) -> Result<u64> {
        fn needs_revision(command: &Command) -> bool {
            match command {
                Command::Parameter { .. } | Command::SetScene { .. } => true,
                Command::Batch { commands } => commands.iter().any(needs_revision),
                _ => false,
            }
        }
        if expected.is_none() && needs_revision(&command) {
            return Err("Parameter commands require an expected revision".into());
        }
        if expected.is_some_and(|revision| revision != self.engine.revision()) {
            return Err("Revision conflict: refresh state before editing".into());
        }
        self.service_banks()?;
        fn recalls(c: &Command) -> bool {
            match c {
                Command::Batch { commands } => commands.iter().any(recalls),
                Command::FadeContent { .. }
                | Command::RestoreCheckpoint { .. }
                | Command::HistoryJump { .. }
                | Command::Undo
                | Command::Redo
                | Command::ReplaceProject { .. }
                | Command::ImportProject { .. }
                | Command::SetAuthoring { .. } => true,
                _ => false,
            }
        }
        let recall = self.banks.active() && recalls(&command);
        self.engine.apply(command)?;
        if recall {
            self.recall_banks()?;
        }
        Ok(self.engine.revision())
    }
    pub fn advance(&mut self, dt: f64) -> Result<Published> {
        if !dt.is_finite() || dt < 0. {
            return Err("Frame delta must be finite and nonnegative".into());
        }
        self.service_banks()?;
        let cue = |s: &Self| {
            if s.banks.active() && s.show_project().is_some() {
                s.engine.performance_status()["show"]["current"].as_u64()
            } else {
                None
            }
        };
        let before = cue(self);
        self.engine.tick(dt);
        if before != cue(self) {
            self.recall_banks()?;
        }
        let resolved = crate::native::actions::resolve(&self.publication());
        let mut errors = resolved.errors;
        for event in resolved.events {
            if let Err(error) = self.engine.apply(Command::Input { event }) {
                errors.push(error);
            }
        }
        for command in resolved.commands {
            if let Err(error) = self.engine.apply(command) {
                errors.push(error);
            }
        }
        for command in resolved.internal {
            let result = Engine::prepare_internal(self.engine.project().clone(), command)
                .and_then(|prepared| self.engine.install(prepared));
            if let Err(error) = result {
                errors.push(error);
            }
        }
        self.action_diagnostics = errors;
        Ok(self.publication())
    }
    pub fn encode_session(&self) -> Result<Vec<u8>> {
        let bytes = serde_json::to_vec(&self.engine.checkpoint()).map_err(|e| e.to_string())?;
        if bytes.len() > crate::migrations::MAX_BYTES {
            return Err("Session exceeds the 64 MiB restore limit".into());
        }
        Ok(bytes)
    }
    pub fn decode_session(bytes: &[u8]) -> Result<Self> {
        Self::decode_session_with_report(bytes).map(|(session, _)| session)
    }
    pub fn decode_session_with_report(bytes: &[u8]) -> Result<(Self, crate::migrations::Report)> {
        let (mut session, report) = crate::session::decode_with_report(bytes)?;
        session.disarm_output();
        Ok((
            Self {
                engine: Engine::from_session(session)?,
                banks: Default::default(),
                action_diagnostics: Vec::new(),
                logs: std::sync::Mutex::new(crate::logs::Journal::new()),
            },
            report,
        ))
    }
    pub fn storage_snapshot(
        &self,
        kind: crate::migrations::Kind,
        title: Option<String>,
        fixtures: Vec<String>,
        layer: Option<usize>,
    ) -> Result<String> {
        let mut project = self.engine.project().clone();
        if let Some(title) = title {
            project.name = title;
        }
        project.output.enabled = false;
        crate::scenic::with_plugins(self.engine.plugins(), || {
            project.validate()?;
            match kind {
                crate::migrations::Kind::Project => serde_json::to_string(&project),
                crate::migrations::Kind::Layout => {
                    serde_json::to_string(&crate::storage_formats::Layout {
                        scene: project.scene,
                        authoring: project.authoring,
                        version: crate::migrations::LAYOUT_VERSION,
                        name: project.name,
                        fixtures: project.fixtures,
                        dmx_models: project.dmx_models,
                        map_images: project.map_images,
                        dimming: project.dimming,
                    })
                }
                crate::migrations::Kind::Content => {
                    let director = "__director".to_owned();
                    let entries = project
                        .content
                        .iter()
                        .chain(std::iter::once((&director, &project.director)))
                        .filter(|(id, _)| fixtures.is_empty() || fixtures.contains(id))
                        .flat_map(|(id, layers)| {
                            layers
                                .iter()
                                .enumerate()
                                .filter(|(i, _)| layer.is_none_or(|selected| selected == *i))
                                .map(|(layer, stack)| crate::model::ContentEntry {
                                    fixture: id.clone(),
                                    layer,
                                    stack: stack.clone(),
                                })
                        })
                        .collect();
                    serde_json::to_string(&crate::storage_formats::Content {
                        version: crate::migrations::CONTENT_VERSION,
                        entries,
                    })
                }
                _ => return Err("Expected project, layout or content snapshot".into()),
            }
            .map_err(|e| e.to_string())
        })
    }
    pub fn content_resource(&mut self, name: String, text: &str) -> Result<()> {
        let document: crate::storage_formats::Content =
            serde_json::from_value(crate::migrations::parse(text.as_bytes())?)
                .map_err(|e| e.to_string())?;
        self.command(
            Command::Input {
                event: crate::inputs::Event::Content {
                    name,
                    entries: document.entries,
                },
            },
            None,
        )?;
        Ok(())
    }
    pub fn load_content_text(
        &mut self,
        text: &str,
        group: Option<String>,
        expected: Option<u64>,
    ) -> Result<u64> {
        let document: crate::storage_formats::Content =
            serde_json::from_value(crate::migrations::parse(text.as_bytes())?)
                .map_err(|e| e.to_string())?;
        let entries = document
            .entries
            .into_iter()
            .filter(|entry| {
                group.as_ref().is_none_or(|group| {
                    group.is_empty()
                        || self.engine.project().fixtures.iter().any(|fixture| {
                            fixture.id == entry.fixture && fixture.groups.contains(group)
                        })
                })
            })
            .collect();
        self.command(Command::ApplyContent { entries }, expected)
    }
    pub fn compose_project(
        &mut self,
        layout: Option<String>,
        content: Option<String>,
        expected: Option<u64>,
    ) -> Result<u64> {
        let mut project = self.engine.project().clone();
        if let Some(text) = layout {
            let layout: crate::storage_formats::Layout =
                serde_json::from_value(crate::migrations::parse(text.as_bytes())?)
                    .map_err(|e| e.to_string())?;
            project.name = layout.name;
            project.authoring = layout.authoring;
            project.scene = layout.scene;
            project.fixtures = layout.fixtures;
            project.dmx_models = layout.dmx_models;
            project.map_images = layout.map_images;
            project.dimming = layout.dimming;
            project
                .content
                .retain(|id, _| project.fixtures.iter().any(|f| &f.id == id));
            for f in &project.fixtures {
                project
                    .content
                    .entry(f.id.clone())
                    .or_insert_with(|| vec![None, None, None]);
            }
        }
        if let Some(text) = content {
            let document: crate::storage_formats::Content =
                serde_json::from_value(crate::migrations::parse(text.as_bytes())?)
                    .map_err(|e| e.to_string())?;
            for entry in document.entries {
                if entry.layer >= crate::model::MAX_LAYERS {
                    return Err("Invalid saved layer".into());
                }
                let layers = if entry.fixture == "__director" {
                    &mut project.director
                } else {
                    project
                        .content
                        .get_mut(&entry.fixture)
                        .ok_or("Saved content references an unknown fixture")?
                };
                layers.resize(layers.len().max(entry.layer + 1), None);
                layers[entry.layer] = entry.stack;
            }
        }
        project.output.enabled = false;
        self.command(
            Command::ReplaceProject {
                project: Box::new(project),
            },
            expected,
        )
    }
    pub fn migrate_document(
        &self,
        kind: crate::migrations::Kind,
        document: serde_json::Value,
    ) -> Result<crate::migrations::Migrated> {
        crate::scenic::with_plugins(self.engine.plugins(), || {
            crate::migrations::validated(kind, document)
        })
    }
    pub fn history(&self) -> serde_json::Value {
        crate::history::view(&self.engine.checkpoint())
    }
    pub fn control_history(&mut self, control: crate::history::Control) -> Result<u64> {
        self.engine.control_history(control)
    }
    pub fn performance(
        &mut self,
        control: Option<crate::performance::Control>,
    ) -> Result<serde_json::Value> {
        use crate::performance::Control;
        self.service_banks()?;
        match control {
            None => Ok(self.engine.performance_status()),
            Some(control) => {
                let recall = matches!(
                    control,
                    Control::Go { .. }
                        | Control::Back { .. }
                        | Control::Jump { .. }
                        | Control::ReleaseShow { .. }
                );
                let result = self.engine.control_performance(control)?;
                if recall {
                    self.recall_banks()?;
                }
                Ok(result)
            }
        }
    }
    pub fn bundle(&self) -> crate::bundle::Bundle {
        crate::bundle::Bundle::from_session(&self.engine.checkpoint())
    }
    pub fn import_bundle(
        &mut self,
        bundle: crate::bundle::Bundle,
        expected: Option<u64>,
    ) -> Result<u64> {
        if expected.is_some_and(|r| r != self.engine.revision()) {
            return Err("Revision conflict: refresh state before editing".into());
        }
        let prepared = Engine::prepare_bundle(self.engine.checkpoint(), bundle)?;
        self.engine.install_bundle(prepared)
    }
    pub fn import_library(
        &mut self,
        item: crate::library::Item,
        expected: Option<u64>,
    ) -> Result<u64> {
        if expected.is_some_and(|r| r != self.engine.revision()) {
            return Err("Revision conflict: refresh state before editing".into());
        }
        let prepared = Engine::prepare_library(self.engine.checkpoint(), item)?;
        self.engine.install_bundle(prepared)
    }
    pub fn catalog(&self) -> Vec<serde_json::Value> {
        crate::wire::catalog(&self.engine.plugins())
    }
    pub fn validate_stack(&self, yaml: &str) -> Result<crate::model::Stack> {
        crate::wire::validate_stack(yaml, self.engine.plugins())
    }
    pub fn import_stack(
        &mut self,
        fixture: String,
        layer: usize,
        yaml: &str,
        expected: Option<u64>,
    ) -> Result<u64> {
        let request = crate::wire::ImportRequest {
            fixture,
            layer,
            yaml: yaml.into(),
            expected_revision: expected,
        }
        .into_command(self.engine.plugins())?;
        self.command(request.command, request.expected_revision)
    }
}

impl EngineSession {
    pub fn preview_color(
        &mut self,
        expected_revision: u64,
        show: bool,
        target: crate::performance::ParameterTarget,
        color: &str,
    ) -> Result<()> {
        self.engine
            .preview_color(expected_revision, show, target, color)
    }
    pub fn preview_colors(
        &mut self,
        expected_revision: u64,
        show: bool,
        targets: &[crate::performance::ParameterTarget],
        color: &str,
    ) -> Result<()> {
        self.engine
            .preview_colors(expected_revision, show, targets, color)
    }
    pub fn clear_color_preview(&mut self) {
        self.engine.clear_color_preview()
    }
    pub fn show_project(&self) -> Option<&Project> {
        self.engine.show_project()
    }
    pub fn apply_repatch(
        &mut self,
        plan: crate::output_patch::RepatchPlan,
        expected_revision: u64,
    ) -> Result<u64> {
        self.engine.apply_repatch(plan, expected_revision)
    }
}
