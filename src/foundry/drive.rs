//! Opt-in engine control on the cue-local stereo frame clock.
use super::{cycles, position, Layer, LayerEvent, Source};
use crate::{model::Track, Error, Plan, Result};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum DriveMode {
    Direct,
    Continuous,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DrivePoint {
    pub frame: u32,
    pub throttle: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub load: Option<u32>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Drive {
    pub mode: DriveMode,
    pub ramp_ms: u32,
    pub points: Vec<DrivePoint>,
}

impl Drive {
    pub(super) fn validate(&self, n: u32, path: &str) -> Result<()> {
        let bad =
            |field: &str, msg: &str| Error::new("noise", format!("{path}.drive.{field}"), msg);
        if self.ramp_ms > 100 || (self.mode == DriveMode::Direct && self.ramp_ms != 0) {
            return Err(bad("ramp_ms", "expected 0–100 ms, zero for direct"));
        }
        if self.points.len() > 512 {
            return Err(bad("points", "maximum 512 changes"));
        }
        let mut last = None;
        for (i, p) in self.points.iter().enumerate() {
            if p.frame >= n || last.is_some_and(|t| t >= p.frame) {
                return Err(bad(
                    &format!("points[{i}].frame"),
                    "expected increasing frames inside the cue",
                ));
            }
            if p.throttle > 100 || p.load.unwrap_or(0) > 100 {
                return Err(bad(
                    &format!("points[{i}]"),
                    "expected throttle and load in 0–100",
                ));
            }
            last = Some(p.frame);
        }
        Ok(())
    }
}

#[derive(Debug, Serialize)]
pub(super) struct Base {
    hz: u32,
    pulse_hz: u32,
    level: u32,
}
impl From<&Layer> for Base {
    fn from(l: &Layer) -> Self {
        Self {
            hz: l.hz,
            pulse_hz: l.pulse_hz,
            level: l.level,
        }
    }
}

// Q16 cycles per reference loop, Q16 percent. Keep the division by
// loop length outside the integrator to avoid drift at steady rates.
const Q: u64 = 65536;
#[derive(Clone, Copy, Default)]
struct State {
    phase: u64,
    pulse: u64,
    now: [u64; 3],
    target: [u64; 3],
}

impl State {
    fn sample(&mut self, l: &LayerEvent, n: u32, t: u32, direct: bool, left: u32) -> i32 {
        let [rate, pulse, level] = self.now;
        let count = if direct {
            (rate / Q) as u32
        } else {
            l.cycles.unwrap()
        };
        let pos = |phase: u64, step: u64, wrap: u32| {
            if direct {
                return position(t % n, n, (step / Q) as u32);
            }
            let p = phase / u64::from(n);
            (((p / Q) as u32) % wrap, (p % Q) as u32)
        };
        let period = u64::from(n) * Q;
        let mut v = if let Some(bank) = &l.spectrum {
            let phase = if direct {
                u64::from(t) * rate
            } else {
                self.phase
            };
            let p = (((phase % period) << 16) / u64::from(n)) as u32;
            let step = ((rate << 16) / u64::from(n)) as u32;
            bank.sample(p.wrapping_add(l.seed << 16), step)
        } else {
            let (k, p) = pos(self.phase, rate, count);
            l.wave(k, p, Some(count))
        };
        if pulse > 0 {
            let (_, p) = pos(self.pulse, pulse, 1);
            v = l.modulate(v, p);
        }
        // Even the largest loop has <=192000 cycles and 576000 frames.
        self.phase = (self.phase + rate) % (period * u64::from(count));
        self.pulse = (self.pulse + pulse) % period;
        if left > 0 {
            for (a, b) in self.now.iter_mut().zip(self.target) {
                let delta = b as i64 - *a as i64;
                *a = (*a as i64 + delta / i64::from(left)) as u64;
            }
        }
        (i64::from(v) * level as i64 / (100 * Q as i64)) as i32
    }
}

/// Dry, cue-local voice. Prepare the plan off the audio thread. After the
/// recorded trace, the last target holds until the host stops or retargets it.
pub struct EngineVoice<'a> {
    track: &'a Track,
    drive: &'a Drive,
    states: [State; 8],
    frame: u64,
    index: usize,
    left: u32,
}

impl Plan {
    /// Only available for an engine with an explicit drive object.
    pub fn engine_voice(&self, id: &str) -> Option<EngineVoice<'_>> {
        let track = self.tracks.iter().find(|tr| tr.id == id)?;
        Some(EngineVoice::new(track, track.drive.as_ref()?))
    }
}

fn layer(event: &crate::model::Event) -> &LayerEvent {
    let Source::Layer(l) = &event.source else {
        unreachable!()
    };
    l
}

impl<'a> EngineVoice<'a> {
    pub(crate) fn new(track: &'a Track, drive: &'a Drive) -> Self {
        let mut states = [State::default(); 8];
        for (s, e) in states.iter_mut().zip(&track.events) {
            let l = layer(e);
            s.now = [l.cycles.unwrap(), l.pulse_cycles, l.level].map(|x| u64::from(x) * Q);
            s.target = s.now;
        }
        Self {
            track,
            drive,
            states,
            frame: 0,
            index: 0,
            left: 0,
        }
    }

    /// Apply before the next frame. Recorded points at that frame take priority.
    pub fn control(&mut self, throttle: u32, load: Option<u32>) -> bool {
        let load = load.unwrap_or(throttle);
        if throttle > 100 || load > 100 {
            return false;
        }
        self.left = self.drive.ramp_ms * 48;
        for (s, e) in self.states.iter_mut().zip(&self.track.events) {
            let b = layer(e).base.as_ref().unwrap();
            let rate = |hz: u32| {
                cycles(
                    (hz * (100 + 4 * throttle) / 100).min(16000),
                    self.track.frames,
                )
            };
            s.target = [
                rate(b.hz),
                rate(b.pulse_hz),
                b.level * (70 + load * 30 / 100) / 100,
            ]
            .map(|x| u64::from(x) * Q);
            if self.left == 0 {
                s.now = s.target;
            }
        }
        true
    }

    /// Unclipped stereo PCM counts, including cue gain and pan. Accumulate
    /// in a wide bus before saturation. No allocation or device clock.
    pub fn next_frame(&mut self) -> [i32; 2] {
        if let Some(p) = self.drive.points.get(self.index) {
            if u64::from(p.frame) == self.frame {
                self.control(p.throttle, p.load);
                self.index += 1;
            }
        }
        let tr = self.track;
        let mut pair = [0; 2];
        for (s, e) in self.states.iter_mut().zip(&tr.events) {
            let l = layer(e);
            let v = s.sample(
                l,
                tr.frames,
                (self.frame % u64::from(tr.frames)) as u32,
                self.drive.mode == DriveMode::Direct,
                self.left,
            );
            let x = v * tr.gain as i32 / 100;
            let pan = (tr.pan + l.pan).clamp(-100, 100);
            pair[0] += x * (100 - pan.max(0)) / 100;
            pair[1] += x * (100 + pan.min(0)) / 100;
        }
        self.left = self.left.saturating_sub(1);
        self.frame = self.frame.saturating_add(1);
        pair
    }
}
