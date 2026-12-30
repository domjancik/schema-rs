#[path = "engine_authoring.rs"]
mod authoring;
pub use authoring::edit_parameter;

use crate::{model::*, scenic};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
};
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    Parameter {
        edit: crate::parameters::ParameterEdit,
    },
    ImportProject {
        json: String,
    },
    SetNodeBypassed {
        fixture: String,
        layer: usize,
        node: u64,
        bypassed: bool,
    },
    SetDebugFocus {
        target: Option<DebugFocus>,
    },
    HistoryJump {
        offset: i32,
    },
    SaveCheckpoint {
        name: String,
    },
    RemoveCheckpoint {
        name: String,
    },
    RestoreCheckpoint {
        name: String,
    },
    ReplaceProject {
        project: Box<Project>,
    },
    SetDimming {
        timeline: crate::output_design::DimmingTimeline,
    },
    SetAuthoring {
        authoring: Option<Authoring>,
    },
    SetScene {
        scene: Box<crate::scene::Scene>,
    },
    UpsertDmxModel {
        id: String,
        model: crate::output_design::ModelDefinition,
    },
    RemoveDmxModel {
        id: String,
    },
    AdoptNode {
        fixture: String,
        layer: usize,
        node: u64,
        child: u64,
    },
    ReplaceChildren {
        fixture: String,
        layer: usize,
        node: u64,
        children: Vec<Node>,
    },
    #[serde(skip)]
    PreparedInput {
        event: crate::inputs::PreparedEvent,
    },
    Input {
        event: crate::inputs::Event,
    },
    MoveNode {
        fixture: String,
        layer: usize,
        node: u64,
        target: u64,
        branch: bool,
        below: bool,
    },
    MoveFixture {
        fixture: String,
        position: [f64; 3],
    },
    SetDimmer {
        fixture: String,
        value: f64,
    },
    SetFixture {
        fixture: Fixture,
    },
    AddFixture {
        fixture: Fixture,
    },
    RemoveFixture {
        fixture: String,
    },
    AddLayer {
        fixture: String,
    },
    SetLayerEnabled {
        fixture: String,
        layer: usize,
        enabled: bool,
    },
    ReplaceLayer {
        fixture: String,
        layer: usize,
        stack: Option<Stack>,
    },
    ApplyContent {
        entries: Vec<ContentEntry>,
    },
    FadeContent {
        entries: Vec<ContentEntry>,
        duration: f64,
    },
    SetProperty {
        fixture: String,
        layer: usize,
        node: u64,
        key: String,
        value: Value,
    },
    SetWledEffect {
        fixture: String,
        layer: usize,
        node: u64,
        effect: String,
    },
    SetVectorRange {
        fixture: String,
        layer: usize,
        node: u64,
        key: String,
        range: Option<Vec<[f64; 2]>>,
    },
    SetDriverRange {
        fixture: String,
        layer: usize,
        node: u64,
        key: String,
        range: [f64; 2],
    },
    ClearDriverRange {
        fixture: String,
        layer: usize,
        node: u64,
        key: String,
    },
    SetDriver {
        fixture: String,
        layer: usize,
        node: u64,
        key: String,
        driver: Option<Node>,
    },
    AddInput {
        #[serde(default)]
        index: Option<usize>,
        fixture: String,
        layer: usize,
        node: u64,
        behavior: String,
    },
    WrapNode {
        fixture: String,
        layer: usize,
        node: u64,
        behavior: String,
    },
    DeleteNode {
        fixture: String,
        layer: usize,
        node: u64,
        branch: bool,
    },
    SetOutput {
        config: OutputConfig,
    },
    Batch {
        commands: Vec<Command>,
    },
    Undo,
    Redo,
    Pause {
        paused: bool,
    },
    Blackout {
        enabled: bool,
    },
}
#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct NodeState {
    #[serde(skip)]
    takeover: crate::position_takeover::Follower,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) spatial: Option<crate::spatial::State>,
    driven: BTreeMap<String, Value>,
    held: Bank,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    sampled: bool,
    accumulator: f64,
    motion: crate::motion::MotionState,
    #[serde(default)]
    native: crate::native::timed::State,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    external_pixels: Option<crate::pixel_extension::State>,
}
impl NodeState {
    pub(crate) fn validate_for(&self, node: &Node, time: f64) -> Result<()> {
        self.native.validate(time)?;
        if let Some(state) = &self.spatial {
            state.validate(&node.behavior, time)?;
        }
        if let Some(state) = &self.external_pixels {
            if node.behavior != crate::pixel_extension::KEY {
                return Err("Pixel extension state belongs to a different node type".into());
            }
            state.validate()?;
        }
        self.held.validate_payload()?;
        let defs = scenic::node_defaults(node)?;
        if !self.accumulator.is_finite() || !self.motion.valid(time) {
            return Err("Invalid session runtime values".into());
        }
        for (key, value) in &self.driven {
            // Parent-specific legacy driver keys have already been checked by scenic::validate.
            if !defs.contains_key(key)
                && node.drivers.contains_key(key)
                && matches!(key.as_str(), "BPM" | "Power" | "Hour" | "Minutes")
                && value.as_f64().is_some_and(f64::is_finite)
            {
                continue;
            }
            if node.drivers.contains_key(key)
                && crate::recipes::component(&defs, key).is_some()
                && value.as_f64().is_some_and(f64::is_finite)
            {
                continue;
            }
            if !node.drivers.contains_key(key)
                || !defs.get(key).is_some_and(|default| {
                    if matches!(
                        crate::recipes::kind(key, default),
                        Some("position" | "rotation")
                    ) {
                        scenic::vector(value).is_ok()
                    } else if crate::recipes::kind(key, default) == Some("color") {
                        value.as_array().is_some_and(|channels| {
                            channels.len() == 4
                                && channels
                                    .iter()
                                    .all(|v| v.as_f64().is_some_and(f64::is_finite))
                        })
                    } else if default.is_boolean() {
                        value.is_boolean()
                    } else {
                        value.as_f64().is_some_and(|v| v.is_finite())
                    }
                })
            {
                return Err("Session contains incompatible driven properties".into());
            }
        }
        let held = &self.held;
        if held.emitters.len() > 1024
            || held.value.is_some_and(|v| !v.is_finite())
            || held
                .position
                .is_some_and(|p| p.iter().any(|v| !v.is_finite()))
            || held
                .colors
                .as_ref()
                .is_some_and(|colors| colors.iter().flatten().any(|v| !v.is_finite()))
        {
            return Err("Invalid held session bank".into());
        }
        if held.emitters.iter().any(|e| {
            !e.intensity.is_finite()
                || e.range <= 0.
                || !e.range.is_finite()
                || e.color
                    .iter()
                    .chain(e.position.iter())
                    .chain(e.direction.iter())
                    .any(|v| !v.is_finite())
        }) {
            return Err("Invalid held session emitter".into());
        }
        Ok(())
    }
}
pub struct PreparedEdit {
    reset_runtime: bool,
    plugin_generation: u64,
    record_history: bool,
    project: Project,
    scripts: HashMap<String, rhai::AST>,
}
pub struct PreparedPluginUpdate {
    changed_components: std::collections::BTreeSet<String>,
    base_revision: u64,
    base_generation: u64,
    plugins: Arc<crate::plugins::Registry>,
    scripts: HashMap<String, rhai::AST>,
    undo_scripts: Vec<HashMap<String, rhai::AST>>,
    redo_scripts: Vec<HashMap<String, rhai::AST>>,
}
pub struct PreparedBundle {
    engine: Engine,
    revision: u64,
    generation: u64,
}
pub struct Engine {
    pub(crate) timeline: crate::timeline::Transport,
    pub(crate) gestures: crate::parameters::Gestures,
    plugins: Arc<crate::plugins::Registry>,
    inputs: std::sync::Arc<crate::inputs::Inputs>,
    project: Project,
    undo: Vec<(Arc<Project>, HashMap<String, rhai::AST>)>,
    redo: Vec<(Arc<Project>, HashMap<String, rhai::AST>)>,
    revision: u64,
    frame: u64,
    time: f64,
    paused: bool,
    blackout: bool,
    last: Snapshot,
    authored_last: Option<Snapshot>,
    debug_focus: Option<DebugFocus>,
    dimming_clock: crate::dimming_clock::Clock,
    performance_gains: BTreeMap<String, crate::performance::Gain>,
    performance_parameters: crate::performance::Parameters,
    pub(crate) trims: crate::live::Trims,
    color_preview: ColorPreview,
    playback: crate::show::Playback,
    inspection_pending: Vec<DebugFocus>,
    inspection_frame: crate::inspection::Frame,
    checkpoints: BTreeMap<String, Arc<Project>>,
    resources: Arc<BTreeMap<String, Vec<u8>>>,
    pixel_runtime: Option<Arc<dyn crate::pixel_extension::Runtime>>,
    nodes: HashMap<String, NodeState>,
    scripts: HashMap<String, rhai::AST>,
    script_engine: rhai::Engine,
}
// Only a palette can differ here. A change to cues or playback inputs
// must still invalidate the stage even in a mixed authoring transaction.
fn palette_only(before: &Project, after: &Project) -> bool {
    fn palette(p: &Project) -> Option<&Palette> {
        p.authoring.as_ref()?.palette.as_ref()
    }
    if palette(before) == palette(after) {
        return false;
    }
    fn other(p: &Project) -> Option<Authoring> {
        let mut a = p.authoring.clone()?;
        a.palette = None;
        (a.show.is_some() || a.led.is_some() || !a.extra.is_empty()).then_some(a)
    }
    before.version == after.version
        && before.scene == after.scene
        && before.name == after.name
        && before.output == after.output
        && before.dimming == after.dimming
        && before.map_images == after.map_images
        && before.dmx_models == after.dmx_models
        && before.fixtures == after.fixtures
        && before.content == after.content
        && before.director == after.director
        && other(before) == other(after)
}

fn retain_history_playback(
    playback: &mut crate::show::Playback,
    revision: u64,
    before: &Project,
    after: &Project,
) -> bool {
    if palette_only(before, after) {
        playback.rebase_checkpoint_revision(revision, revision + 1);
        true
    } else {
        fixture_marks_only(before, after)
    }
}

fn fixture_marks_only(before: &Project, after: &Project) -> bool {
    if before.fixtures.len() != after.fixtures.len()
        || !before
            .fixtures
            .iter()
            .zip(&after.fixtures)
            .any(|(a, b)| a.marker_color != b.marker_color)
    {
        return false;
    }
    let mut comparable = before.clone();
    for (fixture, target) in comparable.fixtures.iter_mut().zip(&after.fixtures) {
        fixture.marker_color.clone_from(&target.marker_color);
    }
    comparable == *after
}
impl Engine {
    pub(crate) fn fork_installation_preview(&self) -> Self {
        Self {
            plugins: self.plugins.clone(),
            inputs: self.inputs.clone(),
            project: self.project.clone(),
            undo: Vec::new(),
            redo: Vec::new(),
            revision: self.revision,
            frame: self.frame,
            time: self.time,
            paused: self.paused,
            blackout: self.blackout,
            last: self.authored_last.as_ref().unwrap_or(&self.last).clone(),
            authored_last: None,
            debug_focus: None,
            dimming_clock: self.dimming_clock.clone(),
            performance_gains: self.performance_gains.clone(),
            performance_parameters: self.performance_parameters.clone(),
            trims: self.trims.clone(),
            gestures: Default::default(),
            timeline: Default::default(),
            color_preview: Default::default(),
            playback: Default::default(),
            inspection_pending: Vec::new(),
            inspection_frame: Default::default(),
            checkpoints: BTreeMap::new(),
            resources: self.resources.clone(),
            pixel_runtime: self.pixel_runtime.clone(),
            nodes: self.nodes.clone(),
            scripts: self.scripts.clone(),
            script_engine: script_engine(),
        }
    }

    pub(crate) fn update_installation_preview(&mut self, command: Command) -> Result<()> {
        let edit = scenic::with_plugins(self.plugins.clone(), || {
            Self::prepare_internal(self.project.clone(), command)
        })?;
        self.install(edit)
    }

    pub(crate) fn tick_installation_preview(&mut self, live: &Self, dt: f64) {
        self.inputs = live.inputs.clone();
        self.dimming_clock = live.dimming_clock.clone();
        self.performance_gains.clone_from(&live.performance_gains);
        self.trims.clone_from(&live.trims);
        self.performance_parameters
            .clone_from(&live.performance_parameters);
        self.paused = live.paused;
        self.blackout = live.blackout;
        self.tick(dt);
    }

    #[cfg(feature = "remote")]
    pub(crate) fn commit_installation_preview(&mut self, draft: Self) -> Result<()> {
        self.install(PreparedEdit {
            reset_runtime: false,
            plugin_generation: draft.plugins.state.generation,
            record_history: true,
            project: draft.project,
            scripts: draft.scripts,
        })
    }
    pub(crate) fn capture_checkpoint(&mut self, name: String, mut project: Project) -> Result<()> {
        crate::session::validate_checkpoint_name(&name)?;
        if self.checkpoints.contains_key(&name) {
            return Err("A checkpoint with this name already exists".into());
        }
        if self.checkpoints.len() >= 32 {
            return Err("At most 32 named checkpoints".into());
        }
        project.output.enabled = false;
        scenic::with_plugins(self.plugins.clone(), || project.validate())?;
        self.checkpoints.insert(name, Arc::new(project));
        self.playback
            .rebase_checkpoint_revision(self.revision, self.revision + 1);
        self.revision += 1;
        Ok(())
    }

    // A setup block emits a delayed SetFixture action, so guarding only
    // the command variant would still allow changing the patch footprint.
    pub(crate) fn local_only_stack(n: &Node) -> bool {
        n.behavior.starts_with("Setup.")
            || n.children
                .iter()
                .chain(n.drivers.values())
                .any(Self::local_only_stack)
    }
    #[cfg(feature = "remote")]
    fn guard_remote_stacks(&self, next: &Project) -> Result<()> {
        for (a, b) in [
            (&self.project.content, &next.content),
            (&next.content, &self.project.content),
        ] {
            for (id, layers) in a {
                for (i, stack) in layers.iter().enumerate() {
                    if let Some(stack) = stack {
                        if Self::local_only_stack(&stack.root)
                            && b.get(id).and_then(|ls| ls.get(i)).and_then(Option::as_ref)
                                != Some(stack)
                        {
                            return Err("Setup stacks require a local operator".into());
                        }
                    }
                }
            }
        }
        Ok(())
    }
    #[cfg(feature = "remote")]
    pub(crate) fn remote_edit(&mut self, command: Command, draft: bool) -> Result<()> {
        let previous = self.revision;
        let parameter = matches!(&command, Command::Parameter { .. })
            || matches!(&command, Command::Batch { commands } if !commands.is_empty() && commands.iter().all(|c| matches!(c, Command::Parameter { edit: crate::parameters::ParameterEdit::Set { .. } })));
        let mut prepared = scenic::with_plugins(self.plugins.clone(), || {
            Self::prepare(self.project.clone(), command)
        })?;
        self.guard_remote_stacks(&prepared.project)?;
        prepared.record_history = !draft;
        self.install(prepared)?;
        if parameter {
            self.gestures.advance_buttons(previous, self.revision);
        }
        Ok(())
    }
    #[cfg(feature = "remote")]
    pub(crate) fn remote_history(&mut self, control: crate::history::Control) -> Result<u64> {
        use crate::history::Control;
        let target = match &control {
            Control::Undo { .. } => self.undo.last().map(|(p, _)| &**p),
            Control::Redo { .. } => self.redo.last().map(|(p, _)| &**p),
            Control::Restore { name, .. } => self.checkpoints.get(name).map(|p| &**p),
            _ => None,
        };
        if let Some(p) = target {
            self.guard_remote_stacks(p)?;
            let current = &self.project;
            if p.dmx_models != current.dmx_models
                || p.director != current.director
                || p.fixtures.len() != current.fixtures.len()
                || p.fixtures.iter().zip(&current.fixtures).any(|(a, b)| {
                    if a == b {
                        return false;
                    }
                    let mut fixture = a.clone();
                    fixture.dimmer = b.dimmer;
                    fixture != *b
                })
            {
                return Err("History step would change protected fixture setup or director".into());
            }
        }
        self.control_history(control)
    }
    pub(crate) fn control_history(&mut self, control: crate::history::Control) -> Result<u64> {
        let (command, expected) = control.parts();
        if expected != self.revision {
            return Err("Revision conflict: refresh history".into());
        }
        match command {
            Command::RestoreCheckpoint { name } => {
                let mut project = self
                    .checkpoints
                    .get(&name)
                    .ok_or("Checkpoint not found")?
                    .as_ref()
                    .clone();
                project.output = self.project.output.clone();
                if project != self.project {
                    self.apply(Command::ReplaceProject {
                        project: Box::new(project),
                    })?;
                }
            }
            command => {
                let entry = match command {
                    Command::Undo => self.undo.last(),
                    Command::Redo => self.redo.last(),
                    _ => None,
                };
                if entry.is_some_and(|(project, _)| project.output != self.project.output) {
                    return Err("History step would change output configuration".into());
                }
                self.apply(command)?;
            }
        }
        Ok(self.revision)
    }

