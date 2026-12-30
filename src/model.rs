use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
pub type Result<T> = std::result::Result<T, String>;
/// Safety budget shared by mapped geometry and intermediate pixel banks.
/// DMX universe width is a routing detail, not a fixture pixel limit.
pub const MAX_PIXELS: usize = 262_144;
// Share the exact field schema with the input adapter. Normalize bottom-up
// without materializing a JSON copy of every subtree.
macro_rules! node_model {
    ($($fields:tt)*) => {
        #[derive(Clone, Debug, Serialize, PartialEq)]
        pub struct Node { $($fields)* }
        #[derive(Deserialize)]
        #[serde(remote="Node", deny_unknown_fields)]
        struct NodeWire { $($fields)* }
    };
}
node_model! {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub bypassed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instrument: Option<Box<crate::parameters::Instrument>>,
    pub id: u64,
    #[serde(deserialize_with = "deserialize_behavior")]
    pub behavior: String,
    #[serde(default)]
    pub properties: BTreeMap<String, Value>,
    #[serde(default)]
    pub children: Vec<Node>,
    #[serde(default)]
    pub drivers: BTreeMap<String, Node>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub driver_ranges: BTreeMap<String, [f64; 2]>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub vector_ranges: BTreeMap<String, Vec<[f64; 2]>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub effect_presets: BTreeMap<String, EffectPreset>,
}

impl<'de> Deserialize<'de> for Node {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        let mut node = NodeWire::deserialize(d)?;
        node.normalize_dim();
        crate::native::selection::migrate(&mut node);
        crate::native::families::migrate(&mut node);
        Ok(node)
    }
}

// Match the old evaluator, including files that serialized both default keys.
pub(crate) fn prefer_dim_value(value: Option<&Value>, driven: bool) -> bool {
    driven
        || value
            .and_then(crate::scenic::number)
            .is_some_and(|v| v != 1.)
}

impl Node {
    pub(crate) fn normalize_dim(&mut self) {
        if self.behavior != "Modify.Color.Dim" {
            return;
        }
        let prefer = prefer_dim_value(
            self.properties.get("Value"),
            self.drivers.contains_key("Value"),
        );
        fn rename<T>(map: &mut BTreeMap<String, T>, prefer: bool) {
            if let Some(old) = map.remove("Amount") {
                if !prefer {
                    map.insert("Value".into(), old);
                }
            }
        }
        rename(&mut self.properties, prefer);
        rename(&mut self.drivers, prefer);
        rename(&mut self.driver_ranges, prefer);
    }
}

pub use crate::native::families::alias as family_alias;
pub fn selector_alias(key: &str) -> Option<(&'static str, usize)> {
    crate::native::selection::legacy(key)
}
pub(crate) fn canonical_behavior(key: &str) -> &str {
    match key {
        "Create.Color.Color" => "Create.Color",
        "Create.Value.Constant" => "Create.Value",
        "Create.Position.Constant" => "Create.Position",
        "Create.Color.Constant" => "Create.Color.Grayscale",
        "Tool.Merge" => "Combine.Merge",
        _ => key,
    }
}

