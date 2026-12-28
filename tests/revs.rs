use demolab_core::*;

fn take() -> Recipe {
    decode(include_bytes!("../examples/revs.json")).unwrap()
}
fn motor(r: &mut Recipe) -> &mut Noise {
    let Sound::Noise(s) = &mut r.cues[0].sound else {
        panic!()
    };
    s
}
fn pcm(r: &Recipe) -> Vec<i16> {
    render(&plan(r).unwrap(), "mix").unwrap().samples
}

#[test]
fn absolute_switch_matches_original_loops_and_smoothing_preserves_prefix() {
    let mut r = freeze(&take()).unwrap();
    let smooth = pcm(&r);
    assert_eq!(
        digest(&render(&plan(&r).unwrap(), "mix").unwrap().wav()),
        "cb61072dc301c6b3119786528b63bcc3d46b01d7460845f1a12ce7565d5fcaa5"
    );
    let d = motor(&mut r).drive.as_mut().unwrap();
    d.mode = DriveMode::Direct;
    d.ramp_ms = 0;
    let direct = pcm(&r);
    motor(&mut r).drive = None;
    for (i, x) in [40, 100, 0, 40].into_iter().enumerate() {
        motor(&mut r).throttle = Some(x);
        let range = i * 48000..(i + 1) * 48000;
        let original = pcm(&r);
        assert_eq!(direct[range.clone()], original[range]);
        if i == 0 {
            assert_eq!(smooth[..48002], original[..48002]);
        }
    }
    assert_ne!(smooth[48000], direct[48000]);
    for ch in 0..2 {
        let step = |v: &[i16], t: usize| v[2 * t + ch].abs_diff(v[2 * t + ch - 2]);
        let nearby = |v: &[i16]| {
            (23760..=24240)
                .filter(|&t| t != 24000)
                .map(|t| step(v, t))
                .max()
                .unwrap()
        };
        assert!(step(&direct, 24000) > 4 * nearby(&direct));
        assert!(step(&smooth, 24000) <= nearby(&smooth));
    }
}

#[test]
fn thousand_seeded_live_and_recorded_retargets() {
    assert_eq!((RATE / 60, RATE / 120), (800, 400));
    for seed in 0..1000u32 {
        let mut r = take();
        r.seed = seed.wrapping_mul(2654435761);
        r.cues[0].gain = if seed == 0 { 0 } else { 100 };
        let s = motor(&mut r);
        s.variation = u32::MAX - seed;
        s.duration_ms = Some(if seed % 2 == 0 { 250 } else { 12000 });
        let d = s.drive.as_mut().unwrap();
        d.ramp_ms = [0, 1, 5, 10, 20, 50, 100][seed as usize % 7];
        for (p, t) in d.points.iter_mut().zip([seed % 128, 128, 129]) {
            p.frame = t;
            p.throttle = (seed * 31 + t) % 101;
            p.load = Some((seed * 19 + t) % 101);
        }
        let saved: Recipe = decode(&compact(&r)).unwrap();
        let scheduled = plan(&saved).unwrap();
        let mut a = scheduled.engine_voice("motor").unwrap();
        let points = std::mem::take(&mut motor(&mut r).drive.as_mut().unwrap().points);
        let live = plan(&r).unwrap();
        let mut b = live.engine_voice("motor").unwrap();
        assert!(!b.control(u32::MAX, None));
        for t in 0..512 {
            for p in &points {
                if p.frame == t {
                    assert!(b.control(p.throttle, p.load));
                }
            }
            let pair = a.next_frame();
            assert_eq!(pair, b.next_frame());
            if seed == 0 {
                assert_eq!(pair, [0, 0]);
            }
        }
    }
}

#[test]
fn steady_continuous_wrap_and_validation() {
    let mut r = take();
    let d = motor(&mut r).drive.take().unwrap();
    let steady = pcm(&r);
    motor(&mut r).drive = Some(Drive {
        points: vec![],
        ..d.clone()
    });
    let p = plan(&r).unwrap();
    let mut v = p.engine_voice("motor").unwrap();
    for pair in steady.chunks_exact(2).cycle().take(3 * 96000) {
        assert_eq!(v.next_frame(), [i32::from(pair[0]), i32::from(pair[1])]);
    }
    for i in 0..7 {
        let mut r = take();
        let d = motor(&mut r).drive.as_mut().unwrap();
        match i {
            0 => d.points[1].frame = 24000,
            1 => d.points[2].frame = 96000,
            2 => d.points[1].load = Some(101),
            3 => d.ramp_ms = u32::MAX,
            4 => d.mode = DriveMode::Direct,
            5 => d.points[1].throttle = 101,
            _ => {
                motor(&mut r).throttle = None;
                motor(&mut r).patch = NoisePatch::Rain;
            }
        }
        assert!(plan(&r).is_err());
    }
}

#[test]
fn timing_and_clipping_faults() {
    let mut r = take();
    let original = pcm(&r);
    motor(&mut r).drive.as_mut().unwrap().points[0].frame += 1;
    let shifted = pcm(&r);
    let first = original
        .iter()
        .zip(shifted)
        .position(|(x, y)| *x != y)
        .unwrap()
        / 2;
    assert!((24001..24010).contains(&first));
    let mut loud = freeze(&r).unwrap();
    for l in &mut motor(&mut loud).layers {
        l.level = 100;
        l.hz = 10000;
        l.pulse_hz = 200;
    }
    loud.cues[0].gain = 100;
    let audio = render(&plan(&loud).unwrap(), "mix").unwrap();
    assert!(audio.clipped > 0);
    assert_eq!(audio.peak, 32768);
    assert!(audio.samples.contains(&i16::MAX));
}

#[test]
fn edge_log_matches_sdk_pcm() {
    use demolab_core::cartridge::*;
    let log: EventLog = decode(include_bytes!("../examples/relay-edges.json")).unwrap();
    let bank = Bank::compile(demo()).unwrap();
    for n in [1, 64, 127, 128, 256, 317, 512, 1024] {
        let (_, wav) = replay(Bank::load(bank.bytes()).unwrap(), &log, n).unwrap();
        assert_eq!(
            digest(&wav),
            "76a34aaf0ac2119bec0c67a7ae37b458bce6daa64c16c06f38841d8e98890755"
        );
    }
}