    pub(crate) fn performance_status(&self) -> Value {
        let gains = self
            .performance_gains
            .iter()
            .filter(|(_, gain)| gain.active(self.time))
            .map(|(fixture, gain)| {
                (
                    fixture.clone(),
                    json!({"gain": gain.value(self.time), "releasing": gain.release.is_some()}),
                )
            })
            .collect::<BTreeMap<_, _>>();
        let parameters = self.performance_parameters.values().flat_map(|by_key| by_key.values())
            .filter(|entry| entry.active(self.time))
            .map(|entry| json!({"target":entry.target,"value":entry.value,"releasing":entry.release.is_some()}))
            .collect::<Vec<_>>();
        json!({"version":1,"revision":self.revision,"gains":gains,"parameters":parameters,
            "show":self.playback.status(&self.project,self.time)})
    }

    pub(crate) fn control_performance(
        &mut self,
        control: crate::performance::Control,
    ) -> Result<Value> {
        use crate::performance::{select, Control, Gain, Parameter};
        self.prune_performance();
        match control {
            Control::Go { expected_revision }
            | Control::Back { expected_revision }
            | Control::Jump {
                expected_revision, ..
            } => {
                if expected_revision != self.revision {
                    return Err("Revision conflict: refreshed authored revision required".into());
                }
                let index = if let Control::Jump { index, .. } = control {
                    Some(index)
                } else {
                    None
                };
                let mut playback = std::mem::take(&mut self.playback);
                let result = playback.go(self, index, matches!(control, Control::Back { .. }));
                self.playback = playback;
                result?;
            }
            Control::Hold { held } => self.playback.hold(held, self.time),
            Control::ReleaseShow { duration } => self.playback.release(duration, self.time)?,
            Control::ApplyMacro {
                id,
                value,
                expected_revision,
            } => {
                if expected_revision != self.revision {
                    return Err("Revision conflict: refreshed authored revision required".into());
                }
                let command = scenic::with_plugins(self.plugins.clone(), || {
                    crate::show::project_macro(&self.project, id, value)
                })?;
                self.apply(command)?;
            }
            Control::SetParameter {
                target,
                value,
                expected_revision,
            } => {
                if expected_revision != self.revision {
                    return Err("Revision conflict: refreshed authored revision required".into());
                }
                if !self.performance_parameters.contains_key(&target.path())
                    && self.performance_parameters.len() >= 256
                {
                    return Err("At most 256 overridden blocks".into());
                }
                let node =
                    parameter_node(&self.project, &target).ok_or("Parameter target changed")?;
                let defaults =
                    scenic::with_plugins(self.plugins.clone(), || scenic::node_defaults(node))?;
                if !value.is_finite()
                    || !defaults.get(&target.key).is_some_and(Value::is_number)
                    || crate::native::actions::supported(&node.behavior)
                {
                    return Err("Select a numeric property on a fixture block that does not dispatch actions".into());
                }
                let command = parameter_edit(&target, value);
                scenic::with_plugins(self.plugins.clone(), || {
                    Self::prepare_internal(self.project.clone(), command)
                })?;
                let path = target.path();
                let key = target.key.clone();
                self.performance_parameters.entry(path).or_default().insert(
                    key,
                    Parameter {
                        target,
                        value,
                        release: None,
                    },
                );
            }
            Control::ReleaseParameters { targets, duration } => {
                if !(0. ..=600.).contains(&duration) {
                    return Err("Release duration must be 0 to 600 seconds".into());
                }
                for target in self.select_parameters(targets)? {
                    let entries = self
                        .performance_parameters
                        .get_mut(&target.path())
                        .expect("selected block");
                    if duration == 0. {
                        entries.remove(&target.key);
                    } else {
                        let entry = entries.get_mut(&target.key).expect("selected key");
                        entry.release.get_or_insert((self.time, duration));
                    }
                }
            }
            Control::CaptureParameters {
                ref targets,
                expected_revision,
                ..
            }
            | Control::PromoteParameters {
                ref targets,
                expected_revision,
            } => {
                if expected_revision != self.revision {
                    return Err("Revision conflict: refreshed authored revision required".into());
                }
                let selected = self.select_parameters(targets.clone())?;
                if selected.is_empty() {
                    return Err("No active parameter overrides".into());
                }
                let commands = selected
                    .iter()
                    .map(|target| {
                        let entry = &self.performance_parameters[&target.path()][&target.key];
                        let node = parameter_node(&self.project, target)
                            .ok_or("Parameter target changed")?;
                        if entry.release.is_some() || node.drivers.contains_key(&target.key) {
                            return Err(
                                "Capture and promotion require held, undriven parameters".into()
                            );
                        }
                        Ok(parameter_edit(target, entry.value))
                    })
                    .collect::<Result<Vec<_>>>()?;
                let command = Command::Batch { commands };
                let prepared = scenic::with_plugins(self.plugins.clone(), || {
                    Self::prepare(self.project.clone(), command)
                })?;
                if let Control::CaptureParameters { name, .. } = control {
                    self.capture_checkpoint(name, prepared.project)?;
                } else {
                    self.install(prepared)?;
                    for target in selected {
                        if let Some(entries) = self.performance_parameters.get_mut(&target.path()) {
                            entries.remove(&target.key);
                        }
                    }
                }
            }
            Control::SetGain { fixture, gain } => {
                if !(0. ..=1.).contains(&gain)
                    || !self.project.fixtures.iter().any(|f| f.id == fixture)
                {
                    return Err("Gain must be 0 to 1 on an existing fixture".into());
                }
                self.performance_gains.insert(
                    fixture,
                    Gain {
                        from: gain,
                        release: None,
                    },
                );
            }
            Control::Release { fixtures, duration } => {
                if !(0. ..=600.).contains(&duration) {
                    return Err("Release duration must be 0 to 600 seconds".into());
                }
                for fixture in select(&self.performance_gains, fixtures)? {
                    if duration == 0. {
                        self.performance_gains.remove(&fixture);
                    } else {
                        let gain = self
                            .performance_gains
                            .get_mut(&fixture)
                            .expect("selected gain");
                        *gain = Gain {
                            from: gain.value(self.time),
                            release: Some((self.time, duration)),
                        };
                    }
                }
            }
            Control::Capture {
                ref fixtures,
                expected_revision,
                ..
            }
            | Control::Promote {
                ref fixtures,
                expected_revision,
            } => {
                if expected_revision != self.revision {
                    return Err("Revision conflict: refreshed authored revision required".into());
                }
                let selected = select(&self.performance_gains, fixtures.clone())?;
                if selected.is_empty() {
                    return Err("No active gain overrides".into());
                }
                let mut project = self.project.clone();
                for fixture in project
                    .fixtures
                    .iter_mut()
                    .filter(|f| selected.contains(&f.id))
                {
                    fixture.dimmer *= self.performance_gains[&fixture.id].value(self.time);
                }
                if let Control::Capture { name, .. } = control {
                    self.capture_checkpoint(name, project)?;
                } else {
                    let prepared = PreparedEdit {
                        reset_runtime: false,
                        plugin_generation: self.plugins.state.generation,
                        record_history: true,
                        project,
                        scripts: self.scripts.clone(),
                    };
                    self.install(prepared)?;
                    for fixture in selected {
                        self.performance_gains.remove(&fixture);
                    }
                }
            }
        }
        Ok(self.performance_status())
    }

    fn prune_performance(&mut self) {
        self.performance_gains.retain(|id, gain| {
            gain.active(self.time) && self.project.fixtures.iter().any(|f| &f.id == id)
        });
        self.performance_parameters.retain(|_, entries| {
            entries.retain(|_, entry| {
                entry.active(self.time) && parameter_node(&self.project, &entry.target).is_some()
            });
            !entries.is_empty()
        });
    }

    fn select_parameters(
        &self,
        targets: Option<Vec<crate::performance::ParameterTarget>>,
    ) -> Result<Vec<crate::performance::ParameterTarget>> {
        if let Some(targets) = targets {
            let valid = targets.iter().collect::<std::collections::BTreeSet<_>>();
            if targets.is_empty()
                || valid.len() != targets.len()
                || !targets.iter().all(|target| {
                    self.performance_parameters
                        .get(&target.path())
                        .and_then(|entries| entries.get(&target.key))
                        .is_some_and(|entry| entry.target == *target)
                })
            {
                return Err("Select distinct parameters with active overrides".into());
            }
            return Ok(targets);
        }
        Ok(self
            .performance_parameters
            .values()
            .flat_map(|entries| entries.values().map(|entry| entry.target.clone()))
            .collect())
    }

