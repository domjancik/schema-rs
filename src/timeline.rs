//! Project-owned timeline definitions and transient playback on the engine clock.
use crate::{
    model::{Authoring, Stack},
    parameters::ParameterRef,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
type Result<T> = std::result::Result<T, String>;
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Library {
    pub version: u32,
    pub assets: BTreeMap<String, Asset>,
    pub timelines: BTreeMap<String, Timeline>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Asset {
    pub name: String,
    pub resource: String,
    pub duration: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Timeline {
    pub name: String,
    pub duration: f64,
    pub tempo: Vec<Tempo>,
    pub lanes: Vec<Lane>,
    pub clips: Vec<Clip>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Tempo {
    pub at: f64,
    pub bpm: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Lane {
    pub id: String,
    pub target: ParameterRef,
    pub keys: Vec<Key>,
    pub stack: Option<Stack>,
    pub muted: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Key {
    pub at: f64,
    pub value: Value,
    pub linear: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ease: Option<Ease>,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Ease {
    In,
    Out,
    Smooth,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Clip {
    pub id: String,
    pub source: Source,
    pub start: f64,
    pub duration: f64,
    pub offset: f64,
    pub rate: f64,
    pub looped: bool,
    pub gain: f64,
    pub muted: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Voice {
    pub path: Vec<String>,
    pub asset: String,
    pub offset: f64,
    pub gain: f64,
    pub rate: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    Timeline(String),
    Audio(String),
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Control {
    Select(String),
    Play,
    Pause,
    Stop,
    Seek(f64),
    Loop(Option<[f64; 2]>),
    Override(ParameterRef, Value),
    Release(ParameterRef),
}
#[derive(Default, Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Snapshot {
    pub selected: Option<String>,
    pub audio: AudioFrame,
    pub beat: f64,
    pub loop_range: Option<[f64; 2]>,
    pub values: Vec<(ParameterRef, Value)>,
    pub diagnostics: Vec<String>,
}
#[derive(Default, Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct AudioFrame {
    pub epoch: u64,
    pub playing: bool,
    pub seconds: f64,
    pub voices: Vec<Voice>,
}
pub trait AudioPlayer {
    fn sync(&mut self, frame: &AudioFrame) -> Result<()>;
}
#[derive(Default)]
pub struct NullPlayer(pub AudioFrame);
impl AudioPlayer for NullPlayer {
    fn sync(&mut self, frame: &AudioFrame) -> Result<()> {
        self.0 = frame.clone();
        Ok(())
    }
}
impl Default for Library {
    fn default() -> Self {
        Self {
            version: 1,
            assets: Default::default(),
            timelines: Default::default(),
        }
    }
}
fn id(s: &str) -> bool {
    (1..=128).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}
pub fn media_path(asset: &str) -> Result<String> {
    if !id(asset) {
        return Err("Invalid media ID".into());
    }
    Ok(format!("media/audio/{asset}"))
}
pub fn load(a: Option<&Authoring>) -> Result<Library> {
    let Some(v) = a.and_then(|a| a.extra.get("timelines")) else {
        return Ok(Library::default());
    };
    let lib: Library = serde_json::from_value(v.clone()).map_err(|e| e.to_string())?;
    lib.validate()?;
    Ok(lib)
}
pub fn store(a: Option<&Authoring>, lib: Library) -> Result<Authoring> {
    lib.validate()?;
    let mut a = a.cloned().unwrap_or(Authoring {
        version: 1,
        palette: None,
        show: None,
        led: None,
        extra: Default::default(),
    });
    a.extra.insert(
        "timelines".into(),
        serde_json::to_value(lib).map_err(|e| e.to_string())?,
    );
    a.validate()?;
    Ok(a)
}
impl Timeline {
    pub fn beat_at(&self, seconds: f64) -> f64 {
        self.convert(seconds, false)
    }
    pub fn seconds_at(&self, beat: f64) -> f64 {
        self.convert(beat, true)
    }
    fn convert(&self, x: f64, inverse: bool) -> f64 {
        let (mut sec, mut beat, mut speed) = (0., 0., 2.);
        for t in &self.tempo {
            let b = beat + (t.at - sec) * speed;
            if (if inverse { b } else { t.at }) > x {
                break;
            }
            sec = t.at;
            beat = b;
            speed = t.bpm / 60.;
        }
        if inverse {
            sec + (x - beat) / speed
        } else {
            beat + (x - sec) * speed
        }
    }
}
fn duration(d: f64) -> bool {
    d.is_finite() && d > 0. && d <= 864000.
}
fn ordered(times: impl Iterator<Item = f64>, end: f64) -> bool {
    let mut prev = -1.;
    for t in times {
        if !(0. ..=end).contains(&t) || t <= prev {
            return false;
        }
        prev = t;
    }
    true
}
impl Library {
    /// Fork just this definition. Nested clips keep their own links.
    pub fn make_independent(&mut self, parent: &str, clip: &str, new_id: &str) -> Result<()> {
        if !id(new_id) || self.timelines.contains_key(new_id) {
            return Err("Expected a fresh timeline ID".into());
        }
        let mut next = self.clone();
        let c = next
            .timelines
            .get_mut(parent)
            .and_then(|t| t.clips.iter_mut().find(|c| c.id == clip))
            .ok_or("Unknown clip")?;
        let Source::Timeline(source) = &mut c.source else {
            return Err("Expected a timeline clip".into());
        };
        let copy = self
            .timelines
            .get(source)
            .ok_or("Unknown timeline")?
            .clone();
        *source = new_id.into();
        next.timelines.insert(new_id.into(), copy);
        next.validate()?;
        *self = next;
        Ok(())
    }

    pub fn validate(&self) -> Result<()> {
        if self.version != 1 || self.timelines.len() > 256 || self.assets.len() > 1024 {
            return Err("Unsupported timeline version or library size".into());
        }
        for (k, a) in &self.assets {
            if !id(k) || !duration(a.duration) {
                return Err("Invalid asset".into());
            }
            if !a.resource.is_empty() {
                crate::bundle::validate_resources(&BTreeMap::from([(a.resource.clone(), vec![])]))?;
            }
        }
        for (k, t) in &self.timelines {
            let mut ids = BTreeSet::new();
            if !id(k)
                || !duration(t.duration)
                || !ordered(t.tempo.iter().map(|v| v.at), t.duration)
                || t.tempo.iter().any(|v| !(1. ..=1000.).contains(&v.bpm))
            {
                return Err(format!("Invalid duration or tempo for {k}"));
            }
            for l in &t.lanes {
                if !id(&l.id)
                    || !ids.insert(&l.id)
                    || !ordered(l.keys.iter().map(|v| v.at), t.duration)
                {
                    return Err(format!("Invalid lane {}", l.id));
                }
                if let Some(s) = &l.stack {
                    crate::scenic::validate(s)?;
                    validate_modulator(&s.root)?;
                }
            }
            for c in &t.clips {
                let end = match &c.source {
                    Source::Timeline(i) => self.timelines.get(i).map(|t| t.duration),
                    Source::Audio(i) => self.assets.get(i).map(|a| a.duration),
                }
                .ok_or_else(|| format!("Missing source for {}", c.id))?;
                if !id(&c.id)
                    || !ids.insert(&c.id)
                    || !duration(c.duration)
                    || !(0. ..t.duration).contains(&c.start)
                    || !(0. ..end).contains(&c.offset)
                    || !(0.01..=16.).contains(&c.rate)
                    || !(0. ..=4.).contains(&c.gain)
                {
                    return Err(format!("Invalid clip {}", c.id));
                }
            }
        }
        for k in self.timelines.keys() {
            self.visit(k, &mut vec![], &mut 4096)?;
        }
        Ok(())
    }
    fn visit<'a>(&'a self, k: &'a str, path: &mut Vec<&'a str>, budget: &mut usize) -> Result<()> {
        if path.contains(&k) {
            return Err(format!("Timeline cycle {} -> {k}", path.join(" -> ")));
        }
        if path.len() >= 16 {
            return Err("Timeline nesting exceeds 16".into());
        }
        let t = &self.timelines[k];
        *budget = budget
            .checked_sub(1 + t.lanes.len() + t.clips.len())
            .ok_or("Timeline expansion exceeds 4096")?;
        path.push(k);
        for c in &t.clips {
            if let Source::Timeline(i) = &c.source {
                self.visit(i, path, budget)?
            }
        }
        path.pop();
        Ok(())
    }
}

fn validate_modulator(n: &crate::model::Node) -> Result<()> {
    if !matches!(
        n.behavior.as_str(),
        "Create.Value"
            | "Create.Value.LFO"
            | "Modify.Value.Clamp"
            | "Modify.Value.Invert"
            | "Modify.Value.MapFromTo"
            | "Modify.Value.MapTo"
            | "Modify.Value.Shape"
            | "Modify.Value.Steps"
            | "Combine.Add"
            | "Combine.Multiply"
    ) || !n.drivers.is_empty()
        || n.instrument.is_some()
        || n.properties
            .get("Clock mode")
            .and_then(crate::scenic::number)
            .unwrap_or_default()
            != 0.
    {
        return Err(format!(
            "Timeline requires a seekable scalar stack, unsupported {}",
            n.behavior
        ));
    }
    for child in &n.children {
        validate_modulator(child)?
    }
    Ok(())
}

impl Lane {
    pub fn sample(&self, t: f64) -> Option<Value> {
        let i = self.keys.partition_point(|k| k.at <= t);
        let a = self.keys.get(i.saturating_sub(1))?;
        if a.linear && i > 0 {
            if let Some(b) = self.keys.get(i) {
                let f = (t - a.at) / (b.at - a.at);
                let f = match a.ease {
                    None => f,
                    Some(Ease::In) => f * f,
                    Some(Ease::Out) => f * (2. - f),
                    Some(Ease::Smooth) => f * f * (3. - 2. * f),
                };
                if let (Some(x), Some(y)) = (a.value.as_f64(), b.value.as_f64()) {
                    return Some(serde_json::json!(x + (y - x) * f));
                }
            }
        }
        Some(a.value.clone())
    }
}
#[derive(Default)]
pub(crate) struct Transport {
    revision: Option<u64>,
    lib: Library,
    state: Snapshot,
    active: bool,
    running: bool,
    cycles: BTreeMap<Vec<String>, u64>,
    manual: BTreeMap<ParameterRef, Value>,
    rows: BTreeMap<ParameterRef, crate::parameters::Descriptor>,
}
use crate::{engine::Engine, parameters::Descriptor, runtime::EngineSession};
impl Engine {
    pub(crate) fn timeline_value(&self, r: &ParameterRef) -> Option<&Value> {
        let values = &self.timeline.state.values;
        let index = values.binary_search_by(|(key, _)| key.cmp(r)).ok()?;
        Some(&values[index].1)
    }
}
impl EngineSession {
    pub fn timeline_control(&mut self, c: Control) -> Result<()> {
        self.engine.control_timeline(c)
    }
    pub fn timeline_snapshot(&self) -> Snapshot {
        self.engine.timeline.state.clone()
    }
    pub fn sync_audio(&self, player: &mut dyn AudioPlayer) -> Result<()> {
        player.sync(&self.engine.timeline.state.audio)
    }
}
type Output = BTreeMap<ParameterRef, (String, Value)>;
impl Transport {
    fn refresh(&mut self, e: &Engine) -> Result<()> {
        if self.revision == Some(e.revision()) {
            return Ok(());
        }
        let p = e.project();
        let l = load(p.authoring.as_ref())?;
        if self.lib != l {
            self.state.audio.epoch += 1;
            self.lib = l;
            if self
                .state
                .selected
                .as_ref()
                .is_some_and(|k| !self.lib.timelines.contains_key(k))
            {
                self.state.selected = None;
                self.active = false;
                self.running = false;
                self.manual.clear();
            }
            if let Some(k) = &self.state.selected {
                let d = self.lib.timelines[k].duration;
                self.state.audio.seconds = self.state.audio.seconds.min(d);
                self.state.loop_range = self.state.loop_range.filter(|r| r[1] <= d);
            }
        }
        self.rows.clear();
        if !self.lib.timelines.is_empty() {
            for d in crate::parameters::catalogue(p) {
                if crate::parameters::remote_writable(p, &d) {
                    self.rows.insert(d.reference.clone(), d);
                }
            }
        }
        self.manual.retain(|k, _| self.rows.contains_key(k));
        self.revision = Some(e.revision());
        Ok(())
    }
    pub(crate) fn control(&mut self, e: &Engine, c: Control) -> Result<()> {
        self.refresh(e)?;
        if let Control::Select(k) = c {
            if !self.lib.timelines.contains_key(&k) {
                return Err("Unknown timeline".into());
            }
            let epoch = self.state.audio.epoch + 1;
            self.state = Snapshot {
                selected: Some(k),
                ..Default::default()
            };
            self.state.audio.epoch = epoch;
            self.manual.clear();
            self.running = false;
            self.active = true;
            return Ok(());
        }
        let d = self.lib.timelines[self
            .state
            .selected
            .as_ref()
            .ok_or("Select a timeline first")?]
        .duration;
        let a = &mut self.state.audio;
        match c {
            Control::Play => {
                if a.seconds >= d {
                    a.seconds = 0.;
                    a.epoch += 1;
                }
                self.active = true;
                self.running = true;
            }
            Control::Pause => self.running = false,
            Control::Stop => {
                self.running = false;
                self.active = false;
                a.seconds = 0.;
                a.epoch += 1;
                self.manual.clear();
            }
            Control::Seek(t) if (0. ..=d).contains(&t) => {
                a.seconds = t;
                a.epoch += 1;
                self.active = true;
            }
            Control::Loop(r) if r.is_none_or(|[x, y]| x >= 0. && x < y && y <= d) => {
                self.state.loop_range = r;
                a.epoch += 1;
            }
            Control::Override(r, v) => {
                let row = self.rows.get(&r).ok_or("Missing parameter")?;
                crate::parameters::timeline_value(e.project(), row, &v)?;
                self.manual.insert(r, v);
            }
            Control::Release(r) => {
                self.manual.remove(&r);
            }
            _ => return Err("Invalid timeline transport position".into()),
        }
        Ok(())
    }
    pub(crate) fn frame(&mut self, e: &Engine, delta: f64, paused: bool, out: &mut Output) {
        let s = &mut self.state;
        s.diagnostics.clear();
        s.values.clear();
        s.audio.voices.clear();
        if let Err(err) = self.refresh(e) {
            self.state.diagnostics.push(err);
            self.state.audio.playing = false;
            return;
        }
        let s = &mut self.state;
        let Some(k) = &s.selected else {
            s.audio.playing = false;
            return;
        };
        let t = &self.lib.timelines[k];
        let a = &mut s.audio;
        if self.running && !paused {
            a.seconds += delta;
            if let Some([start, end]) = s.loop_range {
                if a.seconds >= end {
                    a.seconds = start + (a.seconds - start).rem_euclid(end - start);
                    a.epoch += 1;
                }
            } else if a.seconds >= t.duration {
                a.seconds = t.duration;
                self.running = false;
            }
        }
        a.playing = self.running && !paused;
        s.beat = t.beat_at(a.seconds);
        let mut values = BTreeMap::new();
        let mut cycles = BTreeMap::new();
        if self.active {
            let mut render = Render {
                cycles: &mut cycles,
                lib: &self.lib,
                rows: &self.rows,
                e,
                values: &mut values,
                voices: &mut a.voices,
                diagnostics: &mut s.diagnostics,
            };
            render.visit(t, a.seconds, &mut vec![k.clone()], 1., 1.);
        }
        if cycles
            .iter()
            .any(|(k, n)| self.cycles.get(k).is_some_and(|old| old != n))
        {
            a.epoch += 1;
        }
        self.cycles = cycles;
        values.extend(self.manual.clone());
        for (r, v) in values {
            let Some(d) = self.rows.get(&r) else { continue };
            match crate::parameters::timeline_value(e.project(), d, &v) {
                Ok(native) => {
                    out.insert(r.clone(), (d.key.clone(), native));
                    s.values.push((r, v));
                }
                Err(err) => s.diagnostics.push(err),
            }
        }
    }
}
struct Render<'a> {
    cycles: &'a mut BTreeMap<Vec<String>, u64>,
    lib: &'a Library,
    rows: &'a BTreeMap<ParameterRef, Descriptor>,
    e: &'a Engine,
    values: &'a mut BTreeMap<ParameterRef, Value>,
    voices: &'a mut Vec<Voice>,
    diagnostics: &'a mut Vec<String>,
}
impl Render<'_> {
    fn visit(&mut self, t: &Timeline, time: f64, path: &mut Vec<String>, rate: f64, gain: f64) {
        for l in t.lanes.iter().filter(|l| !l.muted) {
            let Some(d) = self.rows.get(&l.target) else {
                self.diagnostics
                    .push(format!("Unresolved parameter in {}", l.id));
                continue;
            };
            let mut v = if matches!(d.kind.as_str(), "float" | "integer") {
                l.sample(time)
            } else {
                l.keys
                    .get(l.keys.partition_point(|k| k.at <= time).saturating_sub(1))
                    .map(|k| k.value.clone())
            };
            if d.kind == "integer" {
                if let Some(x) = v.as_ref().and_then(Value::as_f64) {
                    v = Some(serde_json::json!(x.round()));
                }
            }
            if let Some(stack) = l.stack.as_ref().filter(|s| s.enabled) {
                let Some(x) = self
                    .e
                    .timeline_scalar(stack, time, d)
                    .filter(|x| x.is_finite() && matches!(d.kind.as_str(), "float" | "integer"))
                else {
                    self.diagnostics
                        .push(format!("Expected numeric modulation in {}", l.id));
                    continue;
                };
                let high = v.as_ref().and_then(Value::as_f64).unwrap_or(d.max);
                let y = d.min + (high - d.min) * x.clamp(0., 1.);
                v = Some(serde_json::json!(if d.kind == "integer" {
                    y.round()
                } else {
                    y
                }));
            }
            if let Some(v) = v {
                self.values.insert(l.target.clone(), v);
            }
        }
        for c in t
            .clips
            .iter()
            .filter(|c| !c.muted && time >= c.start && time < c.start + c.duration)
        {
            let duration = match &c.source {
                Source::Timeline(k) => self.lib.timelines[k].duration,
                Source::Audio(k) => self.lib.assets[k].duration,
            };
            let mut local = c.offset + (time - c.start) * c.rate;
            if c.looped {
                let mut key = path.clone();
                key.push(c.id.clone());
                self.cycles.insert(key, (local / duration).floor() as u64);
                local = local.rem_euclid(duration)
            } else if local >= duration {
                continue;
            }
            path.push(c.id.clone());
            match &c.source {
                Source::Timeline(k) => self.visit(
                    &self.lib.timelines[k],
                    local,
                    path,
                    rate * c.rate,
                    gain * c.gain,
                ),
                Source::Audio(k) => self.voices.push(Voice {
                    path: path.clone(),
                    asset: k.clone(),
                    offset: local,
                    rate: rate * c.rate,
                    gain: gain * c.gain,
                }),
            }
            path.pop();
        }
    }
}

impl Engine {
    #[cfg(feature = "remote")]
    pub(crate) fn timeline_request(
        &mut self,
        control: Option<Control>,
        busy: bool,
    ) -> Result<Value> {
        if let Some(c) = control {
            if busy {
                return Err("Close the active preview first".into());
            }
            self.control_timeline(c)?;
        }
        serde_json::to_value(&self.timeline.state).map_err(|e| e.to_string())
    }
    #[cfg(feature = "native")]
    pub(crate) fn timeline_audio(&self) -> &AudioFrame {
        &self.timeline.state.audio
    }
}
