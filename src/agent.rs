//! Bounded, offline compilation of existing render jobs. No filesystem access.
use crate::{
    compact, decode, digest, error_id, plan, render, Error, Request, Result, BUSES, MAX_INPUT,
    PROFILE, RATE,
};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

pub const FORMAT: &str = "demolab.batch.v1";
pub const MAX_JOBS: usize = 32;
pub const FRAME_BUDGET: u32 = RATE * 60;

pub struct Batch {
    pub report: Value,
    /// Complete WAVs concatenated in successful job order. Empty for preflight.
    pub audio: Vec<u8>,
}

/// Compile one bounded UTF-8 JSON Lines document. Inspect report.failed even
/// on success. A bad row never suppresses diagnostics for the following rows.
pub fn compile(jsonl: &str, preflight: bool) -> Result<Batch> {
    if jsonl.len() > MAX_INPUT || jsonl.is_empty() || jsonl.lines().count() > MAX_JOBS {
        return Err(Error::new(
            "budget",
            "jsonl",
            "expected 1–32 lines and at most 65536 bytes",
        ));
    }
    let mut ids = BTreeSet::new();
    let mut hashes = BTreeMap::new();
    let mut audio = Vec::new();
    let mut frames = 0;
    let mut jobs = Vec::new();
    let mut failed = 0;
    for (i, line) in jsonl.lines().enumerate() {
        let bytes = line.as_bytes();
        let mut compile_row = || -> Result<Value> {
            let q: Request = decode(bytes)?;
            q.validate()?;
            if q.op != "render" || q.monitor.unwrap_or(false) {
                return Err(Error::new(
                    "operation",
                    "op",
                    "expected a render job without monitoring",
                ));
            }
            let id =
                q.id.as_deref()
                    .ok_or_else(|| Error::new("id", "id", "provide a stable job ID"))?;
            let key = id.to_ascii_lowercase();
            if ids.contains(&key) {
                return Err(Error::new(
                    "duplicate",
                    "id",
                    "ID already used by a successful row (case insensitive)",
                ));
            }
            let select = q.selection();
            if select != "mix" && !BUSES.contains(&select) {
                return Err(Error::new(
                    "select",
                    "select",
                    "expected mix, speech, sfx or music",
                ));
            }
            let recipe = q.recipe.as_ref().unwrap();
            let p = plan(recipe)?;
            if p.frames > FRAME_BUDGET - frames {
                return Err(Error::new(
                    "budget",
                    "frames",
                    "batch exceeds 2880000 stereo frames",
                ));
            }
            let mut row = json!({"ok":true,"id":id,"select":select,"frames":p.frames,
                "events":p.event_count(),"recipe_sha256":digest(&compact(recipe)),
                "plan_sha256":digest(&compact(&p))});
            if !preflight {
                let pcm = render(&p, select)?;
                let wav = pcm.wav();
                let hash = digest(&wav);
                let original = hashes.entry(hash.clone()).or_insert_with(|| id.to_owned());
                if original != id {
                    row["same_audio_as"] = json!(original);
                }
                row["file"] = json!(format!("asset-{id}.wav"));
                row["offset"] = json!(audio.len());
                row["bytes"] = json!(wav.len());
                row["wav_sha256"] = json!(hash);
                row["peak"] = json!(pcm.peak);
                row["clipped"] = json!(pcm.clipped);
                row["silent"] = json!(pcm.peak == 0);
                audio.extend_from_slice(&wav);
            }
            ids.insert(key);
            frames += p.frames;
            Ok(row)
        };
        let mut row = compile_row().unwrap_or_else(|error| {
            failed += 1;
            json!({"ok":false,"id":error_id(bytes),"error":error})
        });
        row["line"] = json!(i + 1);
        jobs.push(row);
    }
    let report = json!({"format":FORMAT,"profile":PROFILE,"rate":RATE,"preflight":preflight,
        "input_sha256":digest(jsonl.as_bytes()),"frames":frames,"bytes":audio.len(),
        "succeeded":jobs.len()-failed,"failed":failed,"jobs":jobs});
    Ok(Batch { report, audio })
}
