//! Signed integer oscillators, envelopes and bus mixer. All deliberate wrapping
//! is confined to phase, hashing and the pseudo-random stream.
use crate::model::{Event, Instrument, Patch, Plan, Source};
use crate::{Error, Result, RATE};
pub(crate) struct Stream(pub u32);
impl Stream {
    fn next(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        self.0
    }
    pub fn pick(&mut self, n: usize) -> usize {
        (self.next() >> 8) as usize % n
    }
    pub(crate) fn noise(&mut self) -> i32 {
        (self.next() >> 16) as i32 - 32768
    }
}
pub(crate) fn triangle(age: u32, hz: u32) -> i32 {
    tri((u64::from(age) * u64::from(hz) * 65536 / u64::from(RATE)) as u32)
}
fn tri(p: u32) -> i32 {
    32767 - 2 * ((p & 65535) as i32 - 32768).abs()
}
fn pulse(p: u32, duty: u32) -> i32 {
    if p & 65535 < duty {
        32767
    } else {
        -32767
    }
}
fn phase_step(hz: u32) -> u32 {
    hz * 65536 / RATE
}
pub(crate) fn note_step(m: u32) -> u32 {
    // Equal temperament, 32-bit phase advance per frame, MIDI 24..=99.
    const TABLE: [u32; 76] = [
        2926232, 3100235, 3284585, 3479896, 3686822, 3906052, 4138318, 4384395, 4645104, 4921317,
        5213953, 5523991, 5852465, 6200470, 6569170, 6959793, 7373644, 7812103, 8276635, 8768789,
        9290209, 9842633, 10427907, 11047982, 11704930, 12400941, 13138339, 13919586, 14747287,
        15624207, 16553270, 17537579, 18580418, 19685267, 20855814, 22095965, 23409859, 24801882,
        26276679, 27839171, 29494575, 31248413, 33106541, 35075158, 37160835, 39370534, 41711627,
        44191930, 46819719, 49603764, 52553357, 55678342, 58989149, 62496826, 66213081, 70150316,
        74321671, 78741067, 83423255, 88383859, 93639437, 99207528, 105106715, 111356685,
        117978298, 124993653, 132426162, 140300631, 148643341, 157482134, 166846509, 176767719,
        187278874, 198415056, 210213429, 222713370,
    ];
    TABLE[(m - 24) as usize]
}
fn note(inst: Instrument, m: u32, t: u32, n: u32, noise: i32, phase: &mut u32) -> (i32, i32) {
    use Instrument::*;
    let p = t.wrapping_mul(note_step(m)) >> 16;
    let d = |ms: u32| {
        let len = n.min(ms * 48);
        (len.saturating_sub(t) * 1024 / len) as i32
    };
    match inst {
        Bass => ((pulse(p, 25600) + tri(p) * 2) / 12, 0),
        Pulse => ((pulse(p, 16384) * 7 + tri(p) * 3) / 65, 24),
        Pad => (
            (tri(p) + tri(t.wrapping_mul(note_step(m) + 1200000) >> 16)) / 14,
            25,
        ),
        Pluck => ((tri(p) + tri(2 * p) / 2 + noise / 16) * d(260) / 5000, 15),
        Arp => (tri(p) * d(170) / 7100, -32),
        Kick => {
            let hz = 46 + ((d(55) * d(55)) as u32 / 6200);
            *phase = phase.wrapping_add(phase_step(hz));
            ((tri(*phase) + noise / 24) * d(230) / 2700, 0)
        }
        Snare => ((noise / 2 + triangle(t, 174) / 4) * d(145) / 2600, -8),
        Hat => (noise * d(62) / 9500, 20),
    }
}
fn effect(
    patch: Patch,
    tone: u32,
    t: u32,
    n: u32,
    noise: i32,
    phase: &mut u32,
    low: &mut i32,
) -> i32 {
    use Patch::*;
    let u = (u64::from(t) * 1024 / u64::from(n)) as i32;
    let inv = 1024 - u;
    *low += (noise - *low) / 10;
    let hz = match patch {
        Laser => 100 + inv * inv / 615,
        Explosion => 38 + inv * inv / 16384,
        Pickup => [523, 659, 784, 1047][(u / 256) as usize],
        Siren => 620 + ((t % 28800) as i32 - 14400).abs() / 28,
        Lock => {
            if u < 320 {
                880
            } else {
                1320
            }
        }
        Ignition => 50 + u * u / 800,
        Hit => 62 + inv * inv / 3500,
        Jump => 230 + u * 5 / 6,
    };
    *phase = phase.wrapping_add(phase_step(hz as u32 * tone / 100));
    let tonal = tri(*phase);
    match patch {
        Laser => (tonal + noise / 12) * inv / 1550,
        Explosion => (*low * 2 + tonal / 3 + noise / 7) * inv / 1700,
        Pickup => (tonal + tri(2 * (*phase & 65535)) / 4) * (300 - u % 256) / 580,
        Siren => (tonal + pulse(*phase, 24000) / 4) / 3,
        Lock => {
            if u < 80 {
                (noise / 2 + tonal / 3) * (80 - u) / 80
            } else {
                tonal * inv / 2200
            }
        }
        Ignition => (tonal / 3 + *low + noise / 10) * (256 + u) / 1800,
        Hit => (tonal / 2 + noise / 3) * inv / 1300,
        Jump => (tonal + tri(2 * (*phase & 65535)) / 4) * inv / 1800,
    }
}

