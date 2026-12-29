use demolab_core::*;
use serde_json::{json, Value};
use std::collections::HashSet;

fn recipe(mut sound: Value) -> Recipe {
    sound["kind"] = json!("noise");
    decode(&compact(
        &json!({"format":FORMAT,"name":"Patch","seed":1983,"cues":[{"id":"cue","sound":sound}]}),
    ))
    .unwrap()
}

fn spec(r: &mut Recipe) -> &mut Noise {
    let Sound::Noise(s) = &mut r.cues[0].sound else {
        panic!()
    };
    s
}
fn audio(r: &Recipe) -> Audio {
    render(&plan(r).unwrap(), "sfx").unwrap()
}

#[test]
fn freeze_preserves_all_presets_and_their_stems() {
    let mut seen = HashSet::new();
    for patch in patches()["patches"].as_array().unwrap() {
        let r = recipe(json!({"patch":patch["id"]}));
        let p = plan(&r).unwrap();
        let f = freeze(&r).unwrap();
        assert_eq!(compact(&f), compact(&freeze(&f).unwrap()));
        assert_eq!(compact(&p), compact(&plan(&f).unwrap()));
        let a = audio(&f);
        assert!(a.peak > 1000);
        assert_eq!(a.clipped, 0, "{patch}");
        assert!(seen.insert(digest(&a.wav())));
        assert_eq!(a.samples, render(&p, "mix").unwrap().samples);
        assert_eq!(render(&p, "speech").unwrap().peak, 0);
        if patch["looped"] == true {
            for e in json!(p)["tracks"][0]["events"].as_array().unwrap() {
                assert!(e["cycles"].as_u64().unwrap() > 0);
                assert_eq!(e["frames"], p.frames());
                assert_eq!(e["attack_frames"], 0);
                assert_eq!(e["release_frames"], 0);
            }
        } else {
            assert_eq!(a.samples[..2], [0, 0]);
            assert_eq!(a.samples[a.samples.len() - 2..], [0, 0]);
        }
    }
}

#[test]
fn layer_order_mute_and_cue_time_do_not_reseed_the_sound() {
    let mut r = freeze(&recipe(
        json!({"patch":"footstep","surface":"gravel","variation":18}),
    ))
    .unwrap();
    let original = audio(&r);
    spec(&mut r).layers.reverse();
    assert_eq!(original.samples, audio(&r).samples);
    spec(&mut r).layers[1].level = 0;
    let muted = audio(&r);
    assert_ne!(original.samples, muted.samples);
    spec(&mut r).layers.remove(1);
    assert_eq!(muted.samples, audio(&r).samples);
    r.cues[0].at = 800;
    assert_eq!(muted.samples, audio(&r).samples[1600..]);
}

#[test]
fn throttle_changes_resolved_firing_rate_and_keeps_duration() {
    let mut r = example("engine").unwrap();
    let mut last = 0;
    for throttle in 0..=100 {
        spec(&mut r).throttle = Some(throttle);
        let p = plan(&r).unwrap();
        assert_eq!(p.frames(), 96000);
        let v = json!(p);
        let cycles = v["tracks"][0]["events"][0]["cycles"].as_u64().unwrap();
        assert!(cycles > last);
        last = cycles;
    }
}

#[test]
fn family_jobs_are_stable_and_individually_replayable() {
    let mut r = recipe(json!({"patch":"footstep","surface":"wood","variation":9}));
    let jobs = variants(&r, 4).unwrap();
    assert_eq!(jobs[0]["id"], "footstep-wood-v0009");
    for (i, q) in jobs.iter().enumerate() {
        spec(&mut r).variation = 9 + i as u32;
        assert_eq!(variants(&r, 1).unwrap()[0], *q);
        assert_eq!(handle(&compact(q)).wav, audio(&r).wav());
    }
    spec(&mut r).variation = u32::MAX;
    assert!(variants(&r, 2).is_err());
    for count in [0, 33] {
        assert!(variants(&r, count).is_err());
    }
    assert!(variants(&example("steps").unwrap(), 2).is_err());
}

#[test]
fn thousand_footsteps_round_trip() {
    let mut r = recipe(json!({"patch":"footstep","duration_ms":20}));
    let mut seen = HashSet::new();
    for i in 0..1000 {
        spec(&mut r).variation = i;
        let a = audio(&r);
        let b = audio(&decode(&compact(&r)).unwrap());
        assert_eq!(a.samples, b.samples);
        assert!(seen.insert(digest(&a.wav())));
    }
}

