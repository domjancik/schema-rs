use super::{flag, hsv, num, rgb};
use crate::model::{Bank, Fixture};
use serde_json::Value;
use std::collections::BTreeMap;
pub(crate) fn supported(key: &str) -> bool {
    matches!(
        key,
        "Create.Color.Pixel.Segment"
            | "Create.Color.Pixel.Rainbow"
            | "Create.Color.Pixel.Pulse.Manual"
            | "Modify.Color.Pixel.MatrixOrder"
            | "Modify.Color.RangeSlice"
            | "Modify.Color.Shift"
            | "Modify.Color.Blur"
            | "Modify.Color.Scramble"
            | "Modify.Color.EvenOdd"
            | "Modify.Color.Complement"
            | "Combine.Color.Max"
            | "Combine.Color.Mix"
            | "Setup.Pixels.Circle"
    )
}
pub(crate) fn count(bank: &Bank, fixture: &Fixture) -> usize {
    bank.pixel_positions
        .as_ref()
        .map_or(fixture.pixel_positions.len(), Vec::len)
        .clamp(1, crate::model::MAX_PIXELS)
}
pub(crate) fn sample(colors: &[[f64; 4]], position: f64, wrap: bool) -> [f64; 4] {
    if colors.is_empty() {
        return [0.; 4];
    }
    let p = if wrap {
        position.rem_euclid(colors.len() as f64)
    } else {
        position.clamp(0., colors.len().saturating_sub(1) as f64)
    };
    let a = p.floor() as usize;
    let b = if wrap {
        (a + 1) % colors.len()
    } else {
        (a + 1).min(colors.len() - 1)
    };
    let t = p.fract();
    std::array::from_fn(|i| colors[a][i] + (colors[b][i] - colors[a][i]) * t)
}
fn matrix_order(colors: &[[f64; 4]], columns: usize, layout: usize) -> Option<Vec<[f64; 4]>> {
    if columns == 0 || colors.len() < columns || !colors.len().is_multiple_of(columns) {
        return None;
    }
    let rows = colors.len() / columns;
    let column_first = layout >= 2;
    let serpentine = layout % 2 == 1;
    let line_length = if column_first { rows } else { columns };
    Some(
        (0..colors.len())
            .map(|wire_index| {
                let line = wire_index / line_length;
                let offset = wire_index % line_length;
                let along = if serpentine && line % 2 == 1 {
                    line_length - 1 - offset
                } else {
                    offset
                };
                let (x, y) = if column_first {
                    (line, along)
                } else {
                    (along, line)
                };
                colors[y * columns + x]
            })
            .collect(),
    )
}

