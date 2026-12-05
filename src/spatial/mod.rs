//! Shared spatial systems live on ordinary fixture nodes. Native/WASM identical.
mod emitters;
mod graph;
use crate::model::{Bank, Fixture, Result, Snapshot};
pub use emitters::{Emitter, Payload};
use graph::{Graph, ParticleIndex};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::Arc;
use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap},
};
type V = [f64; 3];
const STEP: f64 = 1. / 30.;
const MAX_PIXELS: usize = 32768;
const MAX_PARTICLES: usize = 512;
pub(crate) const FIRE: &str = "Spatial.System.Fire";
pub(crate) const SPARKS: &str = "Spatial.System.Sparks";
pub(crate) const FUEL: &str = "Spatial.Emit.Fuel";
pub(crate) const EMIT_SPARKS: &str = "Spatial.Emit.Sparks";
pub(crate) const SAMPLE_FIRE: &str = "Spatial.Sample.Fire";
pub(crate) const SAMPLE_SPARKS: &str = "Spatial.Sample.Sparks";
fn distance(a: V, b: V) -> f64 {
    a.iter()
        .zip(b)
        .map(|(a, b)| (a - b).powi(2))
        .sum::<f64>()
        .sqrt()
}
fn num(p: &BTreeMap<String, Value>, k: &str, default: f64) -> f64 {
    p.get(k)
        .and_then(Value::as_f64)
        .filter(|v| v.is_finite())
        .unwrap_or(default)
}
fn text<'a>(p: &'a BTreeMap<String, Value>, k: &str) -> &'a str {
    p.get(k).and_then(Value::as_str).unwrap_or("")
}
fn flag(p: &BTreeMap<String, Value>, k: &str) -> bool {
    p.get(k).and_then(Value::as_bool).unwrap_or(true)
}
fn vector(p: &BTreeMap<String, Value>, k: &str, default: V) -> V {
    p.get(k)
        .and_then(|v| crate::scenic::vector(v).ok())
        .unwrap_or(default)
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Pixel {
    key: String,
    position: V,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Particle {
    position: V,
    velocity: V,
    age: f64,
    life: f64,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct State {
    kind: String,
    clock: Option<f64>,
    accumulator: f64,
    steps: u64,
    seed: u64,
    configured_seed: u64,
    pixels: Arc<Vec<Pixel>>,
    heat: Vec<f64>,
    particles: Vec<Particle>,
    #[serde(skip)]
    graph: Arc<Graph>,
}
impl State {
    pub fn validate(&self, behavior: &str, time: f64) -> Result<()> {
        if !matches!(behavior, FIRE | SPARKS)
            || self.kind != behavior
            || self
                .clock
                .is_some_and(|v| !v.is_finite() || v < 0. || v > time + 1e-6)
            || !self.accumulator.is_finite()
            || !(0. ..STEP + 1e-6).contains(&self.accumulator)
            || self.pixels.len() > MAX_PIXELS
            || self.heat.len() != self.pixels.len()
            || self.particles.len() > MAX_PARTICLES
            || self
                .heat
                .iter()
                .any(|v| !v.is_finite() || !(0. ..=1.).contains(v))
            || self.pixels.iter().any(|p| {
                p.key.len() > 512 || p.position.iter().any(|v| !v.is_finite() || v.abs() > 1e6)
            })
            || self.particles.iter().any(|p| {
                p.position
                    .iter()
                    .chain(&p.velocity)
                    .any(|v| !v.is_finite() || v.abs() > 1e6)
                    || !p.age.is_finite()
                    || !p.life.is_finite()
                    || p.age < 0.
                    || p.life <= 0.
                    || p.life > 60.
                    || p.age > p.life
            })
        {
            return Err("Invalid shared spatial system checkpoint".into());
        }
        Ok(())
    }
    fn random(&mut self) -> f64 {
        self.seed = self
            .seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.seed >> 11) as f64 / ((1u64 << 53) as f64)
    }
    fn sync(&mut self, points: Vec<Pixel>, radius: f64) -> Result<()> {
        if *self.pixels == points && !self.graph.edges.is_empty() && self.graph_radius() == radius {
            return Ok(());
        }
        let graph = Graph::build(&points, radius)?;
        let old: HashMap<_, _> = self
            .pixels
            .iter()
            .zip(&self.heat)
            .map(|(p, h)| (p.key.as_str(), *h))
            .collect();
        let heat = points
            .iter()
            .map(|p| old.get(p.key.as_str()).copied().unwrap_or(0.))
            .collect();
        self.pixels = Arc::new(points);
        self.heat = heat;
        self.graph = Arc::new(graph);
        Ok(())
    }
    fn graph_radius(&self) -> f64 {
        self.graph.radius()
    }
    fn heat_at(&self, p: V, r: f64) -> f64 {
        let mut heat = 0.;
        let mut weight = 0.;
        for i in self.graph.nearby(p, r) {
            let w = (1. - distance(p, self.pixels[i].position) / r).max(0.);
            heat += w * self.heat[i];
            weight += w;
        }
        if weight > 0. {
            heat / weight
        } else {
            0.
        }
    }
}
#[derive(Clone)]
struct System {
    kind: String,
    properties: BTreeMap<String, Value>,
}
#[derive(Clone)]
struct Source {
    key: String,
    target: String,
    kind: String,
    position: V,
    follows: bool,
    fixture: String,
    rate: f64,
    radius: f64,
    velocity: V,
    life: f64,
}
#[derive(Clone)]
struct Sample {
    key: String,
    target: String,
    kind: String,
    fixture: String,
    gain: f64,
}
#[derive(Default)]
struct Declarations {
    domains: BTreeMap<String, (String, String)>,
    known_systems: BTreeMap<String, String>,
    systems: BTreeMap<String, System>,
    sources: BTreeMap<String, Source>,
    samples: BTreeMap<String, Sample>,
}
#[derive(Default)]
pub(crate) struct Frame {
    collect: bool,
    declarations: RefCell<Declarations>,
    outputs: BTreeMap<String, Vec<[f64; 4]>>,
    stats: BTreeMap<String, Value>,
    positions: BTreeMap<String, V>,
    pub diagnostics: Vec<String>,
}
impl Frame {
    pub fn probe(project: &crate::model::Project) -> Self {
        let frame = Self {
            collect: true,
            ..Self::default()
        };
        fn walk(node: &crate::model::Node, fixture: &str, layer: usize, d: &mut Declarations) {
            let key = format!("{fixture}/{layer}/{}", node.id);
            if matches!(node.behavior.as_str(), FIRE | SPARKS) {
                d.known_systems.insert(key.clone(), node.behavior.clone());
            }
            if node.behavior == SAMPLE_FIRE {
                d.domains.insert(
                    key,
                    (fixture.into(), text(&node.properties, "System").into()),
                );
            }
            for child in node.children.iter().chain(node.drivers.values()) {
                walk(child, fixture, layer, d);
            }
        }
        for (fixture, layers) in &project.content {
            for (layer, stack) in layers.iter().enumerate() {
                if let Some(stack) = stack {
                    walk(
                        &stack.root,
                        fixture,
                        layer,
                        &mut frame.declarations.borrow_mut(),
                    );
                }
            }
        }
        frame
    }
    pub fn evaluate(
        &self,
        id: &str,
        behavior: &str,
        p: &BTreeMap<String, Value>,
        fixture: &Fixture,
        bank: &mut Bank,
    ) {
        if matches!(behavior, FUEL | EMIT_SPARKS) {
            if flag(p, "Enabled") && bank.spatial_emitters.len() < 256 {
                let rate =
                    num(p, "Rate", 1.).clamp(0., 10000.) * bank.value.unwrap_or(1.).clamp(0., 1.);
                let radius = num(p, "Radius", 1.).clamp(0.001, 1000.);
                let payload = if behavior == FUEL {
                    Payload::Fuel { rate, radius }
                } else {
                    Payload::Sparks {
                        rate,
                        radius,
                        velocity: vector(p, "Velocity", [0., 1.2, 0.])
                            .map(|v| v.clamp(-1000., 1000.)),
                        lifetime: num(p, "Lifetime", 2.).clamp(0.01, 60.),
                    }
                };
                bank.spatial_emitters.push(Emitter {
                    key: id.into(),
                    system: text(p, "System").into(),
                    fixture: fixture.id.clone(),
                    position: bank
                        .position
                        .or_else(|| self.positions.get(&fixture.id).copied())
                        .unwrap_or(fixture.position),
                    follows_fixture: bank.position.is_none(),
                    payload,
                });
            }
            return;
        }
        if self.collect {
            let mut d = self.declarations.borrow_mut();
            match behavior {
                FIRE | SPARKS => {
                    if d.systems.len() < 64 {
                        d.systems.insert(
                            id.into(),
                            System {
                                kind: behavior.into(),
                                properties: p.clone(),
                            },
                        );
                    }
                }
                SAMPLE_FIRE | SAMPLE_SPARKS => {
                    if behavior == SAMPLE_FIRE {
                        d.domains
                            .insert(id.into(), (fixture.id.clone(), text(p, "System").into()));
                    }
                    if d.samples.len() < 2048 {
                        d.samples.insert(
                            id.into(),
                            Sample {
                                key: id.into(),
                                target: text(p, "System").into(),
                                kind: behavior.into(),
                                fixture: fixture.id.clone(),
                                gain: num(p, "Gain", 1.).clamp(0., 100.),
                            },
                        );
                    }
                    bank.colors = Some(vec![[0., 0., 0., 1.]; fixture.pixel_positions.len()]);
                }
                _ => {}
            }
        } else if matches!(behavior, SAMPLE_FIRE | SAMPLE_SPARKS) {
            bank.colors = Some(
                self.outputs
                    .get(id)
                    .cloned()
                    .unwrap_or_else(|| vec![[0., 0., 0., 1.]; fixture.pixel_positions.len()]),
            );
        } else if let Some(stats) = self.stats.get(id) {
            bank.channels.insert("Spatial system".into(), stats.clone());
        }
    }
    pub fn finish(
        self,
        snapshot: &Snapshot,
        nodes: &mut HashMap<String, crate::engine::NodeState>,
        time: f64,
        dt: f64,
    ) -> Self {
        let mut d = self.declarations.into_inner();
        let mut frame = Self::default();
        let fixtures: BTreeMap<_, _> = snapshot
            .fixtures
            .iter()
            .map(|f| (f.fixture.id.as_str(), f))
            .collect();
        frame.positions = fixtures
            .iter()
            .map(|(id, f)| {
                (
                    (*id).to_owned(),
                    f.result.position.unwrap_or(f.fixture.position),
                )
            })
            .collect();
        for f in fixtures.values() {
            for bank in &f.layers {
                for emitter in &bank.spatial_emitters {
                    if emitter.validate().is_err() || d.sources.len() >= 256 {
                        continue;
                    }
                    let (kind, rate, radius, velocity, life) = match emitter.payload {
                        Payload::Fuel { rate, radius } => (FUEL, rate, radius, [0.; 3], 1.),
                        Payload::Sparks {
                            rate,
                            radius,
                            velocity,
                            lifetime,
                        } => (EMIT_SPARKS, rate, radius, velocity, lifetime),
                    };
                    d.sources
                        .entry(emitter.key.clone())
                        .or_insert_with(|| Source {
                            key: emitter.key.clone(),
                            target: emitter.system.clone(),
                            kind: kind.into(),
                            position: emitter.position,
                            follows: emitter.follows_fixture,
                            fixture: emitter.fixture.clone(),
                            rate,
                            radius,
                            velocity,
                            life,
                        });
                }
            }
        }
        let sample_pixels = d
            .samples
            .values()
            .filter_map(|sample| fixtures.get(sample.fixture.as_str()))
            .map(|f| {
                f.result
                    .pixel_positions
                    .as_ref()
                    .unwrap_or(&f.fixture.pixel_positions)
                    .len()
                    .min(crate::model::MAX_PIXELS)
            })
            .sum::<usize>();
        if sample_pixels > 65536 {
            frame
                .diagnostics
                .push("Shared samplers exceed 65536 pixel reads per frame".into());
            return frame;
        }
        for source in d.sources.values_mut() {
            if source.follows {
                if let Some(f) = fixtures.get(source.fixture.as_str()) {
                    source.position = f.result.position.unwrap_or(f.fixture.position);
                }
            }
        }
        for source in d.sources.values() {
            if !source.target.is_empty()
                && d.known_systems
                    .get(&source.target)
                    .is_none_or(|kind| kind != if source.kind == FUEL { FIRE } else { SPARKS })
                && !d.systems.get(&source.target).is_some_and(|system| {
                    system.kind == if source.kind == FUEL { FIRE } else { SPARKS }
                })
            {
                frame.diagnostics.push(format!(
                    "{}: missing or incompatible emitter target {}",
                    source.fixture, source.target
                ));
            }
        }
        for (key, node) in nodes.iter_mut() {
            if !d.systems.contains_key(key) {
                if let Some(state) = &mut node.spatial {
                    state.clock = Some(time);
                }
            }
        }
        let mut states = BTreeMap::new();
        let mut total_pixels = 0;
        for (kind, system) in &d.systems {
            let state = nodes
                .entry(kind.clone())
                .or_default()
                .spatial
                .get_or_insert_with(|| State {
                    kind: system.kind.clone(),
                    seed: num(&system.properties, "Seed", 1.) as u64,
                    ..State::default()
                });
            let configured_seed = num(&system.properties, "Seed", 1.) as u64;
            if state.configured_seed != configured_seed {
                state.seed = configured_seed;
                state.configured_seed = configured_seed;
            }
            if system.kind == FIRE {
                let mut points = BTreeMap::new();
                for (fixture, _) in d.domains.values().filter(|(_, target)| target == kind) {
                    if let Some(f) = fixtures.get(fixture.as_str()) {
                        for (index, position) in mapped(f).into_iter().enumerate() {
                            let key = format!("{fixture}/{index}");
                            points.entry(key.clone()).or_insert(Pixel { key, position });
                        }
                    }
                }
                total_pixels += points.len();
                if total_pixels > MAX_PIXELS {
                    frame
                        .diagnostics
                        .push("Shared systems exceed 32768 mapped pixels".into());
                    continue;
                }
                if let Err(error) = state.sync(
                    points.into_values().collect(),
                    num(&system.properties, "Neighbor distance", 0.18).clamp(0.001, 1000.),
                ) {
                    frame.diagnostics.push(error);
                    continue;
                }
            }
            states.insert(kind.clone(), state.clone());
        }
        // Only fire -> sparks dependencies are accepted; all fire steps precede sparks.
        for fire in [true, false] {
            for (key, system) in d.systems.iter().filter(|(_, s)| (s.kind == FIRE) == fire) {
                let Some(mut state) = states.remove(key) else {
                    continue;
                };
                let elapsed = state.clock.map_or(dt, |last| (time - last).clamp(0., 0.25));
                state.clock = Some(time);
                if flag(&system.properties, "Enabled") {
                    state.accumulator += elapsed;
                    let sources: Vec<_> = d
                        .sources
                        .values()
                        .filter(|s| {
                            s.target == *key && s.kind == if fire { FUEL } else { EMIT_SPARKS }
                        })
                        .filter(|s| {
                            system
                                .properties
                                .get("All emitters")
                                .and_then(Value::as_bool)
                                .unwrap_or(false)
                                || system
                                    .properties
                                    .get("Emitters")
                                    .and_then(Value::as_array)
                                    .is_some_and(|ids| {
                                        ids.iter().any(|v| v.as_str() == Some(s.key.as_str()))
                                    })
                        })
                        .collect();
                    for _ in 0..8 {
                        if state.accumulator + 1e-9 < STEP {
                            break;
                        }
                        state.accumulator = (state.accumulator - STEP).max(0.);
                        state.steps = state.steps.saturating_add(1);
                        if fire {
                            step_fire(&mut state, system, &sources);
                        } else {
                            let heat_key = text(&system.properties, "Heat system");
                            let heat = d
                                .systems
                                .get(heat_key)
                                .filter(|s| s.kind == FIRE && flag(&s.properties, "Enabled"))
                                .and_then(|_| states.get(heat_key));
                            step_sparks(&mut state, system, &sources, heat);
                        }
                    }
                }
                frame.stats.insert(key.clone(),json!({"steps":state.steps,"pixels":state.heat.len(),"particles":state.particles.len(),"emitters":d.sources.values().filter(|s|s.target==*key).count()}));
                nodes.entry(key.clone()).or_default().spatial = Some(state.clone());
                states.insert(key.clone(), state);
            }
        }
        let fire_indices: BTreeMap<&str, HashMap<&str, usize>> = states
            .iter()
            .filter(|(_, state)| state.kind == FIRE)
            .map(|(key, state)| {
                (
                    key.as_str(),
                    state
                        .pixels
                        .iter()
                        .enumerate()
                        .map(|(i, p)| (p.key.as_str(), i))
                        .collect(),
                )
            })
            .collect();
        let particle_indices: BTreeMap<&str, ParticleIndex> = states
            .iter()
            .filter(|(_, state)| state.kind == SPARKS)
            .map(|(key, state)| {
                let radius =
                    num(&d.systems[key].properties, "Sample radius", 0.15).clamp(0.001, 100.);
                (key.as_str(), ParticleIndex::new(&state.particles, radius))
            })
            .collect();
        for sample in d.samples.values() {
            let Some(f) = fixtures.get(sample.fixture.as_str()) else {
                continue;
            };
            let points = mapped(f);
            let expected = if sample.kind == SAMPLE_FIRE {
                FIRE
            } else {
                SPARKS
            };
            let system = d.systems.get(&sample.target).filter(|s| s.kind == expected);
            let state = states.get(&sample.target);
            let mut colors = vec![[0., 0., 0., 1.]; points.len()];
            if let (Some(system), Some(state)) = (system, state) {
                if flag(&system.properties, "Enabled") {
                    if expected == FIRE {
                        let indices = &fire_indices[sample.target.as_str()];
                        for (i, c) in colors.iter_mut().enumerate() {
                            let key = format!("{}/{i}", sample.fixture);
                            let h = indices.get(key.as_str()).map_or(0., |j| state.heat[*j])
                                * sample.gain;
                            let h = (h * 1.3).clamp(0., 1.);
                            *c = [h, (h * h * 0.72).min(1.), h.powi(5) * 0.3, 1.];
                        }
                    } else {
                        let index = &particle_indices[sample.target.as_str()];
                        for (p, c) in points.iter().zip(&mut colors) {
                            let level = index.intensity(&state.particles, *p) * sample.gain;
                            let v = level.min(1.);
                            *c = [v, v * 0.8, v * 0.3, 1.];
                        }
                    }
                }
            } else if !sample.target.is_empty()
                && d.known_systems
                    .get(&sample.target)
                    .is_none_or(|kind| kind != expected)
            {
                frame.diagnostics.push(format!(
                    "{}: missing or incompatible shared system {}",
                    sample.fixture, sample.target
                ));
            }
            frame.outputs.insert(sample.key.clone(), colors);
        }
        frame
    }
}
fn mapped(f: &crate::model::FixtureSnapshot) -> Vec<V> {
    let base = f.result.position.unwrap_or(f.fixture.position);
    let rotation = f.result.rotation.unwrap_or(f.fixture.rotation);
    f.result
        .pixel_positions
        .as_deref()
        .unwrap_or(&f.fixture.pixel_positions)
        .iter()
        .take(crate::model::MAX_PIXELS)
        .map(|local| {
            let mut p = *local;
            for (axis, turn) in rotation.iter().enumerate() {
                let (a, b) = [(1, 2), (2, 0), (0, 1)][axis];
                let (s, c) = (turn * std::f64::consts::TAU).sin_cos();
                let (x, y) = (p[a], p[b]);
                p[a] = x * c - y * s;
                p[b] = x * s + y * c;
            }
            std::array::from_fn(|i| base[i] + p[i])
        })
        .collect()
}
fn step_fire(state: &mut State, system: &System, sources: &[&Source]) {
    let p = &system.properties;
    let transport = num(p, "Transport", 0.9);
    let mut next = state
        .heat
        .iter()
        .enumerate()
        .map(|(i, h)| {
            let edges = &state.graph.edges[i];
            let mix = (STEP * transport / state.graph.spacings[i]).clamp(0., 0.85);
            let incoming = edges.iter().map(|(j, w)| state.heat[*j] * w).sum::<f64>();
            let v = if edges.is_empty() {
                *h
            } else {
                h * (1. - mix) + incoming * mix
            };
            (v * (-num(p, "Cooling", 0.35) * STEP).exp() - 0.0005).max(0.)
        })
        .collect::<Vec<_>>();
    for (i, h) in next.iter_mut().enumerate() {
        for source in sources {
            let t =
                (1. - distance(state.pixels[i].position, source.position) / source.radius).max(0.);
            let amount = t * t * (3. - 2. * t) * source.rate.clamp(0., 10.);
            if amount > 0. {
                let fuel = if state.random() < 0.16 {
                    0.4 + 0.5 * state.random()
                } else {
                    0.008
                };
                *h = (*h + amount * fuel).min(1.);
            }
        }
    }
    state.heat = next;
}
fn step_sparks(state: &mut State, system: &System, sources: &[&Source], heat: Option<&State>) {
    let p = &system.properties;
    for source in sources {
        let births = source.rate * num(p, "Rate", 1.).clamp(0., 10.) * STEP;
        let count = births.floor() as usize + usize::from(state.random() < births.fract());
        for _ in 0..count.min(MAX_PARTICLES.saturating_sub(state.particles.len())) {
            let position = std::array::from_fn(|i| {
                source.position[i] + (state.random() - 0.5) * source.radius * 2.
            });
            state.particles.push(Particle {
                position,
                velocity: source.velocity,
                age: 0.,
                life: source.life,
            });
        }
    }
    let wind = vector(p, "Wind", [0.1, 0., 0.]).map(|v| v.clamp(-1000., 1000.));
    let gravity = vector(p, "Gravity", [0., -0.17, 0.]).map(|v| v.clamp(-1000., 1000.));
    let influence = num(p, "Heat influence", 0.6).clamp(0., 10.);
    let radius = num(p, "Heat radius", 0.3).clamp(0.001, 100.);
    for spark in &mut state.particles {
        let h = heat.map_or(0., |s| s.heat_at(spark.position, radius));
        for i in 0..3 {
            spark.velocity[i] +=
                (wind[i] + gravity[i] + if i == 1 { h * influence } else { 0. }) * STEP;
            spark.position[i] += spark.velocity[i] * STEP;
        }
        spark.age += STEP;
    }
    state
        .particles
        .retain(|s| s.age < s.life && s.position.iter().all(|v| v.is_finite() && v.abs() < 1e6));
}
/// Validate authored values without requiring targets to exist during imports.
pub(crate) fn validate_node(node: &crate::model::Node) -> Result<()> {
    if !node.behavior.starts_with("Spatial.System.")
        && !node.behavior.starts_with("Spatial.Emit.")
        && !node.behavior.starts_with("Spatial.Sample.")
    {
        return Ok(());
    }
    if ["System", "Heat system", "Emitters"]
        .iter()
        .any(|key| node.drivers.contains_key(*key))
    {
        return Err("Spatial references and emitter lists are authored selections, not scalar driver inputs".into());
    }
    for key in [
        "Neighbor distance",
        "Radius",
        "Lifetime",
        "Heat radius",
        "Sample radius",
    ] {
        if node
            .properties
            .get(key)
            .and_then(Value::as_f64)
            .is_some_and(|v| v <= 0. || v > if key == "Lifetime" { 60. } else { 1000. })
        {
            return Err(format!("{key} must be positive and bounded"));
        }
    }
    for key in ["Rate", "Gain", "Cooling", "Transport", "Heat influence"] {
        if node
            .properties
            .get(key)
            .and_then(Value::as_f64)
            .is_some_and(|v| !(0. ..=10000.).contains(&v))
        {
            return Err(format!("{key} must be 0..10000"));
        }
    }
    for key in ["System", "Heat system"] {
        if node
            .properties
            .get(key)
            .and_then(Value::as_str)
            .is_some_and(|v| v.len() > 512)
        {
            return Err("Spatial reference exceeds 512 bytes".into());
        }
    }
    Ok(())
}
pub(crate) fn authored(project: &crate::model::Project) -> BTreeMap<String, String> {
    fn walk(n: &crate::model::Node, prefix: &str, out: &mut BTreeMap<String, String>) {
        if n.behavior.starts_with("Spatial.") {
            out.insert(format!("{prefix}/{}", n.id), n.behavior.clone());
        }
        for n in n.children.iter().chain(n.drivers.values()) {
            walk(n, prefix, out);
        }
    }
    let mut out = BTreeMap::new();
    for (f, layers) in &project.content {
        for (layer, s) in layers.iter().enumerate() {
            if let Some(s) = s {
                walk(&s.root, &format!("{f}/{layer}"), &mut out);
            }
        }
    }
    out
}
/// Deletion and behavior replacement must not leave references that could later
/// bind to a newly allocated node reusing the same ID. Runs in the edit transaction.
pub(crate) fn reconcile(before: &BTreeMap<String, String>, project: &mut crate::model::Project) {
    let after = authored(project);
    let removed = before
        .iter()
        .filter(|(k, v)| after.get(*k) != Some(*v))
        .map(|(k, _)| k.as_str())
        .collect::<std::collections::HashSet<_>>();
    if removed.is_empty() {
        return;
    }
    fn walk(n: &mut crate::model::Node, removed: &std::collections::HashSet<&str>) {
        if n.behavior.starts_with("Spatial.") {
            for key in ["System", "Heat system"] {
                if n.properties
                    .get(key)
                    .and_then(Value::as_str)
                    .is_some_and(|s| removed.contains(s))
                {
                    n.properties.insert(key.into(), json!(""));
                }
            }
            if let Some(ids) = n
                .properties
                .get_mut("Emitters")
                .and_then(Value::as_array_mut)
            {
                ids.retain(|v| !v.as_str().is_some_and(|s| removed.contains(s)));
            }
        }
        for n in n.children.iter_mut().chain(n.drivers.values_mut()) {
            walk(n, removed);
        }
    }
    for stack in project.content.values_mut().flatten().flatten() {
        walk(&mut stack.root, &removed);
    }
}
pub(crate) fn validate_project(project: &crate::model::Project) -> Result<()> {
    let nodes = authored(project);
    for (prefix, limit) in [
        ("Spatial.System.", 64),
        ("Spatial.Emit.", 256),
        ("Spatial.Sample.", 2048),
    ] {
        if nodes
            .values()
            .filter(|kind| kind.starts_with(prefix))
            .count()
            > limit
        {
            return Err(format!("At most {limit} {prefix} blocks"));
        }
    }
    Ok(())
}

/// Authoring history does not rewind surviving shared simulations. Other node
/// latches follow the existing history policy and are recreated.
pub(crate) fn retain_history_state(
    nodes: &mut HashMap<String, crate::engine::NodeState>,
    project: &crate::model::Project,
) {
    let authored = authored(project);
    nodes.retain(|key, node| {
        let spatial = node
            .spatial
            .take()
            .filter(|state| authored.get(key).is_some_and(|kind| kind == &state.kind));
        *node = crate::engine::NodeState::default();
        node.spatial = spatial;
        node.spatial.is_some()
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    fn pixels() -> Vec<Pixel> {
        vec![
            Pixel {
                key: "a".into(),
                position: [0., 0., 0.],
            },
            Pixel {
                key: "b".into(),
                position: [0., 0.05, 0.],
            },
            Pixel {
                key: "far".into(),
                position: [8., 0., 0.],
            },
        ]
    }
    // Reference equations retained from the approved pixel-graph prototype.
    #[test]
    fn fire_transport_matches_prototype_on_irregular_and_duplicate_pixels() {
        let positions = [
            [0., 0., 0.],
            [0., 0.025, 0.],
            [0., 0.085, 0.],
            [0., 0.085, 0.],
            [0., 0.17, 0.],
            [3., 0., 0.],
        ];
        let points = positions
            .iter()
            .enumerate()
            .map(|(i, p)| Pixel {
                key: i.to_string(),
                position: *p,
            })
            .collect::<Vec<_>>();
        let mut state = State::default();
        state.sync(points, 0.18).unwrap();
        state.heat = vec![0.8, 0.1, 0.3, 0.5, 0.05, 0.2];
        let mut expected = state.heat.clone();
        let system = System {
            kind: FIRE.into(),
            properties: BTreeMap::from([("Transport".into(), json!(0.9))]),
        };
        for _ in 0..24 {
            expected = positions
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    let mut edges = positions
                        .iter()
                        .enumerate()
                        .filter_map(|(j, q)| {
                            let d = distance(*p, *q);
                            (i != j && d <= 0.18).then(|| {
                                (
                                    j,
                                    d,
                                    (((p[1] - q[1]) / d.max(0.001)) * 2.8).exp() / (d + 0.02),
                                )
                            })
                        })
                        .collect::<Vec<_>>();
                    edges.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
                    edges.truncate(24);
                    let sum = edges.iter().map(|e| e.2).sum::<f64>();
                    let spacing = edges.iter().map(|e| e.1 * e.2 / sum).sum::<f64>().max(0.02);
                    let mean = edges.iter().map(|e| expected[e.0] * e.2 / sum).sum::<f64>();
                    let mix = (STEP * 0.9 / spacing).min(0.85);
                    let h = if edges.is_empty() {
                        expected[i]
                    } else {
                        expected[i] * (1. - mix) + mean * mix
                    };
                    (h * (-0.35 * STEP).exp() - 0.0005).max(0.)
                })
                .collect();
            step_fire(&mut state, &system, &[]);
            for (actual, expected) in state.heat.iter().zip(&expected) {
                assert!((actual - expected).abs() < 1e-12, "{actual} != {expected}");
            }
        }
    }
    #[test]
    fn neighbor_search_radius_does_not_change_transport_when_links_are_unchanged() {
        let points = (0..3)
            .map(|i| Pixel {
                key: i.to_string(),
                position: [0., i as f64 * 0.04, 0.],
            })
            .collect::<Vec<_>>();
        let mut a = State::default();
        a.sync(points.clone(), 0.1).unwrap();
        a.heat = vec![1., 0., 0.];
        let mut b = State::default();
        b.sync(points, 0.3).unwrap();
        b.heat = a.heat.clone();
        for (state, radius) in [(&mut a, 0.1), (&mut b, 0.3)] {
            let system = System {
                kind: FIRE.into(),
                properties: BTreeMap::from([
                    ("Neighbor distance".into(), json!(radius)),
                    ("Transport".into(), json!(0.9)),
                ]),
            };
            step_fire(state, &system, &[]);
        }
        for (a, b) in a.heat.iter().zip(&b.heat) {
            assert!((a - b).abs() < 1e-12);
        }
    }
    #[test]
    fn fuel_keeps_prototype_base_and_scales_bursts_by_local_weight() {
        let source = Source {
            key: "fuel".into(),
            target: "fire".into(),
            kind: FUEL.into(),
            position: [0.; 3],
            follows: false,
            fixture: "emitter".into(),
            rate: 0.5,
            radius: 0.5,
            velocity: [0.; 3],
            life: 1.,
        };
        let system = System {
            kind: FIRE.into(),
            properties: BTreeMap::new(),
        };
        for seed in [0, 1] {
            let mut state = State {
                seed,
                ..State::default()
            };
            state
                .sync(
                    vec![Pixel {
                        key: "pixel".into(),
                        position: [0.25, 0., 0.],
                    }],
                    0.18,
                )
                .unwrap();
            let mut reference = state.clone();
            let burst = reference.random() < 0.16;
            let expected = 0.25
                * if burst {
                    0.4 + 0.5 * reference.random()
                } else {
                    0.008
                };
            step_fire(&mut state, &system, &[&source]);
            assert!((state.heat[0] - expected).abs() < 1e-12);
        }
    }
    #[test]
    fn base_heat_travels_up_dense_mapped_pixels_instead_of_staying_near_source() {
        let points = (0..100)
            .flat_map(|i| {
                [-0.025, 0., 0.025]
                    .into_iter()
                    .enumerate()
                    .map(move |(face, x)| Pixel {
                        key: format!("{i}-{face}"),
                        position: [x, i as f64 * 0.04, 0.],
                    })
            })
            .collect::<Vec<_>>();
        let mut state = State::default();
        state.sync(points, 0.18).unwrap();
        state.heat = state
            .pixels
            .iter()
            .map(|p| if p.position[1] < 0.17 { 1. } else { 0. })
            .collect();
        let mut old = state.heat.clone();
        let system = System {
            kind: FIRE.into(),
            properties: BTreeMap::new(),
        };
        for _ in 0..60 {
            let mix = (STEP * 1.2 / 0.18).min(0.85);
            old = state
                .graph
                .edges
                .iter()
                .enumerate()
                .map(|(i, edges)| {
                    let incoming = edges.iter().map(|(j, w)| old[*j] * w).sum::<f64>();
                    ((old[i] * (1. - mix) + incoming * mix) * (-0.35 * STEP).exp() - 0.0005).max(0.)
                })
                .collect();
            step_fire(&mut state, &system, &[]);
        }
        let above = |heat: &[f64]| {
            state
                .pixels
                .iter()
                .zip(heat)
                .filter(|(p, _)| p.position[1] >= 0.8)
                .map(|(_, h)| h)
                .sum::<f64>()
        };
        let restored = above(&state.heat);
        let previous = above(&old);
        assert!(
            restored > previous * 2.,
            "Restored upper heat {restored}, radius-scaled baseline {previous}"
        );
        assert!(restored > 0.1, "Base heat must reach the upper strip");
        eprintln!("Upper-strip heat after two seconds: restored={restored:.6}, radius-scaled={previous:.6}");
    }
    #[test]
    fn mapped_graph_does_not_cross_gaps() {
        let points = pixels();
        let graph = Graph::build(&points, 0.1).unwrap();
        assert_eq!(graph.edges[0][0].0, 1);
        assert!(graph.edges[2].is_empty());
        let mut state = State {
            pixels: Arc::new(points),
            heat: vec![1., 0., 0.],
            graph: Arc::new(graph),
            ..State::default()
        };
        let system = System {
            kind: FIRE.into(),
            properties: BTreeMap::from([("Neighbor distance".into(), json!(0.1))]),
        };
        step_fire(&mut state, &system, &[]);
        assert!(state.heat[1] > 0.);
        assert_eq!(state.heat[2], 0.);
    }
    #[test]
    fn duplicate_geometry_has_bounded_neighbors_and_finite_normalized_weights() {
        let points = (0..100)
            .map(|i| Pixel {
                key: i.to_string(),
                position: [0.; 3],
            })
            .collect::<Vec<_>>();
        let graph = Graph::build(&points, 0.1).unwrap();
        for edges in graph.edges {
            assert_eq!(edges.len(), 24);
            assert!((edges.iter().map(|e| e.1).sum::<f64>() - 1.).abs() < 1e-10);
        }
    }
    #[test]
    fn moving_mapped_pixels_rebuilds_links_and_preserves_identity_heat() {
        let mut state = State::default();
        state.sync(pixels(), 0.1).unwrap();
        state.heat[0] = 0.7;
        let old = state.graph.clone();
        state.sync(pixels(), 0.1).unwrap();
        assert!(Arc::ptr_eq(&old, &state.graph));
        let mut changed = pixels();
        changed[1].position = [4., 0., 0.];
        state.sync(changed, 0.1).unwrap();
        assert_eq!(state.heat[0], 0.7);
        assert!(state.graph.edges[0].is_empty());
    }
    #[test]
    fn spatial_particles_move_through_empty_space() {
        let source = Source {
            key: "emitter".into(),
            target: "system".into(),
            kind: EMIT_SPARKS.into(),
            position: [0.; 3],
            follows: false,
            fixture: "fixture".into(),
            rate: 60.,
            radius: 0.01,
            velocity: [0., 1., 0.],
            life: 2.,
        };
        let system = System {
            kind: SPARKS.into(),
            properties: BTreeMap::new(),
        };
        let mut state = State::default();
        step_sparks(&mut state, &system, &[&source], None);
        assert!(!state.particles.is_empty());
        assert!(state.particles[0].position[1] > 0.02);
        assert!(state.pixels.is_empty());
    }
    #[test]
    fn particle_lookup_matches_direct_distance_sampling() {
        let particles = (0..128)
            .map(|i| Particle {
                position: [
                    (i % 9) as f64 * 0.07 - 0.2,
                    (i % 7) as f64 * 0.09,
                    (i % 5) as f64 * 0.06,
                ],
                velocity: [0.; 3],
                age: 0.2,
                life: 2.,
            })
            .collect::<Vec<_>>();
        let radius = 0.15;
        let index = ParticleIndex::new(&particles, radius);
        for point in [[0.; 3], [0.1, 0.2, 0.1], [-0.15, 0.02, 0.], [5.; 3]] {
            let expected = particles
                .iter()
                .map(|p| {
                    (1. - distance(point, p.position) / radius).max(0.) * (1. - p.age / p.life)
                })
                .sum::<f64>();
            assert!((index.intensity(&particles, point) - expected).abs() < 1e-12);
        }
    }
}