fn deserialize_behavior<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> std::result::Result<String, D::Error> {
    let key = String::deserialize(deserializer)?;
    Ok(canonical_behavior(&key).to_owned())
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct EffectPreset {
    pub properties: BTreeMap<String, Value>,
    pub drivers: BTreeMap<String, Node>,
    pub driver_ranges: BTreeMap<String, [f64; 2]>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub vector_ranges: BTreeMap<String, Vec<[f64; 2]>>,
}

impl Node {
    pub fn find(&self, id: u64) -> Option<&Node> {
        if self.id == id {
            Some(self)
        } else {
            self.children
                .iter()
                .chain(self.drivers.values())
                .find_map(|c| c.find(id))
        }
    }
    pub fn find_mut(&mut self, id: u64) -> Option<&mut Node> {
        if self.id == id {
            Some(self)
        } else {
            self.children
                .iter_mut()
                .chain(self.drivers.values_mut())
                .find_map(|c| c.find_mut(id))
        }
    }
    pub fn max_id(&self) -> u64 {
        self.children
            .iter()
            .chain(self.drivers.values())
            .chain(
                self.effect_presets
                    .values()
                    .flat_map(|preset| preset.drivers.values()),
            )
            .map(Node::max_id)
            .max()
            .unwrap_or(0)
            .max(self.id)
    }
    pub fn reidentify(&mut self, next: &mut u64) {
        self.id = *next;
        *next += 1;
        for child in self
            .children
            .iter_mut()
            .chain(self.drivers.values_mut())
            .chain(
                self.effect_presets
                    .values_mut()
                    .flat_map(|preset| preset.drivers.values_mut()),
            )
        {
            child.reidentify(next);
        }
    }
}
pub const MAX_LAYERS: usize = 32;
fn enabled_by_default() -> bool {
    true
}
fn is_enabled(value: &bool) -> bool {
    *value
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Stack {
    #[serde(default = "enabled_by_default", skip_serializing_if = "is_enabled")]
    pub enabled: bool,
    pub name: String,
    pub root: Node,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum FixtureModel {
    Dimmer,
    Rgb,
    Rgbw,
}
fn default_layers() -> Vec<Option<Stack>> {
    vec![None, None, None]
}
fn default_pixels() -> Vec<[f64; 3]> {
    vec![[0.; 3]]
}
impl FixtureModel {
    pub fn channels(self) -> usize {
        match self {
            Self::Dimmer => 1,
            Self::Rgb => 3,
            Self::Rgbw => 4,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Fixture {
    /// Empty selects the legacy default output; named destinations have independent universes.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub output: String,
    /// Editor-only organizational color; never participates in light evaluation or DMX.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub marker_color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dmx_model: Option<String>,
    /// Explicit offsets from older Rust projects retain their original playback.
    /// New fixtures use the zero-based start of the local patch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setup_channel: Option<usize>,
    #[serde(default)]
    pub rotation: [f64; 3],
    #[serde(default = "default_pixels")]
    pub pixel_positions: Vec<[f64; 3]>,
    #[serde(default)]
    pub pixel_reverse: bool,
    pub id: String,
    pub name: String,
    pub position: [f64; 3],
    pub groups: Vec<String>,
    pub model: FixtureModel,
    pub universe: u16,
    pub address: u16,
    pub dimmer: f64,
}
impl Fixture {
    pub fn channel_offset(&self) -> usize {
        self.setup_channel
            .unwrap_or_else(|| usize::from(self.address.saturating_sub(1)))
    }
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum OutputTransport {
    #[default]
    ArtNet,
    OpenDmx,
}
impl OutputTransport {
    pub fn is_art_net(&self) -> bool {
        *self == Self::ArtNet
    }
}
fn zero_universe(n: &u16) -> bool {
    *n == 0
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct OutputConfig {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub destinations: BTreeMap<String, crate::output_patch::Destination>,
    #[serde(
        default = "crate::output_patch::default_capacity",
        skip_serializing_if = "crate::output_patch::is_default_capacity"
    )]
    pub channels_per_universe: u16,
    #[serde(default, skip_serializing_if = "OutputTransport::is_art_net")]
    pub transport: OutputTransport,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub device: String,
    #[serde(default, skip_serializing_if = "zero_universe")]
    pub universe: u16,
    pub enabled: bool,
    pub target: String,
    pub fps: u32,
}
crate::versioned_document! {crate::migrations::Kind::Project, ProjectWire, "Project";
#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Project {
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub map_images: crate::map_images::Images,
    #[serde(default, skip_serializing_if = "crate::scene::Scene::is_empty")]
    pub scene: crate::scene::Scene,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub authoring: Option<Authoring>,
    #[serde(default = "crate::output_design::default_models")]
    pub dmx_models: BTreeMap<String, crate::output_design::ModelDefinition>,
    #[serde(default)]
    pub dimming: crate::output_design::DimmingTimeline,
    #[serde(default = "default_layers")]
    pub director: Vec<Option<Stack>>,
    pub version: u32,
    pub name: String,
    pub fixtures: Vec<Fixture>,
    pub content: BTreeMap<String, Vec<Option<Stack>>>,
    pub output: OutputConfig,
}
}
/// Ordered curation only. A palette never grants access or loads a plugin.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Palette {
    pub version: u32,
    pub groups: Vec<PaletteGroup>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct PaletteGroup {
    pub name: String,
    #[serde(deserialize_with = "palette_blocks")]
    pub blocks: Vec<String>,
}
fn palette_blocks<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<Vec<String>, D::Error> {
    let mut blocks = Vec::<String>::deserialize(d)?;
    for key in &mut blocks {
        let canonical = canonical_behavior(key);
        if canonical != key {
            *key = canonical.to_owned();
        }
    }
    let mut seen = std::collections::BTreeMap::new();
    blocks.retain_mut(|key| {
        let new = selector_alias(key)
            .or_else(|| family_alias(key))
            .map(|(k, _)| k)
            .unwrap_or(key);
        let retain = seen.entry(new.to_owned()).or_insert_with(|| key.clone()) == key;
        *key = new.to_owned();
        retain
    });
    Ok(blocks)
}
impl Default for Palette {
    fn default() -> Self {
        Self {
            version: 1,
            groups: Vec::new(),
        }
    }
}
impl Palette {
    pub fn validate(&self) -> Result<()> {
        if self.version != 1 {
            return Err("Unsupported palette version".into());
        }
        if self.groups.len() > 64 {
            return Err("Palette exceeds 64 groups".into());
        }
        let mut names = std::collections::HashSet::new();
        for group in &self.groups {
            let name = &group.name;
            if name.is_empty()
                || name.trim() != name
                || name.chars().count() > 80
                || name.chars().any(char::is_control)
                || !names.insert(name.to_lowercase())
            {
                return Err("Palette groups need unique, trimmed names of 1-80 characters".into());
            }
            if group.blocks.len() > 512 {
                return Err("Palette group exceeds 512 blocks".into());
            }
            let mut keys = std::collections::HashSet::new();
            for key in &group.blocks {
                if key.is_empty()
                    || key.len() > 256
                    || key.chars().any(|c| c.is_control() || c.is_whitespace())
                    || canonical_behavior(key) != key
                    || !keys.insert(key)
                {
                    return Err(format!(
                        "Invalid or duplicate block key in palette group {name}"
                    ));
                }
            }
        }
        Ok(())
    }
}

/// Versioned editor data carried with a project and its portable bundle.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Authoring {
    pub version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub palette: Option<Palette>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(deserialize_with = "deserialize_show")]
    pub show: Option<serde_json::Map<String, Value>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub led: Option<serde_json::Map<String, Value>>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}
fn deserialize_show<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<Option<serde_json::Map<String, Value>>, D::Error> {
    let mut show = Option::deserialize(d)?;
    if let Some(map) = &mut show {
        normalize_show(map);
    }
    Ok(show)
}

/// Migrate embedded Show stacks and control links without rewriting arbitrary extension fields.
pub fn normalize_show(show: &mut serde_json::Map<String, Value>) {
    fn graph(v: &mut Value) {
        match v {
            Value::Array(items) => items.iter_mut().for_each(graph),
            Value::Object(map) => {
                if map
                    .get("behavior")
                    .and_then(Value::as_str)
                    .and_then(|k| selector_alias(k).or_else(|| family_alias(k)))
                    .is_some()
                {
                    if let Ok(node) = serde_json::from_value::<Node>(Value::Object(map.clone())) {
                        if let Ok(Value::Object(new)) = serde_json::to_value(node) {
                            *map = new;
                            return;
                        }
                    }
                }
                if map.get("behavior").and_then(Value::as_str) == Some("Modify.Color.Dim") {
                    let prefer = prefer_dim_value(
                        map.get("properties").and_then(|p| p.get("Value")),
                        map.get("drivers").and_then(|d| d.get("Value")).is_some(),
                    );
                    for k in ["properties", "drivers", "driver_ranges"] {
                        if let Some(fields) = map.get_mut(k).and_then(Value::as_object_mut) {
                            if let Some(old) = fields.remove("Amount") {
                                if !prefer {
                                    fields.insert("Value".into(), old);
                                }
                            }
                        }
                    }
                }
                for k in ["layers", "root", "children"] {
                    if let Some(child) = map.get_mut(k) {
                        graph(child)
                    }
                }
                if let Some(drivers) = map.get_mut("drivers").and_then(Value::as_object_mut) {
                    drivers.values_mut().for_each(graph)
                }
            }
            _ => {}
        }
    }
    fn entry(map: &mut serde_json::Map<String, Value>) {
        for k in ["items", "manual", "original"] {
            if let Some(items) = map.get_mut(k).and_then(Value::as_object_mut) {
                items.values_mut().for_each(graph)
            }
        }
        for control in map
            .get_mut("controls")
            .and_then(Value::as_array_mut)
            .into_iter()
            .flatten()
        {
            for link in control
                .get_mut("links")
                .and_then(Value::as_array_mut)
                .into_iter()
                .flatten()
            {
                if let Some((k, _)) = link
                    .get("behavior")
                    .and_then(Value::as_str)
                    .and_then(|k| selector_alias(k).or_else(|| family_alias(k)))
                {
                    if link["behavior"] == "Create.Position.Group.XYZ" {
                        if let Some(Value::String(field)) = link.get_mut("field") {
                            if let Some((prefix, axis)) = field.split_once(':') {
                                if let Some(i) = ["X", "Y", "Z"].iter().position(|v| v == &axis) {
                                    *field = if prefix == "prop" {
                                        format!("component:{i}:prop:Coordinates")
                                    } else {
                                        format!("{prefix}:Coordinates.{axis}")
                                    };
                                }
                            }
                        }
                    }
                    if link["behavior"] == "Create.Value.Expression" {
                        if let Some(Value::String(field)) = link.get_mut("field") {
                            if field.ends_with(":Expression") {
                                *field = field.replace(":Expression", ":Code");
                            }
                        }
                    }
                    link["behavior"] = Value::String(k.into());
                }
                if link.get("behavior").and_then(Value::as_str) == Some("Modify.Color.Dim") {
                    if let Some(Value::String(field)) = link.get_mut("field") {
                        if matches!(field.as_str(), "prop:Amount" | "min:Amount" | "max:Amount") {
                            *field = field.replace("Amount", "Value");
                        }
                    }
                }
            }
        }
    }
    entry(show);
    if let Some(cues) = show.get_mut("cues").and_then(Value::as_array_mut) {
        cues.iter_mut()
            .filter_map(Value::as_object_mut)
            .for_each(entry);
    }
}

impl Authoring {
    pub(crate) fn validate(&self) -> Result<()> {
        if self.version != 1
            || self
                .extra
                .keys()
                .any(|key| matches!(key.as_str(), "version" | "show" | "led" | "palette"))
        {
            return Err("Invalid authoring envelope or unsupported version".into());
        }
        crate::timeline::load(Some(self))?;
        if let Some(palette) = &self.palette {
            palette.validate()?;
        }
        if serde_json::to_vec(self).map_err(|e| e.to_string())?.len() > 1024 * 1024 {
            return Err("Authoring data exceeds 1 MiB".into());
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ContentEntry {
    pub fixture: String,
    pub layer: usize,
    pub stack: Option<Stack>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Bank {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spatial_emitters: Vec<crate::spatial::Emitter>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub actions: BTreeMap<String, crate::native::actions::Action>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub audio: Option<crate::inputs::Audio>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub texture: Option<crate::inputs::Texture>,
    pub rotation: Option<[f64; 3]>,
    pub speed: Option<f64>,
    pub duration: Option<f64>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub channels: BTreeMap<String, Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pixel_positions: Option<Vec<[f64; 3]>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub progress: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pick: Option<usize>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub emitters: Vec<crate::lighting::Emitter>,
    pub position: Option<[f64; 3]>,
    pub fixture_reference: Option<String>,
    pub value: Option<f64>,
    pub colors: Option<Vec<[f64; 4]>>,
}
impl Bank {
    pub fn merge(mut self, other: Self) -> Self {
        for emitter in other.spatial_emitters {
            if self.spatial_emitters.len() < 256
                && !self.spatial_emitters.iter().any(|e| e.key == emitter.key)
            {
                self.spatial_emitters.push(emitter);
            }
        }
        self.actions.extend(other.actions);
        if other.audio.is_some() {
            self.audio = other.audio;
        }
        if other.texture.is_some() {
            self.texture = other.texture;
        }
        for emitter in other.emitters {
            if self.emitters.len() < 1024
                && !self.emitters.iter().any(|e| {
                    e.fixture == emitter.fixture
                        && e.layer == emitter.layer
                        && e.node == emitter.node
                })
            {
                self.emitters.push(emitter);
            }
        }
        if other.rotation.is_some() {
            self.rotation = other.rotation;
        }
        if other.speed.is_some() {
            self.speed = other.speed;
        }
        if other.duration.is_some() {
            self.duration = other.duration;
        }
        if other.progress.is_some() {
            self.progress = other.progress;
        }
        if other.pick.is_some() {
            self.pick = other.pick;
        }
        if other.pixel_positions.is_some() {
            self.pixel_positions = other.pixel_positions;
        }
        for (key, value) in other.channels {
            if let (Some(Value::Object(existing)), Value::Object(incoming)) =
                (self.channels.get_mut(&key), &value)
            {
                existing.extend(incoming.clone());
            } else {
                self.channels.insert(key, value);
            }
        }
        if other.position.is_some() {
            self.position = other.position;
        }
        if other.fixture_reference.is_some() {
            self.fixture_reference = other.fixture_reference;
        }
        if other.value.is_some() {
            self.value = other.value
        }
        if other.colors.is_some() {
            self.colors = other.colors
        }
        self
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FixtureSnapshot {
    pub fixture: Fixture,
    pub result: Bank,
    pub layers: Vec<Bank>,
    pub nodes: BTreeMap<String, Bank>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct DebugFocus {
    pub fixture: String,
    pub layer: usize,
    pub node: u64,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Snapshot {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub debug_focus: Option<DebugFocus>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel_test: Option<crate::dmx_test::Status>,
    #[serde(default)]
    pub plugin_generation: u64,
    #[serde(default)]
    pub actions: BTreeMap<String, crate::native::actions::Action>,
    #[serde(default)]
    pub director: Vec<Bank>,
    #[serde(default)]
    pub director_nodes: BTreeMap<String, Bank>,
    #[serde(default)]
    pub emitters: Vec<crate::lighting::Emitter>,
    pub frame: u64,
    pub revision: u64,
    /// Authored revision used to evaluate the fixture banks and output bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evaluated_revision: Option<u64>,
    pub time: f64,
    pub paused: bool,
    pub blackout: bool,
    pub fixtures: Vec<FixtureSnapshot>,
    /// In-process preview for fixtures with no patch. Never routed or serialized.
    #[serde(skip)]
    pub unpatched_preview: BTreeMap<String, Vec<u8>>,
    pub universes: BTreeMap<u16, Vec<u8>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub destination_universes: BTreeMap<String, BTreeMap<u16, Vec<u8>>>,
    pub diagnostics: Vec<String>,
    pub can_undo: bool,
    pub can_redo: bool,
    pub evaluation_us: u64,
    pub output_status: String,
}
impl Project {
    pub fn demo() -> Self {
        let stack=crate::scenic::parse("name: Spatial wash\nstack:\n  Modify.Color.Dim:\n    Value:\n      Combine.Multiply:\n        in:\n          - Modify.Value.MapTo:\n              Minimum: 0.25\n              Maximum: 1\n              in:\n                - Create.Value.LFO: {Period: 4, Type: 2}\n          - Modify.Value.MapTo:\n              Minimum: 0.2\n              Maximum: 1\n              in:\n                - Spatial.Axis: {Axis: 0, Minimum: -5, Maximum: 5}\n    in:\n      - Create.Color: {Color: '#c7eb8b'}\n").expect("built-in demo");
        let fixtures: Vec<_> = (0..8)
            .map(|i| Fixture {
                output: String::new(),
                marker_color: None,
                dmx_model: None,
                setup_channel: None,
                rotation: [0.; 3],
                pixel_positions: default_pixels(),
                pixel_reverse: false,
                id: format!("fixture-{}", i + 1),
                name: format!("Wash {:02}", i + 1),
                position: [(i % 4) as f64 * 2. - 3., 0., (i / 4) as f64 * 3. - 1.5],
                groups: vec![if i < 4 { "front" } else { "back" }.into()],
                model: FixtureModel::Rgb,
                universe: 0,
                address: (i * 3 + 1) as u16,
                dimmer: 1.,
            })
            .collect();
        let content = fixtures
            .iter()
            .map(|f| (f.id.clone(), vec![Some(stack.clone()), None, None]))
            .collect();
        Self {
            authoring: None,
            scene: Default::default(),
            map_images: Default::default(),
            dmx_models: crate::output_design::default_models(),
            dimming: Default::default(),
            director: default_layers(),
            version: crate::migrations::PROJECT_VERSION,
            name: "Spatial light study".into(),
            fixtures,
            content,
            output: OutputConfig {
                destinations: BTreeMap::new(),
                channels_per_universe: 512,
                transport: OutputTransport::ArtNet,
                device: String::new(),
                universe: 0,
                enabled: false,
                target: "127.0.0.1:6454".into(),
                fps: 40,
            },
        }
    }
    pub fn footprint(&self, f: &Fixture) -> Result<usize> {
        let channels = match &f.dmx_model {
            Some(id) => self
                .dmx_models
                .get(id)
                .ok_or_else(|| format!("Unknown DMX model {id}"))?
                .slots
                .len(),
            None => f.model.channels(),
        };
        Ok(channels * f.pixel_positions.len())
    }
    pub fn validate(&self) -> Result<()> {
        if let Some(authoring) = &self.authoring {
            authoring.validate()?;
        }
        self.scene.validate(&self.fixtures)?;
        crate::map_images::validate(&self.map_images)?;
        self.dimming.validate()?;
        if self.dmx_models.len() > 128 {
            return Err("Too many DMX models".into());
        }
        for (id, model) in &self.dmx_models {
            if !crate::plugins::valid_name(id) {
                return Err("Invalid DMX model ID".into());
            }
            model.validate()?;
        }

        if self.version != crate::migrations::PROJECT_VERSION
            || self.fixtures.len() > 512
            || self.name.len() > 200
            || self.name.chars().any(char::is_control)
        {
            return Err("Invalid project version, name or fixture count".into());
        }
        crate::output_patch::validate_outputs(&self.output)?;
        if self.director.is_empty() || self.director.len() > MAX_LAYERS {
            return Err("Director requires 1..32 layers".into());
        }
        for stack in self.director.iter().flatten() {
            crate::scenic::validate(stack)?;
        }
        let total_slots = self.fixtures.iter().try_fold(0usize, |total, fixture| {
            self.footprint(fixture)
                .map(|count| total.saturating_add(count))
        })?;
        if total_slots > 512 * 512 {
            return Err("Total DMX footprint exceeds 262144 channels".into());
        }
        let mut ids = std::collections::HashSet::new();
        let mut occupied = std::collections::HashSet::new();
        for f in &self.fixtures {
            if !f
                .id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
                || f.id.is_empty()
                || f.id == "__director"
                || f.id.len() > 100
                || !ids.insert(&f.id)
                || f.name.len() > 200
                || f.name.chars().any(char::is_control)
                || f.marker_color.as_ref().is_some_and(|color| {
                    color.len() != 7
                        || !color.starts_with('#')
                        || !color.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)
                })
                || f.groups.len() > 32
                || f.groups
                    .iter()
                    .any(|g| g.len() > 100 || g.chars().any(char::is_control))
                || f.position
                    .iter()
                    .any(|v| !v.is_finite() || v.abs() > 100000.)
                || !f.dimmer.is_finite()
                || !(0.0..=1.0).contains(&f.dimmer)
            {
                return Err(format!("Invalid fixture {}", f.id));
            }
            if f.pixel_positions.len() > MAX_PIXELS
                || f.pixel_positions
                    .iter()
                    .flatten()
                    .chain(&f.rotation)
                    .any(|v| !v.is_finite() || v.abs() > 100000.)
                || f.setup_channel.is_some_and(|v| v > 65535)
            {
                return Err("Invalid fixture pixel/setup context".into());
            }
            for span in crate::output_patch::spans(self, f)? {
                for channel in span.start..span.start + span.length {
                    if !occupied.insert((f.output.as_str(), span.universe, channel)) {
                        return Err(format!(
                            "Channel collision on output '{}' at universe {}, channel {}",
                            f.output,
                            span.universe,
                            channel + 1
                        ));
                    }
                }
            }
            let layers = self
                .content
                .get(&f.id)
                .ok_or_else(|| format!("Missing content for {}", f.id))?;
            if layers.is_empty() || layers.len() > MAX_LAYERS {
                return Err("Fixture requires 1..32 independent layers".into());
            }
            for s in layers.iter().flatten() {
                crate::scenic::validate(s)?;
            }
        }
        crate::parameters::validate(self.content.values().flatten().flatten())?;
        crate::bindings::assignments(self)?;
        crate::bindings::validate_profiles(self)?;
        crate::surface::load(self.authoring.as_ref())?;
        crate::spatial::validate_project(self)?;
        crate::bindings::macros::validate(self)?;
        Ok(())
    }
}

impl Bank {
    pub(crate) fn validate_payload(&self) -> Result<()> {
        if [self.value, self.duration, self.speed, self.progress]
            .into_iter()
            .flatten()
            .any(|v| !v.is_finite())
            || [self.position, self.rotation]
                .into_iter()
                .flatten()
                .flatten()
                .any(|v| !v.is_finite())
            || self
                .colors
                .as_ref()
                .is_some_and(|v| v.len() > MAX_PIXELS || v.iter().flatten().any(|v| !v.is_finite()))
            || self.pixel_positions.as_ref().is_some_and(|v| {
                v.is_empty() || v.len() > MAX_PIXELS || v.iter().flatten().any(|v| !v.is_finite())
            })
            || self.actions.len() > 2048
            || self.channels.len() > 128
        {
            return Err("Invalid result bank payload".into());
        }
        if self.spatial_emitters.len() > 256 {
            return Err("Spatial emitter bank exceeds limit".into());
        }
        for emitter in &self.spatial_emitters {
            emitter.validate()?;
        }
        if let Some(audio) = &self.audio {
            let mut audio = audio.clone();
            audio.prepare()?;
        }
        if let Some(texture) = &self.texture {
            texture.validate()?;
        }
        Ok(())
    }
}
