//! Deterministic 60 Hz game inputs on a continuous, sample-indexed score.
//! Decisions at a boundary only see inputs that have already arrived.
use crate::model::{Event, Instrument, Source};
use crate::{compact, digest, valid_id, Error, Result, Sound, Style, MAX_FRAMES, TICK};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

const LIVING: &str = "demolab.conductor.living.v1";

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Living {
    pub hysteresis: u32,
    pub duck: u32,
    pub stinger_gain: u32,
}

const PROFILE: &str = "demolab.conductor.v1";

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Grid {
    HalfBeat,
    #[default]
    Beat,
    Bar,
}
impl Grid {
    fn rows(self) -> u32 {
        match self {
            Self::HalfBeat => 2,
            Self::Beat => 4,
            Self::Bar => 16,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stinger {
    Boost,
    Spot,
    Hit,
    Clear,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GameInput {
    pub tick: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub intensity: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stinger: Option<Stinger>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Levels {
    pub bass: u32,
    pub lead: u32,
    pub arp: u32,
    pub drums: u32,
}
impl Levels {
    fn get(self, i: Instrument) -> u32 {
        match i {
            Instrument::Bass => self.bass,
            Instrument::Arp => self.arp,
            Instrument::Kick | Instrument::Snare | Instrument::Hat => self.drums,
            _ => self.lead,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stage {
    pub id: String,
    pub min: u32,
    pub layers: Levels,
}
fn stages() -> Vec<Stage> {
    [
        ("cruise", 0, 80, 0, 42, 0),
        ("alert", 25, 90, 0, 75, 64),
        ("chase", 50, 98, 90, 45, 88),
        ("redline", 75, 100, 100, 100, 100),
    ]
    .into_iter()
    .map(|(id, min, bass, lead, arp, drums)| Stage {
        id: id.into(),
        min,
        layers: Levels {
            bass,
            lead,
            arp,
            drums,
        },
    })
    .collect()
}
fn fade() -> u32 {
    2
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Conductor {
    pub style: Style,
    pub bpm: u32,
    pub bars: u32,
    pub root: u32,
    #[serde(default)]
    pub grid: Grid,
    #[serde(default = "fade")]
    pub fade_rows: u32,
    #[serde(default = "stages")]
    pub states: Vec<Stage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub living: Option<Living>,
    pub trace: Vec<GameInput>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frozen: Option<FrozenRun>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Decision {
    pub row: u32,
    pub at: u32,
    pub state: String,
    pub intensity: u32,
    pub layers: Levels,
    pub fade_frames: u32,
    pub intensity_tick: Option<u32>,
    pub stinger: Option<Stinger>,
    pub stinger_tick: Option<u32>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FrozenRun {
    pub schedule_sha256: String,
    pub decisions: Vec<Decision>,
}

#[derive(Debug, Serialize)]
pub struct Run {
    pub profile: &'static str,
    pub bpm: u32,
    pub bars: u32,
    pub grid: Grid,
    pub at: u32,
    pub frames: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub living: Option<Living>,
    pub trace_sha256: String,
    pub schedule_sha256: String,
    pub decisions: Vec<Decision>,
    /// Next eligible absolute frame per trace sample. None means beyond the last boundary.
    pub targets: Vec<Option<u32>>,
}

pub fn conductor_info() -> Value {
    json!({"profile":PROFILE,"tick_rate":60,"frames_per_tick":TICK,"presets":["chase","patrol","living"],
      "living":{"profile":LIVING,"hysteresis":[0,100],"duck":[0,100],"stinger_gain":[0,100],"fade":"smoothstep"},
      "layers":["bass","lead","arp","drums"],"states":stages(),"grid_rows":{"half_beat":2,"beat":4,"bar":16},
      "stingers_low_to_high":["boost","spot","hit","clear"],"max_ticks":1800,"max_states":8,
      "sample":{"tick":81,"intensity":65,"stinger":"spot"}})
}

impl Conductor {
    /// Compute all transition deadlines without rendering PCM. The start and the
    /// combined cue seed are explicit so callers can also use this outside a recipe.
    pub fn schedule(&self, at: u32, seed: u32) -> Result<Run> {
        let bad = |path: &str, message: &str| Error::new("conductor", path, message);
        if !(60..=220).contains(&self.bpm) {
            return Err(bad("bpm", "expected 60–220"));
        }
        if !(1..=16).contains(&self.bars) {
            return Err(bad("bars", "expected 1–16"));
        }
        if !(28..=55).contains(&self.root) {
            return Err(bad("root", "expected MIDI 28–55"));
        }
        if self.fade_rows > self.grid.rows() {
            return Err(bad("fade_rows", "fade cannot exceed the grid interval"));
        }
        if !(1..=8).contains(&self.states.len()) {
            return Err(bad("states", "expected 1–8 states"));
        }
        for (i, s) in self.states.iter().enumerate() {
            if !valid_id(&s.id) || self.states[..i].iter().any(|z| z.id == s.id) {
                return Err(bad(&format!("states[{i}].id"), "expected unique state ID"));
            }
            if s.min > 100 || (i == 0 && s.min != 0) || (i > 0 && self.states[i - 1].min >= s.min) {
                return Err(bad(
                    &format!("states[{i}].min"),
                    "start at zero and use strictly increasing thresholds through 100",
                ));
            }
            let a = s.layers;
            for (k, v) in [
                ("bass", a.bass),
                ("lead", a.lead),
                ("arp", a.arp),
                ("drums", a.drums),
            ] {
                if v > 100 {
                    return Err(bad(&format!("states[{i}].layers.{k}"), "expected 0–100"));
                }
            }
        }
        if let Some(mix) = self.living {
            for (path, value) in [
                ("living.hysteresis", mix.hysteresis),
                ("living.duck", mix.duck),
                ("living.stinger_gain", mix.stinger_gain),
            ] {
                if value > 100 {
                    return Err(bad(path, "expected 0–100"));
                }
            }
        }
        let frame = |row: u32| row * 720000 / self.bpm;
        let rows = self.bars * 16;
        let frames = frame(rows);
        if at > MAX_FRAMES || frames > MAX_FRAMES - at {
            return Err(bad("bars", "score ends after 30 seconds"));
        }
        if self.trace.len() > 1800 {
            return Err(bad("trace", "expected at most 1800 ticks"));
        }
        for (i, t) in self.trace.iter().enumerate() {
            if t.tick > (frames - 1) / TICK || (i > 0 && self.trace[i - 1].tick >= t.tick) {
                return Err(bad(
                    &format!("trace[{i}].tick"),
                    "ticks must increase strictly and lie inside the cue",
                ));
            }
            if t.intensity.is_some_and(|v| v > 100) {
                return Err(bad(&format!("trace[{i}].intensity"), "expected 0–100"));
            }
            if t.intensity.is_none() && t.stinger.is_none() {
                return Err(bad(&format!("trace[{i}]"), "supply intensity or stinger"));
            }
        }
        let mut decisions = Vec::new();
        let mut targets = vec![None; self.trace.len()];
        let mut next = 0;
        let mut intensity = 0;
        let mut active = 0;
        let mut last = self.states[0].layers;
        for row in (0..rows).step_by(self.grid.rows() as usize) {
            let start = frame(row);
            let mut intensity_tick = None;
            let mut stinger = None;
            let mut stinger_tick = None;
            while let Some(t) = self.trace.get(next) {
                if t.tick * TICK > start {
                    break;
                }
                if let Some(value) = t.intensity {
                    intensity = value;
                    intensity_tick = Some(t.tick);
                }
                if t.stinger.is_some() && t.stinger >= stinger {
                    stinger = t.stinger;
                    stinger_tick = Some(t.tick);
                }
                targets[next] = Some(at + start);
                next += 1;
            }
            if row != 0 && intensity_tick.is_none() && stinger.is_none() {
                continue;
            }
            // Enter immediately. On descent test every crossed edge, capping
            // its dead band so a lower state's own pad can always select it.
            let margin = self.living.map_or(0, |mix| mix.hysteresis);
            while active > 0
                && intensity
                    < self.states[active]
                        .min
                        .saturating_sub(margin)
                        .max(self.states[active - 1].min + 1)
            {
                active -= 1;
            }
            while active + 1 < self.states.len() && intensity >= self.states[active + 1].min {
                active += 1;
            }
            let stage = &self.states[active];
            let fade_frames = if row == 0 || stage.layers == last {
                0
            } else {
                frame(row + self.fade_rows) - start
            };
            last = stage.layers;
            decisions.push(Decision {
                row,
                at: at + start,
                state: stage.id.clone(),
                intensity,
                layers: last,
                fade_frames,
                intensity_tick,
                stinger,
                stinger_tick,
            });
        }
        let trace_sha256 = digest(&compact(&self.trace));
        let legacy_hash = digest(&compact(&(
            PROFILE,
            at,
            seed,
            self.style,
            self.bpm,
            self.bars,
            self.root,
            self.grid,
            self.fade_rows,
            &self.states,
            &trace_sha256,
            &decisions,
        )));
        let (profile, schedule_sha256) = match self.living {
            Some(mix) => (LIVING, digest(&compact(&(LIVING, mix, legacy_hash)))),
            None => (PROFILE, legacy_hash),
        };
        if let Some(frozen) = &self.frozen {
            if frozen.schedule_sha256 != schedule_sha256 || frozen.decisions != decisions {
                return Err(bad(
                    "frozen",
                    "schedule changed, remove frozen before editing the run",
                ));
            }
        }
        Ok(Run {
            profile,
            living: self.living,
            bpm: self.bpm,
            bars: self.bars,
            grid: self.grid,
            at,
            frames,
            trace_sha256,
            schedule_sha256,
            decisions,
            targets,
        })
    }

    pub(crate) fn sequence(&self, at: u32, seed: u32, events: &mut Vec<Event>) -> Result<Run> {
        let run = self.schedule(at, seed)?;
        // Generate each part once, including its silent passages. Transitions
        // affect only gain, never the phase, onset or random stream.
        let music = Sound::Music {
            style: self.style,
            bpm: self.bpm,
            bars: self.bars,
            root: self.root,
            parts: 15,
            lead: None,
        };
        crate::score::sequence(&music, at, seed, events);
        for d in &run.decisions {
            if let Some(signal) = d.stinger {
                use Instrument::*;
                let phrase: &[(u32, Instrument, u32, u32)] = match signal {
                    Stinger::Boost => &[(0, Pluck, 19, 2), (1, Pluck, 24, 2), (2, Pulse, 31, 3)],
                    Stinger::Spot => &[(0, Pulse, 24, 2), (2, Pulse, 30, 2)],
                    Stinger::Hit => &[(0, Snare, 0, 3), (0, Pluck, 13, 2), (1, Pluck, 7, 2)],
                    Stinger::Clear => &[
                        (0, Pluck, 24, 3),
                        (2, Pluck, 28, 3),
                        (4, Pluck, 31, 4),
                        (4, Pad, 36, 4),
                    ],
                };
                // Thirty-second notes, on the same absolute rational clock.
                let time = |n: u32| at + (d.row * 2 + n) * 360000 / self.bpm;
                for &(offset, instrument, interval, duration) in phrase {
                    let start = time(offset);
                    let end = time(offset + duration).min(at + run.frames);
                    if start < end {
                        events.push(Event {
                            at: start,
                            frames: end - start,
                            source: Source::Stinger {
                                signal,
                                instrument,
                                midi: self.root + interval,
                            },
                        });
                    }
                }
            }
        }
        events.sort_by_key(|e| e.at);
        Ok(run)
    }
}

impl Run {
    // A decision always exists at cue start. Fades finish before or on the
    // following eligible grid line, including at non-integral row lengths.
    pub(crate) fn scale(&self, sample: i32, instrument: Instrument, at: u32) -> i32 {
        let i = self.decisions.partition_point(|d| d.at <= at) - 1;
        let d = &self.decisions[i];
        let level = d.layers.get(instrument);
        let age = at - d.at;
        if let Some(mix) = self.living {
            let mut gain = i64::from(level) * ONE;
            if age < d.fade_frames {
                let old = i64::from(self.decisions[i - 1].layers.get(instrument));
                gain = old * ONE + (i64::from(level) - old) * ease(age, d.fade_frames);
            }
            // One pulse per winning signal. Finish by the next eligible grid
            // line even when rows alternate between two frame lengths.
            if d.stinger.is_some() && mix.duck > 0 {
                let end = (d.row + self.grid.rows().min(4)) * 720000 / self.bpm - (d.at - self.at);
                if age < end {
                    let depth = if age < 240 {
                        ease(age, 240)
                    } else {
                        ease(end - age, end - 240)
                    };
                    gain = gain * (100 * ONE - i64::from(mix.duck) * depth) / (100 * ONE);
                }
            }
            return (i64::from(sample) * gain / (100 * ONE)) as i32;
        }
        if age >= d.fade_frames {
            return sample * level as i32 / 100;
        }
        let old = self.decisions[i - 1].layers.get(instrument);
        let gain = old * (d.fade_frames - age) + level * age;
        (i64::from(sample) * i64::from(gain) / (100 * i64::from(d.fade_frames))) as i32
    }
}

const ONE: i64 = 1 << 16;

// Q16 cubic, zero endpoint slopes. Round the final polynomial once.
fn ease(age: u32, duration: u32) -> i64 {
    let x = i64::from(age) * ONE / i64::from(duration);
    (x * x * (3 * ONE - 2 * x) + ONE * ONE / 2) / (ONE * ONE)
}
