//! Sparse tracker patterns. A row is one sixteenth. Expand the order list
//! before rendering so every note and crossfade uses one absolute clock.
mod automation;
use crate::model::{Event, Source};
use crate::{plan, valid_id, Error, Recipe, Result, Sound, MAX_FRAMES};
pub use automation::{Automation, Keyframe, Parameter, Shape};
use automation::{Cursor, Q};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

fn one() -> u32 {
    1
}
fn full() -> u32 {
    100
}
fn attack() -> u32 {
    3
}
fn release() -> u32 {
    24
}
fn level() -> u32 {
    20
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Synth {
    pub id: String,
    pub wave: [i32; 16],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub oscillator: Option<crate::Oscillator>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cutoff_hz: Option<u32>,
    #[serde(default = "level")]
    pub level: u32,
    #[serde(default)]
    pub pan: i32,
    #[serde(default = "attack")]
    pub attack_ms: u32,
    #[serde(default)]
    pub decay_ms: u32,
    #[serde(default = "full")]
    pub sustain: u32,
    #[serde(default = "release")]
    pub release_ms: u32,
    #[serde(default)]
    pub noise: u32,
    #[serde(default)]
    pub sweep_pct: u32,
    #[serde(default)]
    pub fixed_pitch: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Cell {
    pub row: u32,
    pub instrument: String,
    pub midi: u32,
    #[serde(default = "one")]
    pub length: u32,
    #[serde(default = "full")]
    pub velocity: u32,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pattern {
    pub id: String,
    pub rows: u32,
    pub notes: Vec<Cell>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub automation: Vec<Automation>,
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Transition {
    #[default]
    Cut,
    Gap,
    Crossfade,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Section {
    pub pattern: String,
    #[serde(default = "one")]
    pub repeat: u32,
    #[serde(default)]
    pub transpose: i32,
    #[serde(default)]
    pub transition: Transition,
    #[serde(default)]
    pub transition_rows: u32,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tracker {
    pub bpm: u32,
    pub instruments: Vec<Synth>,
    pub patterns: Vec<Pattern>,
    pub order: Vec<Section>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<Box<crate::Origin>>,
}

#[derive(Debug, Serialize)]
pub(crate) struct Span {
    pattern: String,
    order: usize,
    iteration: u32,
    transpose: i32,
    first_row: u32,
    rows: u32,
    at: u32,
    frames: u32,
    fade_in: u32,
    fade_out: u32,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    automation: Vec<automation::Curve>,
}
#[derive(Debug, Serialize)]
pub(crate) struct Timeline {
    bpm: u32,
    instruments: Vec<Synth>,
    spans: Vec<Span>,
    #[serde(skip_serializing_if = "legacy_bank")]
    pub(crate) spectra: Vec<Option<crate::oscillator::Spectrum>>,
}

fn legacy_bank(bank: &[Option<crate::oscillator::Spectrum>]) -> bool {
    bank.iter().all(Option::is_none)
}

#[derive(Debug, Serialize)]
pub(crate) struct TrackerNote {
    span: usize,
    row: u32,
    lane: usize,
    pub(crate) instrument: String,
    midi: u32,
    velocity: u32,
    pub(crate) seed: u32,
}

fn bad(path: &str, msg: &str) -> Error {
    Error::new("tracker", path, msg)
}
fn bounds(n: u32, lo: u32, hi: u32, path: &str) -> Result<()> {
    if (lo..=hi).contains(&n) {
        Ok(())
    } else {
        Err(bad(path, &format!("expected {lo}–{hi}")))
    }
}

impl Tracker {
    fn validate(&self, path: &str) -> Result<()> {
        bounds(self.bpm, 60, 220, &format!("{path}.bpm"))?;
        bounds(
            self.instruments.len() as u32,
            1,
            12,
            &format!("{path}.instruments"),
        )?;
        bounds(
            self.patterns.len() as u32,
            1,
            32,
            &format!("{path}.patterns"),
        )?;
        bounds(self.order.len() as u32, 1, 32, &format!("{path}.order"))?;
        let mut ids = BTreeSet::new();
        for (i, ins) in self.instruments.iter().enumerate() {
            let p = format!("{path}.instruments[{i}]");
            if !valid_id(&ins.id) || !ids.insert(&ins.id) {
                return Err(bad(&format!("{p}.id"), "expected a unique instrument ID"));
            }
            for (k, n) in ins.wave.iter().enumerate() {
                if !(-127..=127).contains(n) {
                    return Err(bad(&format!("{p}.wave[{k}]"), "expected -127 to 127"));
                }
            }
            if let Some(mode) = ins.oscillator {
                mode.validate(&p)?;
            }
            if let Some(hz) = ins.cutoff_hz {
                bounds(hz, 20, 20000, &format!("{p}.cutoff_hz"))?;
            }
            if !(-100..=100).contains(&ins.pan) {
                return Err(bad(&format!("{p}.pan"), "expected -100 to 100"));
            }
            for (name, n, limit) in [
                ("level", ins.level, 100),
                ("sustain", ins.sustain, 100),
                ("noise", ins.noise, 100),
                ("attack_ms", ins.attack_ms, 2000),
                ("decay_ms", ins.decay_ms, 2000),
                ("release_ms", ins.release_ms, 2000),
                ("sweep_pct", ins.sweep_pct, 400),
            ] {
                bounds(n, 0, limit, &format!("{p}.{name}"))?;
            }
        }
        let mut patterns = BTreeSet::new();
        for (i, pattern) in self.patterns.iter().enumerate() {
            let p = format!("{path}.patterns[{i}]");
            if !valid_id(&pattern.id) || !patterns.insert(&pattern.id) {
                return Err(bad(&format!("{p}.id"), "expected a unique pattern ID"));
            }
            bounds(pattern.rows, 1, 64, &format!("{p}.rows"))?;
            pattern.validate_curves(&ids, &p)?;
            let mut used = BTreeSet::new();
            for (j, c) in pattern.notes.iter().enumerate() {
                let key = format!("{p}.notes[{j}]");
                if !ids.contains(&c.instrument) {
                    return Err(bad(&format!("{key}.instrument"), "unknown instrument"));
                }
                bounds(c.row, 0, pattern.rows - 1, &format!("{key}.row"))?;
                bounds(c.length, 1, pattern.rows - c.row, &format!("{key}.length"))?;
                bounds(c.midi, 24, 99, &format!("{key}.midi"))?;
                bounds(c.velocity, 0, 100, &format!("{key}.velocity"))?;
                for row in c.row..c.row + c.length {
                    if !used.insert((&c.instrument, row)) {
                        return Err(bad(
                            &format!("{key}.row"),
                            "overlapping notes in one instrument column",
                        ));
                    }
                }
            }
        }
        Ok(())
    }
}

pub(crate) fn sequence(
    t: &Tracker,
    path: &str,
    start: u32,
    seed: u32,
    events: &mut Vec<Event>,
    remaining: &mut usize,
) -> Result<(u32, Timeline)> {
    t.validate(path)?;
    let lanes: BTreeMap<_, _> = t
        .instruments
        .iter()
        .enumerate()
        .map(|(i, ins)| (&ins.id, i))
        .collect();
    let frame = |row: u32| (u64::from(row) * 720000 / u64::from(t.bpm)) as u32;
    let mut spans: Vec<Span> = Vec::new();
    let mut cursor = 0;
    let mut last_overlap = 0;
    let mut point_budget = 4096;
    for (order, section) in t.order.iter().enumerate() {
        let p = format!("{path}.order[{order}]");
        let pat = t
            .patterns
            .iter()
            .find(|pat| pat.id == section.pattern)
            .ok_or_else(|| bad(&format!("{p}.pattern"), "unknown pattern"))?;
        bounds(section.repeat, 1, 16, &format!("{p}.repeat"))?;
        if !(-24..=24).contains(&section.transpose) {
            return Err(bad(
                &format!("{p}.transpose"),
                "expected -24 to 24 semitones",
            ));
        }
        if order == 0 && section.transition != Transition::Cut {
            return Err(bad(
                &format!("{p}.transition"),
                "the first pattern starts with a cut",
            ));
        }
        let rows = section.transition_rows;
        let key = format!("{p}.transition_rows");
        let mut fade = 0;
        match section.transition {
            Transition::Cut => bounds(rows, 0, 0, &key)?,
            Transition::Gap => {
                bounds(rows, 1, 64, &key)?;
                cursor += rows;
            }
            Transition::Crossfade => {
                let prev = spans.last_mut().expect("non-initial section");
                bounds(rows, 1, pat.rows.min(prev.rows), &key)?;
                if rows + last_overlap > prev.rows {
                    return Err(bad(&key, "crossfades cannot overlap one another"));
                }
                fade = frame(cursor) - frame(cursor - rows);
                prev.fade_out = fade;
                cursor -= rows;
            }
        }
        for iteration in 0..section.repeat {
            if start + frame(cursor + pat.rows) > MAX_FRAMES {
                return Err(Error::new("overrun", &p, "arrangement exceeds 30 seconds"));
            }
            if pat.notes.len() > *remaining {
                return Err(Error::new(
                    "budget",
                    &p,
                    "over 2048 tracker notes in this recipe",
                ));
            }
            *remaining -= pat.notes.len();
            let span = spans.len();
            spans.push(Span {
                pattern: pat.id.clone(),
                order,
                iteration,
                transpose: section.transpose,
                first_row: cursor,
                rows: pat.rows,
                at: start + frame(cursor),
                frames: frame(cursor + pat.rows) - frame(cursor),
                fade_in: if iteration == 0 { fade } else { 0 },
                fade_out: 0,
                automation: pat.curves(|row| start + frame(cursor + row), &mut point_budget, &p)?,
            });
            for cell in &pat.notes {
                let lane = lanes[&cell.instrument];
                let ins = &t.instruments[lane];
                let midi = cell.midi as i32
                    + if ins.fixed_pitch {
                        0
                    } else {
                        section.transpose
                    };
                if !(24..=99).contains(&midi) {
                    return Err(bad(
                        &format!("{p}.transpose"),
                        "transposed note outside MIDI 24–99",
                    ));
                }
                let pos = cursor + cell.row;
                // Stable per instrument and local row, including on a pattern repeat.
                let salt = ins.id.bytes().fold(2166136261u32, |x, b| {
                    (x ^ u32::from(b)).wrapping_mul(16777619)
                });
                let note = TrackerNote {
                    span,
                    row: cell.row,
                    lane,
                    instrument: ins.id.clone(),
                    midi: midi as u32,
                    velocity: cell.velocity,
                    seed: seed ^ salt ^ cell.row.wrapping_mul(0x9e3779b9),
                };
                events.push(Event {
                    at: start + frame(pos),
                    frames: frame(pos + cell.length) - frame(pos),
                    source: Source::TrackerNote(note),
                });
            }
            cursor += pat.rows;
            last_overlap = if iteration == 0 && fade > 0 { rows } else { 0 };
        }
    }
    events.sort_by_key(|e| match &e.source {
        Source::TrackerNote(n) => (e.at, n.span, n.lane),
        _ => unreachable!(),
    });
    Ok((
        frame(cursor),
        Timeline {
            bpm: t.bpm,
            instruments: t.instruments.clone(),
            spectra: t
                .instruments
                .iter()
                .map(|s| {
                    s.oscillator
                        .map(|m| crate::oscillator::Spectrum::tracker(m, &s.wave))
                })
                .collect(),
            spans,
        },
    ))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CellEdit {
    pub cue: String,
    pub pattern: String,
    pub row: u32,
    pub instrument: String,
    pub note: CellValue,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum CellValue {
    Note(NoteValue),
    Clear(Clear),
    Interpolate(Interpolation),
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NoteValue {
    pub midi: u32,
    #[serde(default = "one")]
    pub length: u32,
    #[serde(default = "full")]
    pub velocity: u32,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Clear {
    Off,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Column {
    Midi,
    Velocity,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Interpolation {
    pub interpolate: Column,
    pub end_row: u32,
}

pub fn edit_cell(recipe: &Recipe, edit: &CellEdit) -> Result<Recipe> {
    let mut result = recipe.clone();
    let cue = result
        .cues
        .iter_mut()
        .find(|c| c.id == edit.cue)
        .ok_or_else(|| bad("cell.cue", "unknown cue"))?;
    let Sound::Tracker(t) = &mut cue.sound else {
        return Err(bad("cell.cue", "expected a tracker cue"));
    };
    if !t.instruments.iter().any(|i| i.id == edit.instrument) {
        return Err(bad("cell.instrument", "unknown instrument"));
    }
    let pat = t
        .patterns
        .iter_mut()
        .find(|p| p.id == edit.pattern)
        .ok_or_else(|| bad("cell.pattern", "unknown pattern"))?;
    pat.write(edit)?;
    if let Some(origin) = &mut t.origin {
        if edit.pattern == "series" {
            origin.edits.push(edit.clone());
        }
        return crate::edition::finish(result);
    }
    plan(&result)?;
    Ok(result)
}

impl Pattern {
    pub(crate) fn write(&mut self, edit: &CellEdit) -> Result<()> {
        let pat = self;
        if edit.row >= pat.rows {
            return Err(bad("cell.row", "row outside pattern"));
        }
        let target = pat
            .notes
            .iter()
            .position(|c| c.row == edit.row && c.instrument == edit.instrument);
        match &edit.note {
            CellValue::Note(v) => {
                bounds(v.midi, 24, 99, "cell.note.midi")?;
                bounds(v.length, 1, pat.rows - edit.row, "cell.note.length")?;
                bounds(v.velocity, 0, 100, "cell.note.velocity")?;
                if pat.notes.iter().any(|n| {
                    n.instrument == edit.instrument
                        && n.row != edit.row
                        && n.row < edit.row + v.length
                        && edit.row < n.row.saturating_add(n.length)
                }) {
                    return Err(bad(
                        "cell.row",
                        "overlapping notes in one instrument column",
                    ));
                }
                let cell = Cell {
                    row: edit.row,
                    instrument: edit.instrument.clone(),
                    midi: v.midi,
                    length: v.length,
                    velocity: v.velocity,
                };
                if let Some(i) = target {
                    pat.notes[i] = cell;
                } else {
                    pat.notes.push(cell);
                }
            }
            CellValue::Interpolate(range) => {
                let end = range.end_row;
                if end <= edit.row || end >= pat.rows {
                    return Err(bad(
                        "cell.note.end_row",
                        "expected a later row inside the pattern",
                    ));
                }
                let endpoint = |row| {
                    pat.notes
                        .iter()
                        .find(|n| n.row == row && n.instrument == edit.instrument)
                        .map(|n| match range.interpolate {
                            Column::Midi => n.midi,
                            Column::Velocity => n.velocity,
                        })
                        .ok_or_else(|| bad("cell.row", "both endpoints must start a note"))
                };
                let (a, b) = (endpoint(edit.row)?, endpoint(end)?);
                // An edit can arrive before plan validation on the CLI.
                let width = u64::from(end - edit.row);
                let mut found = false;
                for n in &mut pat.notes {
                    if n.instrument == edit.instrument && edit.row < n.row && n.row < end {
                        // Round the positive weighted mean to nearest, ties upward.
                        let value = ((u64::from(a) * u64::from(end - n.row)
                            + u64::from(b) * u64::from(n.row - edit.row)
                            + width / 2)
                            / width) as u32;
                        match range.interpolate {
                            Column::Midi => n.midi = value,
                            Column::Velocity => n.velocity = value,
                        }
                        found = true;
                    }
                }
                if !found {
                    return Err(bad("cell.note.end_row", "no note starts between endpoints"));
                }
            }
            CellValue::Clear(_) => {
                let i = target.ok_or_else(|| bad("cell.row", "no note starts at this row"))?;
                pat.notes.remove(i);
            }
        }
        Ok(())
    }
}

fn ramp(x: u32, n: u32) -> i32 {
    if n == 0 || x >= n {
        1024
    } else {
        (u64::from(x) * 1024 / u64::from(n)) as i32
    }
}

// Linear interpolation includes the wrap from sample 15 to sample 0.
fn wavetable(table: &[i32; 16], phase: u32) -> i32 {
    let index = (phase >> 28) as usize;
    let f = ((phase >> 12) & 65535) as i32;
    (table[index] * (65536 - f) + table[(index + 1) & 15] * f) / 256
}

pub(crate) fn render_note(
    note: &TrackerNote,
    timeline: &Timeline,
    e: &Event,
    gain: u32,
    pan: i32,
    out: &mut [i32],
) {
    let ins = &timeline.instruments[note.lane];
    let span = &timeline.spans[note.span];
    let mut rng = crate::dsp::Stream(note.seed);
    let mut phase = 0u32;
    let step = crate::dsp::note_step(note.midi);
    let spectrum = timeline.spectra[note.lane].as_ref();
    let filter = ins.cutoff_hz.map(crate::mixer::pole);
    let mut low = [crate::mixer::Low::default(), crate::mixer::Low::default()];
    let attack = (ins.attack_ms * 48).max(1);
    let release = (ins.release_ms * 48).max(1);
    let decay = ins.decay_ms * 48;
    let mut volume = Cursor::new(&span.automation, &ins.id, Parameter::Gain);
    let mut balance = Cursor::new(&span.automation, &ins.id, Parameter::Pan);
    let mut cutoff = Cursor::new(&span.automation, &ins.id, Parameter::CutoffHz);
    let level = i64::from(gain * ins.level * note.velocity);
    for i in 0..e.frames {
        let age = e.at + i - span.at;
        let left = span.frames - 1 - age;
        let mix = if age < span.fade_in {
            ramp(age, span.fade_in - 1)
        } else if left < span.fade_out {
            ramp(left, span.fade_out - 1)
        } else {
            1024
        };
        let envelope = if i < attack {
            ramp(i, attack)
        } else {
            1024 - (100 - ins.sustain) as i32 * ramp(i - attack, decay) / 100
        };
        let release_gain = ramp(e.frames - 1 - i, release);
        // Evaluate the guard at the instantaneous pitch, including the 60 ms sweep.
        let bend = ins.sweep_pct * (1024 - ramp(i, 2880)) as u32;
        let advance = (u64::from(step) * u64::from(102400 + bend) / 102400) as u32;
        let tone = match spectrum {
            None => wavetable(&ins.wave, phase),
            Some(bank) => bank.sample(phase, advance),
        };
        let noise = ins.noise as i32;
        let sample = (tone * (100 - noise) + rng.noise() * noise) / 100;
        let mut x = i64::from(sample);
        let frame = e.at + i;
        let coefficient = match &mut cutoff {
            Some(c) => Some(crate::mixer::pole((c.value(frame) / Q) as u32)),
            None => filter,
        };
        if let Some(a) = coefficient {
            for state in &mut low {
                x = state.tick(x, a);
            }
        }
        let x = match &mut volume {
            Some(c) => x * level * c.value(frame) / (1_000_000 * 100 * Q),
            None => x * level / 1_000_000,
        };
        let x = (x * i64::from(envelope) * i64::from(release_gain) * i64::from(mix)
            / (1024 * 1024 * 1024)) as i32;
        let at = 2 * frame as usize;
        if let Some(c) = &mut balance {
            let p = (i64::from(pan) * Q + c.value(frame)).clamp(-100 * Q, 100 * Q);
            out[at] += (i64::from(x) * (100 * Q - p.max(0)) / (100 * Q)) as i32;
            out[at + 1] += (i64::from(x) * (100 * Q + p.min(0)) / (100 * Q)) as i32;
        } else {
            let p = (pan + ins.pan).clamp(-100, 100);
            out[at] += x * (100 - p.max(0)) / 100;
            out[at + 1] += x * (100 + p.min(0)) / 100;
        }
        phase = phase.wrapping_add(advance);
    }
}
