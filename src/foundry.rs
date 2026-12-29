//! Layered game effects. A preset expands to ordinary editable layers.
//! Envelope coordinates are integer percentages so a patch can be retimed.
use crate::model::{Event, Source};
use crate::{valid_id, Error, Recipe, Result, Sound, RATE};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NoisePatch {
    Footstep,
    Engine,
    Blaster,
    Impact,
    Rain,
    Wind,
    Thunder,
    Machinery,
    Turbine,
    Hail,
    Press,
    Shatter,
    Reactor,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Surface {
    #[default]
    Concrete,
    Gravel,
    Metal,
    Wood,
    Snow,
    Water,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Wave {
    Tone,
    Triangle,
    Motor,
    Noise,
    Grit,
    Drops,
    Sine,
    BandSaw,
    BandSquare,
    BandTriangle,
    BandMotor,
    Particles,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layer {
    pub id: String,
    pub source: Wave,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub particles: Option<Particles>,
    pub hz: u32,
    pub end_hz: Option<u32>,
    pub level: u32,
    #[serde(default)]
    pub pan: i32,
    #[serde(default)]
    pub pulse_hz: u32,
    #[serde(default)]
    pub start_pct: u32,
    #[serde(default = "full")]
    pub span_pct: u32,
    #[serde(default)]
    pub attack_pct: u32,
    #[serde(default)]
    pub release_pct: u32,
}
fn full() -> u32 {
    100
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Noise {
    pub patch: NoisePatch,
    pub duration_ms: Option<u32>,
    pub surface: Option<Surface>,
    pub throttle: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drive: Option<Drive>,
    #[serde(default)]
    pub variation: u32,
    #[serde(default)]
    pub layers: Vec<Layer>,
}

mod particles;
pub use particles::Particles;
mod drive;
pub use drive::{Drive, DriveMode, DrivePoint, EngineVoice};

impl NoisePatch {
    fn duration(self) -> u32 {
        use NoisePatch::*;
        match self {
            Footstep => 280,
            Engine => 2000,
            Blaster => 410,
            Impact => 640,
            Rain | Wind => 4000,
            Thunder => 2800,
            Machinery | Turbine => 2000,
            Hail | Reactor => 4000,
            Shatter => 1100,
            Press => 850,
        }
    }
    fn motor(self) -> bool {
        matches!(self, Self::Engine | Self::Turbine)
    }
    fn looped(self) -> bool {
        matches!(
            self,
            Self::Engine
                | Self::Machinery
                | Self::Rain
                | Self::Wind
                | Self::Hail
                | Self::Reactor
                | Self::Turbine
        )
    }
}
pub fn patches() -> Value {
    use NoisePatch::*;
    let list: Vec<_> = [
        Footstep, Engine, Blaster, Impact, Rain, Wind, Thunder, Machinery, Turbine, Hail, Press,
        Shatter, Reactor,
    ]
    .iter()
    .map(|p| json!({"id":p,"duration_ms":p.duration(),"looped":p.looped(),"motor":p.motor()}))
    .collect();
    json!({"patches":list,"surfaces":["concrete","gravel","metal","wood","water","snow"],
        "sources":["tone","triangle","motor","noise","grit","drops","sine","band_saw","band_square","band_triangle","band_motor","particles"],
        "particles":Particles::default(),
        "max_layers":8,"max_variants":32,"default_throttle":40,"drive":{"modes":["direct","continuous"],"max_points":512,"max_ramp_ms":100}})
}

// A hit has a timed gate and optional sweep. A bed wraps over the entire cue.
fn hit(id: &str, source: Wave, level: u32, hz: [u32; 2], gate: [u32; 4], pan: i32) -> Layer {
    let [start_pct, span_pct, attack_pct, release_pct] = gate;
    Layer {
        id: id.into(),
        source,
        level,
        hz: hz[0],
        end_hz: Some(hz[1]),
        particles: None,
        pan,
        pulse_hz: 0,
        start_pct,
        span_pct,
        attack_pct,
        release_pct,
    }
}
fn bed(id: &str, source: Wave, level: u32, hz: u32, pulse_hz: u32, pan: i32) -> Layer {
    Layer {
        id: id.into(),
        source,
        level,
        hz,
        end_hz: None,
        particles: None,
        pan,
        pulse_hz,
        start_pct: 0,
        span_pct: 100,
        attack_pct: 0,
        release_pct: 0,
    }
}

fn grains(mut layer: Layer, density: u32, decay_ms: u32, scatter: u32, hardness: u32) -> Layer {
    layer.particles = Some(Particles {
        density,
        decay_ms,
        scatter,
        hardness,
    });
    layer
}
impl Noise {
    pub fn duration(&self) -> u32 {
        self.duration_ms.unwrap_or_else(|| self.patch.duration())
    }
    pub(crate) fn expand(&mut self) {
        if self.layers.is_empty() {
            self.layers = self.defaults();
        }
        for layer in &mut self.layers {
            if matches!(layer.source, Wave::Particles) {
                layer.particles.get_or_insert_with(Particles::default);
            }
        }
    }
    fn defaults(&self) -> Vec<Layer> {
        use NoisePatch::*;
        use Wave::Noise as Air;
        use Wave::{Drops, Grit, Motor, Tone, Triangle};
        match self.patch {
            Footstep => {
                let mut layers = vec![
                    hit("heel", Tone, 47, [142, 47], [0, 57, 3, 97], 0),
                    hit("sole", Air, 42, [1130, 175], [3, 73, 4, 96], 0),
                ];
                match self.surface.unwrap_or_default() {
                    Surface::Concrete => {
                        layers.push(hit("scuff", Grit, 24, [5300, 2100], [24, 76, 12, 88], 10))
                    }
                    Surface::Gravel => {
                        layers.push(hit("stones", Drops, 47, [4800, 1100], [0, 93, 2, 96], -23));
                        layers.push(hit("grind", Grit, 42, [2350, 810], [28, 72, 10, 90], 24));
                    }
                    Surface::Metal => {
                        layers.push(hit("plate", Tone, 24, [676, 665], [1, 99, 1, 99], -13));
                        layers.push(hit("ring", Tone, 14, [1540, 1539], [3, 83, 1, 99], 17));
                    }
                    Surface::Water => {
                        layers.push(grains(
                            hit(
                                "splash",
                                Wave::Particles,
                                66,
                                [850, 1750],
                                [1, 99, 3, 82],
                                -19,
                            ),
                            76,
                            21,
                            96,
                            20,
                        ));
                        layers.push(hit("wash", Air, 28, [4200, 820], [13, 87, 8, 92], 24));
                    }
                    Surface::Snow => {
                        layers.push(grains(
                            hit(
                                "crystals",
                                Wave::Particles,
                                64,
                                [3100, 920],
                                [1, 94, 6, 78],
                                16,
                            ),
                            94,
                            12,
                            85,
                            55,
                        ));
                        layers.push(hit("crush", Grit, 36, [4400, 1100], [4, 85, 16, 84], -12));
                    }
                    Surface::Wood => {
                        layers.push(hit("knock", Triangle, 34, [380, 217], [4, 70, 2, 98], 12));
                        layers.push(hit("creak", Tone, 15, [530, 300], [32, 68, 23, 77], -10));
                    }
                }
                layers
            }
            Turbine => vec![
                bed("rotor", Wave::BandMotor, 23, 49, 0, 0),
                bed("compressor", Wave::Sine, 12, 338, 3, -16),
                bed("blades", Wave::Sine, 7, 683, 6, 15),
                bed("jet", Air, 34, 1640, 0, -12),
                bed("wake", Air, 24, 710, 2, 22),
            ],
            Hail => vec![
                grains(
                    bed("roof", Wave::Particles, 72, 780, 0, -63),
                    47,
                    34,
                    93,
                    69,
                ),
                grains(
                    bed("glass", Wave::Particles, 61, 1520, 0, 68),
                    36,
                    37,
                    95,
                    36,
                ),
                bed("squall", Air, 16, 2700, 1, -24),
                bed("spray", Air, 14, 6800, 0, 27),
            ],
            Press => vec![
                hit("ram", Air, 36, [3800, 830], [0, 41, 24, 70], -23),
                hit("weight", Wave::Sine, 48, [173, 38], [29, 48, 1, 99], 0),
                hit("plate", Wave::Sine, 21, [640, 620], [29, 71, 1, 99], 12),
                grains(
                    hit(
                        "rattle",
                        Wave::Particles,
                        53,
                        [980, 380],
                        [30, 62, 2, 96],
                        29,
                    ),
                    68,
                    23,
                    75,
                    70,
                ),
                hit("vent", Air, 21, [4600, 1800], [58, 42, 4, 96], -21),
            ],
            Shatter => vec![
                grains(
                    hit(
                        "shards",
                        Wave::Particles,
                        83,
                        [2800, 1480],
                        [0, 97, 1, 93],
                        -33,
                    ),
                    56,
                    29,
                    89,
                    68,
                ),
                grains(
                    hit(
                        "slivers",
                        Wave::Particles,
                        78,
                        [3900, 1800],
                        [4, 96, 3, 84],
                        42,
                    ),
                    33,
                    54,
                    96,
                    46,
                ),
                hit("fracture", Grit, 48, [8900, 1400], [0, 11, 2, 98], 0),
                hit("body", Wave::Sine, 27, [370, 89], [0, 19, 1, 99], 0),
            ],
            Reactor => vec![
                bed("core", Wave::Sine, 26, 64, 2, 0),
                bed("flux", Wave::BandTriangle, 18, 129, 3, 17),
                bed("coolant", Air, 22, 670, 1, -23),
                grains(
                    bed("discharge", Wave::Particles, 46, 2110, 0, 44),
                    11,
                    110,
                    88,
                    73,
                ),
                grains(
                    bed("relay", Wave::Particles, 38, 932, 0, -48),
                    7,
                    148,
                    63,
                    30,
                ),
            ],
            Engine => vec![
                bed("exhaust", Motor, 49, 32, 0, -9),
                bed("block", Triangle, 24, 64, 0, 8),
                bed("intake", Wave::Noise, 22, 490, 16, 14),
                bed("whine", Tone, 9, 256, 0, 6),
            ],
            Blaster => vec![
                hit("crack", Grit, 44, [8600, 1450], [0, 22, 1, 99], 0),
                hit("arc", Triangle, 44, [1340, 61], [0, 70, 1, 99], 0),
                hit("recoil", Tone, 40, [130, 38], [2, 98, 2, 98], 0),
            ],
            Impact => vec![
                hit("strike", Air, 54, [7700, 420], [0, 23, 1, 99], 0),
                hit("mass", Tone, 49, [160, 41], [0, 54, 1, 99], 0),
                hit("debris", Drops, 45, [3250, 250], [9, 91, 2, 98], -28),
                hit("ring", Tone, 19, [630, 586], [1, 94, 1, 99], 24),
            ],
            Rain => vec![
                bed("sheet", Air, 26, 5800, 0, -40),
                bed("mist", Air, 22, 9200, 0, 46),
                bed("drops", Drops, 52, 3750, 0, -68),
                bed("roof", Drops, 46, 1930, 0, 72),
            ],
            Wind => vec![
                bed("gust", Air, 53, 390, 1, -24),
                bed("air", Air, 32, 1260, 2, 34),
                bed("wire", Tone, 8, 338, 1, 13),
            ],
            Thunder => vec![
                hit("split", Grit, 55, [6800, 115], [0, 13, 1, 99], -8),
                hit("boom", Air, 63, [320, 38], [1, 86, 3, 97], 0),
                hit("echo", Air, 46, [194, 51], [12, 88, 16, 84], 60),
                hit("roll", Air, 39, [134, 28], [19, 80, 21, 79], -56),
            ],
            Machinery => vec![
                bed("shaft", Motor, 36, 57, 3, 0),
                bed("teeth", Grit, 37, 1320, 13, 25),
                bed("belt", Triangle, 20, 285, 3, -24),
                bed("bearing", Tone, 12, 1197, 6, 12),
            ],
        }
    }
}

// Per-layer independent streams. Neither changing cue order nor muting a
// different layer changes the random sequence or phase of a retained layer.
fn scramble(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846ca68b);
    x ^ (x >> 16)
}
fn stream(seed: u32, variation: u32, id: &str) -> u32 {
    let name = id.bytes().fold(2166136261u32, |x, b| {
        (x ^ u32::from(b)).wrapping_mul(16777619)
    });
    scramble(name ^ seed ^ variation.wrapping_mul(0x9e3779b9))
}

#[derive(Debug, Serialize)]
pub(crate) struct LayerEvent {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) particles: Option<particles::Cloud>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) spectrum: Option<crate::oscillator::Spectrum>,
    id: String,
    source: Wave,
    seed: u32,
    variation: u32,
    hz: u32,
    end_hz: u32,
    level: u32,
    pub pan: i32,
    attack_frames: u32,
    release_frames: u32,
    cycles: Option<u32>,
    pulse_cycles: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    base: Option<drive::Base>,
}
fn cycles(hz: u32, frames: u32) -> u32 {
    if hz == 0 {
        return 0;
    }
    ((u64::from(hz) * u64::from(frames) + 24000) / u64::from(RATE)).max(1) as u32
}
pub(crate) fn sequence(
    sound: &Noise,
    path: &str,
    start: u32,
    seed: u32,
    events: &mut Vec<Event>,
) -> Result<u32> {
    let bad = |key: &str, message: &str| Error::new("noise", format!("{path}.{key}"), message);
    let duration = sound.duration();
    let looped = sound.patch.looped();
    if !(20..=12000).contains(&duration) || (looped && duration < 250) {
        return Err(bad(
            "duration_ms",
            "expected 20–12000 ms, at least 250 ms for loops",
        ));
    }
    if sound.surface.is_some() && sound.patch != NoisePatch::Footstep {
        return Err(bad("surface", "only valid for footstep"));
    }
    if sound
        .throttle
        .is_some_and(|x| !sound.patch.motor() || x > 100)
    {
        return Err(bad(
            "throttle",
            "only valid for engine or turbine, expected 0–100",
        ));
    }
    let total = duration * 48;
    if let Some(d) = &sound.drive {
        if !sound.patch.motor() {
            return Err(bad("drive", "requires engine or turbine"));
        }
        d.validate(total, path)?;
    }
    let mut spec = sound.clone();
    spec.expand();
    if spec.layers.len() > 8 {
        return Err(bad("layers", "expected at most 8 layers"));
    }
    let mut ids = BTreeSet::new();
    for (i, l) in spec.layers.iter().enumerate() {
        let err = |key: &str, msg: &str| bad(&format!("layers[{i}].{key}"), msg);
        if !valid_id(&l.id) || !ids.insert(&l.id) {
            return Err(err("id", "use a unique layer identifier"));
        }
        if l.level > 100 {
            return Err(err("level", "expected 0–100"));
        }
        if !(-100..=100).contains(&l.pan) {
            return Err(err("pan", "expected -100 to 100"));
        }
        if !(10..=10000).contains(&l.hz) {
            return Err(err("hz", "expected 10–10000 Hz"));
        }
        if l.end_hz.is_some_and(|x| !(10..=10000).contains(&x)) {
            return Err(err("end_hz", "expected 10–10000 Hz or null"));
        }
        if l.pulse_hz > 200 {
            return Err(err("pulse_hz", "expected 0–200 Hz"));
        }
        if l.start_pct > 99 {
            return Err(err("start_pct", "expected 0–99"));
        }
        if !(1..=100 - l.start_pct).contains(&l.span_pct) {
            return Err(err("span_pct", "layer exceeds cue"));
        }
        if l.attack_pct > 99 || (!looped && l.attack_pct == 0) || (looped && l.attack_pct != 0) {
            return Err(err("attack_pct", "use 0 for loops or 1–99 for one-shots"));
        }
        if l.release_pct > 100 - l.attack_pct
            || (!looped && l.release_pct == 0)
            || (looped && l.release_pct != 0)
        {
            return Err(err(
                "release_pct",
                "use 0 for loops or 1–99 for one-shots, attack + release at most 100",
            ));
        }
        if looped {
            if l.start_pct != 0 {
                return Err(err("start_pct", "loop layers must start at zero"));
            }
            if l.span_pct != 100 {
                return Err(err("span_pct", "loop layers must cover the whole cue"));
            }
            if l.end_hz.unwrap_or(l.hz) != l.hz {
                return Err(err("end_hz", "loop layers need a constant rate"));
            }
        }
        if l.particles.is_some() && !matches!(l.source, Wave::Particles) {
            return Err(err("particles", "requires particles source"));
        }
        if matches!(l.source, Wave::Particles) {
            if sound.drive.is_some() {
                return Err(err(
                    "source",
                    "particles require a steady patch without drive",
                ));
            }
            if let Some((field, msg)) = l.particles.unwrap_or_default().invalid() {
                return Err(err(field, msg));
            }
        }
        let offset = total * l.start_pct / 100;
        let frames = total * (l.start_pct + l.span_pct) / 100 - offset;
        let key = stream(seed, sound.variation, &l.id);
        let engine = sound.patch.motor();
        let throttle = sound.throttle.unwrap_or(40);
        let scale = if engine {
            100 + throttle * 4
        } else if looped {
            100
        } else {
            94 + key % 13
        };
        let tune = |hz: u32| (hz * scale / 100).min(16000);
        let hz = tune(l.hz);
        let end_hz = tune(l.end_hz.unwrap_or(l.hz));
        let particles = matches!(l.source, Wave::Particles).then(|| {
            particles::Cloud::new(l.particles.unwrap_or_default(), key, frames, hz, end_hz)
        });
        let level = if engine {
            l.level * (70 + throttle * 30 / 100) / 100
        } else {
            l.level
        };
        events.push(Event {
            at: start + offset,
            frames,
            source: Source::Layer(LayerEvent {
                spectrum: crate::oscillator::Spectrum::layer(l.source),
                id: l.id.clone(),
                base: sound.drive.as_ref().map(|_| drive::Base::from(l)),
                source: l.source,
                seed: key,
                variation: sound.variation,
                hz,
                end_hz,
                level,
                pan: l.pan,
                attack_frames: if looped {
                    0
                } else {
                    (frames * l.attack_pct / 100).max(1)
                },
                release_frames: if looped {
                    0
                } else {
                    (frames * l.release_pct / 100).max(1)
                },
                cycles: looped.then(|| {
                    particles
                        .as_ref()
                        .map_or_else(|| cycles(hz, frames), |c| c.count)
                }),
                particles,
                pulse_cycles: cycles(if engine { tune(l.pulse_hz) } else { l.pulse_hz }, frames),
            }),
        });
    }
    events.sort_by(|a, b| a.at.cmp(&b.at));
    Ok(total)
}

// Q16 phase and knot index. For beds, the point after the last sample is
// exactly knot zero. Interpolate through the seam, including random sources.
fn position(t: u32, frames: u32, cycles: u32) -> (u32, u32) {
    let p = u64::from(t) * u64::from(cycles);
    let n = u64::from(frames);
    (((p / n) as u32) % cycles, ((p % n) * 65536 / n) as u32)
}
fn triangle(phase: u32) -> i32 {
    32767 - 2 * ((phase & 65535) as i32 - 32768).abs()
}
fn tone(phase: u32) -> i32 {
    let x = (phase & 32767) as i32;
    let y = x * (32768 - x) / 8192;
    if phase & 32768 == 0 {
        y
    } else {
        -y
    }
}
fn point(kind: Wave, key: u32, k: u32) -> i32 {
    let n = scramble(key.wrapping_add(k));
    let v = (n >> 16) as i32 - 32768;
    match kind {
        Wave::Drops if n & 31 != 0 => 0,
        Wave::Grit if n & 3 == 0 => 0,
        _ => v,
    }
}
impl LayerEvent {
    pub fn sample(&self, t: u32, n: u32, phase: &mut u64) -> i32 {
        let mut value = if let Some(cloud) = &self.particles {
            cloud.sample(t, n, self.cycles.is_some())
        } else if let Some(bank) = &self.spectrum {
            let (p, step) = if let Some(count) = self.cycles {
                let numerator = u64::from(count) << 32;
                let n = u64::from(n);
                let pos = (u64::from(t) * u64::from(count)) % n;
                (((pos << 32) / n) as u32, (numerator / n) as u32)
            } else {
                let hz = (u64::from(self.hz) * u64::from(n - t)
                    + u64::from(self.end_hz) * u64::from(t))
                    * 65536
                    / u64::from(n);
                let step = (hz * 65536 / u64::from(RATE)) as u32;
                let p = *phase as u32;
                *phase = u64::from(p.wrapping_add(step));
                (p, step)
            };
            bank.sample(p.wrapping_add(self.seed << 16), step)
        } else {
            let (k, p) = if let Some(count) = self.cycles {
                position(t, n, count)
            } else {
                let hz = (u64::from(self.hz) * u64::from(n - t)
                    + u64::from(self.end_hz) * u64::from(t))
                    / u64::from(n);
                let pos = *phase;
                *phase += hz * 65536 / u64::from(RATE);
                ((pos >> 16) as u32, (pos & 65535) as u32)
            };
            self.wave(k, p, self.cycles)
        };
        if self.pulse_cycles > 0 {
            let (_, phase) = position(t, n, self.pulse_cycles);
            value = self.modulate(value, phase);
        }
        if self.cycles.is_none() {
            let attack = t.min(self.attack_frames) * 1024 / self.attack_frames;
            let release = (n - 1 - t).min(self.release_frames) * 1024 / self.release_frames;
            let env = attack.min(release) as i32;
            value = value * env / 1024 * env / 1024;
        }
        value * self.level as i32 / 100
    }
    fn modulate(&self, value: i32, phase: u32) -> i32 {
        value * (40000 + tone(phase + (self.seed >> 16)) * 3 / 4) / 65536
    }
    fn wave(&self, k: u32, p: u32, count: Option<u32>) -> i32 {
        let angle = p + (self.seed & 65535);
        match self.source {
            Wave::Tone => tone(angle),
            Wave::Triangle => triangle(angle),
            Wave::Motor => (5 * tone(angle) + 3 * tone(2 * angle) + 2 * triangle(3 * angle)) / 10,
            kind => {
                let next = if count == Some(k + 1) { 0 } else { k + 1 };
                let a = point(kind, self.seed, k);
                let b = point(kind, self.seed, next);
                let x = if matches!(kind, Wave::Grit) {
                    p.min(16384) * 4
                } else {
                    p
                };
                a + ((b - a) * (x as i32 / 4)) / 16384
            }
        }
    }
}

/// Expand a single recipe to ready-to-submit JSON Lines render jobs.
pub fn variants(r: &Recipe, count: u32) -> Result<Vec<Value>> {
    if !(1..=32).contains(&count) {
        return Err(Error::new("range", "count", "expected 1–32 variants"));
    }
    crate::plan(r)?;
    let [cue] = r.cues.as_slice() else {
        return Err(Error::new("noise", "cues", "choose one Noise Foundry cue"));
    };
    let Sound::Noise(s) = &cue.sound else {
        return Err(Error::new("noise", "cues[0].sound", "expected a noise cue"));
    };
    let prefix = match s.patch {
        NoisePatch::Footstep => format!(
            "footstep-{}",
            json!(s.surface.unwrap_or_default()).as_str().unwrap()
        ),
        NoisePatch::Turbine => format!("turbine-{:03}", s.throttle.unwrap_or(40)),
        NoisePatch::Engine => format!("engine-{:03}", s.throttle.unwrap_or(40)),
        p => json!(p).as_str().unwrap().to_owned(),
    };
    let mut jobs = Vec::new();
    for i in 0..count {
        let variation = s
            .variation
            .checked_add(i)
            .ok_or_else(|| Error::new("range", "count", "variation exceeds u32"))?;
        let mut recipe = r.clone();
        if let Sound::Noise(v) = &mut recipe.cues[0].sound {
            v.variation = variation;
        }
        let id = format!("{prefix}-v{variation:04}");
        jobs.push(json!({"op":"render","id":id,"recipe":recipe}));
    }
    Ok(jobs)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_periodic_layer_repeats_at_the_boundary_without_a_fade() {
        for patch in [
            NoisePatch::Engine,
            NoisePatch::Machinery,
            NoisePatch::Rain,
            NoisePatch::Wind,
            NoisePatch::Hail,
            NoisePatch::Reactor,
            NoisePatch::Turbine,
        ] {
            for duration in [250, 1337, 12000] {
                let sound = Noise {
                    patch,
                    duration_ms: Some(duration),
                    surface: None,
                    throttle: None,
                    drive: None,
                    variation: 17,
                    layers: vec![],
                };
                let mut events = Vec::new();
                let n = sequence(&sound, "sound", 0, 91, &mut events).unwrap();
                for e in events {
                    let Source::Layer(layer) = e.source else {
                        panic!()
                    };
                    for t in 0..128 {
                        assert_eq!(layer.sample(t, n, &mut 0), layer.sample(n + t, n, &mut 0));
                    }
                    assert_eq!(
                        layer.sample(n - 1, n, &mut 0),
                        layer.sample(2 * n - 1, n, &mut 0)
                    );
                }
            }
        }
    }
}
