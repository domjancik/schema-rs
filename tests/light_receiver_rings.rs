use schema_rs::{
    engine::{Command, Engine},
    model::Project,
    scenic,
};

#[test]
fn direct_receiver_matches_world_distance_for_18_mapped_strips() {
    let mut p = if let Ok(path) = std::env::var("SCHEMA_LIGHT_PROJECT") {
        serde_json::from_slice::<Project>(&std::fs::read(path).unwrap()).unwrap()
    } else {
        let mut p = Project::demo();
        let prototype = p.fixtures[0].clone();
        p.fixtures = (0..18)
            .map(|i| {
                let mut f = prototype.clone();
                f.id = format!("ring-{i}");
                f.position = [0., 0., (i / 3) as f64 * 2.];
                f.rotation = [0.; 3];
                f.universe = i * 3;
                f.address = 1;
                f.pixel_positions = (0..360)
                    .map(|j| {
                        let angle = j as f64 / 359. * std::f64::consts::PI;
                        [4. * angle.cos(), 4. * angle.sin(), (i % 3) as f64 * 0.025]
                    })
                    .collect();
                f
            })
            .collect();
        p
    };
    assert_eq!(p.fixtures.len(), 18);
    assert!(p.fixtures.iter().all(|f| f.pixel_positions.len() == 360));
    p.content.clear();
    p.output.enabled = false;
    for f in &p.fixtures {
        p.content.insert(
            f.id.clone(),
            vec![
                Some(
                    scenic::parse(
                        "name: Receive\nstack:\n  Light.Receiver: {Channel: mint, Fixture: source}",
                    )
                    .unwrap(),
                ),
                None,
                None,
            ],
        );
    }
    let mut source = p.fixtures[0].clone();
    source.id = "source".into();
    source.name = "Mint emitter".into();
    source.position = [0.; 3];
    source.rotation = [0.; 3];
    source.pixel_positions.clear();
    p.fixtures.push(source);
    p.content.insert("source".into(), vec![Some(scenic::parse("name: Emit\nstack:\n  Light.Emitter: {Channel: mint, Range: 7, Falloff: 1, Color: '#72dec2'}").unwrap()), None, None]);
    let mut e = Engine::new(p.clone()).unwrap();
    let mut frames = vec![];
    for position in [[-4., 0.1, 0.], [4., 0.1, 0.], [0., 3.5, 5.]] {
        e.apply(Command::MoveFixture {
            fixture: "source".into(),
            position,
        })
        .unwrap();
        e.tick(0.);
        let snap = e.snapshot();
        assert!(snap.diagnostics.is_empty(), "{:?}", snap.diagnostics);
        let mut samples = 0;
        let mut contrast: f64 = 0.;
        for f in &snap.fixtures[..18] {
            let colors = f.result.colors.as_ref().unwrap();
            assert_eq!(colors.len(), 360);
            let mut levels = vec![];
            for (point, color) in f.fixture.pixel_positions.iter().zip(colors) {
                let world: [f64; 3] = std::array::from_fn(|i| point[i] + f.fixture.position[i]);
                let distance = world
                    .iter()
                    .zip(position)
                    .map(|(a, b)| (a - b).powi(2))
                    .sum::<f64>()
                    .sqrt();
                let level = (1. - distance / 7.).max(0.);
                for (actual, channel) in color[..3].iter().zip([114., 222., 194.]) {
                    assert!((actual - channel / 255. * level).abs() < 1e-12);
                }
                levels.push(level);
                samples += 1;
            }
            contrast = contrast.max(
                levels.iter().copied().fold(0., f64::max)
                    - levels.iter().copied().fold(1., f64::min),
            );
        }
        assert_eq!(samples, 6480);
        assert!(contrast > 0.3, "near/far LEDs must visibly differ");
        frames.push(serde_json::json!({"position": position, "snapshot": snap}));
    }
    if let Ok(path) = std::env::var("SCHEMA_LIGHT_REFERENCE") {
        std::fs::write(
            path,
            serde_json::to_vec(&serde_json::json!({"project":p,"frames":frames})).unwrap(),
        )
        .unwrap();
    }
}