    pub fn new(mut project: Project) -> Result<Self> {
        project.project_scene()?;
        project.validate()?;
        let script_engine = script_engine();
        let scripts = compile_scripts(&project, &script_engine)?;
        Ok(Self {
            plugins: scenic::active_plugins(),
            inputs: std::sync::Arc::new(crate::inputs::Inputs::default()),
            project,
            undo: vec![],
            redo: vec![],
            revision: 0,
            frame: 0,
            time: 0.,
            paused: false,
            blackout: false,
            last: Snapshot::default(),
            authored_last: None,
            debug_focus: None,
            dimming_clock: crate::dimming_clock::Clock::default(),
            performance_gains: BTreeMap::new(),
            performance_parameters: BTreeMap::new(),
            trims: Default::default(),
            gestures: Default::default(),
            timeline: Default::default(),
            color_preview: Default::default(),
            playback: Default::default(),
            inspection_pending: Vec::new(),
            inspection_frame: crate::inspection::Frame::default(),
            checkpoints: BTreeMap::new(),
            resources: Arc::new(BTreeMap::new()),
            pixel_runtime: None,
            nodes: HashMap::new(),
            scripts,
            script_engine,
        })
    }
    pub fn new_with_plugins(
        project: Project,
        plugins: Arc<crate::plugins::Registry>,
    ) -> Result<Self> {
        scenic::with_plugins(plugins, || Self::new(project))
    }
    pub fn plugins(&self) -> Arc<crate::plugins::Registry> {
        self.plugins.clone()
    }
    pub fn prepare_plugin_update(
        session: crate::session::Session,
        plugins: Arc<crate::plugins::Registry>,
    ) -> Result<PreparedPluginUpdate> {
        if plugins.state.generation <= session.plugins.state.generation {
            return Err("Plugin generation must advance".into());
        }
        let mut changed_components = std::collections::BTreeSet::new();
        for (id, old) in &session.plugins.state.packages {
            for component in &old.manifest.components {
                let same = plugins.state.packages.get(id).is_some_and(|new| {
                    old.enabled == new.enabled
                        && new.manifest.components.iter().any(|c| c == component)
                });
                if !same {
                    changed_components.insert(crate::plugins::component_key(id, &component.name));
                }
            }
        }
        let registry = plugins.clone();
        scenic::with_plugins(registry, || {
            session.inputs.validate()?;
            session.project.validate()?;
            let script_engine = script_engine();
            let scripts = compile_scripts(&session.project, &script_engine)?;
            for project in session.checkpoints.values() {
                project.validate()?;
                compile_scripts(project, &script_engine)?;
            }
            let mut undo_scripts = Vec::new();
            let mut redo_scripts = Vec::new();
            for p in &session.undo {
                p.validate()?;
                undo_scripts.push(compile_scripts(p, &script_engine)?);
            }
            for p in &session.redo {
                p.validate()?;
                redo_scripts.push(compile_scripts(p, &script_engine)?);
            }
            Ok(PreparedPluginUpdate {
                changed_components,
                base_revision: session.snapshot.revision,
                base_generation: session.plugins.state.generation,
                plugins,
                scripts,
                undo_scripts,
                redo_scripts,
            })
        })
    }
    pub fn install_plugin_update(&mut self, update: PreparedPluginUpdate) -> Result<u64> {
        if update.base_revision != self.revision
            || update.base_generation != self.plugins.state.generation
        {
            return Err("Revision conflict during plugin update".into());
        }
        self.plugins = update.plugins;
        self.scripts = update.scripts;
        for ((_, scripts), updated) in self.undo.iter_mut().zip(update.undo_scripts) {
            *scripts = updated;
        }
        for ((_, scripts), updated) in self.redo.iter_mut().zip(update.redo_scripts) {
            *scripts = updated;
        }
        self.nodes.retain(|key, _| {
            !key.split("@plugin/").skip(1).any(|part| {
                update
                    .changed_components
                    .contains(part.split('/').next().unwrap_or(""))
            })
        });
        Ok(self.plugins.state.generation)
    }
    /// Resume a trusted local publication during a development binary reload.
    /// Native state is reconstructed from node telemetry; session history is not exported.
    pub fn resume_snapshot(&mut self, snapshot: Snapshot) -> Result<()> {
        if !snapshot.time.is_finite() || snapshot.time < 0. {
            return Err("Invalid resume clock".into());
        }
        fn restore(
            n: &Node,
            fixture: &str,
            layer: usize,
            trace: &BTreeMap<String, Bank>,
            states: &mut HashMap<String, NodeState>,
        ) {
            let bank = trace
                .get(&format!("{layer}/{}", n.id))
                .cloned()
                .unwrap_or_default();
            let mut state = NodeState {
                held: bank.clone(),
                accumulator: bank.value.unwrap_or(0.),
                ..NodeState::default()
            };
            let defaults = scenic::node_defaults(n).unwrap_or_default();
            for (key, driver) in &n.drivers {
                if let Some(bank) = trace.get(&format!("{layer}/{}", driver.id)) {
                    latch_driver(&mut state, n, key, bank, defaults.get(key), &[]);
                }
            }
            states.insert(format!("{fixture}/{layer}/{}", n.id), state);
            for child in n.children.iter().chain(n.drivers.values()) {
                restore(child, fixture, layer, trace, states);
            }
        }
        self.nodes.clear();
        for fixture in &snapshot.fixtures {
            if let Some(layers) = self.project.content.get(&fixture.fixture.id) {
                for (layer, stack) in layers.iter().enumerate() {
                    if let Some(stack) = stack {
                        restore(
                            &stack.root,
                            &fixture.fixture.id,
                            layer,
                            &fixture.nodes,
                            &mut self.nodes,
                        );
                    }
                }
            }
        }
        self.time = snapshot.time;
        self.frame = snapshot.frame;
        self.revision = snapshot.revision;
        self.paused = snapshot.paused;
        self.blackout = snapshot.blackout;
        self.last = snapshot;
        Ok(())
    }
    #[cfg(feature = "native")]
    pub(crate) fn paused_for_session(&self) -> bool {
        self.paused
    }
    #[cfg(feature = "native")]
    pub(crate) fn blackout_for_session(&self) -> bool {
        self.blackout
    }
    pub fn current_snapshot(&self) -> Snapshot {
        self.revisioned_snapshot(self.last.clone())
    }
    fn revisioned_snapshot(&self, mut snapshot: Snapshot) -> Snapshot {
        snapshot.revision = self.revision;
        snapshot.plugin_generation = self.plugins.state.generation;
        snapshot.time = self.time;
        snapshot.frame = self.frame;
        snapshot.paused = self.paused;
        snapshot.blackout = self.blackout;
        snapshot.debug_focus = self.debug_focus.clone();
        snapshot.can_undo = !self.undo.is_empty();
        snapshot.can_redo = !self.redo.is_empty();
        snapshot
    }
    pub fn checkpoint(&self) -> crate::session::Session {
        let snapshot =
            self.revisioned_snapshot(self.authored_last.as_ref().unwrap_or(&self.last).clone());
        crate::session::Session {
            inputs: self.inputs.clone(),
            plugins: self.plugins.clone(),
            checkpoints: self.checkpoints.clone(),
            resources: self.resources.clone(),
            version: crate::migrations::SESSION_VERSION,
            project: Arc::new(self.project.clone()),
            snapshot,
            undo: self.undo.iter().map(|(p, _)| p.clone()).collect(),
            redo: self.redo.iter().map(|(p, _)| p.clone()).collect(),
            states: self.nodes.clone(),
        }
    }
    pub fn from_session(session: crate::session::Session) -> Result<Self> {
        scenic::with_plugins(session.plugins.clone(), || {
            Self::from_session_inner(session)
        })
    }
    fn from_session_inner(session: crate::session::Session) -> Result<Self> {
        session.validate()?;
        let mut engine = Self::new((*session.project).clone())?;
        for project in session.undo {
            let scripts = compile_scripts(&project, &engine.script_engine)?;
            engine.undo.push((project, scripts));
        }
        for project in session.redo {
            let scripts = compile_scripts(&project, &engine.script_engine)?;
            engine.redo.push((project, scripts));
        }
        engine.time = session.snapshot.time;
        engine.frame = session.snapshot.frame;
        engine.revision = session.snapshot.revision;
        engine.paused = session.snapshot.paused;
        engine.blackout = session.snapshot.blackout;
        engine.resources = session.resources;
        engine.checkpoints = session.checkpoints;
        engine.last = session.snapshot;
        engine.last.debug_focus = None;
        engine.nodes = session.states;
        engine.inputs = session.inputs;
        engine.last.can_undo = !engine.undo.is_empty();
        engine.last.can_redo = !engine.redo.is_empty();
        Ok(engine)
    }
    pub fn prepare_library(
        session: crate::session::Session,
        item: crate::library::Item,
    ) -> Result<PreparedBundle> {
        item.validate()?;
        let references_init = item.references_init();
        let mut bundle = item.bundle;
        // The startup snapshot is workspace-owned. Retain it in the archive, not as an unrelated runtime dependency.
        if !references_init {
            bundle.assets.content.remove("init");
        }
        if item.kind == crate::library::Kind::Project {
            bundle.project.name = item.title;
            bundle.project.output = session.project.output.clone();
            bundle.project.output.enabled = false;
            return Self::prepare_bundle(session, bundle);
        }
        let revision = session.snapshot.revision;
        let generation = session.plugins.state.generation;
        bundle.project = (*session.project).clone();
        let mut merged = bundle.prepare(session.clone())?;
        // Merge dependencies first, then use the ordinary sparse edit path. Other layers retain state.
        merged.project = session.project;
        merged.undo = session.undo;
        merged.redo = session.redo;
        merged.states = session.states;
        merged.snapshot = session.snapshot;
        let mut engine = Self::from_session(merged)?;
        engine.apply(Command::ApplyContent {
            entries: item.content.ok_or("Missing content")?.entries,
        })?;
        Ok(PreparedBundle {
            engine,
            revision,
            generation,
        })
    }
    pub fn prepare_bundle(
        session: crate::session::Session,
        bundle: crate::bundle::Bundle,
    ) -> Result<PreparedBundle> {
        let revision = session.snapshot.revision;
        let generation = session.plugins.state.generation;
        Ok(PreparedBundle {
            engine: Self::from_session(bundle.prepare(session)?)?,
            revision,
            generation,
        })
    }
    pub fn install_bundle(&mut self, mut prepared: PreparedBundle) -> Result<u64> {
        if self.revision != prepared.revision
            || self.plugins.state.generation != prepared.generation
        {
            return Err("Revision conflict during bundle import".into());
        }
        let mut inputs = (*self.inputs).clone();
        crate::bundle::merge_assets(
            &mut inputs,
            &crate::bundle::Assets::from_inputs(&prepared.engine.inputs),
        )?;
        for name in prepared.engine.resources.keys() {
            inputs.files.insert(name.clone(), true);
        }
        inputs.validate()?;
        prepared.engine.inputs = Arc::new(inputs);
        prepared.engine.time = self.time;
        prepared.engine.frame = self.frame;
        prepared.engine.paused = self.paused;
        prepared.engine.blackout = self.blackout;
        prepared.engine.pixel_runtime = self.pixel_runtime.clone();
        *self = prepared.engine;
        Ok(self.revision)
    }
    pub fn set_pixel_runtime(&mut self, runtime: Option<Arc<dyn crate::pixel_extension::Runtime>>) {
        self.pixel_runtime = runtime;
    }
    pub fn resources(&self) -> Arc<BTreeMap<String, Vec<u8>>> {
        self.resources.clone()
    }
    pub fn project(&self) -> &Project {
        &self.project
    }
    /// Lightweight transient map feedback, keyed by exact fixture/layer/node path.
    pub fn position_takeovers(&self) -> BTreeMap<String, crate::position_takeover::Status> {
        self.nodes
            .iter()
            .filter_map(|(key, state)| {
                state
                    .takeover
                    .status()
                    .cloned()
                    .map(|status| (key.clone(), status))
            })
            .collect()
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    /// Last typed value latched by the driver for the owner's subsequent update.
    pub fn driven_property(
        &self,
        fixture: &str,
        layer: usize,
        node: u64,
        key: &str,
    ) -> Option<&Value> {
        let layers = if fixture == "__director" {
            &self.project.director
        } else {
            self.project.content.get(fixture)?
        };
        let owner = layers.get(layer)?.as_ref()?.root.find(node)?;
        if !owner.drivers.contains_key(key) {
            return None;
        }
        self.nodes
            .get(&format!("{fixture}/{layer}/{node}"))?
            .driven
            .get(key)
    }
    pub fn snapshot(&self) -> Snapshot {
        self.last.clone()
    }
    pub fn apply(&mut self, command: Command) -> Result<()> {
        self.check_gesture_write(&command)?;
        let previous = self.revision;
        let parameter_write = matches!(
            &command,
            Command::Parameter {
                edit: crate::parameters::ParameterEdit::Set { .. }
                    | crate::parameters::ParameterEdit::SetTyped { .. }
            }
        );
        scenic::with_plugins(self.plugins.clone(), || self.apply_inner(command))?;
        if parameter_write {
            self.gestures.advance_buttons(previous, self.revision);
        }
        Ok(())
    }
    fn apply_inner(&mut self, command: Command) -> Result<()> {
        match command {
            Command::SetDebugFocus { target } => {
                if let Some(t) = &target {
                    if t.fixture == "__director" {
                        return Err("Debug output requires a fixture".into());
                    }
                    debug_node(&self.project, t).ok_or("Node does not exist")?;
                }
                self.debug_focus = target;
                return Ok(());
            }
            Command::HistoryJump { offset } => {
                let count = offset.unsigned_abs() as usize;
                if count
                    > if offset < 0 {
                        self.undo.len()
                    } else {
                        self.redo.len()
                    }
                {
                    return Err("History entry is no longer available".into());
                }
                if count == 0 {
                    return Ok(());
                }
                let (from, to) = if offset < 0 {
                    (&mut self.undo, &mut self.redo)
                } else {
                    (&mut self.redo, &mut self.undo)
                };
                let mut span = from.split_off(from.len() - count);
                let (project, scripts) = span.remove(0);
                let keep_nodes = retain_history_playback(
                    &mut self.playback,
                    self.revision,
                    &self.project,
                    &project,
                );
                to.push((
                    Arc::new(std::mem::replace(
                        &mut self.project,
                        Arc::unwrap_or_clone(project),
                    )),
                    self.scripts.clone(),
                ));
                to.extend(span.into_iter().rev());
                self.scripts = scripts;
                if !keep_nodes {
                    retain_history_state(&mut self.nodes, &self.project);
                }
                self.debug_focus = self
                    .debug_focus
                    .take()
                    .filter(|t| debug_node(&self.project, t).is_some());
                self.clear_color_preview();
                self.revision += 1;
                return Ok(());
            }
            Command::SaveCheckpoint { name } => {
                return self.capture_checkpoint(name, self.project.clone());
            }
            Command::RemoveCheckpoint { name } => {
                self.checkpoints
                    .remove(&name)
                    .ok_or("Checkpoint not found")?;
                self.playback
                    .rebase_checkpoint_revision(self.revision, self.revision + 1);
                self.clear_color_preview();
                self.revision += 1;
                return Ok(());
            }
            Command::RestoreCheckpoint { name } => {
                let project = self
                    .checkpoints
                    .get(&name)
                    .ok_or("Checkpoint not found")?
                    .as_ref()
                    .clone();
                return self.apply_inner(Command::ReplaceProject {
                    project: Box::new(project),
                });
            }
            Command::PreparedInput { event } => {
                std::sync::Arc::make_mut(&mut self.inputs).apply(event.0, self.frame + 1)?;
                return Ok(());
            }
            Command::Input { mut event } => {
                event.prepare()?;
                std::sync::Arc::make_mut(&mut self.inputs).apply(event, self.frame + 1)?;
                return Ok(());
            }
            Command::Pause { paused } => {
                self.paused = paused;
                return Ok(());
            }
            Command::Blackout { enabled } => {
                self.blackout = enabled;
                return Ok(());
            }
            Command::Undo => {
                let (p, scripts) = self.undo.pop().ok_or("Nothing to undo")?;
                let keep_nodes =
                    retain_history_playback(&mut self.playback, self.revision, &self.project, &p);
                self.redo.push((
                    Arc::new(std::mem::replace(
                        &mut self.project,
                        Arc::unwrap_or_clone(p),
                    )),
                    self.scripts.clone(),
                ));
                self.scripts = scripts;
                if !keep_nodes {
                    retain_history_state(&mut self.nodes, &self.project);
                }
                self.debug_focus = self
                    .debug_focus
                    .take()
                    .filter(|t| debug_node(&self.project, t).is_some());
                self.clear_color_preview();
                self.revision += 1;
                return Ok(());
            }
            Command::Redo => {
                let (p, scripts) = self.redo.pop().ok_or("Nothing to redo")?;
                let keep_nodes =
                    retain_history_playback(&mut self.playback, self.revision, &self.project, &p);
                self.undo.push((
                    Arc::new(std::mem::replace(
                        &mut self.project,
                        Arc::unwrap_or_clone(p),
                    )),
                    self.scripts.clone(),
                ));
                self.scripts = scripts;
                if !keep_nodes {
                    retain_history_state(&mut self.nodes, &self.project);
                }
                self.debug_focus = self
                    .debug_focus
                    .take()
                    .filter(|t| debug_node(&self.project, t).is_some());
                self.clear_color_preview();
                self.revision += 1;
                return Ok(());
            }
            _ => {}
        }
        let prepared = Self::prepare(self.project.clone(), command)?;
        self.install(prepared)
    }
    /// Build/validate/compile on a control worker; commit only on the owning engine thread.
    pub fn prepare(mut draft: Project, command: Command) -> Result<PreparedEdit> {
        let reset_runtime = matches!(
            command,
            Command::ReplaceProject { .. } | Command::ImportProject { .. }
        );
        let spatial_before = crate::spatial::authored(&draft);
        let original =
            (!reset_runtime && !draft.scene.nodes.is_empty()).then(|| draft.fixtures.clone());
        edit(&mut draft, command, 0)?;
        if let Some(fixtures) = original {
            draft.sync_fixture_nodes(&fixtures)?;
        } else if reset_runtime {
            draft.project_scene()?;
        }
        if !reset_runtime {
            crate::spatial::reconcile(&spatial_before, &mut draft);
        }
        draft.validate()?;
        let scripts = compile_scripts(&draft, &script_engine())?;
        Ok(PreparedEdit {
            reset_runtime,
            plugin_generation: scenic::active_plugins().state.generation,
            record_history: true,
            project: draft,
            scripts,
        })
    }
    pub(crate) fn prepare_internal(project: Project, command: Command) -> Result<PreparedEdit> {
        let mut prepared = Self::prepare(project, command)?;
        prepared.record_history = false;
        Ok(prepared)
    }
    pub(crate) fn host(&self) -> std::sync::Arc<crate::inputs::Inputs> {
        self.inputs.clone()
    }
    pub fn install(&mut self, prepared: PreparedEdit) -> Result<()> {
        let PreparedEdit {
            reset_runtime,
            plugin_generation,
            record_history,
            project: draft,
            scripts,
        } = prepared;
        if plugin_generation != self.plugins.state.generation {
            return Err("Plugin registry changed while preparing edit; retry".into());
        }
        if draft == self.project && !reset_runtime {
            return Ok(());
        }
        if !reset_runtime && palette_only(&self.project, &draft) {
            self.playback
                .rebase_checkpoint_revision(self.revision, self.revision + 1);
        }
        // Retain native state only for nodes whose authored definition did not change.
        let previous = self.project.clone();
        let mut preserve = HashMap::new();
        for (fixture, layers) in draft
            .content
            .iter()
            .chain(std::iter::once((&"__director".to_owned(), &draft.director)))
        {
            for (layer, stack) in layers.iter().enumerate() {
                if let Some(stack) = stack {
                    if let Some(Some(old)) = if fixture == "__director" {
                        previous.director.get(layer)
                    } else {
                        previous.content.get(fixture).and_then(|v| v.get(layer))
                    } {
                        for (key, state) in &self.nodes {
                            let prefix = format!("{fixture}/{layer}/");
                            if let Some(id) = key.strip_prefix(&prefix).and_then(|s| s.parse().ok())
                            {
                                let current = stack.root.find(id);
                                let before = old.root.find(id);
                                let retained_motion = current.zip(before).is_some_and(|(a, b)| {
                                    a.behavior == b.behavior
                                        && matches!(
                                            a.behavior.as_str(),
                                            "Create.Value.Random"
                                                | "Create.Position.Random"
                                                | crate::recipes::BOUNDS
                                                | "Modify.Value.RandomizeTrigger"
                                        )
                                        && a.children == b.children
                                        && a.drivers == b.drivers
                                        && a.properties.get("Seed") == b.properties.get("Seed")
                                });
                                let retained_driver_range =
                                    current.zip(before).is_some_and(|(a, b)| {
                                        a.behavior == b.behavior
                                            && a.properties == b.properties
                                            && a.children == b.children
                                            && a.drivers == b.drivers
                                            && a.bypassed == b.bypassed
                                    });
                                let retained_native = current.zip(before).is_some_and(|(a, b)| {
                                    a.behavior == b.behavior
                                        && crate::native::supported(&a.behavior)
                                        && a.properties.get("Effect") == b.properties.get("Effect")
                                        && a.properties.get("Seed") == b.properties.get("Seed")
                                });
                                let retained_spatial = current.zip(before).is_some_and(|(a, b)| {
                                    a.behavior == b.behavior
                                        && matches!(
                                            a.behavior.as_str(),
                                            crate::spatial::FIRE | crate::spatial::SPARKS
                                        )
                                });
                                let retained_sample = current.zip(before).is_some_and(|(a, b)| {
                                    a.behavior == "Modify.SampleAndHold" && b.behavior == a.behavior
                                });
                                if current == before
                                    || retained_sample
                                    || retained_spatial
                                    || retained_motion
                                    || retained_native
                                    || current.zip(before).is_some_and(|(a, b)| {
                                        a.behavior == b.behavior
                                            && a.properties == b.properties
                                            && a.bypassed == b.bypassed
                                            && a.children == b.children
                                            && a.drivers
                                                .iter()
                                                .any(|(k, d)| b.drivers.get(k) == Some(d))
                                    })
                                    || retained_driver_range
                                {
                                    let mut state = state.clone();
                                    if let Some(node) = current {
                                        state.driven.retain(|key, _| {
                                            node.drivers.contains_key(key)
                                                && before.and_then(|old| old.drivers.get(key))
                                                    == node.drivers.get(key)
                                        });
                                    }
                                    preserve.insert(key.clone(), state);
                                }
                            }
                        }
                    }
                }
            }
        }
        for (key, state) in &self.nodes {
            if key.contains("@plugin/") {
                let mut path = key.split('/');
                let fixture = path.next().unwrap_or("");
                let layer = path.next().and_then(|s| s.parse::<usize>().ok());
                let owner = path
                    .next()
                    .and_then(|s| s.split('@').next())
                    .and_then(|s| s.parse::<u64>().ok());
                fn roots<'a>(
                    p: &'a Project,
                    fixture: &str,
                    layer: Option<usize>,
                ) -> Option<&'a crate::model::Stack> {
                    if fixture == "__director" {
                        p.director.get(layer.unwrap_or(99)).and_then(Option::as_ref)
                    } else {
                        p.content
                            .get(fixture)
                            .and_then(|v| v.get(layer.unwrap_or(99)))
                            .and_then(Option::as_ref)
                    }
                }
                if let (Some(before), Some(current), Some(owner)) = (
                    roots(&previous, fixture, layer),
                    roots(&draft, fixture, layer),
                    owner,
                ) {
                    if before
                        .root
                        .find(owner)
                        .zip(current.root.find(owner))
                        .is_some_and(|(a, b)| a.behavior == b.behavior)
                    {
                        preserve.insert(key.clone(), state.clone());
                    }
                }
            }
        }
        self.nodes = if reset_runtime {
            self.performance_gains.clear();
            self.performance_parameters.clear();
            HashMap::new()
        } else {
            preserve
        };
        if record_history || reset_runtime {
            self.clear_color_preview();
        }
        if record_history {
            self.undo.push((Arc::new(previous), self.scripts.clone()));
        }
        if self.undo.len() > 128 {
            self.undo.remove(0);
        }
        if record_history {
            self.redo.clear();
        }
        self.debug_focus = self
            .debug_focus
            .take()
            .filter(|t| debug_node(&draft, t).is_some());
        self.project = draft;
        self.scripts = scripts;
        self.revision += 1;
        Ok(())
    }
    pub fn tick(&mut self, dt: f64) {
        scenic::with_plugins(self.plugins.clone(), || self.tick_inner(dt));
    }
    pub(crate) fn show_time(&self) -> f64 {
        self.time
    }

    pub(crate) fn adopt_playback_transitions(&mut self) {
        use crate::native::actions::Action;
        let commands = self
            .last
            .actions
            .values()
            .filter_map(|action| match action {
                Action::Adopt {
                    fixture,
                    layer,
                    node,
                    child,
                } => Some(Command::AdoptNode {
                    fixture: fixture.clone(),
                    layer: *layer,
                    node: *node,
                    child: *child,
                }),
                _ => None,
            })
            .collect::<Vec<_>>();
        for command in commands {
            let _ = self.update_installation_preview(command);
        }
    }

    fn advance_show(&mut self, dt: f64) {
        let mut playback = std::mem::take(&mut self.playback);
        if let Some((stage, targets, release)) = playback.advance(self, dt) {
            if !self.blackout && self.last.channel_test.is_none() && self.debug_focus.is_none() {
                self.authored_last = Some(self.last.clone());
                let dimming = self.dimming_status().level;
                for (live, staged) in self.last.fixtures.iter_mut().zip(&stage.last.fixtures) {
                    let fixture = &live.fixture;
                    if !targets.contains(&fixture.id) || fixture.id != staged.fixture.id {
                        continue;
                    }
                    // A cue can reuse authored node IDs. Keep its running progress
                    // visible without overwriting the authored inspection trace.
                    for (key, node) in &staged.nodes {
                        if node.progress.is_some() {
                            live.nodes.insert(format!("show/{key}"), node.clone());
                        }
                    }
                    live.result =
                        crate::native::actions::blend(&staged.result, &live.result, release);
                    let gain = self
                        .performance_gains
                        .get(&fixture.id)
                        .map_or(1., |gain| gain.value(self.time));
                    let bytes = crate::output_design::encode(
                        &self.project,
                        fixture,
                        &live.result,
                        false,
                        dimming * gain,
                    );
                    if let Ok(spans) = crate::output_patch::spans(&self.project, fixture) {
                        if spans.is_empty() {
                            self.last
                                .unpatched_preview
                                .insert(fixture.id.clone(), bytes);
                            continue;
                        }
                        let universes = if fixture.output.is_empty() {
                            &mut self.last.universes
                        } else {
                            self.last
                                .destination_universes
                                .entry(fixture.output.clone())
                                .or_default()
                        };
                        crate::output_patch::write(universes, &spans, &bytes);
                    }
                }
            }
        }
        self.playback = playback;
    }
    fn tick_inner(&mut self, dt: f64) {
        self.gestures.prune(self.revision);
        self.update_timeline(dt.clamp(0., 0.25));
        if let Some(authored) = self.authored_last.take() {
            self.last = authored;
        }
        let started = crate::clock::Instant::now();
        if !self.paused {
            self.time += dt.clamp(0., 0.25)
        }
        self.prune_performance();
        self.frame += 1;
        let mut lighting = crate::lighting::Frame::default();
        let mut spatial = crate::spatial::Frame::probe(&self.project);
        fn has_lighting(n: &Node, plugins: &crate::plugins::Registry) -> bool {
            (n.behavior.starts_with("Light.")
                || (n.behavior == "Create.Color.Pixel.Distance"
                    && (n.drivers.contains_key("Mode")
                        || n.properties.get("Mode").and_then(scenic::number) == Some(2.)))
                || n.behavior.starts_with("Spatial.System.")
                || n.behavior.starts_with("Spatial.Emit.")
                || n.behavior.starts_with("Spatial.Sample."))
                || n.children
                    .iter()
                    .chain(n.drivers.values())
                    .any(|n| has_lighting(n, plugins))
                || plugins
                    .component(&n.behavior)
                    .is_some_and(|c| c.enabled && has_lighting(&c.root, plugins))
        }
        if self
            .project
            .content
            .values()
            .flatten()
            .flatten()
            .any(|s| has_lighting(&s.root, &self.plugins))
        {
            // Probe on cloned state: each actual generator/driver advances only once.
            let mut probe_nodes = self.nodes.clone();
            let probe = self.evaluate_scene(
                &mut probe_nodes,
                &lighting,
                &mut crate::inspection::Capture::default(),
                &spatial,
                started,
            );
            spatial = spatial.finish(
                &probe,
                &mut self.nodes,
                self.time,
                if self.paused { 0. } else { dt.clamp(0., 0.25) },
            );
            lighting.emitters = probe.emitters;
            lighting.rotations = probe
                .fixtures
                .iter()
                .map(|f| {
                    (
                        f.fixture.id.clone(),
                        f.result.rotation.unwrap_or(f.fixture.rotation),
                    )
                })
                .collect();
            lighting.positions = probe
                .fixtures
                .iter()
                .map(|f| {
                    (
                        f.fixture.id.clone(),
                        f.result.position.unwrap_or(f.fixture.position),
                    )
                })
                .collect();
        }
        let mut nodes = std::mem::take(&mut self.nodes);
        let mut capture =
            crate::inspection::Capture::new(std::mem::take(&mut self.inspection_pending));
        let mut snap = self.evaluate_scene(&mut nodes, &lighting, &mut capture, &spatial, started);
        if !capture.targets.is_empty() {
            self.inspection_frame.frame = self.frame;
            self.inspection_frame.revision = self.revision;
            self.inspection_frame
                .blocks
                .retain(|b| b.revision == self.revision);
            for mut block in capture.blocks {
                block.frame = self.frame;
                block.revision = self.revision;
                self.inspection_frame
                    .blocks
                    .retain(|b| b.target != block.target);
                self.inspection_frame.blocks.push(block);
            }
            let excess = self
                .inspection_frame
                .blocks
                .len()
                .saturating_sub(crate::inspection::MAX_TARGETS);
            self.inspection_frame.blocks.drain(..excess);
        }
        self.nodes = nodes;
        snap.diagnostics.extend(spatial.diagnostics);
        snap.evaluation_us = started.elapsed().as_micros() as u64;
        self.last = snap;
        if self.playback.is_active() {
            self.advance_show(dt);
        }
    }
    pub fn set_dimming_clock(
        &mut self,
        control: crate::dimming_clock::Control,
    ) -> Result<crate::dimming_clock::Status> {
        self.dimming_clock
            .control_at(control, crate::clock::Instant::now())?;
        Ok(self.dimming_status())
    }
    pub fn dimming_status(&self) -> crate::dimming_clock::Status {
        self.dimming_clock.status_at(
            self.inputs.clock_seconds,
            &self.project.dimming,
            crate::clock::Instant::now(),
        )
    }
    pub fn request_inspection(
        &mut self,
        targets: Vec<DebugFocus>,
    ) -> Result<crate::inspection::Frame> {
        if targets.len() > crate::inspection::MAX_TARGETS {
            return Err("At most 256 inspected blocks".into());
        }
        for target in &targets {
            debug_node(&self.project, target).ok_or("Inspected block no longer exists")?;
        }
        let mut pending = self.inspection_pending.clone();
        for target in &targets {
            if !pending.contains(target) {
                pending.push(target.clone());
            }
        }
        if pending.len() > crate::inspection::MAX_TARGETS {
            return Err("Inspection queue is full; retry shortly".into());
        }
        self.inspection_pending = pending;
        Ok(crate::inspection::Frame {
            frame: self.inspection_frame.frame,
            revision: self.inspection_frame.revision,
            blocks: self
                .inspection_frame
                .blocks
                .iter()
                .filter(|b| {
                    b.revision == self.revision
                        && self.frame.saturating_sub(b.frame) <= 120
                        && (targets.is_empty() || targets.contains(&b.target))
                })
                .cloned()
                .collect(),
        })
    }

    fn evaluate_scene(
        &self,
        nodes: &mut HashMap<String, NodeState>,
        lighting: &crate::lighting::Frame,
        capture: &mut crate::inspection::Capture,
        spatial: &crate::spatial::Frame,
        now: crate::clock::Instant,
    ) -> Snapshot {
        let sources = crate::bindings::macros::Sources::new(&self.project, &self.gestures);
        let dimming_level = self.dimming_status().level;
        let mut snap = Snapshot {
            debug_focus: self.debug_focus.clone(),
            frame: self.frame,
            revision: self.revision,
            evaluated_revision: Some(self.revision),
            plugin_generation: self.plugins.state.generation,
            time: self.time,
            paused: self.paused,
            blackout: self.blackout,
            can_undo: !self.undo.is_empty(),
            can_redo: !self.redo.is_empty(),
            ..Snapshot::default()
        };
        // Match the native live-object ordering: earlier fixtures publish this tick;
        // later fixtures retain their previous evaluated Position, with setup fallback.
        let mut pixel_budget = crate::pixel_extension::Budget::default();
        let mut live_positions = crate::scene::LivePoses::new(&self.project.scene, &self.last);
        let mut live_layers: BTreeMap<String, Vec<Bank>> = self
            .last
            .fixtures
            .iter()
            .map(|f| (f.fixture.id.clone(), f.layers.clone()))
            .collect();
        for (index, fixture) in self.project.fixtures.iter().enumerate() {
            let mut effective_fixture = fixture.clone();
            if let Some(positions) = self.inputs.pixels.get(&fixture.id) {
                effective_fixture.pixel_positions = positions.clone();
            }
            let fixture = &effective_fixture;
            let layers = &self.project.content[&fixture.id];
            let mut higher = Vec::new();
            let mut results = vec![Bank::default(); layers.len()];
            let mut trace = BTreeMap::new();
            for layer in (0..layers.len()).rev() {
                let result = if let Some(stack) = layers[layer].as_ref().filter(|s| s.enabled) {
                    let mut ctx = Context {
                        now,
                        fixture,
                        sources: &sources,
                        host: &self.inputs,
                        frame: self.frame,
                        prior: &self.last,
                        pixel_runtime: self.pixel_runtime.as_deref(),
                        pixel_budget: &mut pixel_budget,
                        pixel_providers: Vec::new(),
                        index,
                        layer,
                        lighting,
                        spatial,
                        fixtures: &self.project.fixtures,
                        live_positions: &live_positions,
                        live_layers: &live_layers,
                        time: self.time,
                        higher: &higher,
                        prefix: format!("{}/{layer}", fixture.id),
                        nodes,
                        scripts: &self.scripts,
                        script_engine: &self.script_engine,
                        color_preview: &self.color_preview,
                        performance_parameters: &self.performance_parameters,
                        trims: crate::live::bind(&self.trims, &fixture.id, layer, &stack.root),
                        plugins: self.plugins.clone(),
                        parameters: Vec::new(),
                        plugin_inputs: Vec::new(),
                        bindings: Vec::new(),
                        diagnostics: &mut snap.diagnostics,
                        trace: &mut trace,
                        capture,
                        budget: 4096,
                    };
                    evaluate(&stack.root, &mut ctx)
                } else {
                    Bank::default()
                };
                results[layer] = result.clone();
                higher.insert(0, result);
            }
            for bank in &results {
                snap.actions.extend(bank.actions.clone());
                for emitter in bank.emitters.iter().filter(|_| {
                    self.debug_focus
                        .as_ref()
                        .is_none_or(|t| t.fixture != fixture.id)
                }) {
                    if snap.emitters.len() < 1024
                        && !snap.emitters.iter().any(|e| {
                            e.fixture == emitter.fixture
                                && e.layer == emitter.layer
                                && e.node == emitter.node
                        })
                    {
                        snap.emitters.push(emitter.clone());
                    }
                }
            }
            live_layers.insert(fixture.id.clone(), results.clone());
            let result = if let Some(t) = self
                .debug_focus
                .as_ref()
                .filter(|t| t.fixture == fixture.id)
            {
                trace
                    .get(&format!("{}/{}", t.layer, t.node))
                    .cloned()
                    .unwrap_or_default()
            } else {
                results[0].clone()
            };
            if self
                .debug_focus
                .as_ref()
                .is_some_and(|t| t.fixture == fixture.id)
            {
                for emitter in &result.emitters {
                    if snap.emitters.len() < 1024
                        && !snap.emitters.iter().any(|e| {
                            e.fixture == emitter.fixture
                                && e.layer == emitter.layer
                                && e.node == emitter.node
                        })
                    {
                        snap.emitters.push(emitter.clone());
                    }
                }
            }
            live_positions.publish(&self.project.fixtures[index].id, &result);
            let bytes = crate::output_design::encode(
                &self.project,
                fixture,
                &result,
                self.blackout,
                dimming_level
                    * self
                        .performance_gains
                        .get(&fixture.id)
                        .map_or(1., |gain| gain.value(self.time)),
            );
            match crate::output_patch::spans(&self.project, fixture) {
                Ok(spans) if spans.is_empty() => {
                    snap.unpatched_preview.insert(fixture.id.clone(), bytes);
                }
                Ok(spans) => {
                    let universes = if fixture.output.is_empty() {
                        &mut snap.universes
                    } else {
                        snap.destination_universes
                            .entry(fixture.output.clone())
                            .or_default()
                    };
                    crate::output_patch::write(universes, &spans, &bytes);
                }
                Err(error) => snap.diagnostics.push(error),
            }
            snap.fixtures.push(FixtureSnapshot {
                fixture: fixture.clone(),
                result,
                layers: results,
                nodes: trace,
            });
        }
        self.project.scene.evaluate(&mut snap);
        // Director programs run after all fixture programs and contribute deferred actions.
        let mut director_fixture =
            self.project
                .fixtures
                .first()
                .cloned()
                .unwrap_or_else(|| Fixture {
                    output: String::new(),
                    marker_color: None,
                    dmx_model: None,
                    id: "__director".into(),
                    name: "Director".into(),
                    position: [0.; 3],
                    groups: vec![],
                    model: FixtureModel::Dimmer,
                    universe: 0,
                    address: 1,
                    dimmer: 1.,
                    setup_channel: None,
                    rotation: [0.; 3],
                    pixel_positions: vec![[0.; 3]],
                    pixel_reverse: false,
                });
        {
            let fixture = &mut director_fixture;
            fixture.id = "__director".into();
            let mut higher = Vec::new();
            snap.director = vec![Bank::default(); self.project.director.len()];
            let mut trace = BTreeMap::new();
            for layer in (0..self.project.director.len()).rev() {
                let result = if let Some(stack) =
                    self.project.director[layer].as_ref().filter(|s| s.enabled)
                {
                    let mut ctx = Context {
                        now,
                        fixture,
                        sources: &sources,
                        host: &self.inputs,
                        frame: self.frame,
                        prior: &self.last,
                        pixel_runtime: self.pixel_runtime.as_deref(),
                        pixel_budget: &mut pixel_budget,
                        pixel_providers: Vec::new(),
                        index: 0,
                        layer,
                        lighting,
                        spatial,
                        fixtures: &self.project.fixtures,
                        live_positions: &live_positions,
                        live_layers: &live_layers,
                        time: self.time,
                        higher: &higher,
                        prefix: format!("__director/{layer}"),
                        nodes,
                        scripts: &self.scripts,
                        script_engine: &self.script_engine,
                        color_preview: &self.color_preview,
                        performance_parameters: &self.performance_parameters,
                        trims: crate::live::bind(&self.trims, &fixture.id, layer, &stack.root),
                        plugins: self.plugins.clone(),
                        parameters: Vec::new(),
                        plugin_inputs: Vec::new(),
                        bindings: Vec::new(),
                        diagnostics: &mut snap.diagnostics,
                        trace: &mut trace,
                        capture,
                        budget: 4096,
                    };
                    evaluate(&stack.root, &mut ctx)
                } else {
                    Bank::default()
                };
                snap.actions.extend(result.actions.clone());
                snap.director[layer] = result.clone();
                higher.insert(0, result);
            }
            snap.director_nodes = trace;
        }
        for emitter in &mut snap.emitters {
            if emitter.follows_fixture {
                if let Some(position) = snap
                    .fixtures
                    .iter()
                    .find(|f| f.fixture.id == emitter.fixture)
                    .map(|f| f.result.position.unwrap_or(f.fixture.position))
                {
                    emitter.position = position;
                }
            }
        }
        snap.channel_test = crate::dmx_test::apply_at(
            &self.inputs.channel_test,
            &mut snap.universes,
            self.blackout,
            crate::clock::Instant::now(),
        );
        snap
    }
}
fn layers_mut<'a>(p: &'a mut Project, fixture: &str) -> Result<&'a mut Vec<Option<Stack>>> {
    if fixture == "__director" {
        Ok(&mut p.director)
    } else {
        p.content
            .get_mut(fixture)
            .ok_or_else(|| "Unknown fixture".into())
    }
}
fn root_mut<'a>(p: &'a mut Project, fixture: &str, layer: usize) -> Result<&'a mut Node> {
    if fixture == "__director" {
        return p
            .director
            .get_mut(layer)
            .and_then(Option::as_mut)
            .map(|s| &mut s.root)
            .ok_or_else(|| "Missing director layer".into());
    }
    p.content
        .get_mut(fixture)
        .and_then(|v| v.get_mut(layer))
        .and_then(Option::as_mut)
        .map(|s| &mut s.root)
        .ok_or_else(|| "Missing fixture, layer or program".into())
}
fn target<'a>(p: &'a mut Project, fixture: &str, layer: usize, id: u64) -> Result<&'a mut Node> {
    root_mut(p, fixture, layer)?
        .find_mut(id)
        .ok_or_else(|| "Node does not exist".into())
}
fn fixture_mut<'a>(p: &'a mut Project, id: &str) -> Result<&'a mut Fixture> {
    p.fixtures
        .iter_mut()
        .find(|f| f.id == id)
        .ok_or_else(|| "Unknown fixture".into())
}
fn apply_content(p: &mut Project, entries: Vec<ContentEntry>, duration: f64) -> Result<()> {
    if !duration.is_finite() || duration < 0. {
        return Err("Fade duration must be finite and nonnegative".into());
    }
    let mut seen = std::collections::HashSet::new();
    for entry in entries {
        if entry.layer >= MAX_LAYERS || !seen.insert((entry.fixture.clone(), entry.layer)) {
            return Err("Invalid or duplicate content target".into());
        }
        let layers = layers_mut(p, &entry.fixture)?;
        layers.resize_with(layers.len().max(entry.layer + 1), || None);
        let previous = &mut layers[entry.layer];
        *previous = entry
            .stack
            .map(|next| crate::native::actions::transitioned(previous.as_ref(), next, duration));
    }
    Ok(())
}

