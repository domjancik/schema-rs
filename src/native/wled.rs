use super::{num, pixels, rgb, text, timed::State};
use crate::{
    model::{Bank, Fixture},
    scenic,
};
use serde_json::Value;
use std::{collections::BTreeMap, f64::consts::TAU};

const BLACK: [f64; 4] = [0., 0., 0., 1.];
const WHITE: [f64; 4] = [1.; 4];

#[derive(Clone, Copy)]
enum Effect {
    Breath,
    Running,
    Wipe,
    Chase,
    Twinkle,
}

impl Effect {
    fn from_key(key: &str) -> Option<Self> {
        Some(match key.strip_prefix("Create.Color.Pixel.WLED.")? {
            "Breath" => Self::Breath,
            "Running" => Self::Running,
            "Wipe" => Self::Wipe,
            "Chase" => Self::Chase,
            "Twinkle" => Self::Twinkle,
            _ => return None,
        })
    }
}

pub(crate) fn supported(key: &str) -> bool {
    Effect::from_key(key).is_some()
}

// Integrate the previous rate up to a property change. Use the engine's clock
// directly between changes so preview sampling frequency cannot alter phase.
fn phase(state: &mut State, now: f64, rate: f64) -> f64 {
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

pub(crate) fn evaluate(
    key: &str,
    props: &BTreeMap<String, Value>,
    inputs: &[Bank],
    bank: &mut Bank,
    fixture: &Fixture,
    state: &mut State,
    clock: (f64, &str),
) -> bool {
    let Some(effect) = Effect::from_key(key) else {
        return false;
    };
    let (now, identity) = clock;
    let unit = |key, default| num(props, key, default).clamp(0., 1.);
    let speed = unit("Speed", 0.5);
    let position = phase(state, now, 4. * speed);
    let cycle_phase = position.fract();
    let intensity = unit("Intensity", 1.);
    let width = unit("Width", 0.25);
    let softness = unit("Softness", 0.);
    let color = scenic::color(text(props, "Color", "#ffffff")).unwrap_or(WHITE);
    let background = scenic::color(text(props, "Background", "#000000")).unwrap_or(BLACK);
    let palette_mode = num(props, "Palette", 0.).clamp(0., 2.) as u8;
    let stops = if palette_mode == 2 {
        inputs
            .iter()
            .filter_map(|input| input.colors.as_ref()?.first().copied())
            .collect::<Vec<_>>()
    } else {
        Vec::new()
    };
    let palette = |pixel: usize, count: usize| match palette_mode {
        1 => rgb([pixel as f64 / count as f64, 1., 1., 1.]),
        2 if !stops.is_empty() => {
            let index = pixel as f64 / (count - 1).max(1) as f64 * (stops.len() - 1) as f64;
            pixels::sample(&stops, index, false)
        }
        _ => color,
    };
    let seed = if matches!(effect, Effect::Twinkle) {
        let seed = num(props, "Seed", 0.) as i64 as u64;
        // Stable across native/WASM, independent of map iteration and other emitters.
        identity
            .bytes()
            .fold(seed ^ 0xcbf29ce484222325, |hash, byte| {
                (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
            })
    } else {
        0
    };
    let count = pixels::count(bank, fixture);
    let wave = |phase: f64| 0.5 + 0.5 * (TAU * phase).cos();
    let intensity_floor = 1. - intensity;
    let mut out: Vec<_> = (0..count)
        .map(|pixel| {
            let u = pixel as f64 / count as f64;
            let level = match effect {
                Effect::Breath => intensity_floor + intensity * wave(cycle_phase),
                Effect::Running => {
                    intensity_floor + intensity * wave((4. - 3. * width) * u - cycle_phase)
                }
                Effect::Wipe => {
                    let progress = 2. * cycle_phase;
                    let center = (pixel as f64 + 0.5) / count as f64;
                    let front = progress.fract();
                    let coverage = if softness == 0. {
                        u8::from(center < front) as f64
                    } else {
                        // Expand the travel so each half-cycle reaches both endpoints.
                        let edge = front * (1. + softness) - 0.5 * softness;
                        (0.5 + (edge - center) / softness).clamp(0., 1.)
                    };
                    if progress < 1. {
                        coverage
                    } else {
                        1. - coverage
                    }
                }
                Effect::Chase => {
                    let width = width.max(1. / count as f64);
                    let band = (u - cycle_phase + width * 0.5).rem_euclid(1.);
                    u8::from(band < width) as f64
                }
                Effect::Twinkle => {
                    let offset = uniform(seed ^ 0x517cc1b727220a95, 0, pixel);
                    let staggered = position + offset;
                    let cycle = staggered.floor() as u64;
                    if uniform(seed, cycle, pixel) < intensity {
                        (1. - (2. * staggered.fract() - 1.).abs()).powi(2)
                    } else {
                        0.
                    }
                }
            };
            blend(background, palette(pixel, count), level)
        })
        .collect();
    if fixture.pixel_reverse {
        out.reverse();
    }
    bank.colors = Some(out);
    true
}
