//! Map a small integer series into the existing tracker. Every row is a
//! source index. The lineage travels with the plan, including on rests.
use crate::dsp::Stream;
use crate::model::{Event, Source};
use crate::{
    compact, decode, digest, valid_id, Cell, Error, Pattern, Result, Section, Tracker, Transition,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

const PROFILE: &str = "demolab.spectral.v1";
const BANK: &[u8] = include_bytes!("spectral_bank.json");
const ROLES: [&str; 4] = ["lead", "bass", "harmony", "drums"];

#[derive(PartialEq, Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Series {
    pub id: String,
    pub revision: String,
    pub values: Vec<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_sha256: Option<String>,
}

#[derive(PartialEq, Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mapping {
    Linear,
    Quadratic,
    Delta,
    Rank,
}

fn full() -> u32 {
    100
}
#[derive(PartialEq, Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lane {
    #[serde(default)]
    pub seed: u32,
    #[serde(default = "full")]
    pub density: u32,
}
impl Default for Lane {
    fn default() -> Self {
        Self {
            seed: 0,
            density: 100,
        }
    }
}
#[derive(PartialEq, Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Streams {
    pub lead: Lane,
    pub bass: Lane,
    pub harmony: Lane,
    pub drums: Lane,
}

#[derive(PartialEq, Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Frozen {
    pub mapping_sha256: String,
    pub notes: Vec<Cell>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spectral {
    pub source: Series,
    pub mapping: Mapping,
    pub bpm: u32,
    pub root: u32,
    #[serde(default)]
    pub streams: Streams,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frozen: Option<Frozen>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub history: Option<Box<crate::History>>,
}

#[derive(Debug, Serialize)]
pub(crate) struct Lineage {
    profile: &'static str,
    pub source: Series,
    pub mapping: Mapping,
    root: u32,
    bpm: u32,
    streams: Streams,
    seeds: std::collections::BTreeMap<&'static str, u32>,
    degrees: Vec<u32>,
    pub data_sha256: String,
    pub source_sha256: String,
    pub mapping_sha256: String,
    pub notes_sha256: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edition: Option<crate::edition::Edition>,
}

pub fn mappings() -> Value {
    json!({"profile":PROFILE,"presets":["orbit","flux"],"mappings":["linear","quadratic","delta","rank"],
        "editor":{"max_curve_edits":256,"max_note_edits":256,"pattern":"series","example":{"points":[{"row":0,"value":42}]}},"roles":ROLES,"max_values":64,"value_range":[-1000000,1000000],"root_range":[36,60],
        "scale":[0,3,5,7,10,12,15,17,19,22,24],"rows_per_beat":4,"fft_size":4096})
}

fn degrees(values: &[i32], mapping: Mapping) -> Vec<u32> {
    let lo = *values.iter().min().unwrap();
    let hi = *values.iter().max().unwrap();
    let range = i64::from(hi - lo);
    values
        .iter()
        .enumerate()
        .map(|(i, &v)| {
            if range == 0 {
                return 5;
            }
            let x = i64::from(v - lo);
            let (num, den) = match mapping {
                Mapping::Linear => (x, range),
                Mapping::Quadratic => (x * x, range * range),
                Mapping::Delta => (
                    range + i64::from(v - values[i.saturating_sub(1)]),
                    2 * range,
                ),
                Mapping::Rank => {
                    let below = values.iter().filter(|&&z| z < v).count() as i64;
                    let ties = values.iter().filter(|&&z| z == v).count() as i64;
                    (2 * below + ties - 1, 2 * (values.len() as i64 - 1))
                }
            };
            ((num * 10 + den / 2) / den) as u32
        })
        .collect()
}

fn lane_seed(seed: u32, role: &str, salt: u32) -> u32 {
    use sha2::{Digest, Sha256};
    let bytes = Sha256::digest(compact(&(PROFILE, seed, role, salt)));
    u32::from_le_bytes(bytes[..4].try_into().unwrap())
}

impl Spectral {
    pub(crate) fn validate_map(&self, path: &str) -> Result<()> {
        let err = |key: &str, msg: &str| Error::new("spectral", format!("{path}.{key}"), msg);
        let s = &self.source;
        for (name, id) in [("source.id", &s.id), ("source.revision", &s.revision)] {
            if !valid_id(id) {
                return Err(err(name, "expected 1–40 ASCII letters, digits, - or _"));
            }
        }
        if s.parent_sha256.as_ref().is_some_and(|v| {
            v.len() != 64
                || !v
                    .bytes()
                    .all(|x| x.is_ascii_hexdigit() && !x.is_ascii_uppercase())
        }) {
            return Err(err(
                "source.parent_sha256",
                "expected 64 lowercase hex digits",
            ));
        }
        if !(1..=64).contains(&s.values.len()) {
            return Err(err("source.values", "expected 1–64 integers"));
        }
        for (i, &x) in s.values.iter().enumerate() {
            if !(-1_000_000..=1_000_000).contains(&x) {
                return Err(err(
                    &format!("source.values[{i}]"),
                    "expected -1000000 to 1000000",
                ));
            }
        }
        if !(36..=60).contains(&self.root) {
            return Err(err("root", "expected MIDI 36–60"));
        }
        if !(60..=220).contains(&self.bpm) {
            return Err(err("bpm", "expected 60–220"));
        }
        let streams = &self.streams;
        for (role, lane) in
            ROLES
                .into_iter()
                .zip([streams.lead, streams.bass, streams.harmony, streams.drums])
        {
            if lane.density > 100 {
                return Err(err(&format!("streams.{role}.density"), "expected 0–100"));
            }
        }
        Ok(())
    }

