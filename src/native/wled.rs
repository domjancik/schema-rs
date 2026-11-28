use super::{num, pixels, rgb, text, timed::State, Spec};
use crate::{
    inputs::Inputs,
    model::{Bank, EffectPreset, Fixture, Node, Result, Snapshot},
    scenic,
};
use serde_json::{json, Map, Value};
use std::{collections::BTreeMap, f64::consts::TAU, sync::OnceLock};

pub(crate) const KEY: &str = "Create.Color.Pixel.WLED";
pub(crate) const DEFAULT: &str = "Solid";
const BLACK: [f64; 4] = [0., 0., 0., 1.];
const WHITE: [f64; 4] = [1.; 4];

#[derive(serde::Deserialize)]
struct Mode {
    upstream_id: u8,
    family: String,
    summary: String,
    #[serde(default)]
    labels: BTreeMap<String, String>,
    spec: Spec,
}

fn modes() -> &'static BTreeMap<String, Mode> {
    static MODES: OnceLock<BTreeMap<String, Mode>> = OnceLock::new();
    MODES.get_or_init(|| {
        serde_json::from_str(include_str!("wled-modes.json")).expect("native WLED modes")
    })
}

pub(crate) fn name(node: &Node) -> Result<&str> {
    match node.properties.get("Effect") {
        None => Ok(DEFAULT),
        Some(value) => value
            .as_str()
            .filter(|effect| modes().contains_key(*effect))
            .ok_or_else(|| "Unknown native WLED effect".into()),
    }
}

pub(crate) fn spec(effect: &str) -> Result<&'static Spec> {
    modes()
        .get(effect)
        .map(|mode| &mode.spec)
        .ok_or_else(|| format!("Unknown native WLED effect {effect}"))
}

pub(crate) fn defaults(effect: &str) -> Result<BTreeMap<String, Value>> {
    let mut values = spec(effect)?.defaults.clone();
    values.insert("Effect".into(), json!(effect));
    Ok(values)
}

pub(crate) fn catalog_info(info: &mut Map<String, Value>) {
    info.insert(
        "wled_modes".into(),
        json!(modes()
            .iter()
            .map(|(name, mode)| json!({
                "name": name,
                "upstream_id": mode.upstream_id,
                "family": mode.family,
                "summary": mode.summary,
                "defaults": mode.spec.defaults,
                "options": mode.spec.options,
                "parameter_types": mode.spec.types,
                "property_ranges": mode.spec.ranges,
                "property_labels": mode.labels
            }))
            .collect::<Vec<_>>()),
    );
}

pub(crate) fn switch(node: &mut Node, effect: &str) -> Result<()> {
    if node.behavior != KEY {
        return Err("Select a WLED source to change its effect".into());
    }
    let current = name(node)?.to_owned();
    let mut values = defaults(effect)?;
    if effect == current {
        return Ok(());
    }
    let saved = node.effect_presets.remove(effect).unwrap_or_default();
    values.extend(saved.properties);
    let mut properties = std::mem::replace(&mut node.properties, values);
    properties.remove("Effect");
    let drivers = std::mem::replace(&mut node.drivers, saved.drivers);
    let driver_ranges = std::mem::replace(&mut node.driver_ranges, saved.driver_ranges);
    node.effect_presets.insert(
        current,
        EffectPreset {
            properties,
            drivers,
            driver_ranges,
        },
    );
    Ok(())
}

// Integrate the previous rate at an authored or driven speed change.
pub(super) fn phase(state: &mut State, now: f64, rate: f64) -> f64 {
    let start = *state.start.get_or_insert(now);
    let position = state.phase + (now - start) * state.previous;
    if rate != state.previous {
        state.phase = position;
        state.start = Some(now);
        state.previous = rate;
    }
    position
}

fn uniform(seed: u64, cycle: u64, pixel: usize) -> f64 {
    let mut state = State {
        rng: seed
            ^ cycle.wrapping_mul(0xd6e8feb86659fd93)
            ^ (pixel as u64).wrapping_mul(0x9e3779b97f4a7c15),
        ..State::default()
    };
    state.random()
}

fn blend(from: [f64; 4], to: [f64; 4], weight: f64) -> [f64; 4] {
    std::array::from_fn(|i| from[i] + (to[i] - from[i]) * weight)
}

