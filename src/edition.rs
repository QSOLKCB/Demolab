//! Non-destructive source revisions and the handoff to the tracker.
//! Store only one starting map, sparse gestures, and the frozen handoff.
//! Replay both logs before accepting a saved score.
use crate::spectral::Lineage;
use crate::{
    compact, digest, plan, CellEdit, Error, Mapping, Recipe, Result, Series, Sound, Spectral,
    Streams, Tracker, MAX_INPUT,
};
use serde::{Deserialize, Serialize};

const MAX_EDITS: usize = 256;
fn bad(path: &str, msg: &str) -> Error {
    Error::new("edition", path, msg)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Point {
    pub row: usize,
    pub value: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct CurveEdit {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub points: Vec<Point>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub values: Option<Vec<i32>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mapping: Option<Mapping>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub root: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bpm: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub streams: Option<Streams>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct History {
    pub source: Series,
    pub mapping: Mapping,
    pub root: u32,
    pub bpm: u32,
    pub streams: Streams,
    pub mapping_sha256: String,
    pub edits: Vec<CurveEdit>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Origin {
    pub take: Spectral,
    pub edits: Vec<CellEdit>,
}

#[derive(Debug, Serialize)]
pub(crate) struct Edition {
    original_mapping_sha256: String,
    curve_edits: usize,
    note_edits: usize,
    history_sha256: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    score_sha256: Option<String>,
}

impl Edition {
    pub(crate) fn new(
        take: &Spectral,
        mapping: &str,
        edits: &[CellEdit],
        score: Option<&Tracker>,
    ) -> Self {
        Self {
            original_mapping_sha256: take
                .history
                .as_ref()
                .map_or_else(|| mapping.to_owned(), |h| h.mapping_sha256.clone()),
            curve_edits: take.history.as_ref().map_or(0, |h| h.edits.len()),
            note_edits: edits.len(),
            history_sha256: digest(&compact(&(mapping, &take.history, edits))),
            score_sha256: score
                .map(|s| digest(&compact(&(&s.bpm, &s.instruments, &s.patterns, &s.order)))),
        }
    }
}

impl History {
    fn start(s: &Spectral, mapping_sha256: String) -> Self {
        Self {
            source: s.source.clone(),
            mapping: s.mapping,
            root: s.root,
            bpm: s.bpm,
            streams: s.streams.clone(),
            mapping_sha256,
            edits: vec![],
        }
    }
    fn original(&self) -> Spectral {
        Spectral {
            source: self.source.clone(),
            mapping: self.mapping,
            root: self.root,
            bpm: self.bpm,
            streams: self.streams.clone(),
            history: None,
            frozen: None,
        }
    }
    fn replay(&self, path: &str, seed: u32) -> Result<Spectral> {
        let mut s = self.original();
        if s.compile(path, seed)?.1.mapping_sha256 != self.mapping_sha256 {
            return Err(bad(path, "original mapping or seed changed"));
        }
        for (i, e) in self.edits.iter().enumerate() {
            e.apply(&mut s, &format!("{path}.edits[{i}]"))?;
        }
        Ok(s)
    }
    pub(crate) fn verify(&self, s: &Spectral, path: &str, seed: u32) -> Result<()> {
        if !(1..=MAX_EDITS).contains(&self.edits.len()) {
            return Err(bad(path, "expected 1–256 curve edits"));
        }
        let end = self.replay(path, seed)?;
        if end.source != s.source
            || end.mapping != s.mapping
            || end.root != s.root
            || end.bpm != s.bpm
            || end.streams != s.streams
        {
            return Err(bad(
                path,
                "mapping differs from recorded edits, use curve to revise",
            ));
        }
        Ok(())
    }
}

impl CurveEdit {
    fn apply(&self, s: &mut Spectral, path: &str) -> Result<()> {
        let old = s.source.clone();
        if let Some(values) = &self.values {
            if !self.points.is_empty() {
                return Err(bad(path, "choose points or values"));
            }
            s.source.values = values.clone();
        }
        let mut seen = std::collections::BTreeSet::new();
        for p in &self.points {
            if !seen.insert(p.row) {
                return Err(bad(path, "duplicate point row"));
            }
            *s.source
                .values
                .get_mut(p.row)
                .ok_or_else(|| bad(path, "point outside source"))? = p.value;
        }
        if let Some(v) = &self.id {
            s.source.id = v.clone()
        }
        if let Some(v) = &self.revision {
            s.source.revision = v.clone()
        }
        if s.source != old {
            s.source.parent_sha256 = Some(digest(&compact(&old)));
        } else if self.mapping.unwrap_or(s.mapping) == s.mapping
            && self.bpm.unwrap_or(s.bpm) == s.bpm
            && self.root.unwrap_or(s.root) == s.root
            && self.streams.as_ref().unwrap_or(&s.streams) == &s.streams
        {
            return Err(bad(path, "edit makes no change"));
        }
        if let Some(v) = self.mapping {
            s.mapping = v
        }
        if let Some(v) = self.root {
            s.root = v
        }
        if let Some(v) = self.bpm {
            s.bpm = v
        }
        if let Some(v) = &self.streams {
            s.streams = v.clone()
        }
        s.frozen = None;
        s.validate_map(path)
    }
}

impl Origin {
    fn replay(&self, tracker: &Tracker, cue: &str, path: &str) -> Result<crate::Pattern> {
        if self.edits.len() > MAX_EDITS {
            return Err(bad(path, "maximum 256 note edits"));
        }
        let frozen = self
            .take
            .frozen
            .as_ref()
            .ok_or_else(|| bad(path, "missing frozen mapping"))?;
        let mut pattern = crate::Pattern {
            id: "series".into(),
            automation: Vec::new(),
            rows: self.take.source.values.len() as u32,
            notes: frozen.notes.clone(),
        };
        for (i, e) in self.edits.iter().enumerate() {
            if e.cue != cue
                || e.pattern != "series"
                || !tracker.instruments.iter().any(|ins| ins.id == e.instrument)
            {
                return Err(bad(path, "wrong cue, pattern or instrument in edit log"));
            }
            pattern.write(e).map_err(|mut err| {
                err.path = format!("{path}.edits[{i}].{}", err.path);
                err
            })?;
        }
        Ok(pattern)
    }
    pub(crate) fn verify(
        &self,
        tracker: &Tracker,
        cue: &str,
        path: &str,
        seed: u32,
    ) -> Result<Lineage> {
        let (_, mut info) = self.take.compile(&format!("{path}.take"), seed)?;
        let expected = self.replay(tracker, cue, path)?;
        if !tracker
            .patterns
            .iter()
            .any(|p| p.id == "series" && p.rows == expected.rows && p.notes == expected.notes)
        {
            return Err(bad(
                path,
                "series differs from recorded notes, use cell to revise",
            ));
        }
        info.edition = Some(Edition::new(
            &self.take,
            &info.mapping_sha256,
            &self.edits,
            Some(tracker),
        ));
        Ok(info)
    }
}

// Keep saved recipes small enough to send back to the studio with a request envelope.
pub(crate) fn finish(result: Recipe) -> Result<Recipe> {
    if compact(&result).len() > MAX_INPUT - 512 {
        return Err(Error::new(
            "budget",
            "recipe",
            "edited recipe exceeds 65024 bytes",
        ));
    }
    plan(&result)?;
    Ok(result)
}

pub fn revise(
    recipe: &Recipe,
    op: &str,
    cue: Option<&str>,
    curve: Option<&CurveEdit>,
) -> Result<Recipe> {
    if (op == "curve") != curve.is_some() {
        return Err(bad("curve", "supply a curve edit only for curve"));
    }
    plan(recipe)?;
    let mut result = recipe.clone();
    let mut candidates = result.cues.iter_mut().filter(|c| {
        cue.is_none_or(|id| id == c.id)
            && match &c.sound {
                Sound::Spectral(_) => op != "remap",
                Sound::Tracker(t) => t.origin.is_some() && !matches!(op, "derive" | "curve"),
                _ => false,
            }
    });
    let c = candidates
        .next()
        .ok_or_else(|| bad("cue", "no matching source or derived score"))?;
    if candidates.next().is_some() {
        return Err(bad("cue", "select one cue by ID"));
    }
    let seed = c.seed ^ result.seed.rotate_left(13);
    let nothing = || bad("undo", "no recorded edits to undo");
    match (&mut c.sound, op) {
        (Sound::Spectral(s), "curve") => {
            let edit = curve.unwrap();
            if s.history.is_none() {
                s.history = Some(Box::new(History::start(
                    s,
                    s.compile("sound", seed)?.1.mapping_sha256,
                )));
            }
            edit.apply(s, "curve")?;
            s.history.as_mut().unwrap().edits.push(edit.clone());
        }
        (Sound::Spectral(s), "derive") => {
            s.freeze(seed)?;
            let (mut t, _) = s.compile("sound", seed)?;
            t.origin = Some(Box::new(Origin {
                take: s.clone(),
                edits: vec![],
            }));
            c.sound = Sound::Tracker(t);
        }
        (Sound::Spectral(s), "undo") => {
            let mut h = s.history.take().ok_or_else(nothing)?;
            h.edits.pop().ok_or_else(nothing)?;
            *s = h.replay("history", seed)?;
            if !h.edits.is_empty() {
                s.history = Some(h)
            }
        }
        (Sound::Tracker(t), "undo") => {
            let mut origin = t.origin.take().ok_or_else(nothing)?;
            origin.edits.pop().ok_or_else(nothing)?;
            let series = origin.replay(t, &c.id, "origin")?;
            t.patterns
                .iter_mut()
                .find(|p| p.id == "series")
                .ok_or_else(nothing)?
                .notes = series.notes;
            t.origin = Some(origin);
        }
        (sound, "original" | "remap") => {
            let mut take = match sound {
                Sound::Spectral(s) => s.clone(),
                Sound::Tracker(t) => t.origin.as_ref().unwrap().take.clone(),
                _ => unreachable!(),
            };
            if op == "original" {
                if let Some(h) = take.history.take() {
                    take = h.original()
                }
                take.freeze(seed)?;
            }
            *sound = Sound::Spectral(take);
        }
        _ => return Err(bad("op", "expected curve, derive, original, remap or undo")),
    }
    finish(result)
}