    pub(crate) fn compile(&self, path: &str, seed: u32) -> Result<(Tracker, Lineage)> {
        self.validate_map(path)?;
        if let Some(h) = &self.history {
            h.verify(self, &format!("{path}.history"), seed)?;
        }
        let s = &self.source;
        let degrees = degrees(&s.values, self.mapping);
        let streams = &self.streams;
        let mut seeds = std::collections::BTreeMap::new();
        let mut notes = Vec::new();
        let rows = degrees.len() as u32;
        const SCALE: [u32; 11] = [0, 3, 5, 7, 10, 12, 15, 17, 19, 22, 24];
        for (role, lane) in
            ROLES
                .into_iter()
                .zip([streams.lead, streams.bass, streams.harmony, streams.drums])
        {
            let resolved = lane_seed(seed, role, lane.seed);
            seeds.insert(role, resolved);
            let mut rng = Stream(resolved);
            for (i, &degree) in degrees.iter().enumerate() {
                // Consume exactly three draws per row, even for muted or skipped notes.
                let gate = rng.pick(100) as u32;
                let accent = rng.pick(17) as u32;
                let variation = rng.pick(8);
                if gate >= lane.density {
                    continue;
                }
                let row = i as u32;
                let pitch = SCALE[degree as usize];
                let (instrument, midi, length, base) = match role {
                    "lead" => ("lead", self.root + 12 + pitch, 1, 55 + 2 * degree),
                    "bass" if row % 2 == 0 => (
                        "bass",
                        self.root + pitch % 12,
                        if variation < 2 { 1 } else { 2 },
                        80,
                    ),
                    "harmony" if row % 4 == 0 => (
                        "harmony",
                        self.root + 12 + SCALE[(degree as usize + 2).min(10)],
                        4,
                        56,
                    ),
                    "drums" if row % 8 == 0 => ("kick", 35, 2, 84),
                    "drums" if row % 8 == 4 => ("snare", 50, 2, 71),
                    "drums" if row % 2 == 0 || variation == 0 => ("hat", 81, 1, 51),
                    _ => continue,
                };
                notes.push(Cell {
                    row,
                    instrument: instrument.into(),
                    midi,
                    length: length.min(rows - row),
                    velocity: base + accent,
                });
            }
        }
        let source_sha256 = digest(&compact(s));
        let mapping_sha256 = digest(&compact(&(
            PROFILE,
            &source_sha256,
            self.mapping,
            self.root,
            self.bpm,
            seed,
            streams,
            digest(BANK),
        )));
        if let Some(f) = &self.frozen {
            if f.mapping_sha256 != mapping_sha256 || f.notes != notes {
                return Err(Error::new(
                    "spectral",
                    format!("{path}.frozen"),
                    "source, settings or notes changed, remove frozen to remap",
                ));
            }
        }
        let lineage = Lineage {
            profile: PROFILE,
            source: s.clone(),
            mapping: self.mapping,
            root: self.root,
            bpm: self.bpm,
            streams: streams.clone(),
            seeds,
            degrees,
            data_sha256: digest(&compact(&s.values)),
            source_sha256,
            edition: self
                .history
                .as_ref()
                .map(|_| crate::edition::Edition::new(self, &mapping_sha256, &[], None)),
            mapping_sha256,
            notes_sha256: digest(&compact(&notes)),
        };
        let tracker = Tracker {
            origin: None,
            bpm: self.bpm,
            instruments: decode(BANK)?,
            patterns: vec![Pattern {
                id: "series".into(),
                automation: Vec::new(),
                rows,
                notes,
            }],
            order: vec![Section {
                pattern: "series".into(),
                repeat: 1,
                transpose: 0,
                transition: Transition::Cut,
                transition_rows: 0,
            }],
        };
        Ok((tracker, lineage))
    }
    pub(crate) fn freeze(&mut self, seed: u32) -> Result<()> {
        let (mut tracker, info) = self.compile("sound", seed)?;
        self.frozen = Some(Frozen {
            mapping_sha256: info.mapping_sha256,
            notes: tracker.patterns.remove(0).notes,
        });
        Ok(())
    }
}

impl Lineage {
    pub(crate) fn apply_seeds(&self, events: &mut [Event]) {
        for event in events {
            if let Source::TrackerNote(n) = &mut event.source {
                let role = match n.instrument.as_str() {
                    "kick" | "snare" | "hat" => "drums",
                    role => role,
                };
                // Replace the tracker seed with the lane seed, keeping row and instrument separation.
                if let Some(seed) = self.seeds.get(role) {
                    n.seed ^= *seed;
                }
            }
        }
    }
}
