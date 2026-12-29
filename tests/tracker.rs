use demolab_core::*;
use serde_json::json;
use std::collections::HashSet;

fn score(r: &mut Recipe) -> &mut Tracker {
    let Sound::Tracker(t) = &mut r.cues[0].sound else {
        panic!()
    };
    t
}
fn tiny() -> Recipe {
    let mut r = example("title").unwrap();
    let t = score(&mut r);
    t.instruments.truncate(1);
    t.patterns.truncate(1);
    t.order.truncate(1);
    t.patterns[0].rows = 4;
    t.patterns[0].notes.truncate(1);
    t.patterns[0].notes[0].length = 4;
    r
}

#[test]
fn repeat_gap_crossfade_and_absolute_clock() {
    let mut r = tiny();
    r.cues[0].at = 317;
    let t = score(&mut r);
    t.bpm = 137;
    t.order[0].repeat = 3;
    let entry = t.order[0].clone();
    t.order.push(Section {
        repeat: 1,
        transition: Transition::Crossfade,
        transition_rows: 1,
        ..entry.clone()
    });
    t.order.push(Section {
        repeat: 1,
        transition: Transition::Gap,
        transition_rows: 2,
        ..entry
    });
    let at = |row: u32| 317 + row * 720000 / 137;
    let p = plan(&r).unwrap();
    let v = json!(p);
    let spans = &v["tracks"][0]["tracker"]["spans"];
    for (i, row) in [0, 4, 8, 11, 17].into_iter().enumerate() {
        assert_eq!(spans[i]["at"], at(row));
        assert_eq!(spans[i]["frames"], at(row + 4) - at(row));
    }
    assert_eq!(spans[2]["fade_out"], at(12) - at(11));
    assert_eq!(spans[3]["fade_in"], spans[2]["fade_out"]);
    let a = render(&p, "music").unwrap();
    assert_eq!(p.frames(), at(21));
    assert!(a.samples[2 * at(15) as usize..2 * at(17) as usize]
        .iter()
        .all(|&v| v == 0));
}

#[test]
fn crossfade_ramps_are_complementary_in_pcm() {
    let mut r = tiny();
    r.cues[0].gain = 100;
    let t = score(&mut r);
    let ins = &mut t.instruments[0];
    ins.wave = [100; 16];
    ins.sustain = 100;
    ins.level = 100;
    ins.pan = 0;
    ins.attack_ms = 0;
    ins.release_ms = 0;
    t.patterns[0].notes[0].velocity = 100;
    t.order.push(Section {
        transition: Transition::Crossfade,
        transition_rows: 2,
        ..t.order[0].clone()
    });
    let a = render(&plan(&r).unwrap(), "mix").unwrap();
    assert_eq!(a.clipped, 0);
    assert!(a.samples[2..a.samples.len() - 2]
        .iter()
        .all(|&x| (25574..=25600).contains(&x)));
}

#[test]
fn repeats_keep_local_noise_and_transpose_skips_drums() {
    let mut r = tiny();
    let t = score(&mut r);
    t.order[0].repeat = 2;
    t.instruments[0].noise = 40;
    let p = plan(&r).unwrap();
    let pcm = render(&p, "music").unwrap().samples;
    let (a, b) = pcm.split_at(pcm.len() / 2);
    assert_eq!(a, b);
    let mut stage = example("stage").unwrap();
    score(&mut stage).order[0].transpose = 5;
    let v = json!(plan(&stage).unwrap());
    let events = v["tracks"][0]["events"].as_array().unwrap();
    let first = |id: &str| {
        events.iter().find(|e| e["instrument"] == id).unwrap()["midi"]
            .as_u64()
            .unwrap()
    };
    assert_eq!(first("kick"), 35);
    assert_eq!(first("lead"), 72);
}

#[test]
fn cell_upsert_clear_and_overlap_diagnostics() {
    let mut r = tiny();
    let mut req = json!({"op":"cell","recipe":r,"cell":{"cue":"score","pattern":"title","row":1,"instrument":"lead","note":{"midi":59}}});
    assert_eq!(handle(&compact(&req)).json["error"]["code"], "tracker");
    req["cell"]["row"] = json!(0);
    req["cell"]["note"] = json!("off");
    let cleared = handle(&compact(&req));
    assert_eq!(cleared.json["ok"], true);
    let empty: Recipe = decode(&compact(&cleared.json["result"])).unwrap();
    assert_eq!(plan(&empty).unwrap().event_count(), 0);
    req["recipe"] = json!(empty);
    req["cell"]["note"] = json!({"midi":71,"length":2,"velocity":78});
    let changed: Recipe = decode(&compact(&handle(&compact(&req)).json["result"])).unwrap();
    assert_eq!(plan(&changed).unwrap().event_count(), 1);
    assert_eq!(score(&mut r).patterns[0].notes[0].midi, 74);
}

