//! The only filesystem boundary. Never take paths from a JSON document.
use demolab_core::*;
use serde_json::{json, Value};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;

fn io(path: &Path, e: std::io::Error) -> Error {
    Error::new("io", path.display().to_string(), e.to_string())
}
pub fn read(path: &Path, max: usize) -> Result<Vec<u8>> {
    let mut data = Vec::new();
    let file = File::open(path).map_err(|e| io(path, e))?;
    if !file.metadata().map_err(|e| io(path, e))?.is_file() {
        return Err(Error::new(
            "io",
            path.display().to_string(),
            "expected regular file",
        ));
    }
    file.take(max as u64 + 1)
        .read_to_end(&mut data)
        .map_err(|e| io(path, e))?;
    Ok(data)
}
fn put(dir: &Path, name: &str, data: &[u8]) -> Result<()> {
    new_file(&dir.join(name), data)
}
pub fn new_file(path: &Path, data: &[u8]) -> Result<()> {
    File::create_new(path)
        .and_then(|mut f| f.write_all(data))
        .map_err(|e| io(path, e))
}

fn bundle<F>(
    r: &Recipe,
    select: &str,
    stems: bool,
    selected: Option<&Reply>,
    mut emit: F,
) -> Result<Value>
where
    F: FnMut(&str, &[u8]) -> Result<()>,
{
    let p = plan(r)?;
    let mut receipt = report(r, &p);
    receipt["select"] = json!(select);
    receipt["stems"] = json!(stems);
    emit("recipe.json", &compact(r))?;
    emit("plan.json", &compact(&p))?;
    for bus in std::iter::once(select).chain(BUSES.into_iter().filter(|_| stems)) {
        let file = format!("{bus}.wav");
        // Export the exact bytes already returned by the shared API. Verification
        // never supplies a cached result and always re-synthesizes every file.
        if let Some(reply) = selected.filter(|_| bus == select) {
            let info = &reply.json["result"];
            receipt["files"][&file] = json!({
                "sha256": info["wav_sha256"], "bytes": reply.wav.len(),
                "peak": info["peak"], "clipped": info["clipped"]
            });
            emit(&file, &reply.wav)?;
            continue;
        }
        let a = render(&p, bus)?;
        let wav = a.wav();
        receipt["files"][&file] =
            json!({"sha256":digest(&wav),"bytes":wav.len(),"peak":a.peak,"clipped":a.clipped});
        emit(&file, &wav)?;
    }
    Ok(receipt)
}
pub fn export(dir: &Path, q: &Request, stems: bool, reply: &mut Reply) -> Result<()> {
    if stems && q.selection() != "mix" {
        return Err(Error::new("option", "--stems", "requires mix output"));
    }
    let r = q
        .recipe
        .as_ref()
        .ok_or_else(|| Error::new("recipe", "input", "expected a recipe"))?;
    fs::create_dir(dir).map_err(|e| io(dir, e))?;
    let receipt = bundle(r, q.selection(), stems, Some(reply), |name, bytes| {
        put(dir, name, bytes)
    })?;
    // Final commit marker. An interrupted export cannot be mistaken for a verified bank.
    put(dir, "receipt.json", &compact(&receipt))?;
    reply.json["result"]["output"] = json!(dir);
    reply.json["result"]["files"] = receipt["files"].clone();
    Ok(())
}
pub fn verify(path: &Path) -> Result<Value> {
    let dir = if path.is_dir() {
        path
    } else if path.file_name().is_some_and(|f| f == "receipt.json") {
        path.parent().unwrap_or(Path::new("."))
    } else {
        return Err(Error::new(
            "path",
            "verify",
            "expected a directory or receipt.json",
        ));
    };
    let saved = read(&dir.join("receipt.json"), MAX_INPUT)?;
    let doc: Value = decode(&saved)?;
    let select = doc["select"]
        .as_str()
        .filter(|s| *s == "mix" || BUSES.contains(s))
        .ok_or_else(|| Error::new("receipt", "select", "unknown output"))?;
    let stems = doc["stems"]
        .as_bool()
        .ok_or_else(|| Error::new("receipt", "stems", "expected boolean"))?;
    let r: Recipe = decode(&read(&dir.join("recipe.json"), MAX_INPUT)?)?;
    let expected = bundle(&r, select, stems, None, |name, bytes| {
        let got = read(&dir.join(name), bytes.len())?;
        if got != bytes {
            let offset = got
                .iter()
                .zip(bytes)
                .position(|(a, b)| a != b)
                .unwrap_or(got.len().min(bytes.len()));
            let detail = if name.ends_with(".wav") && offset >= 44 {
                format!(
                    "frame {}, channel {}",
                    (offset - 44) / 4,
                    (offset - 44) % 4 / 2
                )
            } else {
                format!("byte {offset}")
            };
            return Err(Error::new(
                "mismatch",
                name,
                format!("first difference at {detail}"),
            ));
        }
        Ok(())
    })?;
    if compact(&expected) != saved {
        return Err(Error::new(
            "mismatch",
            "receipt.json",
            "receipt differs from regenerated metadata",
        ));
    }
    Ok(json!({"verified":true,"receipt":expected}))
}

pub fn batch(op: &str, source: &str, out: Option<&str>) -> Result<Value> {
    let verify = op == "verify-batch";
    let path = Path::new(source);
    let bytes = if verify {
        read(&path.join("jobs.jsonl"), MAX_INPUT)?
    } else if source == "-" {
        let mut bytes = Vec::new();
        std::io::stdin()
            .lock()
            .take(MAX_INPUT as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| io(path, e))?;
        bytes
    } else {
        read(path, MAX_INPUT)?
    };
    let jobs =
        std::str::from_utf8(&bytes).map_err(|_| Error::new("json", "jsonl", "expected UTF-8"))?;
    let batch = agent::compile(jobs, op == "preflight")?;
    let dir = if verify {
        path
    } else if let Some(dest) = out {
        let dir = Path::new(dest);
        fs::create_dir(dir).map_err(|e| io(dir, e))?;
        put(dir, "jobs.jsonl", &bytes)?;
        dir
    } else {
        return Ok(batch.report);
    };
    let emit = |name: &str, data: &[u8]| -> Result<()> {
        if !verify {
            return put(dir, name, data);
        }
        if read(&dir.join(name), data.len())? != data {
            return Err(Error::new("mismatch", name, "batch replay differs"));
        }
        Ok(())
    };
    for row in batch.report["jobs"].as_array().unwrap() {
        if let Some(name) = row["file"].as_str() {
            let off = row["offset"].as_u64().unwrap() as usize;
            let len = row["bytes"].as_u64().unwrap() as usize;
            emit(name, &batch.audio[off..off + len])?;
        }
    }
    emit("report.json", &compact(&batch.report))?;
    Ok(batch.report)
}
