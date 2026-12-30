//! Engine-backed acceptance tests for the P2 /sample and P3 /trace cards.
//! Direct EngineSession publications provide the comparison data. Analytical
//! checks guard against matching two identically wrong evaluations.
use super::{sampling, traces};
use schema_rs::{
    model::{Project, Snapshot},
    runtime::EngineSession,
    scenic,
};

const RECEIVER: &str = "fixture-1";

fn series<'a>(rows: &'a [traces::Series], label: &str) -> &'a [Option<f64>] {
    &rows
        .iter()
        .find(|row| row.label == label)
        .unwrap_or_else(|| panic!("missing {label}"))
        .values
}

fn near(value: Option<f64>, expected: f64) {
    let actual = value.expect("the sample must be present");
    assert!((actual - expected).abs() < 1e-9, "{actual} != {expected}");
}

// A fixed 32 Hz publication clock matches the sampling windows below.
// Captures include the frame at t=0. No output service or live input is used.
fn publications(project: &Project, ticks: &[usize]) -> Vec<Snapshot> {
    assert!(!project.output.enabled);
    let mut engine = EngineSession::new(project.clone()).unwrap();
    let mut results = Vec::new();
    for tick in 0..=*ticks.last().unwrap() {
        let frame = engine
            .advance(if tick == 0 { 0. } else { 1. / 32. })
            .unwrap();
        if ticks.contains(&tick) {
            assert_eq!(frame.snapshot.time, tick as f64 / 32.);
            assert!(!frame.project.output.enabled);
            results.push(frame.snapshot);
        }
    }
    results
}

#[test]
fn moving_receiver_separates_probe_falloff_from_received_gain() {
    let mut project = Project::demo();
    let receiver = scenic::parse(
        "name: Moving receiver
stack:
  Light.Receiver:
    Fixture: fixture-2
    Channel: mint
    Gain: 0.5
    in:
      - Create.Position.Bezier:
          P0: [0, 0, 0]
          P1: [1, 0, 0]
          P2: [2, 0, 0]
          P3: [3, 0, 0]
          Duration: 4
          Loop: false
",
    )
    .unwrap();
    let node = receiver.root.id;
    project.content.get_mut(RECEIVER).unwrap()[0] = Some(receiver);
    project.content.get_mut("fixture-2").unwrap()[0] = Some(
        scenic::parse(
            "name: Green source
stack:
  Light.Emitter:
    Type: 0
    Channel: mint
    Color: '#00ff00'
    Intensity: 1
    Range: 1.5
    Falloff: 2
    in:
      - Create.Position.XYZ: {X: 0, Y: 0, Z: 0}
",
        )
        .unwrap(),
    );
    let original = project.clone();
    // Start at 1 s to exercise warm-up. The third sample is exactly at range.
    let samples = sampling::at(&project, RECEIVER, 0, Some(node), 2., 5, 1.).unwrap();
    let traces = traces::series(&samples);
    let probe = series(&traces, "fixture-2 · Probe at fixture");
    let received = series(&traces, "Out · value");
    let green = series(&traces, "Out · pixel 1 G");
    let frames = publications(&project, &[32, 48, 64, 80, 96]);
    assert_eq!(samples.len(), frames.len());
    for (i, (sample, frame)) in samples.iter().zip(&frames).enumerate() {
        let expected_x = 0.75 * frame.time;
        let falloff = (1. - expected_x / 1.5).max(0.).powi(2);
        let bank = &frame.fixtures[0].result;
        assert_eq!(frame.fixtures[0].fixture.id, RECEIVER);
        assert_eq!(sample.seconds, frame.time);
        assert_eq!(sample.position, [expected_x, 0., 0.]);
        assert_eq!(bank.position, Some(sample.position));
        assert_eq!(sample.block.as_ref().unwrap().frame, frame.frame);
        assert_eq!(frame.emitters.len(), 1);
        near(probe[i], frame.emitters[0].sample(sample.position));
        near(probe[i], falloff);
        near(received[i], falloff * 0.5);
        assert_eq!(received[i], bank.value);
        assert_eq!(sample.output.value, bank.value);
        near(green[i], bank.colors.as_ref().unwrap()[0][1]);
        near(green[i], falloff * 0.5);
    }
    assert_eq!(&probe[2..], &[Some(0.); 3]);
    assert_eq!(project, original);
}

#[test]
fn periodic_two_layer_mask_matches_publication_at_quarters_and_wrap() {
    let mut project = Project::demo();
    let stack = scenic::parse(
        "name: Periodic mask
stack:
  Modify.Color.Dim:
    Value:
      Create.Value.Bezier: {Start: 0, Control1: 0, Control2: 1, End: 1, Duration: 4, Loop: true}
    in:
      - Create.Layer.Above: {Layer: 0}
",
    )
    .unwrap();
    let node = stack.root.id;
    let layers = project.content.get_mut(RECEIVER).unwrap();
    layers[0] = Some(stack);
    layers[1] = Some(
        scenic::parse("name: Green source\nstack:\n  Create.Color: {Color: '#00ff00'}\n").unwrap(),
    );
    let original = project.clone();
    let mask = sampling::at(&project, RECEIVER, 0, Some(node), 4., 5, 0.).unwrap();
    let source = sampling::at(&project, RECEIVER, 1, None, 4., 5, 0.).unwrap();
    let rows = traces::series(&mask);
    let driver = series(&rows, "Driver · Value");
    let input = series(&rows, "In · pixel 1 G");
    let output = series(&rows, "Out · pixel 1 G");
    let frames = publications(&project, &[0, 32, 64, 96, 128]);
    // Cubic Bezier [0,0,1,1] evaluates to 3t² - 2t³ and loops at 4 s.
    // The first publication uses the authored Dim value. Subsequent
    // publications consume the previous tick of the property driver.
    let expected = [0, 32, 64, 96, 128].map(|tick| {
        if tick == 0 {
            1.
        } else {
            let t = (tick - 1) as f64 / 128.;
            t * t * (3. - 2. * t)
        }
    });
    let wrap = sampling::at(&project, RECEIVER, 0, Some(node), 0.125, 5, 4.).unwrap();
    let edge = publications(&project, &[129]);
    near(wrap[1].output.rgb.map(|rgb| rgb[1]), 0.);
    near(
        edge[0].fixtures[0]
            .result
            .colors
            .as_ref()
            .map(|rgb| rgb[0][1]),
        0.,
    );
    assert_eq!(mask.len(), expected.len());
    assert_eq!(source.len(), expected.len());
    assert_eq!(frames.len(), expected.len());
    for (i, frame) in frames.iter().enumerate() {
        let f = &frame.fixtures[0];
        assert_eq!(mask[i].seconds, frame.time);
        assert_eq!(source[i].seconds, frame.time);
        assert_eq!(mask[i].block.as_ref().unwrap().frame, frame.frame);
        near(driver[i], expected[i]);
        near(input[i], 1.);
        near(output[i], expected[i]);
        near(input[i], f.layers[1].colors.as_ref().unwrap()[0][1]);
        near(output[i], f.result.colors.as_ref().unwrap()[0][1]);
        assert_eq!(source[i].layer.rgb, Some([0., 1., 0.]));
        assert_eq!(mask[i].layer, mask[i].output);
        assert_eq!(source[i].output, mask[i].output);
        assert_eq!(source[i].output.rgb, Some([0., expected[i], 0.]));
    }
    assert_eq!(project, original);
}
