//! Ordered bank routing. Legacy identifiers are accepted only at load time.
use super::{flag, num, providers::Context, text, timed::State};
use crate::model::{Bank, Node};
use serde_json::{json, Value};
use std::collections::BTreeMap;
type Props = BTreeMap<String, Value>;

pub(crate) fn legacy(key: &str) -> Option<(&'static str, usize)> {
    Some(match key {
        "Pick.Alternate" => ("Combine.Select", 4),
        "Pick.Audio.Beat" => ("Combine.Select", 5),
        "Pick.Audio.Power" => ("Combine.Select", 6),
        "Pick.BPM" => ("Combine.Select", 7),
        "Pick.Channel" => ("Combine.Select", 8),
        "Pick.Controller" => ("Combine.Select", 9),
        "Combine.Crossfade" => ("Combine.Select", 10),
        "Pick.Group" => ("Combine.Switch", 0),
        "Pick.Time" => ("Combine.Switch", 1),
        "Pick.LTP" => ("Combine.Priority", 0),
        _ => return None,
    })
}
pub(crate) fn supported(k: &str) -> bool {
    matches!(
        k,
        "Combine.Select"
            | "Combine.Switch"
            | "Combine.Priority"
            | "Create.Value.Counter"
            | "Create.Value.FixtureIndex"
            | "Create.Value.Audio.BPM"
            | "Create.Value.Controller.Index"
            | "Create.Value.Clock"
    )
}

// Old files could attach a driver tree to a child's synthetic condition.
// The original picker read the static field, never the child's driver latch.
// Keep these trees and their IDs intact without feeding them into selection.
pub(crate) fn legacy_driver(parent: Option<&str>, key: &str) -> bool {
    matches!(
        (parent, key),
        (Some("Combine.Select"), "Power" | "BPM") | (Some("Combine.Switch"), "Hour" | "Minutes")
    )
}
pub(crate) fn migrate(node: &mut Node) {
    let Some((key, mode)) = legacy(&node.behavior) else {
        return;
    };
    let old = std::mem::replace(&mut node.behavior, key.into());
    let p = &mut node.properties;
    p.insert("Mode".into(), json!(mode));
    if old == "Pick.Time" {
        p.insert("Strict".into(), json!(true));
    }
    let field = match old.as_str() {
        "Pick.Group" => "Group",
        "Pick.Time" => "Hour",
        "Pick.Audio.Power" => "Power",
        "Pick.BPM" => "BPM",
        _ => return,
    };
    let mut cases = vec![];
    for child in &mut node.children {
        let defaults = crate::scenic::node_defaults(child).unwrap_or_default();
        let mut take = |name: &str| {
            if defaults.contains_key(name) {
                child.properties.get(name).cloned()
            } else {
                child.properties.remove(name)
            }
        };
        let v = take(field);
        cases.push(if field == "Hour" {
            let minutes = take("Minutes");
            if v.is_none() && minutes.is_none() {
                Value::Null
            } else {
                let h = v
                    .as_ref()
                    .and_then(crate::scenic::number)
                    .unwrap_or(num(p, "Hour", 0.));
                let m = minutes
                    .as_ref()
                    .and_then(crate::scenic::number)
                    .unwrap_or(num(p, "Minutes", 0.));
                let total = h * 60. + m;
                if total.fract() == 0. && (0. ..1440.).contains(&total) {
                    json!(format!("{:02}:{:02}", total as u32 / 60, total as u32 % 60))
                } else {
                    json!(total.to_string())
                }
            }
        } else if field != "Group" && v.as_ref().is_some_and(Value::is_string) {
            v.as_ref()
                .and_then(crate::scenic::number)
                .map_or_else(|| v.unwrap_or_default(), |x| json!(x))
        } else {
            v.unwrap_or_default()
        });
    }
    p.insert(
        if key == "Combine.Switch" {
            "Cases"
        } else {
            "Thresholds"
        }
        .into(),
        Value::Array(cases),
    );
}
fn minutes(s: &str) -> Option<f64> {
    let (h, m) = s.split_once(':')?;
    let (h, m) = (h.parse::<u8>().ok()?, m.parse::<u8>().ok()?);
    (h < 24 && m < 60).then_some(h as f64 * 60. + m as f64)
}
pub(crate) fn valid_slots(n: &Node, k: &str, v: &Value) -> bool {
    v.as_array().is_some_and(|a| {
        a.len() <= 2048
            && a.iter().all(|x| {
                x.is_null()
                    || if k == "Thresholds" {
                        x.as_f64().is_some_and(|v| v.abs() <= 1e9)
                    } else {
                        x.as_str().is_some_and(|s| {
                            s.len() <= 512
                                && (num(&n.properties, "Mode", 0.) != 1.
                                    || s.is_empty()
                                    || minutes(s).is_some()
                                    || flag(&n.properties, "Strict", false)
                                        && s.parse::<f64>().is_ok_and(f64::is_finite))
                        })
                    }
            })
    })
}
fn slot<'a>(p: &'a Props, key: &str, i: usize) -> Option<&'a Value> {
    p.get(key)?.as_array()?.get(i)
}
fn switch(p: &Props, mode: usize, len: usize, c: &Context) -> usize {
    let case = |i| {
        slot(p, "Cases", i)
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
    };
    if mode == 1 {
        let now = c.host.clock_seconds as f64 / 60.;
        let strict = flag(p, "Strict", false);
        let time = |i| {
            case(i)
                .and_then(|s| minutes(s).or_else(|| s.parse().ok()))
                .unwrap_or_else(|| num(p, "Hour", 0.) * 60. + num(p, "Minutes", 0.))
        };
        if strict {
            return (0..len).rfind(|&i| time(i) < now).unwrap_or(len - 1);
        }
        return (0..len)
            .rev()
            .min_by(|&a, &b| {
                (now - time(a))
                    .rem_euclid(1440.)
                    .total_cmp(&(now - time(b)).rem_euclid(1440.))
            })
            .unwrap();
    }
    (0..len)
        .find(|&i| {
            if mode == 2 {
                case(i) == Some(c.fixture.id.as_str())
            } else {
                c.fixture
                    .groups
                    .iter()
                    .any(|g| g == case(i).unwrap_or(text(p, "Group", "Group")))
            }
        })
        .unwrap_or(len - 1)
}
fn priority(p: &Props, mode: usize, inputs: &[Bank], s: &mut State, time: f64) -> Option<usize> {
    let level = |b: &Bank| {
        b.value.unwrap_or(0.).abs().max(
            b.colors
                .iter()
                .flatten()
                .flat_map(|rgb| &rgb[..3])
                .fold(0_f64, |a, x| a.max(x.abs())),
        )
    };
    let active = |i: usize| level(&inputs[i]) > num(p, "Threshold", 0.);
    let mut indices = 0..inputs.len();
    if mode == 0 {
        let i = indices
            .rfind(|&i| {
                (!flag(p, "AvoidZero", false) || active(i))
                    && s.samples.get(i).is_none_or(|(_, b)| *b != inputs[i])
            })
            .unwrap_or(s.index.min(inputs.len() - 1));
        s.samples = inputs.iter().cloned().map(|b| (time, b)).collect();
        return Some(i);
    }
    let next = match mode {
        1 => indices
            .filter(|&i| active(i))
            .max_by(|&a, &b| level(&inputs[a]).total_cmp(&level(&inputs[b]))),
        2 => indices.find(|&i| active(i)),
        _ => indices.rfind(|&i| active(i)),
    };
    if next.is_some() {
        s.until = time + num(p, "Release", 0.).max(0.);
    }
    next.or_else(|| (time < s.until).then_some(s.index % inputs.len()))
}