fn edit(p: &mut Project, c: Command, depth: usize) -> Result<()> {
    if depth > 8 {
        return Err("Command nesting exceeds limit".into());
    }
    match c {
        Command::Parameter { edit } => crate::parameters::apply(p, edit)?,
        Command::SetNodeBypassed {
            fixture,
            layer,
            node,
            bypassed,
        } => target(p, &fixture, layer, node)?.bypassed = bypassed,
        Command::ImportProject { json } => {
            if depth != 0 {
                return Err("Project import must be a standalone command".into());
            }
            let mut project: Project =
                serde_json::from_value(crate::migrations::parse(json.as_bytes())?)
                    .map_err(|e| e.to_string())?;
            project.output.enabled = false;
            *p = project;
        }
        Command::ReplaceProject { project } => {
            if depth != 0 {
                return Err("Project replacement must be a standalone command".into());
            }
            *p = *project;
        }
        Command::AdoptNode {
            fixture,
            layer,
            node,
            child,
        } => {
            let owner = target(p, &fixture, layer, node)?;
            if owner.behavior != "Transition.Fade" || owner.bypassed {
                return Err("Transition adoption target changed".into());
            }
            let replacement = owner
                .children
                .get(1)
                .filter(|n| n.id == child)
                .cloned()
                .ok_or("Transition adoption target changed")?;
            *target(p, &fixture, layer, node)? = replacement;
        }
        Command::ReplaceChildren {
            fixture,
            layer,
            node,
            mut children,
        } => {
            let mut next = root_mut(p, &fixture, layer)?.max_id() + 1;
            for child in &mut children {
                child.reidentify(&mut next);
            }
            target(p, &fixture, layer, node)?.children = children;
        }
        Command::SetDimming { timeline } => p.dimming = timeline,
        Command::SetScene { scene } => {
            p.scene = *scene;
            p.project_scene()?;
        }
        Command::SetAuthoring { mut authoring } => {
            if let Some(id) = crate::project_folder::project_id(p) {
                let a = authoring.get_or_insert_with(|| crate::model::Authoring {
                    version: 1,
                    palette: None,
                    show: None,
                    led: None,
                    extra: Default::default(),
                });
                a.extra.insert("schema_project_id".into(), json!(id));
            } else if let Some(a) = &mut authoring {
                a.extra.remove("schema_project_id");
            }
            p.authoring = authoring;
        }
        Command::UpsertDmxModel { id, model } => {
            p.dmx_models.insert(id, model);
        }
        Command::RemoveDmxModel { id } => {
            if p.fixtures
                .iter()
                .any(|f| f.dmx_model.as_deref() == Some(&id))
            {
                return Err("DMX model is in use".into());
            }
            p.dmx_models.remove(&id);
        }
        Command::MoveFixture { fixture, position } => fixture_mut(p, &fixture)?.position = position,
        Command::SetDimmer { fixture, value } => fixture_mut(p, &fixture)?.dimmer = value,
        Command::SetFixture { fixture } => {
            let id = fixture.id.clone();
            *fixture_mut(p, &id)? = fixture;
        }
        Command::AddFixture { fixture } => {
            p.content.insert(fixture.id.clone(), vec![None, None, None]);
            p.fixtures.push(fixture)
        }
        Command::RemoveFixture { fixture } => {
            fixture_mut(p, &fixture)?;
            p.fixtures.retain(|f| f.id != fixture);
            p.content.remove(&fixture);
        }
        Command::AddLayer { fixture } => {
            let layers = layers_mut(p, &fixture)?;
            if layers.len() >= MAX_LAYERS {
                return Err("Layer limit reached (32)".into());
            }
            layers.push(None);
        }
        Command::SetLayerEnabled {
            fixture,
            layer,
            enabled,
        } => {
            layers_mut(p, &fixture)?
                .get_mut(layer)
                .and_then(Option::as_mut)
                .ok_or("Layer has no program")?
                .enabled = enabled;
        }
        Command::ReplaceLayer {
            fixture,
            layer,
            stack,
        } => {
            if fixture == "__director" {
                *p.director.get_mut(layer).ok_or("Layer does not exist")? = stack;
            } else {
                fixture_mut(p, &fixture)?;
                *p.content
                    .get_mut(&fixture)
                    .and_then(|v| v.get_mut(layer))
                    .ok_or("Layer does not exist")? = stack;
            }
        }
        Command::ApplyContent { entries } => apply_content(p, entries, 0.)?,
        Command::FadeContent { entries, duration } => apply_content(p, entries, duration)?,
        Command::SetProperty {
            fixture,
            layer,
            node,
            key,
            value,
        } => {
            let n = target(p, &fixture, layer, node)?;
            if scenic::has_effects(&n.behavior) && key == "Effect" {
                return Err("Use SetWledEffect to switch WLED profiles".into());
            }
            if crate::recipes::parameter(&n.behavior, &key) {
                if value.is_null() {
                    // A later field with the same script name must not inherit
                    // the removed endpoint's public assignment.
                    let root = root_mut(p, &fixture, layer)?;
                    crate::parameters::forget_property(root, node, &key);
                    let n = root.find_mut(node).ok_or("Missing script node")?;
                    n.properties.remove(&key);
                    n.drivers.remove(&key);
                    n.driver_ranges.remove(&key);
                } else {
                    n.properties.insert(key, value);
                }
                return Ok(());
            }
            if !scenic::node_defaults(n)?.contains_key(&key) {
                return Err("Unknown property".into());
            }
            n.properties.insert(key, value);
        }
        Command::SetWledEffect {
            fixture,
            layer,
            node,
            effect,
        } => {
            scenic::switch_effect(target(p, &fixture, layer, node)?, &effect)?;
        }
        Command::SetVectorRange {
            fixture,
            layer,
            node,
            key,
            range,
        } => {
            let n = target(p, &fixture, layer, node)?;
            if !n.drivers.contains_key(&key)
                || crate::recipes::vector_axes(&scenic::node_defaults(n)?, &key).is_none()
            {
                return Err("Attach a whole vector driver first".into());
            }
            if let Some(range) = range {
                n.vector_ranges.insert(key, range);
            } else {
                n.vector_ranges.remove(&key);
            }
        }
        Command::SetDriverRange {
            fixture,
            layer,
            node,
            key,
            range,
        } => {
            let owner = target(p, &fixture, layer, node)?;
            if !owner.drivers.contains_key(&key) {
                return Err("Attach a driver before setting its endpoints".into());
            }
            owner.driver_ranges.insert(key, range);
        }
        Command::ClearDriverRange {
            fixture,
            layer,
            node,
            key,
        } => {
            let owner = target(p, &fixture, layer, node)?;
            if !owner.drivers.contains_key(&key) {
                return Err("Attach a driver before clearing its endpoints".into());
            }
            owner.driver_ranges.remove(&key);
        }
        Command::SetDriver {
            fixture,
            layer,
            node,
            key,
            driver,
        } => {
            let root = root_mut(p, &fixture, layer)?;
            let mut next = root.max_id() + 1;
            let n = root.find_mut(node).ok_or("Unknown node")?;
            if let Some(mut driver) = driver {
                driver.reidentify(&mut next);
                n.drivers.insert(key, driver);
            } else {
                n.drivers.remove(&key);
                n.driver_ranges.remove(&key);
                n.vector_ranges.remove(&key);
            }
        }
        Command::AddInput {
            index,
            fixture,
            layer,
            node,
            behavior,
        } => {
            let root = root_mut(p, &fixture, layer)?;
            let next = root.max_id() + 1;
            let target = root.find_mut(node).ok_or("Unknown node")?;
            let index = index.unwrap_or(target.children.len());
            if index > target.children.len() {
                return Err("Invalid input index".into());
            }
            target
                .children
                .insert(index, scenic::new_node(&behavior, next)?);
        }
        Command::WrapNode {
            fixture,
            layer,
            node,
            behavior,
        } => {
            let root = root_mut(p, &fixture, layer)?;
            let next = root.max_id() + 1;
            let n = root.find_mut(node).ok_or("Unknown node")?;
            let mut wrapper = scenic::new_node(&behavior, next)?;
            wrapper.children.push(n.clone());
            *n = wrapper;
        }
        Command::MoveNode {
            fixture,
            layer,
            node,
            target,
            branch,
            below,
        } => {
            let root = root_mut(p, &fixture, layer)?;
            if root.id == node {
                return Err("The attached root cannot be moved; wrap it instead".into());
            }
            let source = root.find(node).ok_or("Source node missing")?;
            if source.find(target).is_some() || root.find(target).is_none() {
                return Err("Invalid target or cycle-forming move".into());
            }
            fn detach(n: &mut Node, id: u64, branch: bool) -> Result<Option<Node>> {
                if let Some(index) = n.children.iter().position(|c| c.id == id) {
                    let mut moving = n.children.remove(index);
                    if !branch {
                        n.children.splice(index..index, moving.children.drain(..));
                    }
                    return Ok(Some(moving));
                }
                let driver_key = n
                    .drivers
                    .iter()
                    .find(|(_, driver)| driver.id == id)
                    .map(|(key, _)| key.clone());
                if let Some(key) = driver_key {
                    let mut moving = n.drivers.remove(&key).ok_or("Driver disappeared")?;
                    if !branch {
                        if moving.children.len() > 1 {
                            return Err(
                                "A driver root with multiple inputs must move as a branch".into()
                            );
                        }
                        if let Some(child) = moving.children.pop() {
                            n.drivers.insert(key.clone(), child);
                        }
                    }
                    if !n.drivers.contains_key(&key) {
                        n.driver_ranges.remove(&key);
                        n.vector_ranges.remove(&key);
                    }
                    return Ok(Some(moving));
                }
                for child in n.children.iter_mut().chain(n.drivers.values_mut()) {
                    if let Some(moving) = detach(child, id, branch)? {
                        return Ok(Some(moving));
                    }
                }
                Ok(None)
            }
            let mut moving = detach(root, node, branch)?.ok_or("Source node missing")?;
            let target = root.find_mut(target).ok_or("Target disappeared")?;
            if below {
                std::mem::swap(target, &mut moving);
                target.children.push(moving);
            } else {
                target.children.push(moving);
            }
        }
        Command::DeleteNode {
            fixture,
            layer,
            node,
            branch,
        } => {
            let root = root_mut(p, &fixture, layer)?;
            if root.id == node {
                if branch || root.children.is_empty() {
                    edit(
                        p,
                        Command::ReplaceLayer {
                            fixture,
                            layer,
                            stack: None,
                        },
                        depth + 1,
                    )?;
                } else if root.children.len() == 1 {
                    *root = root.children.remove(0);
                } else {
                    return Err(
                        "Root has multiple children; remove the branch or its inputs".into(),
                    );
                }
            } else {
                fn remove(n: &mut Node, id: u64, branch: bool) -> bool {
                    if let Some(i) = n.children.iter().position(|c| c.id == id) {
                        let mut child = n.children.remove(i);
                        if !branch {
                            n.children.splice(i..i, child.children.drain(..));
                        }
                        return true;
                    }
                    for c in n.children.iter_mut().chain(n.drivers.values_mut()) {
                        if remove(c, id, branch) {
                            return true;
                        }
                    }
                    false
                }
                if !remove(root, node, branch) {
                    return Err("Node missing; remove drivers through the driver command".into());
                }
            }
        }
        Command::SetOutput { config } => p.output = config,
        Command::Batch { commands } => {
            if commands.len() > 512 {
                return Err("Too many batch commands".into());
            }
            for command in commands {
                edit(p, command, depth + 1)?
            }
        }
        _ => return Err("History and transport controls cannot be nested in a transaction".into()),
    }
    Ok(())
}
fn script_engine() -> rhai::Engine {
    let mut e = rhai::Engine::new();
    e.set_max_operations(2000)
        .set_max_call_levels(16)
        .set_max_expr_depths(32, 16)
        .set_max_string_size(4096)
        .set_max_array_size(128)
        .set_max_map_size(64);
    for (name, function) in [
        ("Sin", f64::sin as fn(f64) -> f64),
        ("Cos", f64::cos),
        ("Tan", f64::tan),
        ("Asin", f64::asin),
        ("Acos", f64::acos),
        ("Atan", f64::atan),
        ("Abs", f64::abs),
        ("Ceiling", f64::ceil),
        ("Floor", f64::floor),
        ("Exp", f64::exp),
        ("Log10", f64::log10),
        ("Sqrt", f64::sqrt),
        ("Round", f64::round),
        ("Truncate", f64::trunc),
    ] {
        e.register_fn(name, function);
    }
    e.register_fn("Pow", f64::powf)
        .register_fn("Min", f64::min)
        .register_fn("Max", f64::max)
        .register_fn("Log", f64::log)
        .register_fn(
            "If",
            |condition: bool, a: f64, b: f64| if condition { a } else { b },
        );
    e.disable_symbol("eval");
    e.on_print(|_| {});
    e.on_debug(|_, _, _| {});
    e
}
fn compile_scripts(p: &Project, e: &rhai::Engine) -> Result<HashMap<String, rhai::AST>> {
    fn walk(n: &Node, e: &rhai::Engine, out: &mut HashMap<String, rhai::AST>) -> Result<()> {
        if matches!(
            n.behavior.as_str(),
            "Script.Value" | "Script.Pixel" | "Create.Value.Expression"
        ) {
            let code = n
                .properties
                .get(if n.behavior == "Create.Value.Expression" {
                    "Expression"
                } else {
                    "Code"
                })
                .and_then(Value::as_str)
                .unwrap_or(if n.behavior == "Script.Pixel" {
                    "1.0"
                } else {
                    "input"
                });
            match e.compile(code) {
                Ok(ast) => {
                    out.insert(code.into(), ast);
                }
                Err(_)
                    if n.behavior == "Create.Value.Expression"
                        || n.properties.get("Keep Last") == Some(&Value::Bool(true)) => {}
                Err(error) => return Err(format!("Script compile: {error}")),
            }
        }
        for c in n.children.iter().chain(n.drivers.values()) {
            walk(c, e, out)?
        }
        Ok(())
    }
    let mut out = HashMap::new();
    for s in p
        .content
        .values()
        .chain(std::iter::once(&p.director))
        .flatten()
        .flatten()
    {
        walk(&s.root, e, &mut out)?
    }
    for component in scenic::active_plugins().components().filter(|c| c.enabled) {
        walk(&component.root, e, &mut out)?;
    }
    Ok(out)
}
struct Context<'a> {
    sources: &'a crate::bindings::macros::Sources<'a>,
    now: crate::clock::Instant,
    host: &'a crate::inputs::Inputs,
    frame: u64,
    prior: &'a Snapshot,
    pixel_runtime: Option<&'a dyn crate::pixel_extension::Runtime>,
    pixel_budget: &'a mut crate::pixel_extension::Budget,
    pixel_providers: Vec<String>,
    fixture: &'a Fixture,
    index: usize,
    layer: usize,
    lighting: &'a crate::lighting::Frame,
    spatial: &'a crate::spatial::Frame,
    fixtures: &'a [Fixture],
    live_positions: &'a crate::scene::LivePoses<'a>,
    live_layers: &'a BTreeMap<String, Vec<Bank>>,
    time: f64,
    higher: &'a [Bank],
    prefix: String,
    nodes: &'a mut HashMap<String, NodeState>,
    scripts: &'a HashMap<String, rhai::AST>,
    script_engine: &'a rhai::Engine,
    color_preview: &'a ColorPreview,
    performance_parameters: &'a crate::performance::Parameters,
    trims: crate::live::Bound<'a>,
    plugins: Arc<crate::plugins::Registry>,
    parameters: Vec<BTreeMap<String, Value>>,
    plugin_inputs: Vec<Bank>,
    bindings: Vec<Arc<crate::plugins::Bindings>>,
    diagnostics: &'a mut Vec<String>,
    trace: &'a mut BTreeMap<String, Bank>,
    capture: &'a mut crate::inspection::Capture,
    budget: usize,
}
fn script_pixel_colors(
    code: &str,
    color: [f64; 4],
    props: &BTreeMap<String, Value>,
    c: &Context<'_>,
) -> Option<Vec<[f64; 4]>> {
    let ast = c.scripts.get(code)?;
    let count = c
        .fixture
        .pixel_positions
        .len()
        .clamp(1, crate::model::MAX_PIXELS);
    let number = |value: &rhai::Dynamic| {
        value
            .as_float()
            .or_else(|_| value.as_int().map(|v| v as f64))
            .ok()
            .filter(|v| v.is_finite())
            .map(|v| v.clamp(0., 1.))
    };
    (0..count)
        .map(|pixel| {
            let mut scope = rhai::Scope::new();
            crate::recipes::bind(&mut scope, props);
            scope
                .push("t", c.time)
                .push("s", c.time)
                .push("input", 0.)
                .push("x", c.fixture.position[0])
                .push("y", c.fixture.position[1])
                .push("z", c.fixture.position[2])
                .push("index", c.index as f64)
                .push("count", c.fixtures.len() as f64)
                .push("pixel", pixel as f64)
                .push("u", pixel as f64 / (count - 1).max(1) as f64);
            let output = c
                .script_engine
                .eval_ast_with_scope::<rhai::Dynamic>(&mut scope, ast)
                .ok()?;
            if let Some(level) = number(&output) {
                return Some([
                    color[0] * level,
                    color[1] * level,
                    color[2] * level,
                    color[3],
                ]);
            }
            let channels = output.try_cast::<rhai::Array>()?;
            let [red, green, blue] = channels.as_slice() else {
                return None;
            };
            Some([number(red)?, number(green)?, number(blue)?, 1.])
        })
        .collect()
}