fn advance_fire(
    state: &mut State,
    count: usize,
    target: u64,
    seed: u64,
    cooling: f64,
    sparks: f64,
) {
    if state.heat.len() != count {
        state.heat = vec![0.; count];
        state.rng = seed;
        state.event = target.saturating_sub(1);
    }
    let stop = target.min(state.event.saturating_add(12));
    for _ in state.event..stop {
        for pixel in 0..count {
            let loss = cooling * (0.03 + state.random() * 0.12);
            state.heat[pixel] = (state.heat[pixel] - loss).max(0.);
        }
        // Carry heat from the pixels below, working downward to keep samples independent.
        for pixel in (1..count).rev() {
            state.heat[pixel] = 0.25 * state.heat[pixel]
                + 0.45 * state.heat[pixel - 1]
                + 0.30 * state.heat[pixel.saturating_sub(2)];
        }
        if state.random() < sparks {
            let pixel = (state.random() * count.min(5) as f64) as usize;
            let heat = 0.48 + state.random() * 0.40;
            state.heat[pixel] = (state.heat[pixel] + heat).min(1.);
        }
    }
    state.event = stop;
}

pub(crate) struct Context<'a> {
    pub fixture: &'a Fixture,
    pub identity: &'a str,
    pub time: f64,
    pub inputs: &'a Inputs,
    pub resources: &'a BTreeMap<String, Vec<u8>>,
    pub prior: &'a Snapshot,
}

fn meter_peak(state: &mut State, now: f64, level: f64, gravity: f64) -> f64 {
    let dt = state.delta(now);
    let peak = state.output - dt * (state.velocity + 0.5 * gravity * dt);
    if peak <= level {
        state.velocity = 0.;
        state.output = level;
    } else {
        state.velocity += gravity * dt;
        state.output = peak;
    }
    state.output
}