#[test]
fn reject_invalid_patch_parameters_and_envelopes() {
    for (s, key) in [
        (json!({"patch":"engine","duration_ms":249}), "duration_ms"),
        (json!({"patch":"impact","duration_ms":12001}), "duration_ms"),
        (json!({"patch":"rain","surface":"wood"}), "surface"),
        (json!({"patch":"footstep","throttle":0}), "throttle"),
        (json!({"patch":"engine","throttle":101}), "throttle"),
    ] {
        assert_eq!(
            plan(&recipe(s)).unwrap_err().path,
            format!("cues[0].sound.{key}")
        );
    }
    let r = freeze(&recipe(json!({"patch":"impact"}))).unwrap();
    for (key, value) in [
        ("hz", 0),
        ("end_hz", 10001),
        ("level", 101),
        ("pan", 101),
        ("start_pct", 100),
        ("span_pct", 0),
        ("pulse_hz", 201),
        ("release_pct", u32::MAX),
    ] {
        let mut v = json!(r);
        v["cues"][0]["sound"]["layers"][0][key] = json!(value);
        let bad: Recipe = decode(&compact(&v)).unwrap();
        assert_eq!(
            plan(&bad).unwrap_err().path,
            format!("cues[0].sound.layers[0].{key}")
        );
    }
    let mut dup = r.clone();
    let first = spec(&mut dup).layers[0].id.clone();
    spec(&mut dup).layers[1].id = first;
    assert!(plan(&dup).is_err());
    let mut engine = freeze(&example("engine").unwrap()).unwrap();
    spec(&mut engine).layers[0].attack_pct = 1;
    assert!(plan(&engine).is_err());
}

#[test]
fn noise_scene_reference_wavs() {
    for (name, frames, sha) in [
        (
            "foundry",
            248640,
            "bdf9245c787d7091d6cf3209c6d56b637a44ef4497ca418e5e48469ee3693f23",
        ),
        (
            "steps",
            176400,
            "9f4f9973bd1b4cee75c93d5b81c515ef919e7ce702140b8da2b4e398b27818b3",
        ),
        (
            "engine",
            96000,
            "30a8a9371f39cbbee8ece98236f9bbaab2683c83352488f8358d8f44d7fc6887",
        ),
    ] {
        let r = example(name).unwrap();
        let a = audio(&r);
        assert_eq!(a.samples.len(), frames * 2);
        assert_eq!(a.clipped, 0);
        assert_eq!(digest(&a.wav()), sha);
    }
}

#[test]
fn particle_contract_rejects_unusable_settings() {
    for (key, value) in [
        ("density", 0),
        ("density", 97),
        ("decay_ms", 1),
        ("decay_ms", 251),
        ("hardness", 101),
        ("scatter", 101),
    ] {
        let r = recipe(
            json!({"patch":"hail","layers":[{"id":"a","source":"particles","hz":500,"level":100,"particles":{(key):value}}]}),
        );
        assert_eq!(
            plan(&r).unwrap_err().path,
            format!("cues[0].sound.layers[0].particles.{key}")
        );
    }
    let mut r = recipe(
        json!({"patch":"turbine","layers":[{"id":"a","source":"particles","hz":500,"level":80}]}),
    );
    let expanded = freeze(&r).unwrap();
    assert_eq!(audio(&r).samples, audio(&expanded).samples);
    assert_eq!(
        json!(expanded)["cues"][0]["sound"]["layers"][0]["particles"]["density"],
        24
    );
    spec(&mut r).drive = Some(Drive {
        mode: DriveMode::Direct,
        ramp_ms: 0,
        points: vec![],
    });
    assert!(plan(&r).is_err());
    assert!(plan(&recipe(json!({"patch":"wind","layers":[{"id":"a","source":"noise","hz":500,"level":75,"particles":{}}]}))).is_err());
}

#[test]
fn dockyard_freeze_and_turbine_live_replay() {
    let r = example("dockyard").unwrap();
    let take = audio(&r);
    assert_eq!(take.clipped, 0);
    assert_eq!(take.samples.len(), 576000);
    let frozen: Recipe = decode(&compact(&freeze(&r).unwrap())).unwrap();
    assert_eq!(audio(&frozen).samples, take.samples);
    let mut solo = r.clone();
    solo.cues.retain(|c| c.id == "launch");
    let printed = audio(&solo);
    let trace = std::mem::take(&mut spec(&mut solo).drive.as_mut().unwrap().points);
    let p = plan(&solo).unwrap();
    let mut voice = p.engine_voice("launch").unwrap();
    let mut points = trace.iter().peekable();
    for (t, pair) in printed.samples.chunks_exact(2).enumerate() {
        if let Some(point) = points.next_if(|v| v.frame == t as u32) {
            assert!(voice.control(point.throttle, point.load));
        }
        assert_eq!(voice.next_frame(), [i32::from(pair[0]), i32::from(pair[1])]);
    }
    assert!(points.next().is_none());
}