fn evaluate(n: &Node, c: &mut Context<'_>) -> Bank {
    if c.budget == 0 {
        c.diagnostics
            .push("Evaluation node budget exhausted".into());
        return Bank::default();
    }
    c.budget -= 1;
    let inputs: Vec<_> = n.children.iter().map(|n| evaluate(n, c)).collect();
    let mut bank = inputs.iter().cloned().fold(Bank::default(), Bank::merge);
    let incoming = (!c.prefix.contains("@plugin/")
        && c.capture.wants(&c.fixture.id, c.layer, n.id))
    .then(|| crate::inspection::Attributes::capture(&bank));
    if n.bypassed {
        if let Some(incoming) = incoming {
            c.capture.record(
                DebugFocus {
                    fixture: c.fixture.id.clone(),
                    layer: c.layer,
                    node: n.id,
                },
                incoming,
                &bank,
                true,
                BTreeMap::new(),
            );
        }
        if !c.prefix.contains("@plugin/") {
            c.trace
                .insert(format!("{}/{}", c.layer, n.id), bank.clone());
        }
        return bank;
    }

    let id = format!("{}/{}", c.prefix, n.id);
    let mut state = c.nodes.remove(&id).unwrap_or_default();
    let mut props = scenic::node_defaults(n).unwrap_or_default();
    props.extend(n.properties.clone());
    if !c.prefix.contains("@plugin/") {
        c.sources.gestures.property(n, &mut props);
    }
    props.extend(state.driven.clone());
    if !c.trims.is_empty() && !c.prefix.contains("@plugin/") {
        crate::live::apply(&c.trims, n, &mut props);
    }
    crate::recipes::apply_components(&mut props, &state.driven);
    if let Some(bindings) = c.bindings.last().and_then(|b| b.get(&n.id)) {
        for (key, name) in bindings {
            if let Some(value) = c.parameters.last().and_then(|p| p.get(name)) {
                props.insert(key.clone(), value.clone());
            }
        }
    }
    if let Some(colors) = c.color_preview.get(&id) {
        for (key, (behavior, color)) in colors {
            if behavior == &n.behavior {
                props.insert(key.clone(), color.clone());
            }
        }
    }
    if let Some(overrides) = c.performance_parameters.get(&id) {
        for (key, entry) in overrides {
            if entry.target.behavior == n.behavior {
                if let Some(authored) = props.get(key).and_then(scenic::number) {
                    props.insert(key.clone(), json!(entry.sample(c.time, authored)));
                }
            }
        }
    }
    if matches!(
        n.behavior.as_str(),
        crate::recipes::BOUNDS | "Create.Rotation.Timed"
    ) {
        let base = props.get("Speed").and_then(scenic::number).unwrap_or(0.5);
        let amount = props
            .get("Speed Audio")
            .and_then(scenic::number)
            .unwrap_or(0.);
        let level = c.host.audio.get(&0).map_or(0., |a| a.level);
        props.insert("Speed".into(), json!((base + level * amount).min(1.)));
    }
    let kernel = crate::native::families::kernel(&n.behavior, &props);
    let controls = crate::native::families::fields(kernel);
    if let Some(fields) = controls {
        props.retain(|k, _| k == "Mode" || fields.contains(k));
        let mode = props.get("Mode").and_then(scenic::number).unwrap_or(0.) as usize;
        if state.native.selection_mode.is_some_and(|prev| prev != mode) {
            state.native = Default::default();
        }
        state.native.selection_mode = Some(mode);
    }
    let num = |key: &str, default: f64| props.get(key).and_then(scenic::number).unwrap_or(default);
    match crate::native::specs().get(kernel).map(|s| s.basis.as_str()) {
        Some("first") => bank = inputs.first().cloned().unwrap_or_default(),
        Some("fresh") => bank = Bank::default(),
        _ => {}
    }
    let value = bank.value.unwrap_or(0.);
    match kernel {
        crate::spatial::FIRE
        | crate::spatial::SPARKS
        | crate::spatial::FUEL
        | crate::spatial::EMIT_SPARKS
        | crate::spatial::SAMPLE_FIRE
        | crate::spatial::SAMPLE_SPARKS => {
            c.spatial
                .evaluate(&id, &n.behavior, &props, c.fixture, &mut bank);
        }
        crate::pixel_extension::KEY => {
            let count = crate::native::pixels::count(&bank, c.fixture);
            let provider = c.pixel_providers.last().map(String::as_str).unwrap_or("");
            let operation = props.get("Operation").and_then(Value::as_str).unwrap_or("");
            let setting = |name| {
                c.parameters
                    .last()
                    .and_then(|parameters| parameters.get(name))
                    .or_else(|| props.get(name))
                    .and_then(Value::as_u64)
                    .unwrap_or(0)
            };
            let columns = setting("Columns");
            let audio_slot = setting("Audio slot");
            let delta = state.native.delta(c.time).min(0.25);
            let output = (|| {
                let parameters = c
                    .parameters
                    .last()
                    .ok_or("Pixel extension requires an installed component")?;
                let runtime = c
                    .pixel_runtime
                    .ok_or("Pixel extension runtime unavailable")?;
                let width = if columns == 0 {
                    count
                } else {
                    columns.min(513) as usize
                };
                if width > count
                    || !count.is_multiple_of(width)
                    || operation.is_empty()
                    || operation.len() > 80
                {
                    return Err("Invalid pixel extension geometry or operation".into());
                }
                let height = count / width;
                let state = state.external_pixels.as_ref().filter(|state| {
                    state.operation == operation && state.width == width && state.height == height
                });
                let input_colors = inputs
                    .iter()
                    .find_map(|bank| bank.colors.as_deref())
                    .or_else(|| {
                        c.plugin_inputs
                            .last()
                            .and_then(|bank| bank.colors.as_deref())
                    })
                    .unwrap_or(&[]);
                let frame = crate::pixel_extension::Frame {
                    protocol: 1,
                    operation,
                    width,
                    height,
                    time: c.time,
                    delta,
                    seed: id.bytes().fold(0x811c9dc5_u32, |hash, byte| {
                        (hash ^ u32::from(byte)).wrapping_mul(0x01000193)
                    }),
                    parameters,
                    audio: c
                        .host
                        .audio
                        .get(&(audio_slot.min(u64::from(u16::MAX)) as usize))
                        .map(Into::into),
                    input_colors,
                    state: state.map(|state| &state.value),
                };
                c.pixel_budget.draw(runtime, provider, &frame)
            })();
            match output {
                Ok((mut colors, saved)) => {
                    if c.fixture.pixel_reverse {
                        colors.reverse();
                    }
                    state.external_pixels = saved;
                    bank.colors = Some(colors);
                }
                Err(error) => {
                    c.diagnostics
                        .push(format!("{}: {provider}: {error}", c.fixture.name));
                    bank.colors = Some(vec![[0.; 4]; count]);
                }
            }
        }
        "Plugin.Input" => {
            bank = c.plugin_inputs.last().cloned().unwrap_or_else(|| {
                c.diagnostics
                    .push("Plugin.Input requires a component context".into());
                Bank::default()
            });
        }
        crate::bindings::macros::SOURCE => {
            bank.value = c.sources.value(n);
            if bank.value.is_none() {
                c.diagnostics.push(format!(
                    "Missing public parameter on node {} · repair the macro source",
                    n.id
                ));
            }
        }
        "Create.Value" => bank.value = Some(num("Value", 1.)),
        "Create.Position.Current" => bank.position = Some(c.fixture.position),
        "Modify.Position.Takeover" => {
            let name = props["Input"].as_str().unwrap_or("position");
            let now = c.now;
            let mut lease = c.host.position_takeovers.active_at(name, now).cloned();
            let min = scenic::vector(&props["Minimum"]).unwrap_or([-100.; 3]);
            let max = scenic::vector(&props["Maximum"]).unwrap_or([100.; 3]);
            if let Some(lease) = &mut lease {
                for i in 0..3 {
                    lease.position[i] =
                        lease.position[i].clamp(min[i].min(max[i]), min[i].max(max[i]));
                }
            }
            let automatic = bank.position.unwrap_or(c.fixture.position);
            let sample = state.takeover.sample_at(
                name,
                automatic,
                lease.as_ref(),
                num("Attack", 0.12).clamp(0., 10.),
                num("Release", 0.6).clamp(0., 10.),
                now,
            );
            bank.position = Some(sample.position);
            bank.channels.insert("Position takeover".into(), json!({"input":name,"phase":sample.phase,"owner":lease.as_ref().map(|l| &l.owner),"automatic_position":automatic,"position":sample.position}));
        }
        "Create.Position.XYZ" => bank.position = Some([num("X", 0.), num("Y", 0.), num("Z", 0.)]),
        "Create.Position.Bezier" | "Create.Value.Bezier" => {
            let t = crate::motion::progress(
                num("Progress", -1.),
                bank.value,
                c.time,
                num("Duration", 4.),
                props.get("Loop").and_then(Value::as_bool).unwrap_or(true),
                props
                    .get("Ping Pong")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
            );
            if n.behavior == "Create.Position.Bezier" {
                let points =
                    ["P0", "P1", "P2", "P3"].map(|k| scenic::vector(&props[k]).unwrap_or([0.; 3]));
                bank.position = Some(std::array::from_fn(|i| {
                    crate::motion::cubic(points.map(|p| p[i]), t)
                }));
            } else {
                bank.value = Some(crate::motion::cubic(
                    [
                        num("Start", 0.),
                        num("Control1", 0.),
                        num("Control2", 1.),
                        num("End", 1.),
                    ],
                    t,
                ));
            }
        }
        "Create.Value.Random" | "Create.Position.Random" => {
            let sample = state.motion.random(crate::motion::RandomParams {
                time: c.time,
                seed: crate::motion::seed(&id, num("Seed", 0.)),
                interval: num("Interval", 1.),
                filter: num("Filter Time", 1.),
                jitter: num("Randomness", 0.),
                paused: props.get("Pause").and_then(Value::as_bool).unwrap_or(false),
            });
            if n.behavior == "Create.Value.Random" {
                bank.value = Some(sample[0]);
            } else {
                let a = scenic::vector(&props["Minimum"]).unwrap_or([-1.; 3]);
                let b = scenic::vector(&props["Maximum"]).unwrap_or([1.; 3]);
                bank.position = Some(std::array::from_fn(|i| a[i] + sample[i] * (b[i] - a[i])));
            }
        }
        "Modify.Value.RandomizeTrigger" => {
            state.motion.init(crate::motion::seed(&id, num("Seed", 0.)));
            let high = value > 0.5;
            if high && !state.motion.trigger {
                state.motion.admitted = state.motion.draw() < num("Probability", 0.5).clamp(0., 1.);
            }
            state.motion.trigger = high;
            bank.value = Some(if high && state.motion.admitted {
                1.
            } else {
                0.
            });
        }
        crate::recipes::BOUNDS => {
            let group = props["Group"].as_str().unwrap_or("");
            if let Some((mut min, mut max)) = crate::lighting::group_bounds(c.fixtures, group) {
                let padding = num("Padding", 0.);
                for i in 0..3 {
                    min[i] -= padding;
                    max[i] += padding;
                }
                let mut position = std::array::from_fn(|i| (min[i] + max[i]) / 2.);
                match num("Motion", 0.) as u8 {
                    0 => {
                        let reverse = props["Reverse"].as_bool().unwrap_or(false);
                        let xyz = scenic::vector(&props["Coordinates"]).unwrap_or([0.5; 3]);
                        position = std::array::from_fn(|i| {
                            let t = if reverse { 1. - xyz[i] } else { xyz[i] };
                            min[i] + (max[i] - min[i]) * t
                        });
                    }
                    1 => {
                        let period = 100. - 99.5 * num("Speed", 0.5).clamp(0., 1.);
                        let dt = state.motion.delta(c.time);
                        state.motion.phase = (state.motion.phase + dt / period).rem_euclid(1.);
                        let t = if props["Reverse"].as_bool().unwrap_or(false) {
                            1. - state.motion.phase
                        } else {
                            state.motion.phase
                        };
                        let axis = (num("Axis", 0.) as usize).min(2);
                        position[axis] = min[axis] + (max[axis] - min[axis]) * t;
                    }
                    2 => {
                        let period = 100. - 99.8 * num("Speed", 0.5).clamp(0., 1.);
                        let filter = if props["Continuous"].as_bool().unwrap_or(true) {
                            period
                        } else {
                            0.
                        };
                        let sample = state.motion.random(crate::motion::RandomParams {
                            time: c.time,
                            seed: crate::motion::seed(&id, num("Seed", 0.)),
                            interval: period,
                            filter,
                            jitter: 0.,
                            paused: false,
                        });
                        position = std::array::from_fn(|i| min[i] + (max[i] - min[i]) * sample[i]);
                    }
                    _ => {}
                }
                bank.position = Some(position);
            } else {
                bank.position = None;
                c.diagnostics.push(format!(
                    "{} node {}: group '{}' has no fixtures",
                    c.fixture.name, n.id, group
                ));
            }
        }
        "Light.Emitter" => {
            if props["Enabled"].as_bool().unwrap_or(true) {
                let tint = crate::recipes::color(&props["Color"]).unwrap_or([1.; 4]);
                let input = bank
                    .colors
                    .as_ref()
                    .and_then(|c| c.first())
                    .copied()
                    .unwrap_or([1.; 4]);
                let color = std::array::from_fn(|i| input[i] * tint[i]);
                let intensity = num("Intensity", 1.).max(0.) * bank.value.unwrap_or(1.).max(0.);
                bank.emitters.push(crate::lighting::Emitter {
                    fixture: c.fixture.id.clone(),
                    node: if c.prefix.contains("@plugin/") {
                        use std::hash::{Hash, Hasher};
                        let mut hash = std::collections::hash_map::DefaultHasher::new();
                        id.hash(&mut hash);
                        hash.finish() | (1_u64 << 63)
                    } else {
                        n.id
                    },
                    layer: c.layer,
                    position: bank.position.unwrap_or(c.fixture.position),
                    follows_fixture: bank.position.is_none(),
                    direction: scenic::vector(&props["Direction"]).unwrap_or([0., -1., 0.]),
                    kind: num("Type", 0.) as u8,
                    color,
                    intensity: intensity * color[3],
                    range: num("Range", 10.).max(0.001),
                    falloff: num("Falloff", 2.).max(0.),
                    angle: num("Angle", 60.).clamp(0.001, 179.),
                    softness: num("Softness", 0.2).clamp(0., 1.),
                    width: num("Width", 2.).max(0.001),
                    height: num("Height", 2.).max(0.001),
                    two_sided: props["Two Sided"].as_bool().unwrap_or(false),
                    channel: props["Channel"].as_str().unwrap_or("default").to_owned(),
                });
                if bank.colors.is_none() {
                    bank.colors = Some(vec![[
                        color[0] * intensity,
                        color[1] * intensity,
                        color[2] * intensity,
                        color[3],
                    ]]);
                }
            }
        }
        "Light.Receiver" => {
            let point = bank
                .position
                .or_else(|| c.lighting.positions.get(&c.fixture.id).copied())
                .unwrap_or(c.fixture.position);
            let reference = bank
                .fixture_reference
                .take()
                .unwrap_or_else(|| props["Fixture"].as_str().unwrap_or("").to_owned());
            let channel = props["Channel"].as_str().unwrap_or("default");
            let include_self = props["Include Self"].as_bool().unwrap_or(false);
            let emitters: Vec<_> = c
                .lighting
                .emitters
                .iter()
                .filter(|emitter| {
                    let matches_reference = reference.is_empty()
                        || emitter.fixture == reference
                        || c.fixtures
                            .iter()
                            .any(|f| f.id == emitter.fixture && f.name == reference);
                    (include_self || emitter.fixture != c.fixture.id)
                        && (channel.is_empty() || emitter.channel == channel)
                        && matches_reference
                })
                .collect();
            let gain = num("Gain", 1.).max(0.);
            let sample = |point| {
                let mut rgb = [0.; 3];
                let mut received = 0.;
                for emitter in &emitters {
                    let amount = emitter.sample(point) * gain;
                    received += amount;
                    for (i, r) in rgb.iter_mut().enumerate() {
                        *r += emitter.color[i] * amount;
                    }
                }
                (received, [rgb[0], rgb[1], rgb[2], 1.])
            };
            if !reference.is_empty()
                && !c
                    .fixtures
                    .iter()
                    .any(|f| f.id == reference || f.name == reference)
            {
                c.diagnostics.push(format!(
                    "{} node {}: light fixture '{}' not found",
                    c.fixture.name, n.id, reference
                ));
            }
            let (received, color) = sample(point);
            bank.value = Some(received);
            let rotation = bank
                .rotation
                .or_else(|| c.lighting.rotations.get(&c.fixture.id).copied())
                .unwrap_or(c.fixture.rotation);
            let pixels = bank
                .pixel_positions
                .as_deref()
                .unwrap_or(&c.fixture.pixel_positions);
            bank.colors = Some(if pixels.is_empty() {
                vec![color]
            } else {
                pixels
                    .iter()
                    .take(crate::model::MAX_PIXELS)
                    .map(|local| sample(crate::lighting::world_point(*local, point, rotation)).1)
                    .collect()
            });
        }
        "Create.Color.Grayscale" => {
            let v = num("Value", 1.);
            bank.colors = Some(vec![
                [v, v, v, 1.];
                crate::native::pixels::count(&bank, c.fixture)
            ])
        }
        "Create.Color" => {
            let mut color = crate::recipes::color(&props["Color"]).unwrap_or([0., 0., 0., 1.]);
            if props.get("Dim by incoming value").and_then(Value::as_bool) == Some(true) {
                let dim = bank.value.unwrap_or(1.).clamp(0., 1.);
                for channel in &mut color[..3] {
                    *channel *= dim;
                }
            }
            bank.colors = Some(vec![color; crate::native::pixels::count(&bank, c.fixture)])
        }
        "Create.Layer.Above" => {
            bank = c
                .higher
                .get(num("Layer", 0.) as usize)
                .cloned()
                .unwrap_or_default()
        }
        "Create.Position" => {
            bank.position = Some(scenic::vector(&props["Position"]).unwrap_or([0.; 3]));
        }
        "Create.Reference.Fixture" => {
            bank.fixture_reference =
                Some(props["Fixture"].as_str().unwrap_or("Fixture").to_owned());
        }
        "Spatial.Distance" | "Create.Value.Distance" => {
            // A child reference takes precedence, then is consumed, as in native Schéma.
            let reference = bank.fixture_reference.take().unwrap_or_else(|| {
                props
                    .get("Fixture")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned()
            });
            let source = if props
                .get("Auto/Setup")
                .and_then(Value::as_bool)
                .unwrap_or(false)
            {
                c.fixture.position
            } else {
                bank.position
                    .unwrap_or_else(|| c.live_positions.position(c.fixture))
            };
            if reference.is_empty()
                && n.behavior == "Spatial.Distance"
                && props.get("Fixture Only") != Some(&Value::Bool(true))
            {
                let point = scenic::vector(&props["Position"]).unwrap_or([0.; 3]);
                bank.value = Some(distance(source, point));
            } else if let Some(target) = c
                .fixtures
                .iter()
                .find(|f| f.id == reference)
                .or_else(|| c.fixtures.iter().find(|f| f.name == reference))
            {
                let position = c.live_positions.position(target);
                bank.value = Some(distance(source, position));
            } else {
                bank.value = None;
                c.diagnostics.push(format!(
                    "{} node {}: referenced fixture '{}' not found",
                    c.fixture.name, n.id, reference
                ));
            }
        }
        "Spatial.Axis" => {
            let axis = (num("Axis", 0.) as usize).min(2);
            bank.value = Some(map(
                c.fixture.position[axis],
                num("Minimum", -5.),
                num("Maximum", 5.),
                0.,
                1.,
            ));
        }
        "Modify.Value.Invert" => bank.value = Some(1. - value),
        "Modify.Value.Clamp" => {
            let a = num("Minimum", 0.);
            let b = num("Maximum", 1.);
            bank.value = Some(value.clamp(a.min(b), a.max(b)))
        }
        "Modify.Value.MapTo" => {
            bank.value = Some(map(value, 0., 1., num("Minimum", 0.), num("Maximum", 1.)))
        }
        "Modify.Value.MapFromTo" => {
            bank.value = Some(map(
                value,
                num("Source Min", 0.),
                num("Source Max", 1.),
                num("Minimum", 0.),
                num("Maximum", 1.),
            ))
        }
        "Modify.Value.Steps" => {
            let steps = (num("Count", 4.) - 1.).max(1.);
            bank.value = Some((value * steps).round() / steps)
        }
        "Modify.Value.Integrate" => {
            if props.get("Reset").and_then(Value::as_bool).unwrap_or(false) {
                state.accumulator = 0.;
            } else if state.native.last_time != Some(c.time) {
                state.accumulator += value;
                state.accumulator = if props
                    .get("Wrap/Clamp")
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
                {
                    state.accumulator.clamp(0., 1.)
                } else {
                    state.accumulator.rem_euclid(1.)
                };
            }
            state.native.last_time = Some(c.time);
            bank.value = Some(state.accumulator)
        }
        "Modify.SampleAndHold" => {
            let sample = props
                .get("Sample")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            // Older sessions have the held bank but no explicit capture flag.
            if !state.sampled && state.held != Bank::default() {
                state.sampled = true;
            }
            if sample || (!state.sampled && bank != Bank::default()) {
                state.held = bank;
                state.sampled = true;
            }
            bank = state.held.clone()
        }
        "Filter.Manual" => {
            if !props.get("Open").and_then(Value::as_bool).unwrap_or(true) {
                bank = Bank::default()
            }
        }
        "Convert.Value.ToColor" => {
            let count = crate::native::pixels::count(&bank, c.fixture);
            bank.colors = Some(vec![[value, value, value, 1.]; count]);
        }
        "Modify.Color.Invert" => {
            if let Some(colors) = bank.colors.as_mut() {
                for color in colors {
                    for channel in color.iter_mut().take(3) {
                        *channel += (1. - 2. * *channel) * num("Value", 0.)
                    }
                }
            }
        }
        "Modify.Color.Dim" => {
            let amount = num("Value", 1.).clamp(0., 1.);
            if let Some(colors) = bank.colors.as_mut() {
                for color in colors {
                    for channel in color.iter_mut().take(3) {
                        *channel *= amount;
                    }
                }
            }
        }
        "Combine.Add" | "Combine.Multiply" => {
            if let Some(first) = inputs.first() {
                bank = first.clone();
                for next in inputs.iter().skip(1) {
                    if let Some(a) = bank.value.as_mut() {
                        let b =
                            next.value
                                .unwrap_or(if n.behavior == "Combine.Add" { 0. } else { 1. });
                        *a = if n.behavior == "Combine.Add" {
                            *a + b
                        } else {
                            *a * b
                        }
                    }
                    if let (Some(a), Some(b)) = (bank.colors.as_mut(), next.colors.as_ref()) {
                        a.truncate(a.len().min(b.len()));
                        for (a, b) in a.iter_mut().zip(b) {
                            for j in 0..4 {
                                a[j] = if n.behavior == "Combine.Add" {
                                    a[j] + b[j]
                                } else {
                                    a[j] * b[j]
                                }
                            }
                        }
                    }
                }
            }
        }
        "Combine.Merge" => {}
        "Script.Pixel" => {
            let code = props["Code"].as_str().unwrap_or("1.0");
            let color = crate::recipes::color(&props["Color"]);
            bank = Bank::default();
            bank.colors = color
                .ok()
                .and_then(|color| script_pixel_colors(code, color, &props, c));
            if bank.colors.is_none() {
                c.diagnostics.push(format!(
                    "{} node {}: pixel script failed, exceeded its budget or returned invalid RGB",
                    c.fixture.name, n.id
                ));
            }
        }
        "Script.Value" | "Create.Value.Expression" => {
            let code = props[if n.behavior == "Script.Value" {
                "Code"
            } else {
                "Expression"
            }]
            .as_str()
            .unwrap_or("input");
            let mut scope = rhai::Scope::new();
            crate::recipes::bind(&mut scope, &props);
            scope
                .push("input", value)
                .push("s", c.time)
                .push("t", c.time)
                .push("x", c.fixture.position[0])
                .push("y", c.fixture.position[1])
                .push("z", c.fixture.position[2])
                .push("index", c.index as f64)
                .push("count", c.fixtures.len() as f64);
            if let Some(parameters) = c.parameters.last() {
                let mut map = rhai::Map::new();
                for (key, value) in parameters {
                    let dynamic = if let Some(v) = value.as_f64() {
                        rhai::Dynamic::from_float(v)
                    } else if let Some(v) = value.as_bool() {
                        rhai::Dynamic::from_bool(v)
                    } else if let Some(v) = value.as_str() {
                        rhai::Dynamic::from(v.to_owned())
                    } else {
                        rhai::Dynamic::from_array(
                            value
                                .as_array()
                                .unwrap_or(&vec![])
                                .iter()
                                .map(|v| rhai::Dynamic::from_float(v.as_f64().unwrap_or(0.)))
                                .collect(),
                        )
                    };
                    map.insert(key.clone().into(), dynamic);
                }
                scope.push("params", map);
            }
            let output = c
                .scripts
                .get(code)
                .ok_or_else(|| "Script not compiled".to_owned())
                .and_then(|ast| {
                    c.script_engine
                        .eval_ast_with_scope::<rhai::Dynamic>(&mut scope, ast)
                        .map_err(|e| e.to_string())
                })
                .and_then(|v| {
                    v.as_float()
                        .or_else(|_| v.as_int().map(|v| v as f64))
                        .map_err(|_| "Script must return a number".into())
                });
            match output {
                Ok(v) if v.is_finite() => {
                    bank.value = Some(v);
                    state.native.output = v;
                }
                _ => {
                    c.diagnostics.push(format!(
                        "{} node {}: script failed or exceeded its budget",
                        c.fixture.name, n.id
                    ));
                    if n.behavior == "Create.Value.Expression"
                        || props.get("Keep Last") == Some(&Value::Bool(true))
                    {
                        bank.value = Some(state.native.output);
                    } else {
                        bank = Bank::default();
                    }
                }
            }
        }
        _ if c.plugins.component(&n.behavior).is_some() => {
            let component = c.plugins.component(&n.behavior).cloned().unwrap();
            if !component.enabled {
                c.diagnostics
                    .push(format!("Component {} is unloaded", n.behavior));
                bank = Bank::default();
            } else {
                let next_prefix = format!("{}/{}@plugin/{}", c.prefix, n.id, component.key);
                let prefix = std::mem::replace(&mut c.prefix, next_prefix);
                c.parameters.push(props.clone());
                c.plugin_inputs.push(bank);
                c.pixel_providers.push(component.provider.clone());
                c.bindings.push(component.bindings.clone());
                bank = evaluate(&component.root, c);
                c.bindings.pop();
                c.plugin_inputs.pop();
                c.pixel_providers.pop();
                c.parameters.pop();
                c.prefix = prefix;
            }
        }
        _ => {
            let mut native_context = crate::native::providers::Context {
                fixture: c.fixture,
                fixtures: c.fixtures,
                positions: c.live_positions,
                rotations: &c.lighting.rotations,
                live_layers: c.live_layers,
                host: c.host,
                prior: c.prior,
                time: c.time,
                frame: c.frame,
                diagnostics: c.diagnostics,
            };
            if !crate::native::selection::evaluate(
                n,
                &props,
                &inputs,
                &mut bank,
                &mut state.native,
                &mut native_context,
            ) && !crate::native::actions::evaluate(
                n,
                &props,
                &inputs,
                &mut bank,
                &mut state.native,
                &mut native_context,
                c.layer,
            ) && !crate::native::spatial::evaluate(
                n,
                &props,
                &inputs,
                &mut bank,
                &mut state.native,
                &mut native_context,
            ) && !crate::native::providers::evaluate(
                n,
                &props,
                &inputs,
                &mut bank,
                &mut state.native,
                &mut native_context,
            ) && !crate::native::pixels::evaluate(
                kernel,
                &props,
                &inputs,
                &mut bank,
                c.fixture,
                c.diagnostics,
            ) && !crate::native::timed::evaluate(
                kernel,
                &props,
                &inputs,
                &mut bank,
                &mut state.native,
                c.time,
            ) && !crate::native::evaluate(kernel, &props, &inputs, &mut bank, c.fixture)
            {
                c.diagnostics
                    .push(format!("Unsupported native behavior {}", n.behavior));
            }
            if matches!(
                kernel,
                "Create.Color.Flash.Timed" | "Create.Color.Flash.BPM"
            ) {
                let count = crate::native::pixels::count(&bank, c.fixture);
                if let Some(colors) = bank.colors.as_mut() {
                    colors.resize(count, colors[0]);
                }
            }
            if state.native.limited {
                c.diagnostics.push(format!(
                    "{}: {} sample buffer reached its memory limit",
                    c.fixture.name, kernel
                ));
            }
        }
    }
    // Preserve selected-export driver timing: owner update precedes driver writes.
    let defaults = (!n.drivers.is_empty()).then(|| scenic::node_defaults(n).unwrap_or_default());
    for (key, driver) in &n.drivers {
        if key != "Mode"
            && controls.is_some_and(|fields| {
                !fields
                    .iter()
                    .any(|f| key.split('.').next() == Some(f.as_str()))
            })
        {
            state.driven.remove(key);
            continue;
        }
        let bank = evaluate(driver, c);
        latch_driver(
            &mut state,
            n,
            key,
            &bank,
            defaults.as_ref().and_then(|d| d.get(key)),
            if c.trims.is_empty() || c.prefix.contains("@plugin/") {
                &[]
            } else {
                &c.trims
            },
        );
    }
    if bank.spatial_emitters.iter().any(|e| e.validate().is_err()) {
        c.diagnostics.push(format!(
            "{} node {}: invalid spatial emitter",
            c.fixture.name, n.id
        ));
        bank.spatial_emitters.clear();
    }
    if bank
        .emitters
        .iter()
        .any(|e| !e.intensity.is_finite() || e.color.iter().any(|v| !v.is_finite()))
        || bank
            .position
            .is_some_and(|p| p.iter().any(|v| !v.is_finite()))
        || bank.value.is_some_and(|v| !v.is_finite())
        || bank
            .colors
            .as_ref()
            .is_some_and(|v| v.iter().flatten().any(|v| !v.is_finite()))
    {
        c.diagnostics.push(format!(
            "{} node {}: non-finite result",
            c.fixture.name, n.id
        ));
        bank = Bank::default();
    }
    if !c.prefix.contains("@plugin/") {
        c.trace.insert(
            format!("{}/{}", c.prefix.rsplit('/').next().unwrap_or("0"), n.id),
            bank.clone(),
        );
    }
    if let Some(incoming) = incoming {
        c.capture.record(
            DebugFocus {
                fixture: c.fixture.id.clone(),
                layer: c.layer,
                node: n.id,
            },
            incoming,
            &bank,
            false,
            n.drivers
                .keys()
                .filter_map(|key| {
                    props
                        .get(key)
                        .filter(|value| value.is_number() || value.is_boolean() || value.is_array())
                        .map(|value| (key.clone(), value.clone()))
                })
                .collect(),
        );
    }
    c.nodes.insert(id, state);
    bank
}
fn latch_driver(
    state: &mut NodeState,
    n: &Node,
    key: &str,
    bank: &Bank,
    default: Option<&Value>,
    trims: &[(u64, &crate::live::Trim)],
) {
    let default = default.cloned().unwrap_or(json!(0.));
    let kind = crate::recipes::kind(key, &default);
    if matches!(kind, Some("position" | "rotation" | "color")) {
        let sample = match kind {
            Some("color") => bank
                .colors
                .as_ref()
                .and_then(|v| v.first())
                .map(|v| json!(v)),
            Some("rotation") => bank.rotation.map(|v| json!(v)),
            _ => bank.position.map(|v| json!(v)),
        };
        if let Some(mut v) = sample {
            if let (Some(ranges), Some(values)) = (n.vector_ranges.get(key), v.as_array_mut()) {
                for ([start, end], axis) in ranges.iter().zip(values) {
                    if let Some(x) = axis.as_f64() {
                        *axis = json!(start + (end - start) * x.clamp(0., 1.));
                    }
                }
            }
            state.driven.insert(key.to_owned(), v);
        } else {
            state.driven.remove(key);
        }
        return;
    }
    let result = driver_value(n, key, bank.value.unwrap_or(0.), trims);
    state.driven.insert(
        key.to_owned(),
        if default.is_boolean() {
            json!(result > 0.5)
        } else if default.as_i64().is_some() {
            json!(result.round())
        } else {
            json!(result)
        },
    );
}
fn driver_value(n: &Node, key: &str, value: f64, trims: &[(u64, &crate::live::Trim)]) -> f64 {
    if let Some([start, end]) = crate::live::range(trims, n, key) {
        let unit = if value.is_finite() {
            value.clamp(0., 1.)
        } else {
            0.
        };
        return start + (end - start) * unit;
    }
    if key.starts_with("param.")
        || key
            .rsplit_once('.')
            .is_some_and(|(k, a)| k != "Coordinates" && matches!(a, "X" | "Y" | "Z"))
    {
        return value.clamp(-1e9, 1e9);
    }
    if key.contains('.') {
        return value.clamp(0., 1.);
    }
    let extended = n.behavior.starts_with("Light.")
        || n.behavior == "Create.Position"
        || n.behavior.starts_with("Create.Position.")
        || matches!(
            n.behavior.as_str(),
            "Create.Value.Bezier" | "Create.Value.Random" | "Modify.Value.RandomizeTrigger"
        );
    if !value.is_finite() {
        return 0.;
    }
    if n.behavior == crate::native::LOOK_MODIFIER {
        let [min, max] = crate::native::specs()[crate::native::LOOK_MODIFIER].ranges[key];
        return value.clamp(min, max);
    }
    // Index and threshold selectors consume raw counters, clock values and
    // provider units. Normalized selection clamps at the point of use.
    if n.behavior == "Combine.Select" && key == "Value" {
        return value;
    }
    if !extended {
        return value.clamp(0., 1.);
    }
    match key {
        "Type" | "Axis" => value.clamp(0., 2.),
        "Range" | "Width" | "Height" | "Duration" | "Interval" => value.clamp(0.001, 1e9),
        "Intensity" | "Gain" | "Falloff" | "Filter Time" | "Padding" => value.clamp(0., 1e9),
        "Angle" => value.clamp(0.001, 179.999),
        "Speed" if n.behavior == "Create.Audio.Sample" => value,
        "Probability" | "Randomness" | "Softness" | "Speed" => value.clamp(0., 1.),
        "Progress" => value.clamp(-1., 1.),
        _ => value.clamp(-1e9, 1e9),
    }
}
fn map(v: f64, a: f64, b: f64, c: f64, d: f64) -> f64 {
    if (b - a).abs() < f64::EPSILON {
        c
    } else {
        c + ((v - a) / (b - a)) * (d - c)
    }
}
fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    a.iter()
        .zip(b)
        .map(|(a, b)| (a - b).powi(2))
        .sum::<f64>()
        .sqrt()
}
pub fn encode_fixture(f: &Fixture, b: &Bank, blackout: bool) -> Vec<u8> {
    let count = f.pixel_positions.len().min(crate::model::MAX_PIXELS);
    let mut result = Vec::with_capacity(count * f.model.channels());
    for pixel in 0..count {
        let color = b
            .colors
            .as_ref()
            .filter(|colors| !colors.is_empty())
            .map(|colors| colors[pixel % colors.len()])
            .unwrap_or_else(|| {
                let v = b.value.unwrap_or(0.);
                [v, v, v, 1.]
            });
        let scale = if blackout {
            0.
        } else {
            f.dimmer * color[3].clamp(0., 1.)
        };
        let byte = |v: f64| (v.clamp(0., 1.) * scale * 255.).round() as u8;
        match f.model {
            FixtureModel::Dimmer => result.push(byte(
                b.value.unwrap_or((color[0] + color[1] + color[2]) / 3.),
            )),
            FixtureModel::Rgb => result.extend([byte(color[0]), byte(color[1]), byte(color[2])]),
            FixtureModel::Rgbw => {
                let white = color[0].min(color[1]).min(color[2]);
                result.extend([
                    byte(color[0] - white),
                    byte(color[1] - white),
                    byte(color[2] - white),
                    byte(white),
                ]);
            }
        }
    }
    result
}