#[test]
fn malformed_or_unbounded_scores_are_rejected() {
    let base = json!(tiny());
    for (pointer, value) in [
        ("/instruments/0/wave/1", json!(-128)),
        ("/instruments/0/wave", json!([0, 1])),
        ("/instruments/0/release_ms", json!(2001)),
        ("/instruments/0/pan", json!(101)),
        ("/patterns/0/notes/0/instrument", json!("missing")),
        ("/patterns/0/notes/0/length", json!(5)),
        ("/order/0/pattern", json!("missing")),
        ("/order/0/transition", json!("gap")),
        ("/order/0/repeat", json!(0)),
        ("/order/0/transpose", json!(-25)),
        ("/bpm", json!(0)),
    ] {
        let mut v = base.clone();
        *v["cues"][0]["sound"].pointer_mut(pointer).unwrap() = value;
        assert_eq!(
            handle(&compact(&json!({"op":"check","recipe":v}))).json["ok"],
            false,
            "{pointer}"
        );
    }
    let mut r = tiny();
    let t = score(&mut r);
    t.patterns[0].notes[0].midi = 98;
    t.order[0].transpose = 2;
    assert!(plan(&r).is_err());
    let mut r = tiny();
    let t = score(&mut r);
    t.patterns[0].rows = 64;
    t.order[0].repeat = 16;
    assert_eq!(plan(&r).unwrap_err().code, "overrun");
    let mut r = tiny();
    let t = score(&mut r);
    let fade = Section {
        transition: Transition::Crossfade,
        transition_rows: 3,
        ..t.order[0].clone()
    };
    t.order.extend([fade.clone(), fade]);
    assert!(plan(&r).is_err());
}

#[test]
fn thousand_seeded_tracker_replays() {
    let mut r = tiny();
    let t = score(&mut r);
    t.bpm = 220;
    t.instruments[0].noise = 28;
    t.patterns[0].rows = 1;
    t.patterns[0].notes[0].length = 1;
    let mut hashes = HashSet::new();
    for seed in 0..1000 {
        r.seed = seed;
        let copy = decode(&compact(&r)).unwrap();
        let a = render(&plan(&r).unwrap(), "mix").unwrap();
        let b = render(&plan(&copy).unwrap(), "music").unwrap();
        assert_eq!(a.samples, b.samples);
        assert!(hashes.insert(digest(&a.wav())));
    }
}

#[test]
fn night_relay_reference_wavs_and_stems() {
    for (name, frames, sha) in [
        (
            "suite",
            835200,
            "d3911c93fa3e59671888fe5b10d50046d949b768301e437ba0fc3c49e25c2ae5",
        ),
        (
            "title",
            153600,
            "56d3606820742b43e9c93f580b94283388a9b350491333b868e2604e852213e6",
        ),
        (
            "stage",
            307200,
            "151f136d5b92621475d4801f0b191122ba323cb87a276d9de945069f50159234",
        ),
        (
            "boss",
            384000,
            "91d8a36d449d9760f63a9137172e0ca4c2dbc95553a3ba852027e83004d3e67a",
        ),
    ] {
        let r = example(name).unwrap();
        let p = plan(&r).unwrap();
        assert_eq!(p.frames(), frames);
        let music = render(&p, "music").unwrap();
        assert_eq!(music.clipped, 0);
        assert_eq!(digest(&music.wav()), sha);
        assert_eq!(music.samples, render(&p, "mix").unwrap().samples);
        assert_eq!(render(&p, "sfx").unwrap().peak, 0);
        assert_eq!(&music.samples[..2], &[0, 0]);
        assert_eq!(&music.samples[music.samples.len() - 2..], &[0, 0]);
    }
}

