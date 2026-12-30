//! Cold-start, output-disabled evaluation for Stagehand. No Studio clock,
//! live input, transport, history or renderer is attached to this engine.
use schema_rs::{
    engine::Engine,
    inspection::Block,
    lighting::Emitter,
    model::{Bank, DebugFocus, Project},
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Level {
    pub(super) value: Option<f64>,
    /// First pixel, in engine color space before patching or device calibration.
    pub(super) rgb: Option<[f64; 3]>,
}

impl From<&Bank> for Level {
    fn from(bank: &Bank) -> Self {
        Self {
            value: bank.value.filter(|v| v.is_finite()),
            rgb: bank
                .colors
                .as_ref()
                .and_then(|colors| colors.first())
                .map(|&[r, g, b, _]| [r, g, b])
                .filter(|rgb| rgb.iter().all(|v| v.is_finite())),
        }
    }
}

#[derive(Clone, Debug)]
pub(super) struct Sample {
    pub(super) frame: Option<schema_rs::model::FixtureSnapshot>,
    pub(super) seconds: f64,
    pub(super) layer: Level,
    pub(super) output: Level,
    pub(super) block: Option<Block>,
    pub(super) position: [f64; 3],
    pub(super) emitters: Vec<Emitter>,
}

pub(super) fn sample(
    project: &Project,
    fixture: &str,
    layer: usize,
    focus: Option<u64>,
) -> Result<Vec<Sample>, String> {
    sample_window(project, fixture, layer, focus, 2., 9)
}

/// Layer is zero-based. Both endpoints are included. Isolate by reading the
/// layer bank, never by muting other layers that a receiver might depend on.
pub(super) fn sample_window(
    project: &Project,
    fixture: &str,
    layer: usize,
    focus: Option<u64>,
    duration: f64,
    count: usize,
) -> Result<Vec<Sample>, String> {
    at(project, fixture, layer, focus, duration, count, 0.)
}
// Limit cold-start work even when zooming into the end of a long animation.
// Time-integrated effects can differ from live playback at a finer cadence.
pub(super) fn at(
    project: &Project,
    fixture: &str,
    layer: usize,
    focus: Option<u64>,
    duration: f64,
    count: usize,
    start: f64,
) -> Result<Vec<Sample>, String> {
    if !(0.01..=120.).contains(&duration)
        || !(0.0..=120.).contains(&start)
        || start + duration > 120.
        || !(2..=33).contains(&count)
    {
        return Err("Choose 2–33 samples and at least 0.01 s within the first 120 seconds.".into());
    }
    let stack = project
        .content
        .get(fixture)
        .and_then(|layers| layers.get(layer))
        .and_then(Option::as_ref)
        .ok_or("Choose a fixture layer containing a stack.")?;
    if !stack.enabled {
        return Err("The selected layer is disabled.".into());
    }
    let target = focus.map(|node| DebugFocus {
        fixture: fixture.to_owned(),
        layer,
        node,
    });
    let mut isolated = project.clone();
    isolated.output.enabled = false;
    let mut engine = Engine::new(isolated)?;
    let mut samples = Vec::with_capacity(count);
    if start > 0. {
        engine.tick(0.);
        let warm = (start * 32.).ceil().clamp(1., 512.) as usize;
        for _ in 1..warm {
            engine.tick(start / warm as f64);
        }
    }
    // Allow at most 512 intermediate ticks in the measured interval. A quarter
    // second has eight exact binary steps under the default sampling schedule.
    let interval = duration / (count - 1) as f64;
    let steps = ((interval * 32.).ceil() as usize).min(512 / (count - 1));
    let dt = interval / steps as f64;
    for i in 0..count {
        if i > 0 {
            for _ in 1..steps {
                engine.tick(dt);
            }
        }
        if let Some(target) = &target {
            engine.request_inspection(vec![target.clone()])?;
        }
        engine.tick(if i == 0 {
            start / (start * 32.).ceil().clamp(1., 512.)
        } else {
            dt
        });
        let snapshot = engine.snapshot();
        let frame = snapshot
            .fixtures
            .iter()
            .find(|f| f.fixture.id == fixture)
            .ok_or("Fixture unavailable in preview.")?;
        let layer_bank = frame
            .layers
            .get(layer)
            .ok_or("Layer unavailable in preview.")?;
        // Inspection caches recent blocks. A skipped block must display a gap
        // rather than the last value from an earlier tick.
        let block = if let Some(target) = &target {
            engine
                .request_inspection(Vec::new())?
                .blocks
                .into_iter()
                .find(|b| b.frame == snapshot.frame && &b.target == target)
        } else {
            None
        };
        samples.push(Sample {
            frame: (frame.fixture.pixel_positions.len() <= 32).then(|| frame.clone()),
            seconds: snapshot.time,
            layer: Level::from(layer_bank),
            output: Level::from(&frame.result),
            position: frame.result.position.unwrap_or(frame.fixture.position),
            block,
            emitters: snapshot.emitters,
        });
    }
    Ok(samples)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cold_start_matches_engine_at_quarter_period_and_wrap() {
        let p = Project::demo();
        let id = "fixture-1";
        let node = p.content[id][0].as_ref().unwrap().root.id;
        let samples = sample_window(&p, id, 0, Some(node), 4., 5).unwrap();
        let mut direct = Engine::new(p.clone()).unwrap();
        direct.tick(0.);
        for (i, point) in samples.iter().enumerate() {
            if i != 0 {
                for _ in 0..32 {
                    direct.tick(1. / 32.);
                }
            }
            let snap = direct.snapshot();
            assert_eq!(point.seconds, i as f64);
            assert_eq!(point.output, Level::from(&snap.fixtures[0].result));
            assert_eq!(point.layer, point.output);
            assert_eq!(point.block.as_ref().unwrap().frame, snap.frame);
        }
        assert_ne!(samples[0].output, samples[2].output);
    }

    #[test]
    fn separate_layer_capture_preserves_output_and_authored_state() {
        let mut p = Project::demo();
        let id = "fixture-1";
        p.content.get_mut(id).unwrap()[1] = Some(
            schema_rs::scenic::parse("name: Solo\nstack:\n  Create.Color: {Color: '#ff0000'}\n")
                .unwrap(),
        );
        let original = p.clone();
        let selected = sample(&p, id, 1, None).unwrap();
        let main = sample(&p, id, 0, None).unwrap();
        assert_eq!(selected.len(), 9);
        for (i, (a, b)) in selected.iter().zip(main).enumerate() {
            assert_eq!(a.seconds, i as f64 / 4.);
            assert_eq!(a.layer.rgb, Some([1., 0., 0.]));
            assert_eq!(a.output, b.output);
            assert!(a.block.is_none());
        }
        assert_eq!(p, original);
    }

    #[test]
    fn rejects_stale_targets_and_invalid_capture_budgets() {
        let p = Project::demo();
        for (duration, count) in [(f64::NAN, 2), (0., 2), (121., 2), (1., 1), (1., 34)] {
            assert!(sample_window(&p, "fixture-1", 0, None, duration, count).is_err());
        }
        assert!(sample(&p, "missing", 0, None).is_err());
        assert!(sample(&p, "fixture-1", 2, None).is_err());
        assert!(sample(&p, "fixture-1", 0, Some(u64::MAX)).is_err());
    }
}
