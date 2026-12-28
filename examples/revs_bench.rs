//! Local diagnostics only. Run with --release. No audio device.
use demolab_core::{cartridge::*, *};
use std::{hint::black_box, time::Instant};

fn timed(name: &str, count: usize, mut f: impl FnMut()) {
    let mut samples = Vec::with_capacity(count);
    for _ in 0..count {
        let t = Instant::now();
        f();
        samples.push(t.elapsed().as_nanos());
    }
    let first = samples.remove(0);
    samples.sort_unstable();
    let q = |pct: usize| samples[(samples.len() * pct).div_ceil(100) - 1];
    println!(
        "{name} ns first {first} warm p50 {} p95 {} p99 {} worst {}",
        q(50),
        q(95),
        q(99),
        q(100)
    );
}

fn main() {
    println!("EngineVoice bytes {}", std::mem::size_of::<EngineVoice>());
    for (name, src) in [
        ("steady", include_str!("engine.json")),
        ("revs", include_str!("revs.json")),
        ("mixed", include_str!("airlock.json")),
    ] {
        let r: Recipe = decode(src.as_bytes()).unwrap();
        let p = plan(&r).unwrap();
        println!("{name} frames {}", p.frames());
        timed(name, 21, || {
            black_box(render(&p, "mix").unwrap());
        });
        let audio = render(&p, "mix").unwrap();
        timed("encode", 21, || {
            black_box(audio.wav());
        });
        if name == "revs" {
            for count in [1, 4, 16] {
                let mut motors: Vec<_> = (0..count)
                    .map(|_| p.engine_voice("motor").unwrap())
                    .collect();
                let mut i = 0;
                timed(&format!("{count} motors, control each 128"), 2001, || {
                    for v in &mut motors {
                        v.control(i % 101, None);
                        for _ in 0..128 {
                            black_box(v.next_frame());
                        }
                    }
                    i += 1;
                });
            }
        }
    }
    let bank = Bank::compile(demo()).unwrap();
    timed("load+drop", 21, || {
        black_box(Bank::load(bank.bytes()).unwrap());
    });
    let mut rt = Runtime::new(bank);
    let mut buf = [0i16; 256];
    for count in [1, 16] {
        rt.reset();
        for slot in 0..count {
            rt.queue(&Event {
                frame: 0,
                command: Command::Play {
                    slot,
                    asset: "motor".into(),
                    gain: 5,
                    pan: 0,
                },
            })
            .unwrap();
        }
        timed(&format!("{count} DMLB voices"), 2001, || {
            rt.pull(black_box(&mut buf)).unwrap()
        });
    }
    rt.reset();
    for i in 0..500 {
        rt.queue(&Event {
            frame: i * 512,
            command: Command::Play {
                slot: (i % 16) as usize,
                asset: "cell".into(),
                gain: 5,
                pan: 0,
            },
        })
        .unwrap();
    }
    timed("cell every 512", 2001, || {
        rt.pull(black_box(&mut buf)).unwrap()
    });
}
