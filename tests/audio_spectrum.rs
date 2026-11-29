use schema_rs::{
    inputs::{Audio, AudioSpectrum},
    pixel_extension::AudioFrame,
};

#[test]
fn audio_spectrum_resolves_known_tones_across_capture_rates() {
    for sample_rate in [22050, 44100, 48000, 96000] {
        let mut input = Audio {
            samples: (0..1024)
                .map(|i| {
                    let t = i as f64 / f64::from(sample_rate);
                    0.12 + 0.65 * (t * 1292.0 * std::f64::consts::TAU).sin()
                        + 0.16 * (t * 6500.0 * std::f64::consts::TAU).sin()
                })
                .collect(),
            sample_rate,
            ..Audio::default()
        };
        input.prepare().unwrap();
        let spectrum = input.spectrum.as_ref().unwrap();
        let bin = |hz: f64| (hz / spectrum.bin_width_hz).round() as usize;
        assert!(spectrum.magnitudes[bin(1292.0)] >= 140);
        assert!((30..=50).contains(&spectrum.magnitudes[bin(6500.0)]));
        assert!(spectrum.magnitudes[bin(3000.0)] < 3);
        assert!(spectrum.magnitudes[0] < 3, "DC offset is removed");
        assert_eq!(input.bands.len(), 16);

        let wire = serde_json::to_value(AudioFrame::from(&input)).unwrap();
        assert_eq!(wire["spectrum"], serde_json::to_value(spectrum).unwrap());
        let saved = serde_json::to_string(&input).unwrap();
        let restored: Audio = serde_json::from_str(&saved).unwrap();
        assert_eq!(restored.spectrum, input.spectrum);
    }
}

#[test]
fn audio_spectrum_accepts_finite_injected_bins_and_rejects_oversized_or_invalid_axes() {
    let mut input = Audio {
        level: 0.3,
        spectrum: Some(AudioSpectrum {
            bin_width_hz: 43.0,
            magnitudes: vec![0, 20, 90, 2],
        }),
        ..Audio::default()
    };
    input.prepare().unwrap();
    assert_eq!(input.spectrum.as_ref().unwrap().magnitudes[2], 90);
    input.spectrum.as_mut().unwrap().magnitudes.resize(514, 0);
    assert!(input.prepare().is_err());
    input.spectrum.as_mut().unwrap().magnitudes.truncate(4);
    input.spectrum.as_mut().unwrap().bin_width_hz = f64::NAN;
    assert!(input.prepare().is_err());
    assert!(serde_json::to_value(AudioFrame::from(&Audio::default()))
        .unwrap()
        .get("spectrum")
        .is_none());
}