pub(crate) fn evaluate(
    props: &BTreeMap<String, Value>,
    inputs: &[Bank],
    bank: &mut Bank,
    state: &mut State,
    engine: Context<'_>,
) -> Result<()> {
    let effect = text(props, "Effect", DEFAULT);
    let Context {
        fixture,
        identity,
        time: now,
        inputs: host,
        ..
    } = engine;
    let count = pixels::count(bank, fixture);
    let output = match effect {
        "Image" => Some(super::wled_image::evaluate(props, count, state, &engine)?),
        "Copy Segment" => Some(super::wled_segments::copy_segment(
            props, inputs, count, &engine,
        )?),
        _ => None,
    };
    if let Some(mut output) = output {
        if fixture.pixel_reverse {
            output.reverse();
        }
        bank.colors = Some(output);
        return Ok(());
    }
    let unit = |key, default| num(props, key, default).clamp(0., 1.);
    let rate = if effect == "Fire" { 40. } else { 4. };
    let position = phase(state, now, rate * unit("Speed", 0.));
    let cycle_phase = position.fract();
    let intensity = unit("Intensity", 1.);
    let width = unit("Width", 0.25);
    let softness = unit("Softness", 0.);
    let color = scenic::color(text(props, "Color", "#ffffff")).unwrap_or(WHITE);
    let background = scenic::color(text(props, "Background", "#000000")).unwrap_or(BLACK);
    let palette_mode =
        num(props, "Palette", 0.).clamp(0., if effect == "Fire" { 3. } else { 2. }) as u8;
    let stops = if palette_mode == 2 {
        inputs
            .iter()
            .filter_map(|input| input.colors.as_ref()?.first().copied())
            .collect::<Vec<_>>()
    } else {
        Vec::new()
    };
    let seed = if matches!(effect, "Twinkle" | "Fire" | "Ripple") {
        identity.bytes().fold(
            num(props, "Seed", 0.) as i64 as u64 ^ 0xcbf29ce484222325,
            |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3),
        )
    } else {
        0
    };
    let columns = num(props, "Columns", 4.) as usize;
    if effect == "Plasma Rotozoom"
        && (columns < 2 || columns >= count || !count.is_multiple_of(columns))
    {
        return Err(
            "WLED Plasma Rotozoom needs complete matrix rows and at least two rows and columns"
                .into(),
        );
    }
    if effect == "Fire" {
        advance_fire(
            state,
            count,
            (position + 1e-9).floor() as u64,
            seed,
            unit("Cooling", 0.45),
            intensity,
        );
    }
    let (level, peak) = if effect == "Gravimeter" {
        let level = host
            .audio
            .get(&(num(props, "Audio slot", 0.) as usize))
            .map_or(0., |input| input.level.clamp(0., 1.));
        let peak = meter_peak(state, now, level, 0.5 + unit("Gravity", 0.45) * 5.5);
        (level, peak)
    } else {
        (0., 0.)
    };
    let marker = (peak * count as f64).ceil() as usize;
    let fill = (level * count as f64).ceil() as usize;
    let peak_color = scenic::color(text(props, "Peak Color", "#ffffff")).unwrap_or(WHITE);
    let ripple_center = uniform(seed, position.floor() as u64, 0);
    let wave = |phase: f64| 0.5 + 0.5 * (TAU * phase).cos();
    let mut out: Vec<_> = (0..count)
        .map(|pixel| {
            let u = pixel as f64 / count as f64;
            let gradient = pixel as f64 / (count - 1).max(1) as f64;
            let (hue, gradient) = match effect {
                "Rainbow" => (
                    u * (0.25 + 3.75 * width) + cycle_phase,
                    (u * (0.25 + 3.75 * width) + cycle_phase).fract(),
                ),
                "Colorloop" => (cycle_phase, cycle_phase),
                "Fire" => (0.68 * state.heat[pixel], state.heat[pixel]),
                "Plasma Rotozoom" => {
                    let x = (pixel % columns) as f64 / columns as f64 - 0.5;
                    let y = (pixel / columns) as f64 / (count / columns) as f64 - 0.5;
                    let angle = TAU * cycle_phase;
                    let scale = TAU * (0.75 + 3.25 * unit("Scale", 0.35));
                    let rotated = x * angle.cos() + y * angle.sin();
                    let value = 0.5
                        + ((x * scale + angle).sin()
                            + (y * scale - angle).sin()
                            + (rotated * scale + 2. * angle).sin())
                            / 6.;
                    (value, value)
                }
                _ => (u, gradient),
            };
            let foreground = match palette_mode {
                1 => rgb([hue, 1., 1., 1.]),
                2 if !stops.is_empty() => {
                    pixels::sample(&stops, gradient * (stops.len() - 1) as f64, false)
                }
                3 => [
                    (3. * gradient).min(1.),
                    (3. * gradient - 1.).clamp(0., 1.),
                    (3. * gradient - 2.).clamp(0., 1.),
                    1.,
                ],
                _ => color,
            };
            let level = match effect {
                "Solid" | "Rainbow" | "Colorloop" => 1.,
                "Fire" => {
                    if palette_mode == 0 {
                        gradient
                    } else {
                        1.
                    }
                }
                "Plasma Rotozoom" => 0.25 + 0.75 * gradient,
                "Gravimeter" => {
                    if marker != 0 && pixel == marker - 1 {
                        return peak_color;
                    }
                    u8::from(pixel < fill) as f64
                }
                "Ripple" => {
                    let radius = cycle_phase;
                    let bandwidth = (0.25 * width).max(1. / count as f64);
                    let distance = ((u - ripple_center).abs() - radius).abs();
                    (1. - distance / bandwidth).max(0.) * (1. - cycle_phase)
                }
                "Blink" => u8::from(cycle_phase < intensity) as f64,
                "Fade" => (2. * cycle_phase - 1.).abs(),
                "Breath" => 1. - intensity + intensity * wave(cycle_phase),
                "Running" => 1. - intensity + intensity * wave((4. - 3. * width) * u - cycle_phase),
                "Wipe" => {
                    let progress = 2. * cycle_phase;
                    let center = (pixel as f64 + 0.5) / count as f64;
                    let front = progress.fract();
                    let coverage = if softness == 0. {
                        u8::from(center < front) as f64
                    } else {
                        let edge = front * (1. + softness) - 0.5 * softness;
                        (0.5 + (edge - center) / softness).clamp(0., 1.)
                    };
                    if progress < 1. {
                        coverage
                    } else {
                        1. - coverage
                    }
                }
                "Chase" => {
                    let width = width.max(1. / count as f64);
                    let band = (u - cycle_phase + width * 0.5).rem_euclid(1.);
                    u8::from(band < width) as f64
                }
                "Scan" => {
                    let span = (count as f64 * width).ceil().max(1.) as usize;
                    let head = ((1. - (2. * cycle_phase - 1.).abs()) * (count - span) as f64)
                        .round() as usize;
                    u8::from((head..head + span).contains(&pixel)) as f64
                }
                "Theater" => {
                    let gap = (2. + 5. * width).round() as usize;
                    let offset = (cycle_phase * gap as f64) as usize;
                    u8::from((pixel + gap - offset).is_multiple_of(gap)) as f64
                }
                "Twinkle" => {
                    let offset = uniform(seed ^ 0x517cc1b727220a95, 0, pixel);
                    let staggered = position + offset;
                    if uniform(seed, staggered.floor() as u64, pixel) < intensity {
                        (1. - (2. * staggered.fract() - 1.).abs()).powi(2)
                    } else {
                        0.
                    }
                }
                _ => unreachable!("WLED effect validated at the scene boundary"),
            };
            blend(background, foreground, level)
        })
        .collect();
    if fixture.pixel_reverse {
        out.reverse();
    }
    bank.colors = Some(out);
    Ok(())
}
