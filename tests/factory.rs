use demolab_core::*;
use serde_json::{json, Value};
use std::collections::HashSet;

fn voice(fields: Value) -> Recipe {
    let mut sound = fields;
    sound["kind"] = json!("voice");
    decode(&compact(
        &json!({"format":FORMAT,"name":"Test","cues":[{"id":"voice","at":43,"sound":sound}]}),
    ))
    .unwrap()
}

#[test]
fn freeze_is_idempotent_and_preserves_plan_and_audio() {
    for (name, sha) in [
        (
            "rollcall",
            "a0b180e5d7d26073abc134a2b7d5bb858f0e12750157b43ebfbcd204372a22b6",
        ),
        (
            "cries",
            "59589559ca0c85f3bdbb21846f8e6259334c4490c231b522f392e194a0b8f31d",
        ),
    ] {
        let r = example(name).unwrap();
        let f = freeze(&r).unwrap();
        let p = plan(&r).unwrap();
        assert_eq!(compact(&p), compact(&plan(&f).unwrap()));
        assert_eq!(compact(&f), compact(&freeze(&f).unwrap()));
        let audio = render(&p, "mix").unwrap();
        assert_eq!(digest(&audio.wav()), sha);
        assert_eq!(audio.clipped, 0);
        assert!(audio.peak > 4000);
        assert_eq!(
            audio.samples,
            render(&plan(&f).unwrap(), "speech").unwrap().samples
        );
        assert_eq!(render(&p, "sfx").unwrap().peak, 0);
    }
}

#[test]
fn override_stress_and_bend_are_local_and_timed() {
    let r = voice(json!({"text":"QSOL","pronunciations":{"qsol":"wAr"},"speed":125}));
    let mut f = freeze(&r).unwrap();
    let p = plan(&f).unwrap();
    let v = json!(p);
    let e = &v["tracks"][0]["events"];
    assert_eq!(e[1]["symbol"], "A");
    assert_eq!(e[1]["stress"], 1);
    assert_eq!(e[1]["frames"], e[1]["ms"].as_u64().unwrap() * 4800 / 125);
    let a = render(&p, "speech").unwrap();
    let Sound::Voice(sound) = &mut f.cues[0].sound else {
        panic!()
    };
    sound.phones[1].bend = 68;
    let b = render(&plan(&f).unwrap(), "speech").unwrap();
    let start = e[1]["at"].as_u64().unwrap() as usize * 2;
    let end = e[2]["at"].as_u64().unwrap() as usize * 2;
    assert_eq!(a.samples[..start], b.samples[..start]);
    assert_ne!(a.samples[start..end], b.samples[start..end]);
    assert_eq!(a.samples[end..], b.samples[end..]);
}

#[test]
fn invalid_controls_are_rejected_before_render() {
    for (fields, field) in [
        (json!({"text":"?"}), "text"),
        (json!({"delivery":"fall","text":"Go"}), "delivery"),
        (json!({"text":"Go","radio":101}), "radio"),
        (json!({"text":"Go","pitch":64}), "pitch"),
        (json!({"text":"Go","speed":0}), "speed"),
        (
            json!({"text":"Go","pronunciations":{"go":"X"}}),
            "pronunciations.go",
        ),
        (
            json!({"phones":[{"symbol":"X","ms":60}]}),
            "phones[0].symbol",
        ),
        (json!({"phones":[{"symbol":"a","ms":0}]}), "phones[0].ms"),
        (
            json!({"phones":[{"symbol":"a","ms":11,"stress":3}]}),
            "phones[0].stress",
        ),
        (
            json!({"phones":[{"symbol":"a","ms":11,"bend":121}]}),
            "phones[0].bend",
        ),
        (json!({"phones":[{"symbol":"_","ms":11}]}), "phones"),
    ] {
        assert_eq!(
            plan(&voice(fields)).unwrap_err().path,
            format!("cues[0].sound.{field}")
        );
    }
    let r = voice(json!({"phones":vec![json!({"symbol":"i","ms":2000});256],"speed":60}));
    assert_eq!(plan(&r).unwrap_err().code, "overrun");
}

#[test]
fn character_accent_radio_and_stress_change_pcm() {
    let mut hashes = HashSet::new();
    for mut patch in [
        json!({}),
        json!({"character":"scout"}),
        json!({"character":"warden"}),
        json!({"character":"droid"}),
        json!({"accent":"broad"}),
        json!({"accent":"rhotic"}),
        json!({"radio":100}),
        json!({"pronunciations":{"fire":"fir"}}),
    ] {
        patch["text"] = json!("Fire!");
        let p = plan(&voice(patch)).unwrap();
        assert!(hashes.insert(digest(&render(&p, "mix").unwrap().wav())));
    }
    for stress in 0..=2 {
        let p = plan(&voice(
            json!({"phones":[{"symbol":"A","ms":180,"stress":stress}]}),
        ))
        .unwrap();
        assert!(hashes.insert(digest(&render(&p, "mix").unwrap().wav())));
    }
}

#[test]
fn all_symbols_and_extremes_are_bounded() {
    let phones: Vec<_> = voices()["symbols"]
        .as_str()
        .unwrap()
        .chars()
        .map(|symbol| json!({"symbol":symbol,"ms":250,"stress":2,"bend":120}))
        .collect();
    for pitch in [65, 260] {
        for character in ["pilot", "scout", "warden", "droid"] {
            let p = plan(&voice(
                json!({"phones":phones,"character":character,"speed":60,"pitch":pitch,"radio":88}),
            ))
            .unwrap();
            assert_eq!(render(&p, "speech").unwrap().clipped, 0);
        }
    }
}

#[test]
fn thousand_seeded_voice_replays() {
    let mut r = voice(json!({"phones":[{"symbol":"a","ms":20}],"radio":65}));
    let mut hashes = HashSet::new();
    for seed in 0..1000 {
        r.seed = seed;
        let a = render(&plan(&r).unwrap(), "mix").unwrap();
        let b: Recipe = decode(&compact(&r)).unwrap();
        assert_eq!(
            a.samples,
            render(&plan(&b).unwrap(), "speech").unwrap().samples
        );
        assert!(hashes.insert(digest(&a.wav())));
    }
}