#[test]
fn custom_wavetable_and_expansion_budget() {
    let mut r = tiny();
    let a = render(&plan(&r).unwrap(), "mix").unwrap();
    score(&mut r).instruments[0].wave[7] = -127;
    let b = render(&plan(&r).unwrap(), "mix").unwrap();
    assert_ne!(a.samples, b.samples);
    // 8 lanes x 16 rows x 16 repeats = 2048, then one extra block.
    let t = score(&mut r);
    t.bpm = 220;
    t.patterns[0].rows = 16;
    t.patterns[0].notes.clear();
    let ins = t.instruments[0].clone();
    t.instruments.clear();
    for lane in 0..8 {
        let id = format!("lane{lane}");
        t.instruments.push(Synth {
            id: id.clone(),
            ..ins.clone()
        });
        for row in 0..16 {
            t.patterns[0].notes.push(Cell {
                instrument: id.clone(),
                row,
                midi: 60,
                length: 1,
                velocity: 100,
            });
        }
    }
    let extra = t.order[0].clone();
    t.order[0].repeat = 16;
    assert_eq!(plan(&r).unwrap().event_count(), 2048);
    score(&mut r).order.push(extra);
    assert_eq!(plan(&r).unwrap_err().code, "budget");
}

fn probe() -> Recipe {
    let mut r = tiny();
    r.cues[0].gain = 100;
    let t = score(&mut r);
    t.bpm = 137;
    let ins = &mut t.instruments[0];
    ins.wave = [100; 16];
    ins.level = 100;
    ins.pan = 0;
    ins.attack_ms = 0;
    ins.release_ms = 0;
    ins.sustain = 100;
    t.patterns[0].notes[0].velocity = 100;
    r
}

fn curve(parameter: Parameter, shape: Shape, points: &[(u32, i32)]) -> Automation {
    Automation {
        instrument: "lead".into(),
        parameter,
        shape,
        points: points
            .iter()
            .map(|&(row, value)| Keyframe { row, value })
            .collect(),
    }
}

#[test]
fn held_note_follows_absolute_frame_clock_and_fixed_point_pan() {
    let mut r = probe();
    r.cues[0].at = 317;
    let t = score(&mut r);
    t.order[0].repeat = 3;
    t.patterns[0].automation = vec![
        curve(Parameter::Gain, Shape::Hold, &[(0, 100), (2, 0), (3, 100)]),
        curve(Parameter::Pan, Shape::Linear, &[(0, -100), (4, 100)]),
    ];
    let p = plan(&r).unwrap();
    let a = render(&p, "music").unwrap();
    let at = |row: usize| 317 + row * 720000 / 137;
    for row in [0, 4, 8] {
        let n = at(row + 4) - at(row);
        for i in at(row) + 1..at(row + 4) - 1 {
            let pan = 2.0 * (i - at(row)) as f64 / n as f64 - 1.0;
            let level = if (at(row + 2)..at(row + 3)).contains(&i) {
                0.0
            } else {
                25600.0
            };
            for (channel, v) in [1.0 - pan.max(0.0), 1.0 + pan.min(0.0)]
                .into_iter()
                .enumerate()
            {
                assert!(
                    (f64::from(a.samples[i * 2 + channel]) - level * v).abs() < 1.01,
                    "frame {i}"
                );
            }
        }
    }
}

#[test]
fn curve_outer_holds_neutral_and_filter_override() {
    let mut r = probe();
    let audio = |r: &Recipe| render(&plan(r).unwrap(), "mix").unwrap().samples;
    let plain = audio(&r);
    score(&mut r).patterns[0].automation = vec![curve(Parameter::Gain, Shape::Linear, &[(2, 100)])];
    assert_eq!(plain, audio(&r));
    score(&mut r).patterns[0].automation =
        vec![curve(Parameter::Gain, Shape::Linear, &[(1, 100), (2, 0)])];
    let a = audio(&r);
    let frame = |row: usize| row * 720000 / 137;
    assert_eq!(a[2], 25600);
    assert!(a[2 * frame(2)..].iter().all(|x| *x == 0));
    for i in frame(1)..frame(2) {
        let expected = 25600.0 * (frame(2) - i) as f64 / (frame(2) - frame(1)) as f64;
        assert!((f64::from(a[i * 2]) - expected).abs() < 1.01);
    }
    score(&mut r).patterns[0].automation.clear();
    score(&mut r).instruments[0].cutoff_hz = Some(100);
    let filtered = audio(&r);
    score(&mut r).patterns[0].automation =
        vec![curve(Parameter::CutoffHz, Shape::Linear, &[(2, 100)])];
    score(&mut r).instruments[0].cutoff_hz = Some(20000);
    assert_eq!(filtered, audio(&r));
}

