use demolab_core::*;
use serde_json::{json, Value};
use std::f64::consts::TAU;

fn audio(samples: Vec<i16>) -> Audio {
    Audio {
        samples,
        peak: 0,
        clipped: 0,
    }
}
fn check_recipe(v: &Value) -> Audio {
    let recipe = decode(&compact(v)).unwrap();
    render(&plan(&recipe).unwrap(), "music").unwrap()
}

#[test]
fn projection_and_fourier_bins_match_independent_hann_sums() {
    let n = 4096;
    let x = audio(
        (0..n)
            .flat_map(|i| {
                let t = TAU * 440.0 * i as f64 / 48000.0;
                let v = (12000.0 * t.sin() - 3600.0 * (3.0 * t).cos()).round() as i16;
                [v, -v]
            })
            .collect(),
    );
    let r = workbench(&x, Some(2048), &Workbench::default()).unwrap();
    assert_eq!(r["signal"]["correlation_ppm"], -1000000);
    let reference = |hz: f64| {
        let (mut s, mut c) = (0.0, 0.0);
        for i in 0..n {
            let v = x.samples[i * 2] as f64 * (1.0 - (TAU * i as f64 / n as f64).cos()) / 2.0;
            let angle = TAU * hz * i as f64 / 48000.0;
            s += v * angle.sin();
            c += v * angle.cos();
        }
        s.hypot(c) / n as f64
    };
    for h in 1..=8 {
        let measured = r["harmonics"][h - 1]["stereo_milli"].as_f64().unwrap() / 1000.0;
        assert!(
            (measured - 4.0 * reference(440.0 * h as f64)).abs() < 0.5,
            "H{h} {measured}"
        );
    }
    let fft = spectrum(&x, Some(2048)).unwrap();
    for k in [0, 1, 37, 38, 112, 113, 114, 2048] {
        let measured = (fft["power_q20"][k].as_f64().unwrap() / 1048576.0).sqrt();
        assert!(
            (measured - reference(k as f64 * 48000.0 / n as f64)).abs() < 0.5,
            "bin {k}"
        );
    }
    assert_eq!(
        r["patch"]["cues"][0]["sound"]["instruments"][0]["oscillator"]["partials"],
        json!([100, 0, 30, 0, 0, 0, 0, 0])
    );
    for key in ["patch", "envelope"] {
        let take = check_recipe(&r[key]);
        assert!(take.peak > 0 && take.clipped == 0);
    }
}

#[test]
fn spectrogram_preserves_short_transients_and_antiphase() {
    let mut signal = audio(vec![0; 96000 * 2]);
    for i in 0..96000 {
        let k = if i < 48000 { 16 } else { 256 };
        let x = (10000.0 * (TAU * k as f64 * i as f64 / 4096.0).sin()).round() as i16;
        signal.samples[2 * i] = x;
        signal.samples[2 * i + 1] = -x;
    }
    let r = workbench(&signal, None, &Workbench::default()).unwrap();
    let map = &r["spectrogram"];
    let edges = map["bin_edges"].as_array().unwrap();
    assert_eq!(edges.len(), 129);
    assert_eq!(edges[128], 2049);
    let cols = map["columns"].as_array().unwrap();
    assert_eq!(cols.len(), 64);
    for (i, k) in [(8, 16), (50, 256)] {
        let col = &cols[i];
        let bins = col["power_q20"].as_array().unwrap();
        let j = (0..128).max_by_key(|&j| bins[j].as_u64()).unwrap();
        assert!((edges[j].as_u64().unwrap()..edges[j + 1].as_u64().unwrap()).contains(&k));
        let frame = col["centers"][0].as_u64().unwrap() as u32;
        assert_eq!(
            bins[j],
            spectrum(&signal, Some(frame)).unwrap()["power_q20"][k as usize]
        );
    }
    let mut impulse = audio(vec![0; MAX_FRAMES as usize * 2]);
    *impulse.samples.last_mut().unwrap() = 32767;
    let report = workbench(&impulse, None, &Workbench::default()).unwrap();
    assert_eq!(
        report["signal"]["channels"][1]["step_frame"],
        MAX_FRAMES - 1
    );
    assert!(
        report["spectrogram"]["columns"][63]["power_q20"][0]
            .as_u64()
            .unwrap()
            > 0
    );
}

#[test]
fn full_scale_square_keeps_headroom_in_the_projection() {
    let a = audio(
        (0..4096)
            .flat_map(|i| {
                let x = if i * 440 % 48000 < 24000 {
                    i16::MAX
                } else {
                    i16::MIN
                };
                [x, x]
            })
            .collect(),
    );
    let report = workbench(&a, None, &Workbench::default()).unwrap();
    let fundamental = report["harmonics"][0]["stereo_milli"].as_u64().unwrap();
    assert!((41_700_000..41_750_000).contains(&fundamental));
    assert_eq!(report["signal"]["channels"][0]["max_step"], 65535);
    assert_eq!(report["signal"]["channels"][1]["rail_samples"], 4096);
    assert_eq!(report["signal"]["correlation_ppm"], 1000000);
    assert_eq!(check_recipe(&report["patch"]).clipped, 0);
}

#[test]
fn rails_steps_silence_and_single_frame_ranges() {
    let a = audio(vec![11, 2, 0, 0, 0, 0, 32767, -32768, 32766, -32768, 0, 0]);
    let r = workbench(
        &a,
        None,
        &Workbench {
            start: 1,
            end: Some(5),
            midi: 99,
        },
    )
    .unwrap();
    let m = &r["signal"]["channels"];
    assert_eq!(m[1]["rail_samples"], 2);
    assert_eq!(m[1]["peak"], 32768);
    assert_eq!(m[0]["step_frame"], 3);
    assert_eq!(m[0]["near_step"], 1);
    assert_eq!(m[1]["near_step"], 0);
    assert_eq!(m[1]["dc_milli"], -16384000);
    assert_eq!(
        r["signal"]["wave"][3],
        json!([4, 5, 32766, 32766, -32768, -32768])
    );
    let silent = workbench(&audio(vec![0, 0]), None, &Workbench::default()).unwrap();
    assert_eq!(silent["signal"]["correlation_ppm"], Value::Null);
    assert_eq!(silent["signal"]["channels"][0]["step_frame"], Value::Null);
    assert_eq!(
        silent["envelope"]["cues"][0]["sound"]["source"]["values"],
        json!([0])
    );
    assert_eq!(check_recipe(&silent["patch"]).peak, 0);
    check_recipe(&silent["envelope"]);
    for samples in [vec![], vec![1], vec![1, 2, 3]] {
        assert!(workbench(&audio(samples), None, &Workbench::default()).is_err())
    }
    for (start, end, midi, at) in [
        (0, 0, 69, 0),
        (0, 7, 69, 0),
        (3, 2, 24, 3),
        (0, 1, 23, 0),
        (0, 1, 100, 0),
        (1, 4, 60, 4),
        (1, 4, 60, 0),
        (0, u32::MAX, 69, 0),
    ] {
        assert!(workbench(
            &a,
            Some(at),
            &Workbench {
                start,
                end: Some(end),
                midi
            }
        )
        .is_err());
    }
}