pub(crate) fn evaluate(
    key: &str,
    p: &BTreeMap<String, Value>,
    inputs: &[Bank],
    bank: &mut Bank,
    f: &Fixture,
    diagnostics: &mut Vec<String>,
) -> bool {
    let n = |key, default| num(p, key, default);
    let count = count(bank, f);
    match key {
        "Create.Color.Pixel.Segment" => {
            let colors: Vec<_> = inputs
                .iter()
                .map(|b| {
                    b.colors
                        .as_ref()
                        .and_then(|c| c.first())
                        .copied()
                        .unwrap_or([0., 0., 0., 1.])
                })
                .collect();
            let repeat = n("Repeat", 1.).max(1.) as usize;
            let mut out = if colors.is_empty() {
                vec![[0., 0., 0., 1.]; count]
            } else {
                (0..count)
                    .map(|i| colors[(i * repeat * colors.len() / count) % colors.len()])
                    .collect()
            };
            if f.pixel_reverse {
                out.reverse();
            }
            *bank = Bank {
                colors: Some(out),
                ..Bank::default()
            };
        }
        "Create.Color.Pixel.Rainbow" => {
            bank.colors = Some(
                (0..count)
                    .map(|i| {
                        let i = if f.pixel_reverse { count - 1 - i } else { i };
                        rgb([
                            n("Position", 0.5) + i as f64 / count as f64 * n("Width", 0.6),
                            1.,
                            1.,
                            1.,
                        ])
                    })
                    .collect(),
            );
        }
        "Create.Color.Pixel.Pulse.Manual" => {
            let width = n("Width", 0.6).abs().max(1e-9);
            let pos = n("Position", 0.5);
            bank.colors = Some(
                (0..count)
                    .map(|i| {
                        let i = if f.pixel_reverse { count - 1 - i } else { i };
                        let x = (i as f64 + 0.5) / count as f64;
                        let level = (1. - (x - pos).abs() / width).clamp(0., 1.);
                        [level, level, level, 1.]
                    })
                    .collect(),
            );
        }
        "Setup.Pixels.Circle" => {
            let count = n("Count", 3.)
                .round()
                .clamp(1., crate::model::MAX_PIXELS as f64) as usize;
            let radius = n("Radius", 1.);
            let positions = (0..count)
                .map(|i| {
                    let a = i as f64 / count as f64 * std::f64::consts::TAU;
                    [radius * a.cos(), 0., radius * a.sin()]
                })
                .collect();
            bank.actions.insert(
                format!("7/pixels/{}", f.id),
                super::actions::Action::Pixels {
                    fixture: f.id.clone(),
                    positions,
                },
            );
        }
        "Combine.Color.Max" | "Combine.Color.Mix" => {
            let count = inputs
                .iter()
                .filter_map(|b| b.colors.as_ref().map(Vec::len))
                .max()
                .unwrap_or(0)
                .min(crate::model::MAX_PIXELS);
            let mut out: Vec<[f64; 4]> = vec![[0.; 4]; count];
            for (i, result) in out.iter_mut().enumerate() {
                let mut seen = 0;
                for colors in inputs
                    .iter()
                    .filter_map(|b| b.colors.as_ref())
                    .filter(|c| !c.is_empty())
                {
                    for (ch, value) in result.iter_mut().enumerate() {
                        if key.ends_with("Max") {
                            *value = value.max(colors[i % colors.len()][ch]);
                        } else {
                            *value += colors[i % colors.len()][ch];
                        }
                    }
                    seen += 1;
                }
                if key.ends_with("Mix") && seen > 0 {
                    for ch in result {
                        *ch /= seen as f64;
                    }
                }
            }
            bank.colors = Some(out);
        }
        "Modify.Color.Pixel.MatrixOrder" => {
            if let Some(colors) = bank.colors.as_mut() {
                let columns = n("Columns", 1.) as usize;
                let layout = n("Layout", 0.).clamp(0., 3.) as usize;
                if let Some(mapped) = matrix_order(colors, columns, layout) {
                    *colors = mapped;
                } else {
                    diagnostics.push(format!(
                        "Matrix Order needs a whole number of rows: {} colors, {columns} columns",
                        colors.len()
                    ));
                    colors.fill([0.; 4]);
                }
            }
        }
        "Modify.Color.RangeSlice"
        | "Modify.Color.Shift"
        | "Modify.Color.Blur"
        | "Modify.Color.Scramble"
        | "Modify.Color.EvenOdd"
        | "Modify.Color.Complement" => {
            if let Some(colors) = bank.colors.as_ref() {
                let mut out = colors.clone();
                let len = colors.len();
                if len > 0 {
                    match key {
                        "Modify.Color.RangeSlice" => {
                            for (i, color) in out.iter_mut().enumerate() {
                                let t = if len <= 1 {
                                    0.
                                } else {
                                    i as f64 / (len - 1) as f64
                                };
                                let position = (n("From", 0.) + (n("To", 1.) - n("From", 0.)) * t)
                                    * len.saturating_sub(1) as f64;
                                *color = sample(colors, position, false);
                            }
                        }

                        "Modify.Color.Shift" => {
                            for (i, color) in out.iter_mut().enumerate() {
                                *color =
                                    sample(colors, i as f64 - n("Offset", 0.) * len as f64, true);
                            }
                        }
                        "Modify.Color.Blur" => {
                            let radius = (n("Value", 0.).abs() * len as f64).round().min(len as f64)
                                as isize;
                            // Odd, centred circular window. Once it covers the strip,
                            // each pixel contributes exactly once.
                            let width = (radius as usize * 2 + 1).min(len);
                            let start = (len - radius as usize) % len;
                            let mut total = [0.; 4];
                            for offset in 0..width {
                                for (sum, v) in total.iter_mut().zip(colors[(start + offset) % len])
                                {
                                    *sum += v;
                                }
                            }
                            for (i, color) in out.iter_mut().enumerate() {
                                *color = total.map(|v| v / width as f64);
                                let a = colors[(start + i) % len];
                                let b = colors[(start + i + width) % len];
                                for ch in 0..4 {
                                    total[ch] += b[ch] - a[ch];
                                }
                            }
                        }
                        "Modify.Color.Scramble" => {
                            let mut state = super::timed::State {
                                rng: n("Seed", 0.) as i64 as u64,
                                ..Default::default()
                            };
                            for i in 0..(n("Value", 0.).clamp(0., 1.) * len as f64).round() as usize
                            {
                                let j = (state.random() * len as f64) as usize;
                                out.swap(i, j.min(len - 1));
                            }
                        }
                        "Modify.Color.EvenOdd" => {
                            let even = f.channel_offset().is_multiple_of(2);
                            if even && flag(p, "Flip Even", true) {
                                out.reverse();
                            }
                            if !(if even {
                                flag(p, "Show Even", true)
                            } else {
                                flag(p, "Show Odd", true)
                            }) {
                                if f.setup_channel.is_some() {
                                    // Existing Rust shows used a transparent blackout.
                                    out.fill([0.; 4]);
                                } else {
                                    for color in &mut out {
                                        for component in &mut color[..3] {
                                            *component *= 0.01;
                                        }
                                    }
                                }
                            }
                        }
                        _ => {
                            for color in &mut out {
                                let mut h = hsv(*color);
                                h[0] += 0.5;
                                *color = rgb(h);
                            }
                        }
                    }
                }
                bank.colors = Some(out);
            }
        }
        _ => return false,
    }
    true
}

#[cfg(test)]
#[test]
fn blur_centres_and_wraps() {
    let p = crate::model::Project::demo();
    let mut b = Bank {
        colors: Some(vec![[0.; 4]; 5]),
        ..Bank::default()
    };
    b.colors.as_mut().unwrap()[0] = [1.; 4];
    evaluate(
        "Modify.Color.Blur",
        &BTreeMap::from([("Value".into(), serde_json::json!(0.2))]),
        &[],
        &mut b,
        &p.fixtures[0],
        &mut vec![],
    );
    assert_eq!(
        b.colors.unwrap(),
        [[1. / 3.; 4], [1. / 3.; 4], [0.; 4], [0.; 4], [1. / 3.; 4]]
    );
}
