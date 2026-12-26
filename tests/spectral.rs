use demolab_core::*;
use serde_json::{json, Value};
use std::collections::HashSet;

fn spectral(r: &mut Recipe) -> &mut Spectral {
    let Sound::Spectral(s) = &mut r.cues[0].sound else {
        panic!()
    };
    s
}
fn tiny() -> Recipe {
    let mut r = example("orbit").unwrap();
    spectral(&mut r).source.values = vec![-1_000_000, 0, 0, 1_000_000];
    r
}
fn track(r: &Recipe) -> Value {
    json!(plan(r).unwrap())["tracks"][0].take()
}

#[test]
fn mappings_are_integer_bounded_and_define_ties_and_flat_signals() {
    let mut r = tiny();
    for (m, expected) in [
        (Mapping::Linear, [0, 5, 5, 10]),
        (Mapping::Quadratic, [0, 3, 3, 10]),
        (Mapping::Rank, [0, 5, 5, 10]),
        (Mapping::Delta, [5, 8, 5, 8]),
    ] {
        spectral(&mut r).mapping = m;
        assert_eq!(track(&r)["spectral"]["degrees"], json!(expected));
        let mut flat = r.clone();
        spectral(&mut flat).source.values = vec![23];
        assert_eq!(track(&flat)["spectral"]["degrees"], json!([5]));
    }
    spectral(&mut r).mapping = Mapping::Rank;
    spectral(&mut r).source.values = vec![0, 1, 2, 999];
    assert_eq!(track(&r)["spectral"]["degrees"], json!([0, 3, 7, 10]));
}

#[test]
fn freeze_binds_inputs_and_notes_without_changing_plan_or_audio() {
    let r = example("orbit").unwrap();
    let a = plan(&r).unwrap();
    let f = freeze(&r).unwrap();
    let b = plan(&f).unwrap();
    assert_eq!(compact(&a), compact(&b));
    assert_eq!(compact(&f), compact(&freeze(&f).unwrap()));
    assert_eq!(
        render(&a, "mix").unwrap().samples,
        render(&b, "music").unwrap().samples
    );
    let mut stale = f.clone();
    spectral(&mut stale).source.values[0] += 1;
    assert_eq!(plan(&stale).unwrap_err().path, "cues[0].sound.frozen");
    stale = f.clone();
    stale.seed += 1;
    assert!(plan(&stale).is_err());
    stale = f;
    spectral(&mut stale).frozen.as_mut().unwrap().notes[0].velocity = 0;
    assert!(plan(&stale).is_err());
}

#[test]
fn lineage_distinguishes_data_revision_and_mapping() {
    let mut r = example("orbit").unwrap();
    let a = track(&r);
    let b = track(&example("flux").unwrap());
    let sa = &a["spectral"];
    let sb = &b["spectral"];
    assert_eq!(sa["data_sha256"], sb["data_sha256"]);
    assert_eq!(sa["source_sha256"], sb["source_sha256"]);
    assert_eq!(sa["seeds"], sb["seeds"]);
    assert_ne!(sa["mapping_sha256"], sb["mapping_sha256"]);
    assert_ne!(sa["notes_sha256"], sb["notes_sha256"]);
    spectral(&mut r).source.revision = "synthetic-2".into();
    spectral(&mut r).source.parent_sha256 = Some(sa["source_sha256"].as_str().unwrap().into());
    let c = track(&r);
    assert_eq!(a["events"], c["events"]);
    assert_eq!(sa["data_sha256"], c["spectral"]["data_sha256"]);
    assert_ne!(sa["source_sha256"], c["spectral"]["source_sha256"]);
}

#[test]
fn changing_one_lane_never_consumes_another_stream() {
    let r = example("orbit").unwrap();
    let t = track(&r);
    for role in ["lead", "bass", "harmony", "drums"] {
        for key in ["density", "seed"] {
            let mut v = json!(r);
            v["cues"][0]["sound"]["streams"][role][key] = json!(0);
            let edited: Recipe = decode(&compact(&v)).unwrap();
            let b = track(&edited);
            let others = |track: &Value| {
                track["events"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|e| {
                        let id = e["instrument"].as_str().unwrap();
                        if role == "drums" {
                            !matches!(id, "kick" | "snare" | "hat")
                        } else {
                            id != role
                        }
                    })
                    .cloned()
                    .collect::<Vec<_>>()
            };
            assert_eq!(others(&t), others(&b));
            assert_ne!(t["events"], b["events"]);
        }
    }
}

#[test]
fn spectrum_matches_antiphase_stereo_tone_and_silence() {
    let samples = (0..4096)
        .flat_map(|i| {
            let x =
                (12000.0 * (std::f64::consts::TAU * 80.0 * i as f64 / 4096.0).sin()).round() as i16;
            [x, -x]
        })
        .collect();
    let mut a = Audio {
        samples,
        peak: 12000,
        clipped: 0,
    };
    let v = spectrum(&a, Some(2048)).unwrap();
    assert_eq!(v["peaks"][0]["bin"], 80);
    assert_eq!(v["peaks"][0]["millihz"], 937500);
    assert!(v["centroid_millihz"].as_u64().unwrap().abs_diff(937500) < 20);
    assert_eq!(v["power_q20"].as_array().unwrap().len(), 2049);
    assert!(spectrum(&a, Some(4096)).is_err());
    a.samples.fill(0);
    let silent = spectrum(&a, None).unwrap();
    assert!(silent["centroid_millihz"].is_null());
    assert_eq!(silent["peaks"], json!([]));
    assert_eq!(silent["windows"], 3);
}

#[test]
fn invalid_data_and_streams_have_precise_paths() {
    for (path, value) in [
        ("/source/values", json!([])),
        ("/source/values", json!(vec![1; 65])),
        ("/source/values/0", json!(1000001)),
        ("/source/id", json!("bad id")),
        ("/root", json!(61)),
        ("/bpm", json!(0)),
        ("/streams/drums/density", json!(101)),
    ] {
        let mut v = json!(tiny());
        *v["cues"][0]["sound"].pointer_mut(path).unwrap() = value;
        let r: Recipe = decode(&compact(&v)).unwrap();
        let e = plan(&r).unwrap_err();
        assert_eq!(
            e.path,
            format!(
                "cues[0].sound{}",
                path.replace("/0", "[0]").replace('/', ".")
            )
        );
    }
    let mut r = tiny();
    spectral(&mut r).source.parent_sha256 = Some("X".repeat(64));
    assert_eq!(
        plan(&r).unwrap_err().path,
        "cues[0].sound.source.parent_sha256"
    );
}

#[test]
fn a_thousand_seeded_plans_replay() {
    let mut r = tiny();
    let mut hashes = HashSet::new();
    for seed in 0..1000 {
        r.seed = seed;
        let p = compact(&plan(&r).unwrap());
        assert_eq!(p, compact(&plan(&freeze(&r).unwrap()).unwrap()));
        assert!(hashes.insert(digest(&p)));
    }
}
