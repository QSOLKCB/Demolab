use demolab_core::*;
use serde_json::{json, Value};

fn score(mode: Value) -> Recipe {
    decode(&compact(&json!({"format":FORMAT,"name":"Probe","cues":[{"id":"probe","gain":100,"sound":{
     "kind":"tracker","bpm":220,
     "instruments":[{"id":"one","wave":[0,49,90,117,127,117,90,49,0,-49,-90,-117,-127,-117,-90,-49],"oscillator":mode,"level":100}],
     "patterns":[{"id":"p","rows":1,"notes":[{"instrument":"one","midi":69,"row":0}]}],
     "order":[{"pattern":"p"}]}}]}))).unwrap()
}
fn audio(r: &Recipe) -> Audio {
    render(&plan(r).unwrap(), "mix").unwrap()
}
fn tracker(r: &mut Recipe) -> &mut Tracker {
    let Sound::Tracker(t) = &mut r.cues[0].sound else {
        panic!()
    };
    t
}

#[test]
fn dc_silence_filter_and_invalid_controls() {
    let mut r = score(json!({"kind":"table"}));
    let a = audio(&r);
    tracker(&mut r).instruments[0].cutoff_hz = Some(100);
    let b = audio(&r);
    assert!(b.peak > 0 && b.peak < a.peak / 5);
    tracker(&mut r).instruments[0].wave = [127; 16];
    assert_eq!(audio(&r).peak, 0);
    tracker(&mut r).instruments[0].cutoff_hz = Some(19);
    assert!(plan(&r).is_err());
    for op in [
        json!({"kind":"fm","ratio":0,"depth":100}),
        json!({"kind":"pm","ratio":9,"depth":50}),
        json!({"kind":"fm","ratio":8,"depth":101}),
        json!({"kind":"additive","partials":[0,0,0,0,0,0,0,-101]}),
    ] {
        assert!(plan(&score(op)).is_err());
    }
    for op in [
        json!({"kind":"additive","partials":[1,2]}),
        json!({"kind":"table","depth":1}),
        json!({"kind":"fm","ratio":1.5,"depth":1}),
    ] {
        assert!(decode::<Oscillator>(&compact(&op)).is_err());
    }
}

#[test]
fn thousand_seeded_sweeps_replay_after_reload() {
    let mut r = score(json!(null));
    for n in 0..1000u32 {
        r.seed = n.wrapping_mul(0x9e3779b9);
        let t = tracker(&mut r);
        t.patterns[0].notes[0].midi = 24 + n % 76;
        let ins = &mut t.instruments[0];
        ins.sweep_pct = if n % 2 == 0 { 400 } else { n % 401 };
        ins.noise = n % 13;
        ins.cutoff_hz = [None, Some(20), Some(20000)][n as usize % 3];
        let ratio = 1 + (n / 4) % 8;
        let depth = n % 101;
        ins.oscillator = Some(match n % 4 {
            0 => Oscillator::Table {},
            1 => Oscillator::Additive {
                partials: [100, -100, 0, 0, 100, 100, -100, 100],
            },
            2 => Oscillator::Fm { ratio, depth },
            _ => Oscillator::Pm { ratio, depth },
        });
        let a = audio(&r);
        assert_eq!(a.clipped, 0);
        assert_eq!(a.samples.first(), Some(&0));
        assert_eq!(a.samples.last(), Some(&0));
        let copy: Recipe = decode(&compact(&r)).unwrap();
        assert_eq!(a.samples, audio(&copy).samples);
    }
}

#[test]
fn driven_sources_match_periodic_layers_across_wrap() {
    for source in [
        "sine",
        "band_motor",
        "band_saw",
        "band_square",
        "band_triangle",
    ] {
        let mut r: Recipe = decode(&compact(
            &json!({"format":FORMAT,"name":"Probe","cues":[{"id":"loop","sound":{
          "kind":"noise","patch":"engine","duration_ms":251,"throttle":40,
          "layers":[{"source":source,"id":"one","level":100,"hz":1123}]}}]}),
        ))
        .unwrap();
        let a = audio(&r);
        for mode in [DriveMode::Direct, DriveMode::Continuous] {
            let Sound::Noise(s) = &mut r.cues[0].sound else {
                panic!()
            };
            s.drive = Some(Drive {
                mode,
                ramp_ms: 0,
                points: vec![],
            });
            let p = plan(&r).unwrap();
            let mut motor = p.engine_voice("loop").unwrap();
            for pair in a
                .samples
                .chunks_exact(2)
                .cycle()
                .take(p.frames() as usize * 2)
            {
                assert_eq!(motor.next_frame(), [i32::from(pair[0]), i32::from(pair[1])]);
            }
        }
    }
}

#[test]
fn approaching_source_reserves_doppler_headroom() {
    // At 3600 Hz, the sixth partial is at 21600 Hz.
    // After a 20% closing speed that would reach 27000 Hz.
    let recipe = |x, end| {
        decode::<Recipe>(&compact(&json!({"format":FORMAT,"name":"Approach",
        "cues":[{"id":"test","spatial":{"x_cm":x,"to":[end,0],"acoustics":{}},
         "sound":{"kind":"noise","patch":"machinery","duration_ms":1000,
         "layers":[{"id":"layer","source":"band_saw","level":50,"hz":3600}]}}]})))
        .unwrap()
    };
    let scale = |r: &Recipe| {
        serde_json::to_value(plan(r).unwrap()).unwrap()["tracks"][0]["events"][0]["spectrum"]
            ["pitch_scale_q16"]
            .as_u64()
            .unwrap()
    };
    assert_eq!(scale(&recipe(100, 6960)), 65536);
    assert_eq!(scale(&recipe(100, 100)), 65536);
    assert_eq!(scale(&recipe(6960, 100)), 81921);
    assert_eq!(scale(&recipe(-6960, -100)), 81921);
    assert_eq!(scale(&recipe(10, 100)), 65536);
    let mut r = score(json!({"kind":"additive","partials":[0,0,0,0,0,0,0,100]}));
    let t = tracker(&mut r);
    t.patterns[0].notes[0].midi = 99;
    // Eighth harmonic at ~19.91 kHz, pushed over Nyquist on approach.
    assert!(audio(&r).peak > 0);
    r.cues[0].spatial = Some(Spatial {
        x_cm: 500,
        to: Some([50, 0]),
        acoustics: Some(Acoustics::default()),
        ..Default::default()
    });
    assert_eq!(audio(&r).peak, 0);
}
