use demolab_core::*;
use serde_json::json;

fn director(r: &mut Recipe) -> &mut Conductor {
    let Sound::Conductor(c) = &mut r.cues[0].sound else {
        panic!()
    };
    c
}
fn input(tick: u32, intensity: u32, stinger: Option<Stinger>) -> GameInput {
    GameInput {
        tick,
        intensity: Some(intensity),
        stinger,
    }
}
fn pcm(r: &Recipe) -> Vec<i16> {
    render(&plan(r).unwrap(), "music").unwrap().samples
}

#[test]
fn exact_boundary_collisions_and_tail_are_explicit() {
    let mut r = example("patrol").unwrap();
    let c = director(&mut r);
    c.bars = 1;
    c.trace = vec![
        input(0, 10, None),
        input(1, 26, Some(Stinger::Hit)),
        input(23, 57, Some(Stinger::Boost)),
        input(24, 82, None),
        input(25, 10, Some(Stinger::Clear)),
        input(47, 24, Some(Stinger::Clear)),
        input(95, 99, Some(Stinger::Spot)),
    ];
    let s = c.schedule(317, 1).unwrap();
    assert_eq!(s.frames, 76800);
    assert_eq!(
        s.targets,
        vec![
            Some(317),
            Some(19517),
            Some(19517),
            Some(19517),
            Some(38717),
            Some(38717),
            None
        ]
    );
    assert_eq!(s.decisions.len(), 3);
    let d = &s.decisions[1];
    assert_eq!(d.at, 19517);
    assert_eq!(d.state, "redline");
    assert_eq!(d.intensity_tick, Some(24));
    assert_eq!(d.stinger, Some(Stinger::Hit));
    assert_eq!(d.stinger_tick, Some(1));
    assert_eq!(d.fade_frames, 9600);
    assert_eq!(s.decisions[2].stinger_tick, Some(47));
}

#[test]
fn continuous_score_survives_layer_changes_and_fades() {
    let mut r = example("patrol").unwrap();
    let c = director(&mut r);
    c.bars = 2;
    c.states[0].layers = Levels {
        bass: 0,
        lead: 0,
        arp: 0,
        drums: 0,
    };
    c.trace = vec![input(24, 99, None), input(73, 0, None)];
    let mut loud = r.clone();
    director(&mut loud).trace = vec![input(0, 99, None)];
    let reference = pcm(&loud);
    let changed = pcm(&r);
    let a = 19200;
    let b = 76800;
    assert!(changed[..2 * a].iter().all(|&x| x == 0));
    assert_eq!(
        &changed[2 * (a + 9600)..2 * b],
        &reference[2 * (a + 9600)..2 * b]
    );
    assert!(changed[2 * (b + 9600)..].iter().all(|&x| x == 0));
    // Each individual layer is rounded before summing.
    for n in 0..9600 {
        let rising = i32::from(reference[2 * (a + n)]) * n as i32 / 9600;
        let falling = i32::from(reference[2 * (b + n)]) * (9600 - n as i32) / 9600;
        assert!(i32::from(changed[2 * (a + n)]).abs_diff(rising) < 8);
        assert!(i32::from(changed[2 * (b + n)]).abs_diff(falling) < 8);
    }
    director(&mut r).fade_rows = 0;
    assert_eq!(&pcm(&r)[2 * a..2 * b], &reference[2 * a..2 * b]);
}

#[test]
fn stingers_play_above_muted_layers_and_stop_at_the_cue_end() {
    let mut r = example("patrol").unwrap();
    r.cues[0].at = 511;
    let c = director(&mut r);
    c.bars = 1;
    c.grid = Grid::HalfBeat;
    c.states[0].layers = Levels {
        bass: 0,
        lead: 0,
        arp: 0,
        drums: 0,
    };
    let mut hashes = std::collections::HashSet::new();
    for signal in [Stinger::Boost, Stinger::Spot, Stinger::Hit, Stinger::Clear] {
        director(&mut r).trace = vec![GameInput {
            tick: 84,
            intensity: None,
            stinger: Some(signal),
        }];
        let s = pcm(&r);
        assert_eq!(s.len(), (511 + 76800) * 2);
        assert!(s[..2 * (511 + 67200)].iter().all(|&x| x == 0));
        assert!(s.iter().any(|&x| x != 0));
        assert!(hashes.insert(digest(&render(&plan(&r).unwrap(), "music").unwrap().wav())));
    }
}