fn parameter_node<'a>(
    project: &'a Project,
    target: &crate::performance::ParameterTarget,
) -> Option<&'a Node> {
    project
        .content
        .get(&target.fixture)?
        .get(target.layer)?
        .as_ref()?
        .root
        .find(target.node)
        .filter(|node| node.behavior == target.behavior)
}

fn parameter_edit(target: &crate::performance::ParameterTarget, value: f64) -> Command {
    Command::SetProperty {
        fixture: target.fixture.clone(),
        layer: target.layer,
        node: target.node,
        key: target.key.clone(),
        value: json!(value),
    }
}

// Undo changes authored controls, not the last sample taken by a surviving latch.
fn retain_history_state(nodes: &mut HashMap<String, NodeState>, project: &Project) {
    let mut samples = Vec::new();
    for (key, state) in nodes.iter_mut().filter(|(_, s)| s.sampled) {
        let mut parts = key.rsplitn(3, '/');
        let (Some(id), Some(layer), Some(fixture)) = (parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        let (Ok(node), Ok(layer)) = (id.parse(), layer.parse()) else {
            continue;
        };
        let target = DebugFocus {
            fixture: fixture.into(),
            layer,
            node,
        };
        if debug_node(project, &target).is_some_and(|n| n.behavior == "Modify.SampleAndHold") {
            samples.push((key.clone(), std::mem::take(&mut state.held)));
        }
    }
    crate::spatial::retain_history_state(nodes, project);
    for (key, held) in samples {
        nodes.insert(
            key,
            NodeState {
                held,
                sampled: true,
                ..Default::default()
            },
        );
    }
}

fn debug_node<'a>(p: &'a Project, t: &DebugFocus) -> Option<&'a Node> {
    (if t.fixture == "__director" {
        &p.director
    } else {
        p.content.get(&t.fixture)?
    })
    .get(t.layer)?
    .as_ref()?
    .root
    .find(t.node)
}

