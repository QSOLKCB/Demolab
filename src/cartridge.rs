//! DMLB v1. Validate, synthesize and verify a bank before the first audio callback.
use crate::{
    compact, decode, digest, plan, render, valid_id, Audio, Error, Recipe, Result, MAX_FRAMES,
    MAX_INPUT, RATE,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{collections::VecDeque, sync::Arc};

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
    "device_extensions":["queue_batch","queue_auto"],"commands":["play","set","stop","stop_all"],"example":demo()})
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
    clips: Vec<Clip>,
    renders: usize,
    bytes: Vec<u8>,
    hash: String,
}
#[derive(Clone)]
struct Clip {
    samples: Arc<Vec<i16>>,
    peak: u32,
    clipped: u32,
    source: usize,
    hash: [u8; 32],
}

// Hash exactly the exported WAV without building a second full clip.
fn wav_hash(audio: &Audio) -> [u8; 32] {
    let mut header = Vec::with_capacity(44);
    audio.write_wav_header(&mut header);
    let mut digest = Sha256::new();
    digest.update(header);
    let mut block = [0u8; 4096];
    for samples in audio.samples.chunks(block.len() / 2) {
        for (bytes, x) in block.chunks_exact_mut(2).zip(samples) {
            bytes.copy_from_slice(&x.to_le_bytes());
        }
        digest.update(&block[..samples.len() * 2]);
    }
    digest.finalize().into()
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
        // Budget every entry above, including aliases. Only skip synthesis
        // after exact normalized recipe AND selection equality.
        let mut clips: Vec<Clip> = Vec::with_capacity(count);
        let mut keys = Vec::with_capacity(count);
        let mut renders = 0;
        for (i, (a, (_, p))) in manifest.assets.iter().zip(plans).enumerate() {
            let key = compact(&(&a.recipe, &a.select));
            let clip = if let Some(j) = keys.iter().position(|k| *k == key) {
                clips[j].clone()
            } else {
                renders += 1;
                let audio = render(&p, &a.select)?;
                let hash = wav_hash(&audio);
                // Different sources can print the same PCM. Their clipping
                // histories need not match, so share only the sample buffer.
                let same = clips
                    .iter()
                    .find(|c| c.hash == hash && *c.samples == audio.samples);
                let (source, samples) = match same {
                    Some(c) => (c.source, Arc::clone(&c.samples)),
                    None => (i, Arc::new(audio.samples)),
                };
                Clip {
                    source,
                    samples,
                    hash,
                    peak: audio.peak,
                    clipped: audio.clipped,
                }
            };
            keys.push(key);
            payload.extend_from_slice(&clip.hash);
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
            renders,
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
        let mut resident = 0;
        let mut unique = 0;
        let assets: Vec<_> = self
            .manifest
            .assets
            .iter()
            .zip(&self.clips)
            .enumerate()
            .map(|(i,(a,c))|{
                if c.source==i {
                    resident+=c.samples.len()*2;
                    unique+=1;
                }
                json!({"id":a.id,"select":a.select,"looped":a.looped,"frames":c.samples.len()/2,
            "peak":c.peak,"clipped":c.clipped,"wav_sha256":hex(&c.hash),"pcm_source":self.manifest.assets[c.source].id})
            })
            .collect();
        json!({"format":BANK_FORMAT,"name":self.manifest.name,"bank_sha256":self.hash,
            "bank_bytes":self.bytes.len(),"pcm_bytes":frames*4,
            "resident_pcm_bytes":resident,"saved_pcm_bytes":frames*4-resident,"unique_clips":unique,"renders":self.renders,"rate":RATE,"assets":assets})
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
    scales: [i32; 2],
}
fn scales(gain: u32, pan: i32) -> [i32; 2] {
    [
        gain as i32 * (100 - pan.max(0)),
        gain as i32 * (100 + pan.min(0)),
    ]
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
    bank: Arc<Bank>,
    voices: [Voice; VOICES],
    active: u16,
    max_active: u32,
    replacements: u64,
    pending: VecDeque<(u64, Action)>,
    frame: u64,
    peak: u32,
    clipped: u64,
}
impl Runtime {
    pub fn new(bank: Bank) -> Self {
        Self::from_shared(Arc::new(bank))
    }
    /// Share a prepared bank with independent clocks and queues.
    pub fn from_shared(bank: Arc<Bank>) -> Self {
        Self {
            bank,
            voices: [Voice::default(); VOICES],
            active: 0,
            max_active: 0,
            replacements: 0,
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
        self.active = 0;
        self.max_active = 0;
        self.replacements = 0;
        self.pending.clear();
        self.frame = 0;
        self.peak = 0;
        self.clipped = 0;
    }
    pub fn stats(&self) -> Value {
        json!({"frame":self.frame,"queued":self.pending.len(),"active":self.active.count_ones(),"active_mask":self.active,
            "max_active":self.max_active,"replacements":self.replacements,"queue_free":MAX_EVENTS-self.pending.len(),"peak":self.peak,"clipped":self.clipped,"bank_sha256":self.bank.sha256()})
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
                        scales: scales(gain, pan),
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
    /// Append a page atomically, including across the queue ring's wrap.
    pub fn queue_batch(&mut self, events: &[Event]) -> Result<()> {
        let initial = self.pending.len();
        if events.len() > MAX_EVENTS - initial {
            return Err(event_error("events", "queue full"));
        }
        for (i, event) in events.iter().enumerate() {
            if let Err(mut e) = self.queue(event) {
                self.pending.truncate(initial);
                e.path = format!("events[{i}].{}", e.path);
                return Err(e);
            }
        }
        Ok(())
    }
    /// Choose the lowest free slot at the append horizon. Return the
    /// explicit event so recordings never depend on allocator policy.
    pub fn queue_auto(&mut self, frame: u64, asset: String, gain: u32, pan: i32) -> Result<Event> {
        if frame < self.frame || self.pending.back().is_some_and(|(f, _)| *f > frame) {
            return Err(event_error(
                "frame",
                "cannot queue a past or out-of-order frame",
            ));
        }
        let survives = |v: Voice, start: u64| {
            self.bank.manifest.assets[v.index].looped
                || frame - start < ((self.bank.clips[v.index].samples.len() - v.offset) / 2) as u64
        };
        let mut used = self.active;
        for (i, &v) in self.voices.iter().enumerate() {
            if used & (1 << i) != 0 && !survives(v, self.frame) {
                used &= !(1 << i);
            }
        }
        for &(start, action) in &self.pending {
            match action {
                Action::Play(i, v) if survives(v, start) => used |= 1 << i,
                Action::Play(i, _) | Action::Stop(i) => used &= !(1 << i),
                Action::Clear => used = 0,
                Action::Set(..) => {}
            }
        }
        let slot = used.trailing_ones() as usize;
        if slot >= VOICES {
            return Err(event_error("slot", "all slots occupied"));
        }
        let event = Event {
            frame,
            command: Command::Play {
                slot,
                asset,
                gain,
                pan,
            },
        };
        self.queue(&event)?;
        Ok(event)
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
            Action::Play(i, v) => {
                self.replacements += u64::from(self.active & (1 << i) != 0);
                self.active |= 1 << i;
                self.voices[i] = v;
            }
            Action::Set(i, gain, pan) => self.voices[i].scales = scales(gain, pan),
            Action::Stop(i) => self.active &= !(1 << i),
            Action::Clear => self.active = 0,
        }
        self.max_active = self.max_active.max(self.active.count_ones());
    }
    /// Fill interleaved stereo PCM16. A loop restarts at the first frame of the
    /// prepared clip. No sound state is shared between otherwise identical slots.
    pub fn pull(&mut self, out: &mut [i16]) -> Result<()> {
        if out.is_empty() || out.len() % 2 != 0 || out.len() > 2 * MAX_BLOCK {
            return Err(event_error("block", "expected 1–4096 stereo frames"));
        }
        // Accumulate one contiguous span at a time. Split at each command
        // deadline before advancing any voice past that deadline.
        let mut rest = out;
        while !rest.is_empty() {
            while self.pending.front().is_some_and(|(f, _)| *f == self.frame) {
                if let Some((_, action)) = self.pending.pop_front() {
                    self.apply(action);
                }
            }
            let mut sums = [[0i32; 2]; 128];
            let limit = (rest.len() / 2).min(sums.len());
            let frames = self
                .pending
                .front()
                .map_or(limit, |(f, _)| (*f - self.frame).min(limit as u64) as usize);
            let (span, next) = rest.split_at_mut(2 * frames);
            rest = next;
            self.frame += frames as u64;
            if self.active == 0 {
                span.fill(0);
                continue;
            }
            let mut mask = self.active;
            while mask != 0 {
                let i = mask.trailing_zeros() as usize;
                mask &= mask - 1;
                let v = &mut self.voices[i];
                let pcm = &self.bank.clips[v.index].samples;
                let mut dst = &mut sums[..frames];
                while !dst.is_empty() {
                    let len = dst.len().min((pcm.len() - v.offset) / 2);
                    let (part, tail) = dst.split_at_mut(len);
                    let end = v.offset + 2 * len;
                    for (sum, pair) in part.iter_mut().zip(pcm[v.offset..end].chunks_exact(2)) {
                        sum[0] += i32::from(pair[0]) * v.scales[0] / 10000;
                        sum[1] += i32::from(pair[1]) * v.scales[1] / 10000;
                    }
                    dst = tail;
                    v.offset = end;
                    if end == pcm.len() {
                        if !self.bank.manifest.assets[v.index].looped {
                            self.active &= !(1 << i);
                            break;
                        }
                        v.offset = 0;
                    }
                }
            }
            for (sample, &s) in span.iter_mut().zip(sums.as_flattened()) {
                let y = s.clamp(-32768, 32767);
                self.clipped += u64::from(y != s);
                self.peak = self.peak.max(y.unsigned_abs());
                *sample = y as i16;
            }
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
        "max_active":rt.max_active,"replacements":rt.replacements,
        "frames":log.frames,"events":log.events.len(),"rate":RATE,"channels":2,"peak":rt.peak,
        "clipped":rt.clipped,"wav_sha256":digest(&wav),"bytes":wav.len()});
    Ok((report, wav))
}
