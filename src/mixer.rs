//! Fixed-point post-synthesis desk. Every selection shares the same detector
//! inputs and limiter gain, so exported stems include the mix automation.
use crate::{model::Track, Audio, Error, Plan, Recipe, Result, BUSES};
mod master;
pub use master::Master;
mod propagation;
pub(crate) use propagation::Arrival;
pub use propagation::{Acoustics, Facing};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Bus {
    #[default]
    Speech,
    Sfx,
    Music,
}
impl Bus {
    pub fn name(self) -> &'static str {
        BUSES[self as usize]
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Spatial {
    pub x_cm: i32,
    pub z_cm: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<[i32; 2]>,
    pub occlusion: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub acoustics: Option<Acoustics>,
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Mixer {
    pub speech: Channel,
    pub sfx: Channel,
    pub music: Channel,
    pub sidechain: Sidechain,
    pub room: Room,
    pub tail_ms: u32,
    pub ceiling: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub master: Option<Master>,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Channel {
    pub gain: u32,
    pub pan: i32,
    pub mute: bool,
    pub highpass_hz: u32,
    pub lowpass_hz: u32,
    pub eq_db: [i32; 3],
    pub compressor: Compressor,
    pub send: u32,
    pub duck: u32,
}
impl Default for Channel {
    fn default() -> Self {
        Self {
            gain: 100,
            pan: 0,
            mute: false,
            highpass_hz: 0,
            lowpass_hz: 0,
            eq_db: [0; 3],
            compressor: Compressor::default(),
            send: 0,
            duck: 0,
        }
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Compressor {
    pub threshold: u32,
    pub ratio: u32,
    pub attack_ms: u32,
    pub release_ms: u32,
}
impl Default for Compressor {
    fn default() -> Self {
        Self {
            threshold: 8000,
            ratio: 1,
            attack_ms: 5,
            release_ms: 100,
        }
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Sidechain {
    pub key: Bus,
    pub threshold: u32,
    pub attack_ms: u32,
    pub hold_ms: u32,
    pub release_ms: u32,
}
impl Default for Sidechain {
    fn default() -> Self {
        Self {
            key: Bus::Speech,
            threshold: 600,
            attack_ms: 6,
            hold_ms: 85,
            release_ms: 180,
        }
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Room {
    pub size_ms: u32,
    pub feedback: u32,
    pub damping: u32,
}
impl Default for Room {
    fn default() -> Self {
        Self {
            size_ms: 32,
            feedback: 55,
            damping: 45,
        }
    }
}

pub fn mixer_info() -> Value {
    json!({"buses":BUSES,"presets":["neutral","indoor","outdoor","master"],"defaults":Mixer::default(),
        "master":Master::default(),
        "eq_bands":["low","mid","high"],"crossovers_hz":[250,3500],
        "coordinates":"centimetres, +x right, +z front",
        "acoustics":{"defaults":Acoustics::default(),"sound_cm_s":34300,"max_speed_cm_s":8575,"axes":["x","y","z"]},"level_unit":"PCM16",
        "order":["spatial","sum","highpass","lowpass","eq","compressor","fader","sidechain_key","room","duck","master","limiter"]})
}

pub fn mix(recipe: &Recipe, preset: &str) -> Result<Recipe> {
    let mut r = recipe.clone();
    let mut m = Mixer::default();
    match preset {
        "neutral" => {}
        "indoor" | "outdoor" | "master" => {
            let inside = preset != "outdoor";
            m.speech = Channel {
                gain: 120,
                highpass_hz: 95,
                eq_db: [-2, 2, 3],
                compressor: Compressor {
                    threshold: 5200,
                    ratio: 3,
                    ..Default::default()
                },
                send: if inside { 9 } else { 2 },
                ..Default::default()
            };
            m.sfx = Channel {
                gain: 90,
                duck: 38,
                lowpass_hz: if inside { 6800 } else { 16000 },
                send: if inside { 65 } else { 12 },
                compressor: Compressor {
                    threshold: 6500,
                    ratio: 4,
                    ..Default::default()
                },
                ..Default::default()
            };
            m.music = Channel {
                gain: 78,
                duck: 68,
                highpass_hz: 32,
                eq_db: [2, -2, 1],
                send: if inside { 20 } else { 3 },
                ..Default::default()
            };
            m.room = if inside {
                Room {
                    size_ms: 34,
                    feedback: 68,
                    damping: 43,
                }
            } else {
                Room {
                    size_ms: 76,
                    feedback: 23,
                    damping: 65,
                }
            };
            m.ceiling = 30000;
            m.tail_ms = 700;
            if preset == "master" {
                m.master = Some(Master {
                    frequency_hz: 2400,
                    gain_db: 3,
                    width: 120,
                    trim_db: 2,
                    compressor: Compressor {
                        threshold: 10000,
                        ratio: 3,
                        attack_ms: 4,
                        release_ms: 120,
                    },
                    release_ms: 150,
                    ..Default::default()
                });
                m.ceiling = 27000;
            }
        }
        _ => {
            return Err(Error::new(
                "preset",
                "preset",
                "choose neutral, indoor, outdoor or master",
            ))
        }
    }
    r.mixer = Some(m);
    crate::plan(&r)?;
    Ok(r)
}

fn bound(path: &str, n: impl Into<i64>, lo: i64, hi: i64) -> Result<()> {
    if !(lo..=hi).contains(&n.into()) {
        return Err(Error::new("range", path, format!("expected {lo}..={hi}")));
    }
    Ok(())
}
impl Spatial {
    pub(crate) fn validate(self, path: &str) -> Result<()> {
        let p = format!("{path}.spatial");
        bound(&format!("{p}.x_cm"), self.x_cm, -10000, 10000)?;
        bound(&format!("{p}.z_cm"), self.z_cm, -10000, 10000)?;
        if let Some(end) = self.to {
            for (i, v) in end.into_iter().enumerate() {
                bound(&format!("{p}.to[{i}]"), v, -10000, 10000)?;
            }
        }
        bound(&format!("{p}.occlusion"), self.occlusion, 0, 100)
    }
}
impl Mixer {
    fn channels(self) -> [Channel; 3] {
        [self.speech, self.sfx, self.music]
    }
    pub(crate) fn validate(self) -> Result<()> {
        if let Some(m) = self.master {
            m.validate()?;
        }
        bound("mixer.tail_ms", self.tail_ms, 0, 3000)?;
        if self.ceiling != 0 {
            bound("mixer.ceiling", self.ceiling, 1000, 32767)?;
        }
        bound("mixer.room.size_ms", self.room.size_ms, 15, 90)?;
        bound("mixer.room.feedback", self.room.feedback, 0, 90)?;
        bound("mixer.room.damping", self.room.damping, 0, 100)?;
        let s = self.sidechain;
        bound("mixer.sidechain.threshold", s.threshold, 1, 32767)?;
        bound("mixer.sidechain.attack_ms", s.attack_ms, 0, 500)?;
        bound("mixer.sidechain.hold_ms", s.hold_ms, 0, 2000)?;
        bound("mixer.sidechain.release_ms", s.release_ms, 0, 3000)?;
        for (name, c) in BUSES.into_iter().zip(self.channels()) {
            let p = format!("mixer.{name}");
            bound(&format!("{p}.gain"), c.gain, 0, 200)?;
            bound(&format!("{p}.pan"), c.pan, -100, 100)?;
            for (i, v) in c.eq_db.iter().enumerate() {
                bound(&format!("{p}.eq_db[{i}]"), *v, -12, 12)?;
            }
            for (k, v) in [("highpass_hz", c.highpass_hz), ("lowpass_hz", c.lowpass_hz)] {
                if v != 0 {
                    bound(&format!("{p}.{k}"), v, 20, 20000)?;
                }
            }
            if c.lowpass_hz != 0 && c.highpass_hz >= c.lowpass_hz {
                return Err(Error::new(
                    "range",
                    format!("{p}.lowpass_hz"),
                    "must exceed highpass_hz or be zero",
                ));
            }
            bound(&format!("{p}.send"), c.send, 0, 100)?;
            bound(&format!("{p}.duck"), c.duck, 0, 100)?;
            c.compressor.validate(&p)?;
        }
        Ok(())
    }
}

// Q16 filter states retain fractional samples, including at low cutoffs.
const Q: i64 = 65536;
pub(crate) fn pole(hz: u32) -> i64 {
    let w = 6283 * i64::from(hz);
    Q * w / (48000000 + w)
}
#[derive(Default)]
pub(crate) struct Low(i64);
impl Low {
    pub(crate) fn tick(&mut self, x: i64, a: i64) -> i64 {
        self.0 += (x * Q - self.0) * a / Q;
        self.0 / Q
    }
}

// Linear trajectory with continuous fractional delay in the far ear. Roll off
// beyond one metre and darken the rear hemisphere and obstructed paths.
fn place(track: &Track, s: Spatial, src: &[i32], dst: &mut [i32]) {
    let start = 2 * track.at as usize;
    let n = i64::from(track.frames.saturating_sub(1)).max(1);
    let [ex, ez] = s.to.unwrap_or([s.x_cm, s.z_cm]);
    let mut low = [Low::default(), Low::default()];
    for t in 0..i64::from(track.frames) {
        let pos = |a: i32, b: i32| i64::from(a) * 256 + i64::from(b - a) * 256 * t / n;
        let x = pos(s.x_cm, ex);
        let z = pos(s.z_cm, ez);
        let dist = (x * x + z * z).isqrt();
        let side = x * 256 / dist.max(2560);
        let behind = (-z).max(0) * 100 / dist.max(2560);
        let shade = (i64::from(s.occlusion) * 9 + behind * 4).min(980);
        let a = Q * (1000 - shade) / 1000;
        for (ch, state) in low.iter_mut().enumerate() {
            let far = if ch == 0 { side } else { -side }.max(0);
            let delay = far * 30;
            let sample = |offset: i64| {
                if offset > t {
                    0
                } else {
                    i64::from(src[start + (t - offset) as usize * 2 + ch])
                }
            };
            let v = (sample(delay / 256) * (256 - delay % 256)
                + sample(delay / 256 + 1) * (delay % 256))
                / 256;
            let v = state.tick(v, a) * (512 - far) / 512 * 25600 / dist.max(25600);
            dst[start + t as usize * 2 + ch] += (v * (200 - i64::from(s.occlusion)) / 200) as i32;
        }
    }
}

const DB: [i64; 25] = [
    1029, 1154, 1295, 1453, 1631, 1830, 2053, 2303, 2584, 2900, 3254, 3651, 4096, 4596, 5157, 5786,
    6492, 7284, 8173, 9170, 10289, 11544, 12953, 14533, 16306,
];
#[derive(Default)]
struct Tone {
    hp: Low,
    lp: Low,
    bass: Low,
    body: Low,
}
impl Tone {
    fn tick(&mut self, mut v: i64, c: &Channel) -> i64 {
        if c.highpass_hz > 0 {
            v -= self.hp.tick(v, pole(c.highpass_hz));
        }
        if c.lowpass_hz > 0 {
            v = self.lp.tick(v, pole(c.lowpass_hz));
        }
        if c.eq_db == [0; 3] {
            return v;
        }
        let lo = self.bass.tick(v, pole(250));
        let body = self.body.tick(v, pole(3500));
        let [l, m, h] = c.eq_db.map(|db| DB[(db + 12) as usize]);
        (lo * l + (body - lo) * m + (v - body) * h) / 4096
    }
}

type Stereo = [i64; 2];
fn peak(x: Stereo) -> i64 {
    x[0].abs().max(x[1].abs())
}
// Four unequal feedback delays per send. Each bus keeps its own return,
// avoiding double-counting a shared wet signal in the three printed stems.
struct Tap {
    ring: Vec<Stereo>,
    head: usize,
    damp: Stereo,
}
impl Tap {
    fn tick(&mut self, input: Stereo, room: Room, cross: bool) -> Stereo {
        let out = self.ring[self.head];
        for i in 0..2 {
            let v = out[if cross { 1 - i } else { i }];
            let d = i64::from(room.damping);
            self.damp[i] = (v * (110 - d) + self.damp[i] * d) / 110;
            self.ring[self.head][i] = input[i] + self.damp[i] * i64::from(room.feedback) / 100;
        }
        self.head += 1;
        if self.head == self.ring.len() {
            self.head = 0;
        }
        out
    }
}

const UNITY: i64 = 1 << 20;
fn approach(now: i64, target: i64, ms: u32) -> i64 {
    let n = i64::from(ms).max(1) * 48;
    if ms == 0 {
        target
    } else {
        now + (target - now).signum() * (((target - now).abs() + n - 1) / n)
    }
}
impl Compressor {
    fn validate(self, p: &str) -> Result<()> {
        let d = self;
        bound(&format!("{p}.compressor.threshold"), d.threshold, 1, 32767)?;
        bound(&format!("{p}.compressor.ratio"), d.ratio, 1, 20)?;
        bound(&format!("{p}.compressor.attack_ms"), d.attack_ms, 0, 500)?;
        bound(&format!("{p}.compressor.release_ms"), d.release_ms, 0, 3000)?;
        Ok(())
    }
    fn next(self, now: i64, p: i64) -> i64 {
        let d = self;
        let target = if p > i64::from(d.threshold) {
            (p - i64::from(d.threshold)) * UNITY * i64::from(d.ratio - 1) / i64::from(d.ratio) / p
        } else {
            0
        };
        approach(
            now,
            target,
            if target > now {
                d.attack_ms
            } else {
                d.release_ms
            },
        )
    }
}
struct Strip {
    cfg: Channel,
    tone: [Tone; 2],
    taps: Vec<Tap>,
    compression: i64,
    input_peak: i64,
    max_compression: i64,
    max_duck: i64,
}
impl Strip {
    fn new(cfg: Channel, room: Room) -> Self {
        let taps = if cfg.send == 0 {
            vec![]
        } else {
            [31, 43, 53, 67]
                .into_iter()
                .map(|mult| Tap {
                    ring: vec![[0; 2]; (room.size_ms * mult + 1) as usize],
                    head: 0,
                    damp: [0; 2],
                })
                .collect()
        };
        Self {
            cfg,
            taps,
            tone: Default::default(),
            compression: 0,
            input_peak: 0,
            max_compression: 0,
            max_duck: 0,
        }
    }
    fn dry(&mut self, mut v: Stereo) -> Stereo {
        self.input_peak = self.input_peak.max(peak(v));
        let c = &self.cfg;
        if c.mute {
            return [0; 2];
        }
        for (t, x) in self.tone.iter_mut().zip(&mut v) {
            *x = t.tick(*x, c);
        }
        self.compression = c.compressor.next(self.compression, peak(v));
        self.max_compression = self.max_compression.max(self.compression);
        let g = i64::from(c.gain) * (UNITY - self.compression);
        let v = v.map(|x| x * g / (100 * UNITY));
        [
            v[0] * i64::from(100 - c.pan.max(0)) / 100,
            v[1] * i64::from(100 + c.pan.min(0)) / 100,
        ]
    }
    fn wet(&mut self, mut v: Stereo, room: Room, env: i64) -> Stereo {
        let mut wet = [0; 2];
        for (i, tap) in self.taps.iter_mut().enumerate() {
            let out = tap.tick(v, room, i % 2 == 0);
            for j in 0..2 {
                wet[j] += out[j];
            }
        }
        let reduction = env * i64::from(self.cfg.duck) / 100;
        self.max_duck = self.max_duck.max(reduction);
        for i in 0..2 {
            v[i] = (v[i] + wet[i] * i64::from(self.cfg.send) / 400) * (UNITY - reduction) / UNITY;
        }
        v
    }
}

#[derive(Default)]
struct Meter {
    peaks: Stereo,
    squares: Stereo,
    clipped: u32,
}
impl Meter {
    fn print(&mut self, mut v: Stereo) -> Stereo {
        for (i, x) in v.iter_mut().enumerate() {
            let y = (*x).clamp(-32768, 32767);
            self.clipped += u32::from(y != *x);
            self.peaks[i] = self.peaks[i].max(y.abs());
            self.squares[i] += y * y;
            *x = y;
        }
        v
    }
    fn report(&self, n: usize) -> Value {
        json!({"peak":self.peaks,"rms":self.squares.map(|v|(v/n as i64).isqrt()),"clipped":self.clipped})
    }
}
fn percent(q: i64) -> i64 {
    (q * 100 + UNITY / 2) / UNITY
}

pub(crate) fn process(plan: &Plan, select: &str, monitor: bool) -> (Audio, Value) {
    let cfg = plan.mixer.unwrap_or_default();
    let sc = cfg.sidechain;
    let key = sc.key as usize;
    let n = plan.frames as usize;
    let mut buses = BUSES.map(|_| vec![0i32; 2 * n]);
    let mut scratch = Vec::new();
    for (label, bus) in BUSES.iter().zip(&mut buses) {
        for t in plan.tracks.iter().filter(|t| t.bus == *label) {
            if let Some(spatial) = t.spatial {
                scratch.resize(2 * n, 0);
                scratch[2 * t.at as usize..2 * (t.at + t.frames) as usize].fill(0);
                crate::dsp::synth_track(t, &mut scratch);
                if let Some(a) = spatial.acoustics {
                    a.place(t, spatial, cfg.room, &scratch, bus);
                } else {
                    place(t, spatial, &scratch, bus);
                }
            } else {
                crate::dsp::synth_track(t, bus);
            }
        }
    }
    drop(scratch);
    let selected = BUSES.iter().position(|s| *s == select);
    let mut strips = cfg.channels().map(|ch| Strip::new(ch, cfg.room));
    let mut meters = BUSES.map(|_| Meter::default());
    let mut master = Meter::default();
    // One DSP pass also supplies compact stereo extrema for timeline previews.
    let bins = if monitor { n.min(1024) } else { 0 };
    let mut envelope = BUSES.map(|_| vec![[i16::MAX, i16::MIN]; bins]);
    let mut samples = Vec::with_capacity(2 * n);
    let (mut hold, mut env, mut limiter, mut max_limit) = (0, 0, 0, 0);
    let ceiling = i64::from(cfg.ceiling);
    let mut stage = cfg.master.map(master::Stage::new);
    let release = cfg
        .master
        .filter(|m| !m.bypass)
        .map_or(80, |m| m.release_ms);
    let mut keyed_frames = 0u32;
    for t in 0..n {
        let mut v = [[0; 2]; 3];
        for i in 0..3 {
            v[i] = strips[i].dry([i64::from(buses[i][2 * t]), i64::from(buses[i][2 * t + 1])]);
        }
        let active = peak(v[key]) >= i64::from(sc.threshold);
        let open = active || hold > 0;
        if active {
            hold = sc.hold_ms * 48;
            keyed_frames += 1;
        } else if hold > 0 {
            hold -= 1;
        }
        env = if open {
            approach(env, UNITY, sc.attack_ms)
        } else {
            approach(env, 0, sc.release_ms)
        };
        let mut sum = [0; 2];
        let mut p = 0;
        for i in 0..3 {
            v[i] = strips[i].wet(v[i], cfg.room, if i == key { 0 } else { env });
        }
        if let Some(stage) = &mut stage {
            stage.apply(&mut v)
        }
        for i in 0..3 {
            p = p.max(peak(v[i]));
            for (x, y) in sum.iter_mut().zip(v[i]) {
                *x += y;
            }
        }
        let pre = peak(sum);
        // Two PCM counts of guard for truncation when summing three
        // independently quantised, possibly opposite-polarity samples.
        if ceiling > 0 {
            p = p.max(peak(sum));
            let needed = if p >= ceiling {
                UNITY - (ceiling - 2) * UNITY / p
            } else {
                0
            };
            limiter = needed.max(approach(limiter, 0, release));
            max_limit = max_limit.max(limiter);
        }
        sum = [0; 2];
        for i in 0..3 {
            v[i] = meters[i].print(v[i].map(|x| x * (UNITY - limiter) / UNITY));
            if monitor {
                let pair = &mut envelope[i][t * bins / n];
                pair[0] = pair[0].min(v[i][0].min(v[i][1]) as i16);
                pair[1] = pair[1].max(v[i][0].max(v[i][1]) as i16);
            }
            for (x, y) in sum.iter_mut().zip(v[i]) {
                *x += y;
            }
        }
        let total = master.print(sum);
        if let Some(stage) = &mut stage {
            stage.observe(pre, limiter, total, t, n)
        }
        samples.extend(selected.map_or(total, |i| v[i]).map(|x| x as i16));
    }
    let mut info = json!({"mix":master.report(n),"key":sc.key,"keyed_frames":keyed_frames,"limiter_reduction_pct":percent(max_limit)});
    if let Some(stage) = stage {
        info["master"] = stage.report(&master, n)
    }
    for (i, s) in strips.iter().enumerate() {
        let mut m = meters[i].report(n);
        m["input_peak"] = json!(s.input_peak);
        m["compression_pct"] = json!(percent(s.max_compression));
        m["duck_pct"] = json!(percent(s.max_duck));
        if monitor {
            m["envelope"] = json!(envelope[i]);
        }
        info[BUSES[i]] = m;
    }
    let m = selected.map_or(&master, |i| &meters[i]);
    let clipped = if selected.is_some() {
        m.clipped
    } else {
        master.clipped + meters.iter().map(|m| m.clipped).sum::<u32>()
    };
    (
        Audio {
            samples,
            peak: peak(m.peaks) as u32,
            clipped,
        },
        info,
    )
}
