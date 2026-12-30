//! Read-only traces from the same evaluated frames as the layer preview.
use super::sampling::Sample;
use schema_rs::{inspection::Block, lighting::Emitter};

pub(super) struct Series {
    pub(super) label: String,
    pub(super) values: Vec<Option<f64>>,
}

const LIMIT: usize = 12;

fn record(rows: &mut Vec<Series>, count: usize, index: usize, label: String, v: f64) {
    if !v.is_finite() {
        return;
    }
    if let Some(row) = rows.iter_mut().find(|r| r.label == label) {
        row.values[index] = Some(v);
    } else if rows.len() < LIMIT {
        let mut values = vec![None; count];
        values[index] = Some(v);
        rows.push(Series { label, values });
    }
}

fn block(rows: &mut Vec<Series>, count: usize, index: usize, b: &Block) {
    for (name, v) in &b.driven_properties {
        if let Some(n) = v.as_f64() {
            record(rows, count, index, format!("Driver · {name}"), n);
        } else if let Some(vector) = v.as_array() {
            for (k, part) in vector.iter().take(4).enumerate() {
                if let Some(n) = part.as_f64() {
                    record(rows, count, index, format!("Driver · {name}[{k}]"), n);
                }
            }
        }
    }
    for key in ["value", "progress", "speed", "duration"] {
        for (side, bank) in [("In", &b.incoming), ("Out", &b.outgoing)] {
            if let Some(n) = bank.attributes.get(key).and_then(|v| v.as_f64()) {
                record(rows, count, index, format!("{side} · {key}"), n);
            }
        }
    }
    for (side, bank) in [("In", &b.incoming), ("Out", &b.outgoing)] {
        if let Some(colors) = bank.attributes.get("colors") {
            for (k, channel) in ["R", "G", "B"].iter().enumerate() {
                if let Some(n) = colors[0][k].as_f64() {
                    record(rows, count, index, format!("{side} · pixel 1 {channel}"), n);
                }
            }
        }
    }
}

fn source(rows: &mut Vec<Series>, count: usize, index: usize, e: &Emitter, point: [f64; 3]) {
    for (name, v) in [
        ("Probe at fixture", e.sample(point)),
        ("Range (m)", e.range),
        ("Falloff", e.falloff),
        ("Intensity", e.intensity),
        ("X (m)", e.position[0]),
        ("Y (m)", e.position[1]),
        ("Z (m)", e.position[2]),
    ] {
        record(rows, count, index, format!("{} · {name}", e.fixture), v);
    }
}

pub(super) fn series(samples: &[Sample]) -> Vec<Series> {
    let mut rows = Vec::new();
    // Prefer the focused emitter. Otherwise accept only one identifiable
    // source across the whole window. Never stitch different sources together.
    let focused = samples.iter().find_map(|s| {
        let t = &s.block.as_ref()?.target;
        s.emitters
            .iter()
            .find(|e| e.fixture == t.fixture && e.layer == t.layer && e.node == t.node)
    });
    let same =
        |a: &Emitter, b: &Emitter| a.fixture == b.fixture && a.layer == b.layer && a.node == b.node;
    let chosen = focused.or_else(|| {
        let mut all = samples.iter().flat_map(|s| &s.emitters);
        let first = all.next()?;
        all.all(|e| same(first, e)).then_some(first)
    });
    for (i, s) in samples.iter().enumerate() {
        if let Some(b) = &s.block {
            block(&mut rows, samples.len(), i, b);
        }
        if let Some(e) = chosen.and_then(|c| s.emitters.iter().find(|e| same(e, c))) {
            source(&mut rows, samples.len(), i, e, s.position);
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use schema_rs::{inspection::Attributes, model::DebugFocus};
    use serde_json::json;

    #[test]
    fn driver_and_output_preserve_missing_samples() {
        let mut b = Block {
            target: DebugFocus {
                fixture: "Light".into(),
                node: 3,
                layer: 0,
            },
            frame: 0,
            revision: 1,
            incoming: Attributes::default(),
            outgoing: Attributes::default(),
            bypassed: false,
            driven_properties: Default::default(),
        };
        let mut rows = vec![];
        for (i, n) in [(0, 0.25), (2, 0.75)] {
            b.driven_properties.insert("Dim".into(), json!(n));
            b.outgoing.attributes.insert("value".into(), json!(n * 0.5));
            block(&mut rows, 3, i, &b);
        }
        assert_eq!(rows[0].label, "Driver · Dim");
        assert_eq!(rows[0].values, [Some(0.25), None, Some(0.75)]);
        assert_eq!(rows[1].values, [Some(0.125), None, Some(0.375)]);
    }

    #[test]
    fn probe_samples_engine_falloff_through_the_boundary() {
        let emitter = Emitter {
            fixture: "Source".into(),
            node: 1,
            layer: 0,
            position: [0.; 3],
            direction: [0., -1., 0.],
            kind: 0,
            color: [1.; 4],
            intensity: 1.,
            range: 2.,
            falloff: 1.,
            angle: 0.,
            softness: 0.,
            width: 1.,
            height: 1.,
            two_sided: false,
            channel: String::new(),
            follows_fixture: false,
        };
        let mut rows = vec![];
        for i in 0..4 {
            source(&mut rows, 4, i, &emitter, [i as f64, 0., 0.]);
        }
        assert_eq!(rows[0].values, [Some(1.), Some(0.5), Some(0.), Some(0.)]);
    }
}
