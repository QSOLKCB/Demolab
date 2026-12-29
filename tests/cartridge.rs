use demolab_core::{cartridge::*, compact, decode, plan, render, MAX_FRAMES, MAX_INPUT};
use serde_json::json;
use sha2::{Digest, Sha256};

fn tiny() -> Manifest {
    decode(br#"{"format":"demolab.bank.v1","name":"Test","assets":[{"id":"beep","looped":true,"recipe":{"format":"demolab.v1","name":"Blip","cues":[{"id":"cue","sound":{"kind":"sfx","patch":"pickup","duration_ms":20}}]}}]}"#).unwrap()
}
fn play(slot: usize) -> Command {
    Command::Play {
        slot,
        asset: "beep".into(),
        gain: 100,
        pan: 0,
    }
}
fn player() -> Runtime {
    Runtime::new(Bank::compile(tiny()).unwrap())
}
fn log(rt: &Runtime) -> EventLog {
    EventLog {
        format: LOG_FORMAT.into(),
        bank_sha256: rt.bank().sha256().into(),
        frames: 5201,
        events: vec![
            Event {
                frame: 7,
                command: play(0),
            },
            Event {
                frame: 2011,
                command: Command::Set {
                    slot: 0,
                    gain: 74,
                    pan: 100,
                },
            },
            Event {
                frame: 3820,
                command: Command::Stop { slot: 0 },
            },
        ],
    }
}

#[test]
fn compact_and_order_independent_with_all_asset_hashes() {
    let mut m = demo();
    let a = Bank::compile(m.clone()).unwrap();
    m.assets.reverse();
    let b = Bank::compile(m).unwrap();
    assert_eq!(a.bytes(), b.bytes());
    assert_eq!(Bank::load(a.bytes()).unwrap().report(), a.report());
    assert_eq!(
        Bank::compile(a.manifest().clone()).unwrap().bytes(),
        a.bytes()
    );
    assert_eq!(a.report()["assets"].as_array().unwrap().len(), 6);
    assert!(a.report()["pcm_bytes"].as_u64().unwrap() > a.bytes().len() as u64 * 100);
}

#[test]
fn rejects_corruption_truncation_and_valid_checksum_with_stale_wav() {
    let bank = Bank::compile(tiny()).unwrap();
    for n in 0..bank.bytes().len() {
        assert!(Bank::load(&bank.bytes()[..n]).is_err());
    }
    for i in 0..bank.bytes().len() {
        let mut buf = bank.bytes().to_vec();
        buf[i] ^= 1;
        assert!(Bank::load(&buf).is_err());
    }
    let mut b = bank.bytes().to_vec();
    *b.last_mut().unwrap() ^= 1;
    let h = Sha256::digest(&b[48..]);
    b[16..48].copy_from_slice(&h);
    assert!(Bank::load(&b).is_err());
    assert!(Bank::load(&vec![0; MAX_INPUT + 1]).is_err());
}

#[test]
fn validates_before_allocating_audio() {
    let mut m = tiny();
    m.assets.push(m.assets[0].clone());
    assert!(Bank::compile(m.clone()).is_err());
    m.assets[1].id = "fx".into();
    m.assets[1].select = "left".into();
    assert!(Bank::compile(m).is_err());
    let mut m = tiny();
    m.assets[0].recipe.frames = Some(MAX_FRAMES);
    for id in ["two", "three"] {
        let mut a = m.assets[0].clone();
        a.id = id.into();
        m.assets.push(a);
    }
    assert!(Bank::compile(m).is_err());
    let mut m = tiny();
    m.format = "demolab.bank.v2".into();
    assert!(Bank::compile(m).is_err());
}

#[test]
fn exact_start_pan_stop_loop_and_order_at_same_sample() {
    let mut rt = player();
    let log = log(&rt);
    let raw = render(&plan(&tiny().assets[0].recipe).unwrap(), "mix")
        .unwrap()
        .samples;
    rt.schedule(&log).unwrap();
    let mut v = vec![0; 8000];
    rt.pull(&mut v).unwrap();
    assert_eq!(&v[..14], &[0; 14]);
    assert_eq!(v[14..1934], raw);
    assert_eq!(v[1934..3854], raw);
    for f in 2011..3820 {
        assert_eq!(v[f * 2], 0);
        assert_eq!(
            i32::from(v[f * 2 + 1]),
            i32::from(raw[(f - 7) % 960 * 2 + 1]) * 74 / 100
        );
    }
    assert!(v[7640..].iter().all(|x| *x == 0));
    rt.reset();
    for cmd in [play(0), play(1), Command::StopAll {}, play(1)] {
        rt.queue(&Event {
            frame: 0,
            command: cmd,
        })
        .unwrap();
    }
    rt.pull(&mut v[..1920]).unwrap();
    assert_eq!(v[..1920], raw);
}

#[test]
fn rejected_schedule_preserves_playhead_and_queue() {
    let mut rt = player();
    let good = log(&rt);
    rt.schedule(&good).unwrap();
    rt.pull(&mut [0; 84]).unwrap();
    let before = rt.stats();
    for case in 0..7 {
        let mut bad = good.clone();
        match case {
            0 => bad.bank_sha256.clear(),
            1 => bad.events[2].frame = 0,
            2 => bad.events[2].frame = u64::from(bad.frames),
            3 => bad.events[2].command = play(VOICES),
            4 => {
                bad.events[2].command = Command::Set {
                    slot: 0,
                    gain: 101,
                    pan: 0,
                }
            }
            5 => {
                bad.events[2].command = Command::Play {
                    slot: 0,
                    asset: "unknown".into(),
                    gain: 50,
                    pan: 0,
                }
            }
            _ => bad.frames = 0,
        }
        assert!(rt.schedule(&bad).is_err());
        assert_eq!(rt.stats(), before);
    }
    assert!(rt
        .queue(&Event {
            frame: 41,
            command: play(0)
        })
        .is_err());
    assert!(rt.pull(&mut [0; 3]).is_err());
    assert!(rt.pull(&mut [0; 8194]).is_err());
    assert_eq!(rt.stats(), before);
}

#[test]
fn queue_bound_saturation_and_one_shots() {
    let mut m = tiny();
    m.assets[0].looped = false;
    let mut rt = Runtime::new(Bank::compile(m).unwrap());
    for i in 0..MAX_EVENTS {
        rt.queue(&Event {
            frame: 0,
            command: play(i % VOICES),
        })
        .unwrap();
    }
    assert!(rt
        .queue(&Event {
            frame: 0,
            command: play(0)
        })
        .is_err());
    let mut pcm = vec![0; 2048];
    rt.pull(&mut pcm).unwrap();
    assert!(pcm[1920..].iter().all(|v| *v == 0));
    assert_eq!(rt.stats()["active"], 0);
    assert!(rt.stats()["clipped"].as_u64().unwrap() > 0);
}

#[test]
fn thousand_partitions_one_pcm_stream() {
    let mut rt = player();
    let l = log(&rt);
    let mut reference = vec![0; l.frames as usize * 2];
    let mut pcm = reference.clone();
    for block in 1..=1000 {
        rt.schedule(&l).unwrap();
        for chunk in pcm.chunks_mut(block * 2) {
            rt.pull(chunk).unwrap();
        }
        if block == 1 {
            reference.copy_from_slice(&pcm);
        }
        assert_eq!(pcm, reference, "block {block}");
    }
    let j = json!({"op":"replay","manifest":tiny(),"log":l,"block":17});
    let result = demolab_core::handle(&compact(&j));
    assert_eq!(result.json["ok"], true);
    assert_eq!(
        result.wav[44..],
        reference
            .iter()
            .flat_map(|x| x.to_le_bytes())
            .collect::<Vec<_>>()
    );
}

#[test]
fn prepared_samples_share_storage_but_keep_loop_and_clock_state() {
    use std::sync::Arc;
    let mut m = tiny();
    for id in ["once", "renamed", "stem"] {
        let mut a = m.assets[0].clone();
        a.id = id.into();
        a.looped = false;
        if id == "renamed" {
            a.recipe.name = "Other".into();
        }
        if id == "stem" {
            a.select = "speech".into();
        }
        m.assets.push(a);
    }
    let bank = Arc::new(Bank::compile(m).unwrap());
    let info = bank.report();
    assert_eq!(info["renders"], 3);
    assert_eq!(info["unique_clips"], 2);
    assert_eq!(info["pcm_bytes"], 15360);
    assert_eq!(info["resident_pcm_bytes"], 7680);
    assert_eq!(info["saved_pcm_bytes"], 7680);
    assert_eq!(info["assets"][2]["pcm_source"], "beep");
    assert_eq!(Bank::load(bank.bytes()).unwrap().report(), info);
    let mut a = Runtime::from_shared(bank.clone());
    let mut b = Runtime::from_shared(bank);
    assert!(std::ptr::eq(a.bank(), b.bank()));
    a.queue_auto(0, "beep".into(), 100, 0).unwrap();
    b.queue_auto(0, "once".into(), 100, 0).unwrap();
    let mut x = [0; 3840];
    let mut y = x;
    a.pull(&mut x).unwrap();
    assert_eq!(b.frame(), 0);
    b.pull(&mut y).unwrap();
    assert_eq!(x[..1920], y[..1920]);
    assert_eq!(x[..1920], x[1920..]);
    assert_eq!(y[1920..], [0; 1920]);
}

#[test]
fn allocation_projects_future_endings_stops_and_replacements() {
    let mut m = tiny();
    let mut once = m.assets[0].clone();
    once.id = "once".into();
    once.looped = false;
    m.assets.push(once);
    let mut rt = Runtime::new(Bank::compile(m).unwrap());
    let mut recorded = vec![];
    let mut start = |rt: &mut Runtime, t, id: &str, expected| {
        let e = rt.queue_auto(t, id.into(), 25, 0).unwrap();
        assert!(matches!(e.command,Command::Play{slot,..} if slot==expected));
        recorded.push(e);
    };
    start(&mut rt, 1, "once", 0);
    start(&mut rt, 960, "beep", 1);
    start(&mut rt, 961, "once", 0);
    let mut pcm = [0; 4096];
    rt.pull(&mut pcm[..2048]).unwrap();
    start(&mut rt, 1920, "beep", 2);
    start(&mut rt, 1921, "beep", 0);
    for slot in 3..VOICES {
        start(&mut rt, 1921, "beep", slot);
    }
    let before = rt.stats();
    assert!(rt.queue_auto(1921, "beep".into(), 10, 0).is_err());
    assert_eq!(rt.stats(), before);
    rt.pull(&mut pcm[2048..]).unwrap();
    assert_eq!(rt.stats()["active_mask"], 65535);
    assert_eq!(rt.stats()["max_active"], 16);
    assert_eq!(rt.stats()["replacements"], 0);
    let mut l = log(&rt);
    l.events = decode(&compact(&recorded)).unwrap();
    rt.schedule(&l).unwrap();
    let mut copy = [0; 4096];
    rt.pull(&mut copy).unwrap();
    assert_eq!(pcm, copy);
    rt.queue_batch(&[
        Event {
            frame: 2048,
            command: play(7),
        },
        Event {
            frame: 2048,
            command: Command::Stop { slot: 5 },
        },
    ])
    .unwrap();
    assert!(matches!(
        rt.queue_auto(2048, "beep".into(), 0, 0).unwrap().command,
        Command::Play { slot: 5, .. }
    ));
    rt.pull(&mut [0; 2]).unwrap();
    assert_eq!(rt.stats()["replacements"], 1);
    rt.queue(&Event {
        frame: 2049,
        command: Command::StopAll {},
    })
    .unwrap();
    assert!(matches!(
        rt.queue_auto(2049, "beep".into(), 0, 0).unwrap().command,
        Command::Play { slot: 0, .. }
    ));
}

#[test]
fn streaming_pages_wrap_and_reject_atomically() {
    let mut rt = player();
    let events: Vec<_> = (0..3000)
        .map(|frame| Event {
            frame,
            command: play(0),
        })
        .collect();
    rt.queue_batch(&events[..1024]).unwrap();
    assert!(rt.queue_batch(&events[1024..1025]).is_err());
    rt.pull(&mut [0; 1800]).unwrap();
    let before = rt.stats();
    let mut page = events[1024..1800].to_vec();
    page.last_mut().unwrap().command = play(16);
    assert!(rt.queue_batch(&page).is_err());
    assert_eq!(rt.stats(), before);
    rt.queue_batch(&events[1024..1800]).unwrap();
    rt.pull(&mut [0; 1800]).unwrap();
    for chunk in events[1800..].chunks(317) {
        rt.queue_batch(chunk).unwrap();
        rt.pull(&mut vec![0; chunk.len() * 2]).unwrap();
    }
    assert_eq!(rt.stats()["replacements"], 2999);
    assert_eq!(rt.stats()["queue_free"], 1024);
    assert_eq!(rt.frame(), 3000);
}

#[test]
fn seeded_pan_gain_restarts_and_clipping_match_scalar_reference() {
    let m = tiny();
    let source = render(&plan(&m.assets[0].recipe).unwrap(), "mix")
        .unwrap()
        .samples;
    let mut rt = Runtime::new(Bank::compile(m).unwrap());
    let mut seed = 9u32;
    let mut draw = |bound| {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        seed % bound
    };
    for _ in 0..1000 {
        rt.reset();
        let mut expected = vec![0i32; 2 * 161];
        let mut restarts = Vec::new();
        for slot in 0..VOICES {
            let start = draw(128) as usize;
            let gain = draw(101);
            let pan = draw(201) as i32 - 100;
            let e = Event {
                frame: 0,
                command: Command::Play {
                    slot,
                    asset: "beep".into(),
                    gain,
                    pan,
                },
            };
            rt.queue(&e).unwrap();
            for frame in 0..161 {
                let t = if frame < start { frame } else { frame - start };
                let g = if frame < start { gain } else { 100 - gain };
                expected[frame * 2] +=
                    i32::from(source[t * 2]) * g as i32 * (100 - pan.max(0)) / 10000;
                expected[frame * 2 + 1] +=
                    i32::from(source[t * 2 + 1]) * g as i32 * (100 + pan.min(0)) / 10000;
            }
            // Collect restarts in chronological order after the initial starts.
            restarts.push(Event {
                frame: start as u64,
                command: Command::Play {
                    slot,
                    asset: "beep".into(),
                    gain: 100 - gain,
                    pan,
                },
            });
        }
        restarts.sort_by_key(|e| e.frame);
        rt.queue_batch(&restarts).unwrap();
        let mut actual = [0; 322];
        for chunk in actual.chunks_mut(2 * (1 + draw(161) as usize)) {
            rt.pull(chunk).unwrap();
        }
        let mut clipped = 0;
        for (x, y) in expected.into_iter().zip(actual) {
            assert_eq!(x.clamp(-32768, 32767), i32::from(y));
            if x != i32::from(y) {
                clipped += 1
            }
        }
        assert_eq!(rt.stats()["clipped"], clipped);
        assert_eq!(rt.stats()["replacements"], 16);
    }
}