#[test]
fn automation_rejects_unordered_duplicate_invalid_or_excess_points() {
    use Parameter::*;
    for (param, points) in [
        (Gain, vec![]),
        (Gain, vec![(0, -1)]),
        (Gain, vec![(0, 101)]),
        (Pan, vec![(0, -101)]),
        (Pan, vec![(0, 101)]),
        (CutoffHz, vec![(0, 19)]),
        (CutoffHz, vec![(0, 20001)]),
        (Gain, vec![(0, 1), (0, 2)]),
        (Pan, vec![(1, 1), (0, 0)]),
        (Gain, vec![(u32::MAX, 100)]),
    ] {
        let mut r = tiny();
        score(&mut r).patterns[0].automation = vec![curve(param, Shape::Linear, &points)];
        assert!(plan(&r).is_err());
    }
    let mut r = tiny();
    let c = curve(Gain, Shape::Linear, &[(0, 100)]);
    score(&mut r).patterns[0].automation = vec![c.clone(), c];
    assert!(plan(&r).is_err());
    score(&mut r).patterns[0].automation[1].instrument = "missing".into();
    assert!(plan(&r).is_err());
    let t = score(&mut r);
    t.bpm = 220;
    t.patterns[0].automation = [Gain, Pan, CutoffHz]
        .map(|p| {
            curve(
                p,
                Shape::Linear,
                &[(0, 50), (1, 50), (2, 50), (3, 50), (4, 50)],
            )
        })
        .to_vec();
    let s = t.order[0].clone();
    t.order = vec![Section { repeat: 16, ..s }; 6];
    // At four rows/pass only 1440 points. Use more columns to exceed the cap.
    for id in ["other", "third"] {
        let mut ins = t.instruments[0].clone();
        ins.id = id.into();
        t.instruments.push(ins);
        for i in 0..3 {
            let mut c = t.patterns[0].automation[i].clone();
            c.instrument = id.into();
            t.patterns[0].automation.push(c);
        }
    }
    assert!(plan(&r).unwrap_err().message.contains("4096"));
}

#[test]
fn switchyard_replay_and_sparse_interpolation() {
    let r = example("switchyard").unwrap();
    let p = plan(&r).unwrap();
    let a = render(&p, "mix").unwrap();
    assert_eq!(a.clipped, 0);
    assert_eq!(
        digest(&a.wav()),
        "a79d3722c46308d29110d0b6bef8fc4244a40f8ff74f346345ff58d57068d6cb"
    );
    let v = json!(p);
    let spans = &v["tracks"][0]["tracker"]["spans"];
    for (i, row) in [0, 16, 30, 47].into_iter().enumerate() {
        assert_eq!(
            spans[i]["automation"][0]["points"][0]["at"],
            row * 720000 / 137
        );
    }
    let filled = edit_cell(
        &r,
        &CellEdit {
            cue: "score".into(),
            pattern: "east".into(),
            row: 0,
            instrument: "bell".into(),
            note: CellValue::Interpolate(Interpolation {
                interpolate: Column::Velocity,
                end_row: 12,
            }),
        },
    )
    .unwrap();
    let mut saved: Recipe = decode(&compact(&filled)).unwrap();
    assert_eq!(
        score(&mut saved).patterns[0].notes[..5]
            .iter()
            .map(|n| n.velocity)
            .collect::<Vec<_>>(),
        [48, 60, 68, 84, 96]
    );
    assert_eq!(compact(&filled), compact(&saved));
    assert_ne!(
        a.samples,
        render(&plan(&saved).unwrap(), "mix").unwrap().samples
    );
}

#[test]
fn thousand_automated_replays() {
    let mut r = tiny();
    let t = score(&mut r);
    t.patterns[0].rows = 1;
    t.patterns[0].notes[0].length = 1;
    for i in 0..1000 {
        r.seed = i;
        let t = score(&mut r);
        t.bpm = 180 + i % 41;
        t.patterns[0].automation = vec![
            curve(
                Parameter::Gain,
                Shape::Linear,
                &[(0, (i % 101) as i32), (1, 100)],
            ),
            curve(
                Parameter::Pan,
                Shape::Linear,
                &[(0, (i % 201) as i32 - 100), (1, -100)],
            ),
            curve(
                Parameter::CutoffHz,
                Shape::Linear,
                &[(0, 20), (1, 20000 - i as i32)],
            ),
        ];
        let saved = decode(&compact(&r)).unwrap();
        let a = render(&plan(&r).unwrap(), "mix").unwrap();
        assert_eq!(a.clipped, 0);
        assert_eq!(
            a.samples,
            render(&plan(&saved).unwrap(), "music").unwrap().samples
        );
    }
}