type ColorPreview = BTreeMap<String, BTreeMap<String, (String, Value)>>;

impl Engine {
    /// The runtime Show graph includes both branches of a running transition.
    pub fn show_project(&self) -> Option<&Project> {
        self.playback.stage.as_deref().map(Self::project)
    }
    pub fn clear_color_preview(&mut self) {
        self.color_preview.clear();
        if let Some(stage) = self.playback.stage.as_mut() {
            stage.color_preview.clear();
        }
    }
    /// Coalesce scrub samples by node and property, after evaluating normal drivers.
    pub fn preview_color(
        &mut self,
        expected_revision: u64,
        show: bool,
        target: crate::performance::ParameterTarget,
        color: &str,
    ) -> Result<()> {
        self.preview_colors(expected_revision, show, &[target], color)
    }

    /// Validate the entire selection before replacing any sample.
    pub fn preview_colors(
        &mut self,
        expected_revision: u64,
        show: bool,
        targets: &[crate::performance::ParameterTarget],
        color: &str,
    ) -> Result<()> {
        if expected_revision != self.revision {
            return Err("Revision conflict".into());
        }
        scenic::color(color)?;
        let engine = if show {
            self.playback
                .stage
                .as_deref_mut()
                .ok_or("Show is not active")?
        } else {
            self
        };
        scenic::with_plugins(engine.plugins.clone(), || -> Result<()> {
            for target in targets {
                let node = debug_node(
                    &engine.project,
                    &DebugFocus {
                        fixture: target.fixture.clone(),
                        layer: target.layer,
                        node: target.node,
                    },
                )
                .ok_or("Unknown preview node")?;
                if node.behavior != target.behavior {
                    return Err("Preview behavior changed".into());
                }
                if !scenic::node_defaults(node)?.contains_key(&target.key)
                    || !scenic::is_color_property(
                        node,
                        &target.key,
                        scenic::node_spec(node)?.as_deref(),
                    )
                {
                    return Err("Expected a color property".into());
                }
            }
            Ok(())
        })?;
        for target in targets {
            engine
                .color_preview
                .entry(target.path())
                .or_default()
                .insert(target.key.clone(), (target.behavior.clone(), json!(color)));
        }
        Ok(())
    }

