//! Independent references for the fixed-point FFT and scheduled stereo mixer.
use demolab_core::{cartridge::*, compact, decode, plan, render, spectrum, Audio, RATE, TICK};
use std::f64::consts::TAU;

#[test]
fn hann_energy_including_dc_and_nyquist() {
    // Parseval with a real one-sided spectrum. DC and Nyquist occur once.
    const N: usize = 4096;
    for bin in [0., 1., 19.5, 900., 2047., 2048.] {
        let mut audio = Audio {
            samples: Vec::new(),
            clipped: 0,
            peak: 0,
        };
        let mut mean = 0.;
        for i in 0..N {
            let angle = TAU * i as f64 / N as f64;
            let x = (32767. * (angle * bin).cos()).round() as i16;
            audio.samples.extend([x, -x]);
            mean += (f64::from(x) * (1. - angle.cos()) / 2.).powi(2) / N as f64;
        }
        let spec = spectrum(&audio, Some(2048)).unwrap();
        let bins = spec["power_q20"].as_array().unwrap();
        assert_eq!(bins.len(), 2049);
        let power: f64 = bins
            .iter()
            .enumerate()
            .map(|(i, v)| {
                let weight = if i == 0 || i == 2048 { 1. } else { 2. };
                weight * v.as_f64().unwrap() / 1048576.
            })
            .sum();
        let error = (power / mean - 1.).abs();
        eprintln!("bin {bin} relative energy error {error}");
        assert!(error < 0.0001);
    }
}

#[test]
fn a_thousand_reloaded_logs_match_absolute_frame_reference() {
    assert_eq!((RATE / 120, TICK), (400, 800));
    let mut m = demo();
    m.assets.retain(|a| a.id == "cell");
    let r = &mut m.assets[0].recipe;
    let mut recipe = serde_json::to_value(&*r).unwrap();
    recipe["cues"][0]["sound"]["duration_ms"] = 20.into();
    *r = decode(&compact(&recipe)).unwrap();
    let pcm = render(&plan(r).unwrap(), "mix").unwrap().samples;
    let mut cycle = m.assets[0].clone();
    cycle.id = "loop".into();
    cycle.looped = true;
    m.assets.push(cycle);
    let mut rt = Runtime::new(Bank::compile(m).unwrap());
    let mut seed = 12012u32;
    let mut draw = |n: u32| {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 8) % n
    };
    const N: usize = 1301;
    let mut clipped = 0u64;
    for case in 0..1000 {
        let mut events = Vec::new();
        for slot in 0..16 {
            events.push(Event {
                frame: 0,
                command: Command::Play {
                    slot,
                    asset: if slot % 2 == 0 { "cell" } else { "loop" }.into(),
                    gain: 100,
                    pan: 0,
                },
            });
        }
        for frame in [
            63, 64, 65, 126, 127, 128, 129, 316, 317, 318, 399, 400, 799, 800, 959, 960, 961, 1024,
            1300,
        ] {
            let slot = draw(16) as usize;
            let gain = draw(101);
            let pan = draw(201) as i32 - 100;
            let command = match draw(16) {
                0 => Command::StopAll {},
                1..=4 => Command::Stop { slot },
                5..=10 => Command::Set { slot, gain, pan },
                _ => Command::Play {
                    slot,
                    asset: "loop".into(),
                    gain,
                    pan,
                },
            };
            events.push(Event { frame, command });
        }
        let log = EventLog {
            format: LOG_FORMAT.into(),
            frames: N as u32,
            bank_sha256: rt.bank().sha256().into(),
            events,
        };
        rt.schedule(&decode(&compact(&log)).unwrap()).unwrap();
        let mut out = [0i16; N * 2];
        for chunk in out.chunks_mut(2 * (1 + draw(1024) as usize)) {
            rt.pull(chunk).unwrap();
        }
        let mut voices = [None; 16];
        let mut commands = log.events.iter().peekable();
        let mut saturated = 0u64;
        for t in 0..N {
            while commands.peek().is_some_and(|e| e.frame == t as u64) {
                match &commands.next().unwrap().command {
                    Command::Play {
                        slot,
                        asset,
                        gain,
                        pan,
                    } => voices[*slot] = Some((t, asset == "loop", *gain, *pan)),
                    Command::Set { slot, gain, pan } => {
                        if let Some(v) = &mut voices[*slot] {
                            v.2 = *gain;
                            v.3 = *pan
                        }
                    }
                    Command::Stop { slot } => voices[*slot] = None,
                    Command::StopAll {} => voices.fill(None),
                }
            }
            let mut stereo = [0i64; 2];
            for &(start, looped, gain, pan) in voices.iter().flatten() {
                let age = t - start;
                if !looped && age >= pcm.len() / 2 {
                    continue;
                }
                for ch in 0..2 {
                    let balance = if ch == 0 { 100 - pan } else { 100 + pan };
                    let sample = pcm[(2 * age) % pcm.len() + ch];
                    stereo[ch] +=
                        i64::from(sample) * i64::from(gain) * i64::from(balance.min(100)) / 10000;
                }
            }
            for ch in 0..2 {
                let expected = stereo[ch].clamp(-32768, 32767);
                saturated += u64::from(expected != stereo[ch]);
                assert_eq!(
                    out[2 * t + ch],
                    expected as i16,
                    "case {case}, frame {t}, channel {ch}"
                );
            }
        }
        assert_eq!(rt.stats()["clipped"], saturated);
        clipped += saturated;
    }
    assert!(clipped > 0);
    eprintln!("{clipped} saturated samples");
}

#[test]
fn every_advertised_preset_matches_the_merged_baseline() {
    use demolab_core::{describe, digest, example};
    let mut presets = describe()["presets"].as_array().unwrap().clone();
    for line in include_str!("presets.sha256").lines() {
        let (expected, id) = line.split_once("  ").unwrap();
        assert_eq!(presets.remove(0), id);
        let audio = render(&plan(&example(id).unwrap()).unwrap(), "mix").unwrap();
        assert_eq!(digest(&audio.wav()), expected, "preset {id}");
    }
    assert!(presets.is_empty());
}
