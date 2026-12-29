//! Offline wall-clock observations. No audio device or file IO in timed pulls.
use demolab_core::cartridge::{demo, Bank, Command, Event, Runtime};
use std::{hint::black_box, time::Instant};

fn main() {
    let json_mode = std::env::args().nth(1).as_deref() == Some("--json");
    let mut rows = Vec::new();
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
    let median_reload = (times[5] + times[6]) as f64 / 2.;
    if !json_mode {
        println!(
            "8 aliases, first and warm median load us: {} {}",
            times[0], median_reload
        );
    }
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
        let over = times
            .iter()
            .filter(|&&ns| ns * 48000 > 128 * 1_000_000_000)
            .count();
        if json_mode {
            rows.push(serde_json::json!({"voices":voices,"blocks":times.len(),
                "p50_ns":times[9999],"p95_ns":times[18999],"p99_ns":times[19799],
                "max_ns":times[19999],"over_block_duration":over}));
        } else {
            println!(
                "{voices} voices, 128 frames, p50/p95/p99/max ns: {} {} {} {}",
                times[9999], times[18999], times[19799], times[19999]
            );
        }
    }
    if json_mode {
        println!(
            "{}",
            serde_json::json!({"rate":48000,"frames":128,"aliases":8,
            "first_load_us":times[0],"median_reload_us":median_reload,
            "pull":rows})
        );
    }
}
