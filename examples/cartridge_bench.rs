//! Offline wall-clock observations. No audio device or file IO in timed pulls.
use demolab_core::cartridge::{demo, Bank, Command, Event, Runtime};
use std::{hint::black_box, time::Instant};

fn main() {
    let mut manifest = demo();
    let motor = manifest
        .assets
        .iter()
        .find(|a| a.id == "motor")
        .unwrap()
        .clone();
    manifest.assets.clear();
    for i in 0..8 {
        let mut asset = motor.clone();
        asset.id = format!("motor{i}");
        manifest.assets.push(asset);
    }
    let bytes = Bank::compile(manifest).unwrap().bytes().to_owned();
    let mut times = Vec::new();
    for _ in 0..11 {
        let start = Instant::now();
        let bank = Bank::load(&bytes).unwrap();
        times.push(start.elapsed().as_micros());
        black_box(bank);
    }
    times[1..].sort_unstable();
    println!(
        "8 aliases, first and warm median load us: {} {}",
        times[0], times[6]
    );
    for voices in [0, 1, 4, 16] {
        let mut player = Runtime::new(Bank::load(&bytes).unwrap());
        for slot in 0..voices {
            player
                .queue(&Event {
                    frame: 0,
                    command: Command::Play {
                        slot,
                        asset: format!("motor{}", slot % 8),
                        gain: 5,
                        pan: 0,
                    },
                })
                .unwrap();
        }
        let mut pcm = [0; 256];
        let mut times = Vec::with_capacity(20000);
        for i in 0..20100 {
            let start = Instant::now();
            player.pull(black_box(&mut pcm)).unwrap();
            let elapsed = start.elapsed().as_nanos();
            if i >= 100 {
                times.push(elapsed);
            }
            black_box(&pcm);
        }
        times.sort_unstable();
        println!(
            "{voices} voices, 128 frames, p50/p95/p99/max ns: {} {} {} {}",
            times[9999], times[18999], times[19799], times[19999]
        );
    }
}
