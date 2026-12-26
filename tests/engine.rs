use demolab_core::*;
use std::collections::HashSet;

#[test]
fn four_golden_mixes_and_stem_sums() {
    for (name, n, sha) in [
        (
            "relay",
            384000,
            "2a806648c73485fc781d220a47870f0f2d919f55fe87821a8db2fda569cfee1a",
        ),
        (
            "pursuit",
            288000,
            "f9b8736e87c8f14c0d103e22c87ae304a453f3427d92882c5394654af82b337a",
        ),
        (
            "orbital",
            256000,
            "0ae69913f28f98cf8b51751459f741f1d1e6f4961fa473d5c0c18c63ab38fe26",
        ),
        (
            "launch",
            320000,
            "de561b92a2bb6619bf0cf43c4c8837694cbdbb5663fd522449e7e0f6329a288c",
        ),
    ] {
        let mut r = example(name).unwrap();
        let p = plan(&r).unwrap();
        assert_eq!(p.frames(), n);
        let a = render(&p, "mix").unwrap();
        assert_eq!(digest(&a.wav()), sha);
        assert_eq!(a.clipped, 0);
        let mut sum = vec![0i32; n as usize * 2];
        for bus in BUSES {
            let b = render(&p, bus).unwrap();
            assert!(b.peak > 0);
            for (x, y) in sum.iter_mut().zip(b.samples) {
                *x += i32::from(y)
            }
        }
        assert!(sum.iter().zip(&a.samples).all(|(&x, &y)| x == i32::from(y)));
        r.cues.reverse();
        assert_eq!(compact(&plan(&r).unwrap()), compact(&p));
    }
}

#[test]
fn thousand_short_seeded_replays() {
    let mut r = example("relay").unwrap();
    r.cues.truncate(1);
    r.cues[0].sound = Sound::Sfx {
        patch: Patch::Explosion,
        tone: 200,
        duration_ms: 20,
    };
    let mut seen = HashSet::new();
    for seed in 0..1000 {
        r.seed = seed;
        let a = render(&plan(&r).unwrap(), "sfx").unwrap();
        let b: Recipe = decode(&compact(&r)).unwrap();
        assert_eq!(
            a.samples,
            render(&plan(&b).unwrap(), "sfx").unwrap().samples
        );
        assert!(seen.insert(digest(&a.wav())));
    }
}

#[test]
fn exact_event_frames_and_seed_isolation() {
    let mut r = example("pursuit").unwrap();
    let p = plan(&r).unwrap();
    let a = render(&p, "music").unwrap();
    r.cues[1].seed += 1;
    r.cues[2].at += 1;
    let q = plan(&r).unwrap();
    assert_eq!(a.samples, render(&q, "music").unwrap().samples);
    let before = render(&p, "sfx").unwrap();
    let after = render(&q, "sfx").unwrap();
    assert_eq!(
        before.samples[..before.samples.len() - 2],
        after.samples[2..]
    );
    r.cues.truncate(1);
    if let Sound::Music {
        bpm, parts, lead, ..
    } = &mut r.cues[0].sound
    {
        *bpm = 137;
        *parts = 2;
        *lead = Some(vec![Some(96); 16]);
    }
    let p = plan(&r).unwrap();
    assert_eq!(p.frames(), 64 * 720000 / 137);
    assert_eq!(p.event_count(), 64);
    let v = serde_json::to_value(&p).unwrap();
    for (i, e) in v["tracks"][0]["events"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
    {
        assert_eq!(e["at"], i * 720000 / 137);
    }
}
#[test]
fn limits_and_errors_are_data() {
    let mut r = example("relay").unwrap();
    r.frames = Some(100);
    assert_eq!(plan(&r).unwrap_err().code, "overrun");
    r.frames = None;
    r.cues.push(r.cues[0].clone());
    assert_eq!(plan(&r).unwrap_err().path, "cues[4].id");
    r.cues.pop();
    r.cues[0].at = u32::MAX;
    assert_eq!(plan(&r).unwrap_err().code, "range");
    r.cues[0].at = 0;
    r.cues[1].sound = Sound::Speech {
        text: "?".into(),
        pitch: 100,
        speed: 100,
    };
    assert_eq!(plan(&r).unwrap_err().path, "cues[1].sound.text");
    assert!(decode::<Recipe>(&[0; MAX_INPUT + 1]).is_err());
    assert!(
        decode::<Recipe>(br#"{"format":"demolab.v1","name":"X","name":"Y","cues":[]}"#).is_err()
    );
    let reply = handle(br#"{"id":"bad","op":"check","recipe":{"unknown":1}}"#);
    assert_eq!(reply.json["id"], "bad");
    assert_eq!(reply.json["ok"], false);
    assert!(reply.wav.is_empty());
}
#[test]
fn clipped_and_muted_output_are_reported() {
    let mut r = example("relay").unwrap();
    r.cues.truncate(1);
    r.cues[0].sound = Sound::Sfx {
        patch: Patch::Hit,
        duration_ms: 100,
        tone: 100,
    };
    let mut q = Request::new("render");
    let first = r.cues[0].clone();
    for i in 1..10 {
        let mut c = first.clone();
        c.id = format!("hit{i}");
        r.cues.push(c)
    }
    q.recipe = Some(r);
    assert!(
        execute(&q).unwrap().json["result"]["clipped"]
            .as_u64()
            .unwrap()
            > 0
    );
    q.select = Some("music".into());
    assert_eq!(execute(&q).unwrap().json["result"]["silent"], true);
}