#[test]
fn a_thousand_absolute_grids_do_not_drift() {
    let mut r = example("patrol").unwrap();
    let c = director(&mut r);
    c.bars = 6;
    for n in 0..1000u32 {
        c.bpm = 60 + n % 161;
        let width = match n % 3 {
            0 => {
                c.grid = Grid::HalfBeat;
                2
            }
            1 => {
                c.grid = Grid::Beat;
                4
            }
            _ => {
                c.grid = Grid::Bar;
                16
            }
        };
        let ticks = (96 * 720000 / c.bpm - 1) / 800;
        c.trace = (0..=ticks)
            .step_by(13)
            .map(|t| input(t, t % 101, None))
            .collect();
        let s = c.schedule(91, n).unwrap();
        assert_eq!(
            s.schedule_sha256,
            c.schedule(91, n).unwrap().schedule_sha256
        );
        for (e, actual) in c.trace.iter().zip(&s.targets) {
            let periods = (e.tick * 800 * c.bpm).div_ceil(720000 * width);
            let row = width * periods;
            let expected = (row < 96).then_some(91 + row * 720000 / c.bpm);
            assert_eq!(*actual, expected);
        }
    }
}

#[test]
fn full_60hz_trace_and_sparse_changes_render_identically() {
    let r = example("chase").unwrap();
    let mut dense = r.clone();
    let c = director(&mut dense);
    let sparse = c.trace.clone();
    let mut level = 0;
    c.trace = (0..768)
        .map(|tick| {
            let action = sparse.iter().find(|t| t.tick == tick);
            if let Some(i) = action.and_then(|t| t.intensity) {
                level = i
            }
            input(tick, level, action.and_then(|t| t.stinger))
        })
        .collect();
    assert_eq!(pcm(&r), pcm(&dense));
    let frozen = freeze(&dense).unwrap();
    assert_eq!(
        compact(&plan(&dense).unwrap()),
        compact(&plan(&frozen).unwrap())
    );
    assert!(compact(&frozen).len() < MAX_INPUT);
}

#[test]
fn freeze_rejects_edited_inputs_and_decisions() {
    let r = example("chase").unwrap();
    let f = freeze(&r).unwrap();
    assert_eq!(pcm(&r), pcm(&f));
    assert_eq!(compact(&f), compact(&freeze(&f).unwrap()));
    let mut stale = f.clone();
    director(&mut stale).trace[0].intensity = Some(2);
    assert_eq!(plan(&stale).unwrap_err().path, "cues[0].sound.frozen");
    let mut changed = f.clone();
    director(&mut changed).frozen.as_mut().unwrap().decisions[0]
        .layers
        .arp = 5;
    assert!(plan(&changed).is_err());
    let mut moved = f;
    moved.cues[0].at = 1;
    assert!(plan(&moved).is_err());
}

#[test]
fn invalid_trace_or_mixer_settings_fail_before_synthesis() {
    for (path, value) in [
        ("/trace/0/tick", json!(4294967295u32)),
        ("/trace/1/tick", json!(0)),
        ("/trace/0/intensity", json!(101)),
        ("/trace/1", json!({"tick":2})),
        ("/states/0/min", json!(1)),
        ("/states/1/min", json!(0)),
        ("/states/2/id", json!("cruise")),
        ("/states/1/layers/lead", json!(101)),
        ("/fade_rows", json!(5)),
        ("/bpm", json!(0)),
        ("/bars", json!(17)),
        ("/root", json!(56)),
    ] {
        let mut v = json!(example("chase").unwrap());
        *v["cues"][0]["sound"].pointer_mut(path).unwrap() = value;
        let r: Recipe = decode(&compact(&v)).unwrap();
        let e = plan(&r).unwrap_err();
        assert_eq!(e.code, "conductor");
        assert!(e.path.starts_with("cues[0].sound."));
    }
}

