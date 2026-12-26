//! DMLB v1. Validate, synthesize and verify a bank before the first audio callback.
use crate::{
    compact, decode, digest, plan, render, valid_id, Audio, Error, Recipe, Result, MAX_FRAMES,
    MAX_INPUT, RATE,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::VecDeque;

pub const BANK_FORMAT: &str = "demolab.bank.v1";
pub const LOG_FORMAT: &str = "demolab.events.v1";
pub const MAX_ASSETS: usize = 32;
pub const MAX_BANK_FRAMES: u32 = 60 * RATE;
pub const VOICES: usize = 16;
pub const MAX_EVENTS: usize = 1024;
pub const MAX_BLOCK: usize = 4096;
const HEADER: usize = 48;

pub fn info() -> Value {
    json!({"format":BANK_FORMAT,"magic":"DMLB","version":1,"event_format":LOG_FORMAT,
    "rate":RATE,"channels":2,"encoding":"pcm_s16le","max_bank_bytes":MAX_INPUT,
    "max_assets":MAX_ASSETS,"max_bank_frames":MAX_BANK_FRAMES,"slots":VOICES,
    "max_events":MAX_EVENTS,"max_log_frames":MAX_FRAMES,"max_block":MAX_BLOCK,
    "commands":["play","set","stop","stop_all"],"example":demo()})
}

pub fn demo() -> Manifest {
    decode(include_bytes!("../examples/relay-bank.json")).expect("embedded game bank")
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub format: String,
    pub name: String,
    pub assets: Vec<Asset>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Asset {
    pub id: String,
    #[serde(default)]
    pub looped: bool,
    #[serde(default = "mix")]
    pub select: String,
    pub recipe: Recipe,
}
fn mix() -> String {
    "mix".into()
}

pub struct Bank {
    manifest: Manifest,
    clips: Vec<Audio>,
    bytes: Vec<u8>,
    hash: String,
}
fn bad(path: &str, msg: &str) -> Error {
    Error::new("bank", path, msg)
}
fn prefix(mut e: Error, i: usize) -> Error {
    e.path = format!(
        "assets[{i}].{}",
        if e.path == "select" {
            e.path
        } else {
            format!("recipe.{}", e.path)
        }
    );
    e
}
impl Bank {
    /// Asset order is canonical by ID. Play commands resolve the ID once on submission.
    pub fn compile(mut manifest: Manifest) -> Result<Self> {
        if manifest.format != BANK_FORMAT {
            return Err(bad("format", "expected demolab.bank.v1"));
        }
        if manifest.name.trim().is_empty()
            || manifest.name.chars().count() > 64
            || manifest.name.chars().any(char::is_control)
        {
            return Err(bad("name", "use 1–64 printable characters"));
        }
        let count = manifest.assets.len();
        if !(1..=MAX_ASSETS).contains(&count) {
            return Err(bad("assets", "expected 1–32 assets"));
        }
        let mut ids = std::collections::BTreeSet::new();
        let mut frames = 0;
        let mut plans = Vec::with_capacity(count);
        for (i, a) in manifest.assets.iter().enumerate() {
            if !valid_id(&a.id) || !ids.insert(&a.id) {
                return Err(bad(
                    &format!("assets[{i}].id"),
                    "expected unique ASCII identifier",
                ));
            }
            if a.select != "mix" && !crate::BUSES.contains(&a.select.as_str()) {
                return Err(bad(
                    &format!("assets[{i}].select"),
                    "choose mix, music, speech or sfx",
                ));
            }
            let p = plan(&a.recipe).map_err(|e| prefix(e, i))?;
            frames += p.frames();
            if frames > MAX_BANK_FRAMES {
                return Err(bad("assets", "decoded bank exceeds 60 seconds"));
            }
            plans.push((a.id.clone(), p));
        }
        manifest.assets.sort_by(|a, b| a.id.cmp(&b.id));
        plans.sort_by(|a, b| a.0.cmp(&b.0));
        let mut payload = compact(&manifest);
        if HEADER + payload.len() + count * 32 > MAX_INPUT {
            return Err(bad("assets", "normalized bank exceeds 65536 bytes"));
        }
        let mut clips = Vec::with_capacity(count);
        for (a, (_, p)) in manifest.assets.iter().zip(plans) {
            let clip = render(&p, &a.select)?;
            payload.extend_from_slice(&Sha256::digest(clip.wav()));
            clips.push(clip);
        }
        let mut bytes = Vec::with_capacity(HEADER + payload.len());
        bytes.extend_from_slice(b"DMLB");
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&(count as u16).to_le_bytes());
        bytes.extend_from_slice(&RATE.to_le_bytes());
        bytes.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        bytes.extend_from_slice(&Sha256::digest(&payload));
        bytes.extend_from_slice(&payload);
        Ok(Self {
            manifest,
            clips,
            hash: digest(&bytes),
            bytes,
        })
    }
    /// No partial installs. Check the envelope before parsing any asset.
    pub fn load(bytes: &[u8]) -> Result<Self> {
        if !(HEADER..=MAX_INPUT).contains(&bytes.len()) || &bytes[..4] != b"DMLB" {
            return Err(bad("bank", "invalid DMLB header or size"));
        }
        if bytes[4..6] != 1u16.to_le_bytes() || bytes[8..12] != RATE.to_le_bytes() {
            return Err(bad("version", "unsupported bank version or sample rate"));
        }
        let count = u16::from_le_bytes([bytes[6], bytes[7]]) as usize;
        let payload = &bytes[HEADER..];
        if !(1..=MAX_ASSETS).contains(&count)
            || payload.len() <= count * 32
            || bytes[12..16] != (payload.len() as u32).to_le_bytes()
        {
            return Err(bad("bank", "invalid asset count or payload length"));
        }
        if Sha256::digest(payload)[..] != bytes[16..HEADER] {
            return Err(bad("bank", "payload checksum mismatch"));
        }
        let m: Manifest = decode(&payload[..payload.len() - count * 32])?;
        if m.assets.len() != count {
            return Err(bad("assets", "count mismatch"));
        }
        let bank = Self::compile(m)?;
        if bank.bytes != bytes {
            return Err(bad(
                "bank",
                "non-canonical manifest or asset WAV hash mismatch",
            ));
        }
        Ok(bank)
    }
    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
    pub fn sha256(&self) -> &str {
        &self.hash
    }
    pub fn report(&self) -> Value {
        let frames: usize = self.clips.iter().map(|c| c.samples.len() / 2).sum();
        let hashes = &self.bytes[self.bytes.len() - 32 * self.clips.len()..];
        let assets: Vec<_> = self
            .manifest
            .assets
            .iter()
            .zip(&self.clips)
            .zip(hashes.chunks_exact(32))
            .map(|((a, c), h)| {
                json!({"id":a.id,"select":a.select,"looped":a.looped,"frames":c.samples.len()/2,
            "peak":c.peak,"clipped":c.clipped,"wav_sha256":hex(h)})
            })
            .collect();
        json!({"format":BANK_FORMAT,"name":self.manifest.name,"bank_sha256":self.hash,
            "bank_bytes":self.bytes.len(),"pcm_bytes":frames*4,"rate":RATE,"assets":assets})
    }
}
fn hex(data: &[u8]) -> String {
    const DIGITS: &[u8] = b"0123456789abcdef";
    data.iter()
        .flat_map(|b| {
            [
                DIGITS[(b >> 4) as usize] as char,
                DIGITS[(b & 15) as usize] as char,
            ]
        })
        .collect()
}
pub(crate) fn pack(manifest: Manifest) -> Result<Value> {
    let bank = Bank::compile(manifest)?;
    let mut data = bank.report();
    data["bank_hex"] = json!(hex(bank.bytes()));
    Ok(data)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventLog {
    pub format: String,
    pub bank_sha256: String,
    pub frames: u32,
    pub events: Vec<Event>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Event {
    pub frame: u64,
    pub command: Command,
}
fn unity() -> u32 {
    100
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    Play {
        slot: usize,
        asset: String,
        #[serde(default = "unity")]
        gain: u32,
        #[serde(default)]
        pan: i32,
    },
    Set {
        slot: usize,
        gain: u32,
        pan: i32,
    },
    Stop {
        slot: usize,
    },
    StopAll {},
}
#[derive(Clone, Copy, Default)]
struct Voice {
    index: usize,
    offset: usize,
    gain: u32,
    pan: i32,
}
#[derive(Clone, Copy)]
enum Action {
    Play(usize, Voice),
    Set(usize, u32, i32),
    Stop(usize),
    Clear,
}
fn event_error(field: &str, message: &str) -> Error {
    Error::new("event", field, message)
}
fn params(slot: usize, gain: u32, pan: i32) -> Result<()> {
    if slot >= VOICES {
        return Err(event_error("slot", "expected 0–15"));
    }
    if gain > 100 {
        return Err(event_error("gain", "expected 0–100"));
    }
    if !(-100..=100).contains(&pan) {
        return Err(event_error("pan", "expected -100 to 100"));
    }
    Ok(())
}

/// A single device clock. Load and queue on the owning thread. Pull performs
/// no synthesis, string lookups or heap allocation on its success path.
pub struct Runtime {
    bank: Bank,
    voices: [Option<Voice>; VOICES],
    pending: VecDeque<(u64, Action)>,
    frame: u64,
    peak: u32,
    clipped: u64,
}
impl Runtime {
    pub fn new(bank: Bank) -> Self {
        Self {
            bank,
            voices: [None; VOICES],
            pending: VecDeque::with_capacity(MAX_EVENTS),
            frame: 0,
            peak: 0,
            clipped: 0,
        }
    }
    pub fn bank(&self) -> &Bank {
        &self.bank
    }
    pub fn frame(&self) -> u64 {
        self.frame
    }
    pub fn reset(&mut self) {
        self.voices.fill(None);
        self.pending.clear();
        self.frame = 0;
        self.peak = 0;
        self.clipped = 0;
    }
    pub fn stats(&self) -> Value {
        json!({"frame":self.frame,"queued":self.pending.len(),"active":self.voices.iter().flatten().count(),"peak":self.peak,"clipped":self.clipped,"bank_sha256":self.bank.sha256()})
    }
    fn resolve(&self, command: &Command) -> Result<Action> {
        Ok(match *command {
            Command::Play {
                slot,
                ref asset,
                gain,
                pan,
            } => {
                params(slot, gain, pan)?;
                let index = self
                    .bank
                    .manifest
                    .assets
                    .binary_search_by(|a| a.id.cmp(asset))
                    .map_err(|_| event_error("asset", "unknown asset ID"))?;
                Action::Play(
                    slot,
                    Voice {
                        index,
                        offset: 0,
                        gain,
                        pan,
                    },
                )
            }
            Command::Set { slot, gain, pan } => {
                params(slot, gain, pan)?;
                Action::Set(slot, gain, pan)
            }
            Command::Stop { slot } => {
                params(slot, 0, 0)?;
                Action::Stop(slot)
            }
            Command::StopAll {} => Action::Clear,
        })
    }
    /// Append in frame order. Equal timestamps retain submission order.
    pub fn queue(&mut self, event: &Event) -> Result<()> {
        if self.pending.len() >= MAX_EVENTS {
            return Err(event_error("events", "queue full"));
        }
        if event.frame < self.frame || self.pending.back().is_some_and(|(f, _)| *f > event.frame) {
            return Err(event_error(
                "frame",
                "cannot queue a past or out-of-order frame",
            ));
        }
        let action = self.resolve(&event.command)?;
        self.pending.push_back((event.frame, action));
        Ok(())
    }
    /// A rejected log leaves playback and pending events untouched.
    pub fn schedule(&mut self, log: &EventLog) -> Result<()> {
        if log.format != LOG_FORMAT {
            return Err(event_error("format", "expected demolab.events.v1"));
        }
        if log.bank_sha256 != self.bank.sha256() {
            return Err(event_error(
                "bank_sha256",
                "event log belongs to another bank",
            ));
        }
        if !(1..=MAX_FRAMES).contains(&log.frames) {
            return Err(event_error("frames", "expected 1–1440000 frames"));
        }
        if log.events.len() > MAX_EVENTS {
            return Err(event_error("events", "expected at most 1024 events"));
        }
        let mut pending = VecDeque::with_capacity(MAX_EVENTS);
        let mut last = 0;
        for (i, event) in log.events.iter().enumerate() {
            if event.frame < last || event.frame >= u64::from(log.frames) {
                return Err(event_error(
                    &format!("events[{i}].frame"),
                    "outside log or out of order",
                ));
            }
            last = event.frame;
            let action = self.resolve(&event.command).map_err(|mut e| {
                e.path = format!("events[{i}].command.{}", e.path);
                e
            })?;
            pending.push_back((last, action));
        }
        self.reset();
        self.pending = pending;
        Ok(())
    }
    fn apply(&mut self, cmd: Action) {
        match cmd {
            Action::Play(i, v) => self.voices[i] = Some(v),
            Action::Set(i, gain, pan) => {
                if let Some(v) = &mut self.voices[i] {
                    v.gain = gain;
                    v.pan = pan;
                }
            }
            Action::Stop(i) => self.voices[i] = None,
            Action::Clear => self.voices.fill(None),
        }
    }
    /// Fill interleaved stereo PCM16. A loop restarts at the first frame of the
    /// prepared clip. No sound state is shared between otherwise identical slots.
    pub fn pull(&mut self, out: &mut [i16]) -> Result<()> {
        if out.is_empty() || out.len() % 2 != 0 || out.len() > 2 * MAX_BLOCK {
            return Err(event_error("block", "expected 1–4096 stereo frames"));
        }
        for pair in out.chunks_exact_mut(2) {
            while self.pending.front().is_some_and(|(f, _)| *f == self.frame) {
                if let Some((_, action)) = self.pending.pop_front() {
                    self.apply(action);
                }
            }
            let mut sum = [0i32; 2];
            for slot in &mut self.voices {
                let Some(v) = slot else { continue };
                let pcm = &self.bank.clips[v.index].samples;
                let p = v.pan;
                sum[0] += i32::from(pcm[v.offset]) * v.gain as i32 * (100 - p.max(0)) / 10000;
                sum[1] += i32::from(pcm[v.offset + 1]) * v.gain as i32 * (100 + p.min(0)) / 10000;
                v.offset += 2;
                if v.offset == pcm.len() {
                    if self.bank.manifest.assets[v.index].looped {
                        v.offset = 0;
                    } else {
                        *slot = None;
                    }
                }
            }
            for (sample, s) in pair.iter_mut().zip(sum) {
                let y = s.clamp(-32768, 32767);
                self.clipped += u64::from(y != s);
                self.peak = self.peak.max(y.unsigned_abs());
                *sample = y as i16;
            }
            self.frame += 1;
        }
        Ok(())
    }
}

pub fn replay(bank: Bank, log: &EventLog, block: usize) -> Result<(Value, Vec<u8>)> {
    if !(1..=MAX_BLOCK).contains(&block) {
        return Err(event_error("block", "expected 1–4096 frames"));
    }
    let mut rt = Runtime::new(bank);
    rt.schedule(log)?;
    let mut samples = vec![0; log.frames as usize * 2];
    for chunk in samples.chunks_mut(block * 2) {
        rt.pull(chunk)?;
    }
    let wav = Audio {
        samples,
        peak: rt.peak,
        clipped: rt.clipped as u32,
    }
    .wav();
    let report = json!({"format":LOG_FORMAT,"bank_sha256":rt.bank.sha256(),"log_sha256":digest(&compact(log)),
        "frames":log.frames,"events":log.events.len(),"rate":RATE,"channels":2,"peak":rt.peak,
        "clipped":rt.clipped,"wav_sha256":digest(&wav),"bytes":wav.len()});
    Ok((report, wav))
}
