use demolab_core::*;
use serde_json::{json, Value};

fn shot() -> Recipe {
    decode(br#"{"format":"demolab.v1","name":"Tick","cues":[{"id":"shot","gain":70,"sound":{"kind":"sfx","patch":"laser","duration_ms":20}}],"mixer":{}}"#).unwrap()
}
fn take(r: &Recipe, bus: &str) -> Audio {
    render(&plan(r).unwrap(), bus).unwrap()
}
fn meters(r: &Recipe) -> Value {
    let reply = handle(&compact(&json!({"op":"meters","recipe":r})));
    assert!(reply.wav.is_empty());
    assert_eq!(reply.json["ok"], true);
    reply.json["result"]["meters"].clone()
}
fn energy(p: &[i16]) -> u64 {
    p.iter().map(|x| i64::from(*x).pow(2) as u64).sum()
}

#[test]
fn neutral_desk_preserves_legacy_pcm_and_bus_override_moves_the_signal() {
    let r = example("relay").unwrap();
    let neutral = mix(&r, "neutral").unwrap();
    for bus in ["mix", "speech", "sfx", "music"] {
        assert_eq!(take(&r, bus).samples, take(&neutral, bus).samples);
    }
    let mut r = shot();
    let a = take(&r, "sfx");
    r.cues[0].bus = Some(Bus::Music);
    assert_eq!(take(&r, "music").samples, a.samples);
    assert_eq!(take(&r, "sfx").peak, 0);
    r.mixer.as_mut().unwrap().music.pan = 100;
    let stereo = take(&r, "mix");
    assert!(stereo.samples.chunks_exact(2).all(|p| p[0] == 0));
    assert_eq!(stereo.peak, a.peak);
}

#[test]
fn key_is_post_mute_and_acts_during_solo_then_releases() {
    let mut r = shot();
    let mut key = r.cues[0].clone();
    key.bus = Some(Bus::Speech);
    key.id = "key".into();
    key.at = 3000;
    if let Sound::Sfx { duration_ms, .. } = &mut r.cues[0].sound {
        *duration_ms = 260;
    }
    r.cues.push(key);
    let dry = take(&r, "sfx").samples;
    let m = r.mixer.as_mut().unwrap();
    m.sidechain = Sidechain {
        threshold: 1,
        attack_ms: 0,
        hold_ms: 20,
        release_ms: 0,
        ..Default::default()
    };
    m.sfx.duck = 100;
    m.speech.duck = 100;
    let wet = take(&r, "sfx").samples;
    assert_eq!(wet[..6000], dry[..6000]);
    assert_eq!(energy(&wet[6200..9300]), 0);
    assert!(energy(&dry[6200..9300]) > 0);
    assert_eq!(wet[10000..], dry[10000..]);
    let info = meters(&r);
    assert_eq!(info["speech"]["duck_pct"], 0);
    assert_eq!(info["sfx"]["duck_pct"], 100);
    r.mixer.as_mut().unwrap().speech.mute = true;
    assert_eq!(take(&r, "sfx").samples, dry);
    assert_eq!(meters(&r)["keyed_frames"], 0);
}

#[test]
fn linked_compressor_limiter_and_reconstructed_stems() {
    let mut r = shot();
    let dry = take(&r, "mix");
    r.mixer.as_mut().unwrap().sfx.compressor = Compressor {
        threshold: 300,
        ratio: 8,
        attack_ms: 0,
        release_ms: 0,
    };
    let compressed = take(&r, "mix");
    assert!(compressed.peak < dry.peak / 2);
    assert!(meters(&r)["sfx"]["compression_pct"].as_u64().unwrap() > 0);
    let mut r = example("indoor").unwrap();
    r.mixer.as_mut().unwrap().ceiling = 1100;
    let a = take(&r, "mix");
    assert!(a.peak <= 1100 && a.peak > 1000);
    assert_eq!(a.clipped, 0);
    assert!(meters(&r)["limiter_reduction_pct"].as_u64().unwrap() > 0);
    let stems = BUSES.map(|s| take(&r, s));
    for (i, sample) in a.samples.iter().enumerate() {
        assert_eq!(
            i32::from(*sample),
            stems.iter().map(|s| i32::from(s.samples[i])).sum::<i32>()
        );
    }
}

#[test]
fn filters_change_spectral_energy_and_room_has_a_bounded_tail() {
    let mut r = shot();
    let a = take(&r, "mix");
    let hi = |a: &Audio| {
        spectrum(a, None).unwrap()["centroid_millihz"]
            .as_u64()
            .unwrap()
    };
    r.mixer.as_mut().unwrap().sfx.lowpass_hz = 300;
    let low = take(&r, "mix");
    assert!(energy(&low.samples) < energy(&a.samples));
    assert!(hi(&low) < hi(&a));
    r.mixer.as_mut().unwrap().sfx = Channel {
        highpass_hz: 3000,
        ..Default::default()
    };
    assert!(hi(&take(&r, "mix")) > hi(&a));
    r.mixer.as_mut().unwrap().sfx = Channel {
        eq_db: [-12, -12, -12],
        ..Default::default()
    };
    assert!(take(&r, "mix").peak < a.peak / 3);
    let m = r.mixer.as_mut().unwrap();
    m.sfx = Channel {
        send: 80,
        ..Default::default()
    };
    m.tail_ms = 600;
    let room = take(&r, "mix");
    assert_eq!(room.samples.len(), 620 * 96);
    assert_eq!(room.samples[..a.samples.len()], a.samples);
    assert!(energy(&room.samples[1920..9600]) > energy(&room.samples[48000..]));
    r.frames = Some(960);
    assert_eq!(plan(&r).unwrap_err().path, "mixer.tail_ms");
}

#[test]
fn distance_occlusion_mirror_and_interaural_delay() {
    let mut r = shot();
    let a = take(&r, "mix");
    r.cues[0].spatial = Some(Spatial {
        x_cm: 100,
        ..Default::default()
    });
    let right = take(&r, "mix");
    assert_eq!(a.peak, right.peak);
    r.cues[0].spatial.as_mut().unwrap().x_cm = -100;
    let left = take(&r, "mix");
    for (l, r) in left
        .samples
        .chunks_exact(2)
        .zip(right.samples.chunks_exact(2))
    {
        assert_eq!([l[0], l[1]], [r[1], r[0]]);
    }
    assert_eq!(
        energy(
            &right.samples[..60]
                .iter()
                .step_by(2)
                .copied()
                .collect::<Vec<_>>()
        ),
        0
    );
    assert!(energy(&right.samples[..60]) > 0);
    r.cues[0].spatial = Some(Spatial {
        z_cm: 400,
        ..Default::default()
    });
    assert_eq!(take(&r, "mix").peak, a.peak / 4);
    r.cues[0].spatial.as_mut().unwrap().occlusion = 90;
    assert!(take(&r, "mix").peak < a.peak / 5);
    r.cues[0].spatial = Some(Spatial {
        x_cm: -100,
        to: Some([100, 0]),
        ..Default::default()
    });
    let moving = take(&r, "mix");
    let balance = |p: &[i16]| {
        p.chunks_exact(2)
            .map(|p| i64::from(p[0]).abs() - i64::from(p[1]).abs())
            .sum::<i64>()
    };
    assert!(balance(&moving.samples[..800]) > 0 && balance(&moving.samples[1100..]) < 0);
}

#[test]
fn malformed_mix_controls_fail_before_synthesis() {
    for (path, value) in [
        ("/mixer/music/eq_db/2", 13),
        ("/mixer/speech/compressor/ratio", 0),
        ("/mixer/sidechain/hold_ms", 2001),
        ("/mixer/music/lowpass_hz", 10),
        ("/mixer/sfx/duck", 101),
        ("/mixer/ceiling", 999),
        ("/mixer/room/feedback", 91),
        ("/mixer/tail_ms", 3001),
        ("/cues/0/spatial/to/0", -10001),
    ] {
        let mut v = json!(example("indoor").unwrap());
        *v.pointer_mut(path).unwrap() = json!(value);
        let reply = handle(&compact(&json!({"op":"check","recipe":v})));
        assert_eq!(reply.json["error"]["code"], "range", "{path}");
    }
    let mut r = shot();
    r.mixer.as_mut().unwrap().sfx = Channel {
        highpass_hz: 1000,
        lowpass_hz: 999,
        ..Default::default()
    };
    assert_eq!(plan(&r).unwrap_err().path, "mixer.sfx.lowpass_hz");
}

#[test]
fn thousand_short_mixes_replay_without_state_leaks() {
    let mut r = shot();
    for i in 0..1000u32 {
        r.seed = i;
        let m = r.mixer.as_mut().unwrap();
        m.ceiling = 1000 + i;
        m.sfx.eq_db = [(i % 25) as i32 - 12, 2, -5];
        m.sfx.gain = i % 201;
        m.sfx.send = i % 101;
        m.sfx.compressor.ratio = 1 + i % 20;
        m.sfx.highpass_hz = 20 + i;
        r.cues[0].spatial = Some(Spatial {
            x_cm: i as i32 - 500,
            z_cm: 50,
            to: Some([100, -100]),
            occlusion: i % 101,
            ..Default::default()
        });
        let p = plan(&r).unwrap();
        let a = render(&p, "mix").unwrap();
        assert!(a.peak <= 1000 + i);
        assert_eq!(a.samples, render(&p, "sfx").unwrap().samples);
    }
}

#[test]
fn mastering_bypass_neutral_mono_and_range_checks() {
    let mut r = shot();
    r.cues[0].pan = 60;
    let original = take(&r, "mix").samples;
    r.mixer.as_mut().unwrap().master = Some(Master::default());
    assert_eq!(original, take(&r, "mix").samples);
    let mut cfg = Master {
        width: 0,
        gain_db: 12,
        trim_db: -8,
        bypass: true,
        ..Master::default()
    };
    r.mixer.as_mut().unwrap().master = Some(cfg);
    assert_eq!(original, take(&r, "mix").samples);
    cfg.bypass = false;
    r.mixer.as_mut().unwrap().master = Some(cfg);
    assert!(take(&r, "mix")
        .samples
        .chunks_exact(2)
        .all(|p| p[0] == p[1]));
    let report = meters(&r);
    assert_eq!(report["master"]["correlation_milli"], 1000);
    assert_eq!(report["master"]["side_rms"], 0);
    assert!(report["master"]["estimated_loudness_centi_db"].is_null());
    r.mixer.as_mut().unwrap().sfx.mute = true;
    assert!(meters(&r)["master"]["correlation_milli"].is_null());
    for (key, value) in [
        ("frequency_hz", 39),
        ("frequency_hz", 18001),
        ("q_tenths", 2),
        ("q_tenths", 81),
        ("width", 201),
        ("trim_db", -13),
        ("gain_db", 13),
        ("release_ms", 3001),
        ("compressor/ratio", 0),
    ] {
        let mut v = json!(r);
        let path = format!("/mixer/master/{key}");
        *v.pointer_mut(&path).unwrap() = json!(value);
        assert!(plan(&decode(&compact(&v)).unwrap()).is_err(), "{path}");
    }
}

#[test]
fn seeded_masters_preserve_the_ceiling_and_stem_sum() {
    let mut r = shot();
    for (bus, pan) in [(Bus::Music, -100), (Bus::Speech, 100)] {
        let mut cue = r.cues[0].clone();
        cue.bus = Some(bus);
        cue.id = format!("layer{}", r.cues.len());
        cue.pan = pan;
        r.cues.push(cue);
    }
    let mut seed = 8u32;
    let mut draw = |n| {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        seed % n
    };
    for _ in 0..1000 {
        let m = r.mixer.as_mut().unwrap();
        m.ceiling = 1000 + draw(31768);
        let ceiling = m.ceiling;
        m.master = Some(Master {
            frequency_hz: 40 + draw(17961),
            q_tenths: 3 + draw(78),
            gain_db: draw(25) as i32 - 12,
            width: draw(201),
            trim_db: draw(25) as i32 - 12,
            release_ms: draw(3001),
            compressor: Compressor {
                ratio: 1 + draw(20),
                threshold: 1 + draw(32767),
                attack_ms: draw(10),
                release_ms: draw(100),
            },
            bypass: false,
        });
        let result = take(&r, "mix");
        let copy: Recipe = decode(&compact(&r)).unwrap();
        let stems = BUSES.map(|s| take(&copy, s));
        assert!(result.peak <= ceiling && result.clipped == 0);
        for (i, &x) in result.samples.iter().enumerate() {
            assert_eq!(
                i32::from(x),
                stems.iter().map(|s| i32::from(s.samples[i])).sum::<i32>()
            );
        }
    }
}