pub const BUSES: [&str; 3] = ["speech", "sfx", "music"];
pub struct Audio {
    pub samples: Vec<i16>,
    pub peak: u32,
    pub clipped: u32,
}
fn event_into(
    phrase: &mut crate::factory::Phrase,
    e: &Event,
    seed: u32,
    gain: u32,
    pan: i32,
    out: &mut [i32],
    track: &crate::model::Track,
) {
    if let Source::TrackerNote(note) = &e.source {
        return crate::tracker::render_note(
            note,
            track.tracker.as_ref().expect("compiled tracker timeline"),
            e,
            gain,
            pan,
            out,
        );
    }
    if let Source::Vocal(v) = e.source {
        if let Some(join) = v.transition {
            phrase.render(v, join, e, seed, track, out);
            return;
        }
    }
    let mut rng = Stream(seed);
    let mut throat = crate::factory::Throat::default();
    let (mut prev, mut low, mut phase) = (0, 0, 0u32);
    let n = e.frames;
    let mut layer_phase = 0u64;
    let attack = match e.source {
        Source::Note {
            instrument: Instrument::Pad,
            ..
        } => 960,
        Source::Note {
            instrument: Instrument::Kick,
            ..
        } => 24,
        Source::Phone { .. } | Source::Vocal(_) => 160,
        _ => 72,
    };
    let release = match e.source {
        Source::Note { .. } | Source::Stinger { .. } => n / 5,
        _ => 240,
    };
    for t in 0..n {
        let noise = rng.noise();
        let (s, offset) = match e.source {
            Source::TrackerNote(_) => unreachable!(),
            Source::Layer(ref l) => (l.sample(t, n, &mut layer_phase), l.pan),
            Source::Vocal(v) => (throat.sample(v, t, n, noise), 0),
            Source::Note { instrument, midi }
            | Source::Stinger {
                instrument, midi, ..
            } => note(instrument, midi, t, n, noise, &mut phase),
            Source::Phone { symbol, pitch } => {
                (crate::voice::sample(symbol, pitch, t, noise, prev), 0)
            }
            Source::Effect { patch, tone } => {
                (effect(patch, tone, t, n, noise, &mut phase, &mut low), 0)
            }
        };
        prev = noise;
        // Foundry events already carry their own envelope or periodic seam.
        let env = if matches!(e.source, Source::Layer(_)) {
            1024
        } else {
            (t.min(attack) * 1024 / attack).min((n - 1 - t).min(release) * 1024 / release)
        };
        let x = (i64::from(s) * i64::from(gain) * i64::from(env) / 102400) as i32;
        let x = match (&track.conductor, &e.source) {
            (Some(run), Source::Note { instrument, .. }) => run.scale(x, *instrument, e.at + t),
            (Some(run), Source::Stinger { .. }) => run
                .living
                .map_or(x, |mix| x * mix.stinger_gain as i32 / 100),
            _ => x,
        };
        let p = (pan + offset).clamp(-100, 100);
        let i = 2 * (e.at + t) as usize;
        out[i] += x * (100 - p.max(0)) / 100;
        out[i + 1] += x * (100 + p.min(0)) / 100;
    }
}
pub(crate) fn synth_track(track: &crate::model::Track, bus: &mut [i32]) {
    if let Some(drive) = &track.drive {
        let mut motor = crate::EngineVoice::new(track, drive);
        let start = track.at as usize * 2;
        for pair in bus[start..start + track.frames as usize * 2].chunks_exact_mut(2) {
            let [l, r] = motor.next_frame();
            pair[0] += l;
            pair[1] += r;
        }
        return;
    }
    let mut phrase = crate::factory::Phrase::default();
    for e in &track.events {
        // A lane mute or scheduling another cue cannot reseed existing hits.
        let salt = match e.source {
            Source::Note { instrument, .. } => instrument as u32 + 1,
            Source::Stinger { instrument, .. } => instrument as u32 + 101,
            _ => 0,
        };
        let seed = track.seed ^ (e.at - track.at).wrapping_mul(0x9e3779b9) ^ salt;
        event_into(&mut phrase, e, seed, track.gain, track.pan, bus, track);
    }
}
/// A stem retains its timing and headroom. Clipped stem samples are counted
/// even when cancellation would hide them in the master.
pub fn render(plan: &Plan, select: &str) -> Result<Audio> {
    Ok(render_with_meters(plan, select, false, false)?.0)
}
pub(crate) fn render_with_meters(
    plan: &Plan,
    select: &str,
    meters: bool,
    monitor: bool,
) -> Result<(Audio, Option<serde_json::Value>)> {
    if select != "mix" && !BUSES.contains(&select) {
        return Err(Error::new(
            "select",
            "select",
            "expected mix, speech, sfx or music",
        ));
    }
    if meters || monitor || plan.mixer.is_some() || plan.tracks.iter().any(|t| t.spatial.is_some())
    {
        let (audio, info) = crate::mixer::process(plan, select, monitor);
        return Ok((audio, Some(info)));
    }
    let n = plan.frames as usize * 2;
    let mut master = vec![0i32; n];
    let mut bus = vec![0i32; n];
    let mut clipped = 0;
    for label in BUSES {
        if select != "mix" && select != label {
            continue;
        }
        bus.fill(0);
        for track in plan.tracks.iter().filter(|t| t.bus == label) {
            synth_track(track, &mut bus);
        }
        for (x, y) in master.iter_mut().zip(bus.iter()) {
            let stem = (*y).clamp(-32768, 32767);
            if stem != *y {
                clipped += 1
            }
            *x += stem;
        }
    }
    let mut peak = 0;
    let samples = master
        .into_iter()
        .map(|x| {
            let y = x.clamp(-32768, 32767);
            if y != x {
                clipped += 1
            }
            peak = peak.max(y.unsigned_abs());
            y as i16
        })
        .collect();
    Ok((
        Audio {
            samples,
            peak,
            clipped,
        },
        None,
    ))
}
impl Audio {
    pub fn wav(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.samples.len() * 2 + 44);
        self.write_wav_header(&mut out);
        for s in &self.samples {
            out.extend(s.to_le_bytes());
        }
        out
    }
    pub(crate) fn write_wav_header(&self, out: &mut Vec<u8>) {
        let n = self.samples.len() as u32 * 2;
        out.extend(b"RIFF");
        out.extend((36 + n).to_le_bytes());
        out.extend(b"WAVEfmt ");
        for value in [16, 1 + (2 << 16), RATE, RATE * 4, 4 + (16 << 16)] {
            out.extend(value.to_le_bytes());
        }
        out.extend(b"data");
        out.extend(n.to_le_bytes());
    }
}