    /// Install between frames. Prepare both graphs before modifying either.
    pub fn apply_repatch(
        &mut self,
        plan: crate::output_patch::RepatchPlan,
        expected_revision: u64,
    ) -> Result<u64> {
        if expected_revision != self.revision || self.project != plan.base {
            return Err("Stale repatch plan".into());
        }
        if plan.next == self.project {
            return Ok(self.revision);
        }
        let prepare = |e: &Engine, p: Project| {
            scenic::with_plugins(e.plugins.clone(), || {
                Self::prepare(p, Command::Batch { commands: vec![] })
            })
        };
        let authored = prepare(self, plan.next)?;
        if let Some(stage) = self.playback.stage.as_deref_mut() {
            let mut next = authored.project.clone();
            for (id, layers) in &mut next.content {
                if let Some(current) = stage.project.content.get(id) {
                    layers.clone_from(current);
                }
            }
            let mut staged = prepare(stage, next)?;
            staged.record_history = false;
            stage.install(staged)?;
            self.playback
                .targets
                .retain(|id| authored.project.content.contains_key(id));
        }
        self.install(authored)?;
        self.playback
            .rebase_checkpoint_revision(expected_revision, self.revision);
        Ok(self.revision)
    }
}

impl Engine {
    fn update_timeline(&mut self, dt: f64) {
        let mut tr = std::mem::take(&mut self.timeline);
        let mut out = std::mem::take(&mut self.gestures.2);
        out.clear();
        tr.frame(self, dt, self.paused, &mut out);
        self.gestures.2 = out;
        self.timeline = tr;
    }
    pub(crate) fn control_timeline(&mut self, c: crate::timeline::Control) -> Result<()> {
        let mut tr = std::mem::take(&mut self.timeline);
        let result = tr.control(self, c);
        self.timeline = tr;
        result?;
        self.update_timeline(0.);
        Ok(())
    }
    pub(crate) fn timeline_scalar(
        &self,
        s: &Stack,
        time: f64,
        d: &crate::parameters::Descriptor,
    ) -> Option<f64> {
        let index = self
            .project
            .fixtures
            .iter()
            .position(|f| f.id == d.fixture)?;
        let mut ctx = Context {
            now: crate::clock::Instant::now(),
            fixture: &self.project.fixtures[index],
            sources: &crate::bindings::macros::Sources::new(&self.project, &self.gestures),
            host: &self.inputs,
            frame: self.frame,
            prior: &self.last,
            pixel_runtime: None,
            pixel_budget: &mut Default::default(),
            pixel_providers: vec![],
            index,
            layer: d.layer,
            lighting: &Default::default(),
            spatial: &Default::default(),
            fixtures: &self.project.fixtures,
            live_positions: &crate::scene::LivePoses::new(&self.project.scene, &self.last),
            live_layers: &Default::default(),
            time,
            higher: &[],
            prefix: "@timeline".into(),
            nodes: &mut Default::default(),
            scripts: &self.scripts,
            script_engine: &self.script_engine,
            color_preview: &Default::default(),
            performance_parameters: &Default::default(),
            trims: Vec::new(),
            plugins: self.plugins.clone(),
            parameters: vec![],
            plugin_inputs: vec![],
            bindings: vec![],
            diagnostics: &mut vec![],
            trace: &mut Default::default(),
            capture: &mut crate::inspection::Capture::new(vec![]),
            budget: 4096,
        };
        evaluate(&s.root, &mut ctx).value
    }
}
