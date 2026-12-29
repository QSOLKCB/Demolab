use crate::{Error, Result, RATE};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const MAX_FRAMES: u32 = RATE * 30;
pub const MAX_INPUT: usize = 65_536;
pub const FORMAT: &str = "demolab.v1";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recipe {
    pub format: String,
    pub name: String,
    #[serde(default)]
    pub seed: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frames: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mixer: Option<crate::Mixer>,
    pub cues: Vec<Cue>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cue {
    pub id: String,
    #[serde(default)]
    pub at: u32,
    #[serde(default)]
    pub seed: u32,
    #[serde(default = "gain")]
    pub gain: u32,
    #[serde(default)]
    pub pan: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bus: Option<crate::Bus>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spatial: Option<crate::Spatial>,
    pub sound: Sound,
}
fn gain() -> u32 {
    80
}
fn pitch() -> u32 {
    118
}
fn normal() -> u32 {
    100
}
fn tempo() -> u32 {
    144
}
fn bars() -> u32 {
    4
}
fn parts() -> u32 {
    15
}
fn root() -> u32 {
    36
}
fn duration() -> u32 {
    600
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Style {
    Demoscene,
    Industrial,
    Drift,
    Disco,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Patch {
    Laser,
    Explosion,
    Pickup,
    Siren,
    Lock,
    Ignition,
    Hit,
    Jump,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Sound {
    Conductor(crate::Conductor),
    Spectral(crate::Spectral),
    Tracker(crate::Tracker),
    Voice(crate::Voice),
    Noise(crate::Noise),
    Speech {
        text: String,
        #[serde(default = "pitch")]
        pitch: u32,
        #[serde(default = "normal")]
        speed: u32,
    },
    Sfx {
        patch: Patch,
        #[serde(default = "duration")]
        duration_ms: u32,
        #[serde(default = "normal")]
        tone: u32,
    },
    Music {
        style: Style,
        #[serde(default = "tempo")]
        bpm: u32,
        #[serde(default = "bars")]
        bars: u32,
        #[serde(default = "root")]
        root: u32,
        #[serde(default = "parts")]
        parts: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        lead: Option<Vec<Option<u32>>>,
    },
}

#[derive(Debug, Serialize)]
pub struct Plan {
    pub(crate) frames: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) mixer: Option<crate::Mixer>,
    pub(crate) tracks: Vec<Track>,
}
impl Plan {
    pub fn frames(&self) -> u32 {
        self.frames
    }
    pub fn event_count(&self) -> usize {
        self.tracks.iter().map(|t| t.events.len()).sum()
    }
}
#[derive(Debug, Serialize)]
pub(crate) struct Track {
    pub id: String,
    pub bus: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spatial: Option<crate::Spatial>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arrival: Option<crate::mixer::Arrival>,
    pub at: u32,
    pub frames: u32,
    pub gain: u32,
    pub pan: i32,
    pub seed: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tracker: Option<crate::tracker::Timeline>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spectral: Option<crate::spectral::Lineage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conductor: Option<crate::Run>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drive: Option<crate::Drive>,
    pub events: Vec<Event>,
}
#[derive(Debug, Serialize)]
pub(crate) struct Event {
    pub at: u32,
    pub frames: u32,
    #[serde(flatten)]
    pub source: Source,
}
#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum Source {
    Stinger {
        signal: crate::Stinger,
        instrument: Instrument,
        midi: u32,
    },
    TrackerNote(crate::tracker::TrackerNote),
    Layer(crate::foundry::LayerEvent),
    Vocal(crate::factory::Vocal),
    Phone {
        symbol: char,
        pitch: u32,
    },
    Effect {
        patch: Patch,
        tone: u32,
    },
    Note {
        instrument: Instrument,
        midi: u32,
    },
}
#[derive(Debug, Serialize, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Instrument {
    Bass,
    Pulse,
    Pluck,
    Pad,
    Arp,
    Kick,
    Snare,
    Hat,
}

pub fn valid_id(id: &str) -> bool {
    (1..=40).contains(&id.len())
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_-".contains(&c))
}
fn range(n: u32, lo: u32, hi: u32, path: &str) -> Result<()> {
    if (lo..=hi).contains(&n) {
        Ok(())
    } else {
        Err(Error::new(
            "range",
            path,
            format!("expected {lo}..={hi}, received {n}"),
        ))
    }
}
pub fn plan(r: &Recipe) -> Result<Plan> {
    if r.format != FORMAT {
        return Err(Error::new(
            "version",
            "format",
            format!("expected {FORMAT}"),
        ));
    }
    if r.name.trim().is_empty()
        || r.name.chars().count() > 64
        || r.name.chars().any(char::is_control)
    {
        return Err(Error::new("name", "name", "use 1–64 printable characters"));
    }
    if !(1..=32).contains(&r.cues.len()) {
        return Err(Error::new("budget", "cues", "expected 1–32 cues"));
    }
    if let Some(n) = r.frames {
        range(n, 1, MAX_FRAMES, "frames")?;
    }
    if let Some(m) = r.mixer {
        m.validate()?;
    }
    let mut ids = BTreeSet::new();
    let mut frames = 0;
    let mut work = 0u64;
    let mut notes_left = 2048;
    let mut tracks = Vec::new();
    for (i, c) in r.cues.iter().enumerate() {
        let p = format!("cues[{i}]");
        if !valid_id(&c.id) || !ids.insert(&c.id) {
            return Err(Error::new(
                "id",
                format!("{p}.id"),
                "use a unique 1–40 character ASCII id containing letters, digits, - or _",
            ));
        }
        range(c.at, 0, MAX_FRAMES - 1, &format!("{p}.at"))?;
        range(c.gain, 0, 100, &format!("{p}.gain"))?;
        if !(-100..=100).contains(&c.pan) {
            return Err(Error::new(
                "range",
                format!("{p}.pan"),
                "expected -100..=100",
            ));
        }
        if let Some(s) = c.spatial {
            s.validate(&p)?;
        }
        let mut events = Vec::new();
        let seed = c.seed ^ r.seed.rotate_left(13);
        let check = |field: &str, n, lo, hi| range(n, lo, hi, &format!("{p}.sound.{field}"));
        let mut tracker = None;
        let mut spectral = None;
        let mut conductor = None;
        let (bus, len) = match &c.sound {
            Sound::Conductor(sound) => {
                let run = sound.sequence(c.at, seed, &mut events).map_err(|mut e| {
                    e.path = format!("{p}.sound.{}", e.path);
                    e
                })?;
                let len = run.frames;
                conductor = Some(run);
                ("music", len)
            }
            Sound::Spectral(sound) => {
                let path = format!("{p}.sound");
                let (t, info) = sound.compile(&path, seed)?;
                let (len, timeline) =
                    crate::tracker::sequence(&t, &path, c.at, 0, &mut events, &mut notes_left)?;
                info.apply_seeds(&mut events);
                tracker = Some(timeline);
                spectral = Some(info);
                ("music", len)
            }
            Sound::Tracker(t) => {
                let (len, timeline) = crate::tracker::sequence(
                    t,
                    &format!("{p}.sound"),
                    c.at,
                    if t.origin.is_some() { 0 } else { seed },
                    &mut events,
                    &mut notes_left,
                )?;
                if let Some(origin) = &t.origin {
                    let info = origin.verify(t, &c.id, &format!("{p}.sound.origin"), seed)?;
                    info.apply_seeds(&mut events);
                    spectral = Some(info);
                }
                tracker = Some(timeline);
                ("music", len)
            }
            Sound::Noise(s) => (
                "sfx",
                crate::foundry::sequence(s, &format!("{p}.sound"), c.at, seed, &mut events)?,
            ),
            Sound::Voice(v) => (
                "speech",
                crate::factory::sequence(v, &format!("{p}.sound"), c.at, &mut events)?,
            ),
            Sound::Sfx {
                patch,
                tone,
                duration_ms,
            } => {
                check("tone", *tone, 50, 200)?;
                check("duration_ms", *duration_ms, 20, 8000)?;
                let len = duration_ms * 48;
                events.push(Event {
                    at: c.at,
                    frames: len,
                    source: Source::Effect {
                        patch: *patch,
                        tone: *tone,
                    },
                });
                ("sfx", len)
            }
            Sound::Speech { text, pitch, speed } => {
                check("pitch", *pitch, 65, 260)?;
                check("speed", *speed, 60, 180)?;
                if text.len() > 96
                    || !text.bytes().any(|b| b.is_ascii_alphabetic())
                    || !text
                        .bytes()
                        .all(|b| b.is_ascii_alphabetic() || b" .,!?'-".contains(&b))
                {
                    return Err(Error::new(
                        "text",
                        format!("{p}.sound.text"),
                        "use 1–96 English letters, spaces or . , ! ? ' - with at least one letter",
                    ));
                }
                (
                    "speech",
                    crate::voice::sequence(text, *pitch, *speed, c.at, &mut events),
                )
            }
            Sound::Music {
                bpm,
                bars,
                root,
                parts,
                lead,
                ..
            } => {
                check("bpm", *bpm, 60, 220)?;
                check("bars", *bars, 1, 16)?;
                check("root", *root, 28, 55)?;
                check("parts", *parts, 0, 15)?;
                if let Some(notes) = lead {
                    if notes.len() != 16 {
                        return Err(Error::new(
                            "length",
                            format!("{p}.sound.lead"),
                            "expected 16 MIDI pitches or null rests",
                        ));
                    }
                    for (j, v) in notes.iter().enumerate() {
                        if let Some(n) = v {
                            check(&format!("lead[{j}]"), *n, 24, 96)?
                        }
                    }
                }
                (
                    "music",
                    crate::score::sequence(&c.sound, c.at, seed, &mut events),
                )
            }
        };
        let arrival = match c.spatial {
            Some(
                s @ crate::Spatial {
                    acoustics: Some(a), ..
                },
            ) => {
                let arrival = a.plan(s, c.at, len, r.mixer.unwrap_or_default().room, &p)?;
                let scale = a.pitch_scale(s, len);
                if let Some(t) = &mut tracker {
                    for bank in t.spectra.iter_mut().flatten() {
                        bank.pitch_scale_q16 = scale;
                    }
                }
                for event in &mut events {
                    if let Source::Layer(layer) = &mut event.source {
                        if let Some(cloud) = &mut layer.particles {
                            cloud.pitch_scale_q16 = scale;
                        }
                        if let Some(bank) = &mut layer.spectrum {
                            bank.pitch_scale_q16 = scale;
                        }
                    }
                }
                Some(arrival)
            }
            _ => None,
        };
        let end = arrival.as_ref().map_or(c.at + len, |a| a.end_exclusive);
        if end > r.frames.unwrap_or(MAX_FRAMES) {
            return Err(Error::new(
                "overrun",
                &p,
                format!(
                    "cue ends at frame {end}, limit is {}",
                    r.frames.unwrap_or(MAX_FRAMES)
                ),
            ));
        }
        work += events.iter().map(|e| u64::from(e.frames)).sum::<u64>();
        if work > u64::from(RATE) * 180 {
            return Err(Error::new(
                "budget",
                &p,
                "over 180 seconds of active voices",
            ));
        }
        frames = frames.max(end);
        tracks.push(Track {
            id: c.id.clone(),
            bus: c.bus.map_or(bus, crate::Bus::name),
            spatial: c.spatial,
            arrival,
            at: c.at,
            frames: len,
            gain: c.gain,
            pan: c.pan,
            seed,
            tracker,
            spectral,
            conductor,
            drive: match &c.sound {
                Sound::Noise(s) => s.drive.clone(),
                _ => None,
            },
            events,
        });
    }
    // Normalization can expand defaults on short user-supplied segments.
    // Leave room for the JSON Lines envelope when replaying the export.
    if (r.mixer.is_some()
        || r.cues.iter().any(|c| {
            c.spatial.is_some()
                || c.bus.is_some()
                || matches!(
                    c.sound,
                    Sound::Voice(_)
                        | Sound::Noise(_)
                        | Sound::Tracker(_)
                        | Sound::Spectral(_)
                        | Sound::Conductor(_)
                )
        }))
        && crate::compact(r).len() > MAX_INPUT - 256
    {
        return Err(Error::new(
            "budget",
            "cues",
            "normalized recipe too large, split the sound bank",
        ));
    }
    frames += r.mixer.map_or(0, |m| m.tail_ms * 48);
    if frames > r.frames.unwrap_or(MAX_FRAMES) {
        return Err(Error::new(
            "overrun",
            "mixer.tail_ms",
            "cue end plus tail exceeds frame budget",
        ));
    }
    tracks.sort_by(|a, b| a.at.cmp(&b.at).then(a.id.cmp(&b.id)));
    Ok(Plan {
        frames: r.frames.unwrap_or(frames),
        mixer: r.mixer,
        tracks,
    })
}
