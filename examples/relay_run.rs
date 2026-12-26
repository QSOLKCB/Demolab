//! Play Relay Run in a terminal. Device-independent audio goes to stdout
//! (raw stereo PCM16LE), the terminal and score go to stderr.
use demolab_core::{
    cartridge::{Bank, Command, Event, EventLog, Runtime, LOG_FORMAT},
    compact, MAX_INPUT, TICK,
};
use serde::Deserialize;
use std::{
    fs::File,
    io::{self, BufRead, Read, Write},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

#[derive(Deserialize)]
struct Course {
    gates: Vec<i32>,
    demo: Vec<i32>,
    first: u32,
    interval: u32,
    lead: u32,
    finish: u32,
    ticks: u32,
}
fn draw(course: &Course, tick: u32, lane: i32, cells: u32) {
    let mut screen = format!(
        "\x1b[H\x1b[2J RELAY RUN    {cells:02}/12    {:.1} s\n A / S / D + Enter to steer\n",
        tick as f64 / 60.
    );
    for row in (0..=10).rev() {
        let mut lanes = [' '; 3];
        for (i, x) in course.gates.iter().enumerate() {
            let gate = course.first + i as u32 * course.interval;
            if gate >= tick && (gate - tick) / 8 == row {
                lanes = ['X'; 3];
                lanes[(*x + 1) as usize] = '*';
            }
        }
        if row == 0 {
            lanes[(lane + 1) as usize] = '^';
        }
        screen.push_str(&format!(
            "   |   {}   :   {}   :   {}   |\n",
            lanes[0], lanes[1], lanes[2]
        ));
    }
    eprint!("{screen}");
}
fn play(slot: usize, id: &str, gain: u32, pan: i32) -> Command {
    Command::Play {
        slot,
        asset: id.into(),
        gain,
        pan,
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let path = args
        .next()
        .ok_or("usage: relay_run BANK [--demo] [--log NEW.json]")?;
    let mut auto = false;
    let mut log_path = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--demo" => auto = true,
            "--log" => log_path = Some(args.next().ok_or("missing log path")?),
            _ => return Err("unknown argument".into()),
        }
    }
    use std::io::IsTerminal;
    if io::stdout().is_terminal() {
        return Err("pipe stdout to aplay -q -t raw -f S16_LE -r 48000 -c 2 or a file".into());
    }
    let mut bytes = Vec::new();
    File::open(path)?
        .take(MAX_INPUT as u64 + 1)
        .read_to_end(&mut bytes)?;
    let bank = Bank::load(&bytes).map_err(|e| e.message)?;
    let course: Course = serde_json::from_str(include_str!("relay-course.json"))?;
    let mut log = EventLog {
        format: LOG_FORMAT.into(),
        bank_sha256: bank.sha256().into(),
        frames: course.ticks * TICK,
        events: Vec::new(),
    };
    let mut player = Runtime::new(bank);
    let (tx, rx) = mpsc::channel();
    if !auto {
        thread::spawn(move || {
            for line in io::stdin().lock().lines().map_while(Result::ok) {
                let x = match line.trim().to_ascii_lowercase().as_str() {
                    "a" => -1,
                    "s" => 0,
                    "d" => 1,
                    _ => continue,
                };
                if tx.send(x).is_err() {
                    break;
                }
            }
        });
    }
    let mut lane = 0;
    let mut cells = 0;
    let mut out = io::stdout().lock();
    let mut samples = [0i16; TICK as usize * 2];
    let mut raw = [0u8; TICK as usize * 4];
    let start = Instant::now();
    for tick in 0..course.ticks {
        let mut emit = |command| -> Result<(), String> {
            let event = Event {
                frame: player.frame(),
                command,
            };
            player.queue(&event).map_err(|e| e.message)?;
            log.events.push(event);
            Ok(())
        };
        if tick == 0 {
            emit(play(0, "motor", 48, 0))?;
            emit(play(1, "score", 46, 0))?;
            emit(play(2, "ready", 85, 0))?;
        }
        let mut next = lane;
        if tick < course.finish {
            if auto {
                for (i, &x) in course.demo.iter().enumerate() {
                    if tick + course.lead == course.first + i as u32 * course.interval {
                        next = x;
                    }
                }
            } else if let Some(x) = rx.try_iter().last() {
                next = x;
            }
        }
        if lane != next {
            lane = next;
            emit(Command::Set {
                slot: 0,
                gain: 48,
                pan: lane * 65,
            })?;
        }
        for (i, &gate) in course.gates.iter().enumerate() {
            if tick == course.first + i as u32 * course.interval {
                let hit = gate == lane;
                cells += u32::from(hit);
                emit(play(3, if hit { "cell" } else { "crash" }, 72, lane * 50))?;
            }
        }
        if tick == course.finish {
            emit(Command::StopAll {})?;
            emit(play(2, "finish", 88, 0))?;
        }
        if !auto && tick % 4 == 0 {
            draw(&course, tick, lane, cells);
        }
        player.pull(&mut samples).map_err(|e| e.message)?;
        for (dst, s) in raw.chunks_exact_mut(2).zip(samples) {
            dst.copy_from_slice(&s.to_le_bytes());
        }
        out.write_all(&raw)?;
        if !auto {
            let deadline = start + Duration::from_micros(u64::from(tick + 1) * 1_000_000 / 60);
            thread::sleep(deadline.saturating_duration_since(Instant::now()));
        }
    }
    out.flush()?;
    if let Some(path) = log_path {
        File::create_new(path)?.write_all(&compact(&log))?;
    }
    eprintln!("Relay Run · {cells}/12 · {}", player.stats());
    Ok(())
}