#[test]
fn crossing_arbitration_reversal_and_frozen_replay() {
    let mut r = example("living").unwrap();
    let run = director(&mut r).schedule(317, 7).unwrap();
    let states: Vec<_> = run.decisions.iter().map(|d| d.state.as_str()).collect();
    assert_eq!(
        states,
        [
            "cruise", "alert", "chase", "chase", "chase", "chase", "alert", "redline", "redline",
            "chase", "cruise"
        ]
    );
    assert_eq!(run.decisions[7].stinger, Some(Stinger::Hit));
    assert_eq!(run.decisions[7].at, 317 + 288 * 800);
    let mut frozen: Recipe = decode(&compact(&freeze(&r).unwrap())).unwrap();
    assert_eq!(pcm(&r), pcm(&frozen));
    director(&mut frozen).living.as_mut().unwrap().duck = 0;
    assert!(plan(&frozen).is_err());
    let full = pcm(&r);
    director(&mut r).trace.truncate(7);
    let prefix = 288 * 800 * 2;
    assert_eq!(&full[..prefix], &pcm(&r)[..prefix]);
}

#[test]
fn living_fade_and_event_pulse_follow_cubic_reference() {
    let mut r = example("living").unwrap();
    let c = director(&mut r);
    c.bars = 1;
    c.states[0].layers = Levels {
        bass: 0,
        lead: 0,
        arp: 0,
        drums: 0,
    };
    c.living = Some(Living {
        duck: 100,
        hysteresis: 0,
        stinger_gain: 0,
    });
    c.trace = vec![input(24, 100, Some(Stinger::Hit))];
    let take = pcm(&r);
    director(&mut r).trace = vec![input(0, 100, None)];
    let reference = pcm(&r);
    let smooth = |x: f64| x * x * (3. - 2. * x);
    let beat = 19200;
    for i in 0..beat {
        let attack = if i < 240 {
            i as f64 / 240.
        } else {
            (beat - i) as f64 / (beat - 240) as f64
        };
        let level = smooth(i as f64 / beat as f64) * (1. - smooth(attack));
        for k in [2 * (beat + i), 2 * (beat + i) + 1] {
            assert!((f64::from(take[k]) - level * f64::from(reference[k])).abs() < 9.);
        }
    }
    assert_eq!(&take[4 * beat..], &reference[4 * beat..]);
}

#[test]
fn seeded_dead_bands_are_bounded_and_replayable() {
    let mut r = example("living").unwrap();
    let c = director(&mut r);
    let mut seed = 7007u32;
    let mut draw = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        seed % 101
    };
    for i in 0..1000 {
        let margin = draw();
        c.living = Some(Living {
            duck: draw(),
            hysteresis: margin,
            stinger_gain: draw(),
        });
        c.trace = (0..24).map(|t| input(t * 24, draw(), None)).collect();
        let s = c.schedule(0, i).unwrap();
        let copy: Conductor = decode(&compact(c)).unwrap();
        assert_eq!(
            s.schedule_sha256,
            copy.schedule(0, i).unwrap().schedule_sha256
        );
        let mut old = 0;
        for d in s.decisions {
            let level = d.intensity;
            let expected = (0..4)
                .rev()
                .find(|&j| {
                    level >= 25 * j
                        || (j <= old && level + margin >= 25 * j && level + 24 >= 25 * j)
                })
                .unwrap();
            assert_eq!(d.state, c.states[expected as usize].id);
            old = expected;
        }
    }
    for field in ["duck", "stinger_gain", "hysteresis"] {
        let mut v = serde_json::to_value(&*c).unwrap();
        v["living"][field] = json!(101);
        assert!(serde_json::from_value::<Conductor>(v)
            .unwrap()
            .schedule(0, 0)
            .is_err());
    }
}