fn counter(p: &Props, s: &mut State, bank: &Bank, first: bool) -> f64 {
    let lo = num(p, "Minimum", 0.).round();
    let hi = num(p, "Maximum", 15.).round().max(lo);
    let up = flag(p, "Increment", false) || bank.value.is_some_and(|v| v > 0.5);
    let down = flag(p, "Decrement", false);
    let step = i32::from(up && !s.high) - i32::from(down && !s.latch);
    s.high = up;
    s.latch = down;
    if first || flag(p, "Reset", false) {
        s.output = lo;
    }
    if !flag(p, "Reset", false) {
        s.output += step as f64;
    }
    s.output = if flag(p, "Wrap", true) {
        lo + (s.output - lo).rem_euclid(hi - lo + 1.)
    } else {
        s.output.clamp(lo, hi)
    };
    s.output
}
fn step(s: &mut State, p: &Props, len: usize) -> usize {
    if flag(p, "Random", false) {
        (s.random() * len as f64) as usize % len
    } else if flag(p, "Reverse", false) {
        (s.index % len + len - 1) % len
    } else {
        (s.index % len + 1) % len
    }
}
fn thresholds(p: &Props, len: usize, x: f64, fallback: Option<f64>) -> usize {
    (0..len)
        .rfind(|&i| {
            slot(p, "Thresholds", i)
                .and_then(Value::as_f64)
                .or(fallback)
                .unwrap_or(i as f64)
                <= x
        })
        .unwrap_or(0)
}
pub(crate) fn evaluate(
    node: &Node,
    p: &Props,
    inputs: &[Bank],
    bank: &mut Bank,
    s: &mut State,
    c: &mut Context,
) -> bool {
    let key = node.behavior.as_str();
    if !supported(key) {
        return false;
    }
    let n = |k, d| num(p, k, d);
    let on = |k| flag(p, k, false);
    let mode = n("Mode", 0.) as usize;
    if s.selection_mode.is_some_and(|old| old != mode) {
        *s = State::default();
    }
    s.selection_mode = Some(mode);
    let first = s.last_time.is_none();
    s.delta(c.time);
    let audio = c.host.audio.get(&0).filter(|_| {
        c.frame
            .saturating_sub(*c.host.audio_frames.get(&0).unwrap_or(&c.frame))
            <= 120
    });
    if audio.is_none()
        && (key == "Create.Value.Audio.BPM" || key == "Combine.Select" && (5..=7).contains(&mode))
    {
        c.diagnostics.push(format!(
            "{}: Audio analysis provider is not configured",
            c.fixture.name
        ));
        *bank = Bank::default();
        return true;
    }
    if key.starts_with("Create.") {
        let t = c.host.clock_seconds as f64;
        bank.value = match key {
            "Create.Value.Clock" => Some(match mode {
                1 => t / 86400.,
                2 => (t / 3600.).floor(),
                3 => (t / 60.).floor() % 60.,
                4 => t % 60.,
                _ => t,
            }),
            "Create.Value.FixtureIndex" => {
                if mode == 2 {
                    Some(c.fixture.channel_offset() as f64)
                } else {
                    c.fixtures
                        .iter()
                        .filter(|f| mode != 1 || f.groups.iter().any(|g| g == text(p, "Group", "")))
                        .position(|f| f.id == c.fixture.id)
                        .map(|i| i as f64)
                }
            }
            "Create.Value.Audio.BPM" => audio.map(|a| a.bpm),
            "Create.Value.Controller.Index" => Some(c.host.last_controller.unwrap_or(0) as f64),
            _ => Some(counter(p, s, bank, first)),
        };
        return true;
    }
    let len = inputs.len();
    *bank = Bank::default();
    if len == 0 {
        return true;
    }
    let last = len - 1;
    let value = n("Value", 0.);
    let mut pick = None;
    let index = match key {
        "Combine.Switch" => switch(p, mode, len, c),
        "Combine.Priority" => {
            if let Some(i) = priority(p, mode, inputs, s, c.time) {
                i
            } else {
                return true;
            }
        }
        _ => match mode {
            0 | 1 | 10 => {
                let blend = mode == 10 || on("Blend");
                let scaled = match mode {
                    0 if on("Wrap") => value.rem_euclid(len as f64),
                    0 => value.clamp(0., last as f64),
                    1 => value.clamp(0., 1.) * if blend { last } else { len } as f64,
                    _ => n("Fader", 0.).clamp(0., 1.) * last as f64,
                };
                let i = (scaled.floor() as usize).min(last);
                if blend && len > 1 {
                    let a = if mode == 10 { i.min(last - 1) } else { i };
                    let t = super::timed::ease(scaled - a as f64, n("Shape", 0.) as usize, 0);
                    *bank = super::actions::blend(&inputs[a], &inputs[(a + 1) % len], t);
                    if mode != 10 {
                        bank.pick = Some(i)
                    }
                    s.index = i;
                    s.start = None;
                    return true;
                }
                i
            }
            2 => thresholds(p, len, value, None),
            3 => {
                let rising = on("Advance") && !s.latch;
                s.latch = on("Advance");
                if on("Reset") {
                    0
                } else if rising {
                    step(s, p, len)
                } else {
                    s.index % len
                }
            }
            4 => {
                let period = n("Period", 2.).max(0.001);
                if first {
                    s.until = c.time + period
                }
                let advance = !on("Pause") && (c.time >= s.until || on("Skip") && !s.latch);
                s.latch = on("Skip");
                if advance {
                    let i = step(s, p, len);
                    s.until = c.time
                        + period
                            * (1. + (s.random() * 2. - 1.) * n("Randomness", 0.).clamp(0., 1.));
                    i
                } else {
                    s.index % len
                }
            }
            5..=7 => {
                let a = audio.unwrap();
                let event = *c.host.audio_frames.get(&0).unwrap_or(&0);
                let changed = s.event != event;
                s.event = event;
                let i = s.index % len;
                match mode {
                    5 if changed
                        && a.beats
                            .get(n("Frequency", 0.) as usize)
                            .copied()
                            .unwrap_or(false)
                        && a.level >= n("Threshold", 0.5)
                        && s.random() < n("Probability", 0.5) =>
                    {
                        (i + 1) % len
                    }
                    6 if (changed || first) && c.time >= s.until => {
                        s.until = c.time + n("Wait", 1.).max(0.);
                        thresholds(p, len, a.power, Some(n("Power", 0.5)))
                    }
                    7 if changed || first => thresholds(p, len, a.bpm, Some(n("BPM", 100.))),
                    _ => i,
                }
            }
            8 => {
                let raw = c.fixture.channel_offset();
                pick = Some(raw);
                raw % len
            }
            _ => c.host.last_controller.unwrap_or(0) % len,
        },
    };
    let duration = n("Duration", 0.);
    if s.index != index {
        s.phase = (s.index % len) as f64;
        s.index = index;
        s.start = (!first && duration > 0.).then_some(c.time);
    }
    if let Some(start) = s.start.filter(|t| c.time - *t < duration) {
        *bank = super::actions::blend(
            &inputs[(s.phase as usize) % len],
            &inputs[index],
            (c.time - start) / duration,
        );
    } else {
        s.start = None;
        *bank = inputs[index].clone();
    }
    bank.pick = Some(pick.unwrap_or(index));
    true
}
