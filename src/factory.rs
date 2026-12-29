//! Voice Factory. Compile words or cries to editable segments before synthesis.
//! Durations are specified at 100% speed. Freezing never bakes in the speed.
use crate::model::{Event, Source};
use crate::{voice, Error, Recipe, Result, Sound, MAX_INPUT, RATE};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

mod refinery;
pub(crate) use refinery::Phrase;
pub use refinery::Refinery;

const VOWELS: &str = "aAeEioOuU";
const SYMBOLS: &str = "aAeEioOuUwyrlmnNsSzhfvTDbdgptk_";

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Character {
    #[default]
    Pilot,
    Scout,
    Warden,
    Droid,
}

impl Character {
    // Base pitch in Hz, vocal tract frequency scale in %, aspiration in 1/64.
    fn profile(self) -> (u32, u32, i32) {
        match self {
            Self::Pilot => (122, 100, 2),
            Self::Scout => (189, 113, 4),
            Self::Warden => (87, 86, 5),
            Self::Droid => (149, 105, 0),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Accent {
    #[default]
    Neutral,
    Broad,
    Rhotic,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Delivery {
    #[default]
    Speech,
    Charge,
    Hurt,
    Fall,
    Victory,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Segment {
    pub symbol: char,
    pub ms: u32,
    #[serde(default)]
    pub stress: u32,
    #[serde(default)]
    pub bend: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Voice {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refinery: Option<Refinery>,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub character: Character,
    #[serde(default)]
    pub accent: Accent,
    #[serde(default)]
    pub delivery: Delivery,
    pub pitch: Option<u32>,
    #[serde(default = "normal")]
    pub speed: u32,
    #[serde(default)]
    pub radio: u32,
    #[serde(default)]
    pub pronunciations: BTreeMap<String, String>,
    #[serde(default)]
    pub phones: Vec<Segment>,
}
fn normal() -> u32 {
    100
}

pub fn voices() -> Value {
    let cast = [
        Character::Pilot,
        Character::Scout,
        Character::Warden,
        Character::Droid,
    ];
    let characters: Vec<_> = cast
        .iter()
        .map(|c| {
            let (pitch, formant_percent, breath) = c.profile();
            json!({"id":c, "pitch":pitch, "formant_percent":formant_percent,"breath":breath})
        })
        .collect();
    json!({"refinery":{"defaults":Refinery::default(),"join_ms":[0,50],"formant_pct":[80,120],"expression":[0,150],"band_hz":[1800,6000]},"characters":characters,"accents":["neutral","broad","rhotic"],
           "deliveries":["speech","charge","hurt","fall","victory"],
           "symbols":SYMBOLS,"vowels":VOWELS,"pause":"_",
           "segment":{"symbol":"A","ms":160,"stress":2,"bend":-24}})
}

fn pronunciation(word: &str) -> String {
    match word {
        "relay" => "rilEy",
        "online" => "onlAyn",
        "alpha" => "alfa",
        "bravo" => "brAvO",
        "contact" => "kontakt",
        "attack" => "atak",
        "incoming" => "inkumiN",
        "under" => "under",
        "cover" => "kuver",
        "me" => "mi",
        "need" => "nid",
        "help" => "help",
        "get" => "get",
        "out" => "aut",
        "retreat" => "ritrit",
        "clear" => "klir",
        "hold" => "hOld",
        "line" => "lAyn",
        "stop" => "stop",
        "charge" => "tSArdS",
        "back" => "bak",
        "fall" => "fol",
        "now" => "nau",
        "right" => "rAyt",
        "left" => "left",
        "down" => "daun",
        "unit" => "yUnit",
        "dispatch" => "dispAtS",
        "backup" => "bakup",
        "pursuit" => "pursUt",
        "sector" => "sektor",
        "zero" => "zirO",
        "six" => "siks",
        "seven" => "seven",
        "eight" => "Et",
        "nine" => "nAyn",
        "ten" => "ten",
        _ => return voice::word(word),
    }
    .into()
}

fn segment(symbol: char, ms: u32, stress: u32, bend: i32) -> Segment {
    Segment {
        symbol,
        ms,
        stress,
        bend,
    }
}

impl Voice {
    fn automatic(&self) -> Vec<Segment> {
        use Delivery::*;
        let s = segment;
        match self.delivery {
            Charge => {
                return vec![
                    s('h', 52, 0, 0),
                    s('u', 110, 1, 28),
                    s('r', 87, 1, 25),
                    s('A', 390, 2, 64),
                    s('h', 90, 0, 0),
                ]
            }
            Hurt => return vec![s('g', 40, 0, 0), s('u', 176, 2, -69), s('h', 84, 0, 0)],
            Fall => {
                return vec![
                    s('h', 60, 0, 0),
                    s('a', 180, 2, 73),
                    s('A', 770, 2, -112),
                    s('h', 155, 0, 0),
                ]
            }
            Victory => {
                return vec![
                    s('y', 90, 1, 10),
                    s('e', 290, 2, 65),
                    s('a', 260, 1, -43),
                    s('h', 72, 0, 0),
                ]
            }
            Speech => {}
        }
        let mut result: Vec<Segment> = Vec::new();
        let mut word = String::new();
        let mut last_vowel = None;
        for ch in self.text.to_ascii_lowercase().chars().chain(['\0']) {
            if ch.is_ascii_alphabetic() {
                word.push(ch);
                continue;
            }
            if ch == '\'' {
                continue;
            }
            if !word.is_empty() {
                let phones = self.pronunciations.get(&word).cloned().unwrap_or_else(|| {
                    if self.refinery.is_some() {
                        match word.as_str() {
                            "airlock" => "erlok",
                            "oxygen" => "oksidSen",
                            "engage" => "engEdS",
                            "engine" => "endSin",
                            "systems" => "sistemz",
                            "system" => "sistem",
                            "evacuate" => "ivakyUEt",
                            "shield" => "Sild",
                            "station" => "stESun",
                            "emergency" => "imerdSensi",
                            "signal" => "signal",
                            "alert" => "alert",
                            "approach" => "uprOtS",
                            "radio" => "rEdiO",
                            "launch" => "lontS",
                            "weapons" => "weponz",
                            "offline" => "oflAyn",
                            "danger" => "dEndSer",
                            _ => return pronunciation(&word),
                        }
                        .into()
                    } else {
                        pronunciation(&word)
                    }
                });
                let mut first = true;
                for c in phones.chars() {
                    if "ptkbdg".contains(c) {
                        result.push(s('_', 22, 0, 0));
                    }
                    let vowel = VOWELS.contains(c);
                    let stress = u32::from(first && vowel);
                    if vowel {
                        first = false;
                        last_vowel = Some(result.len());
                    }
                    let ms = if c == '_' {
                        72
                    } else {
                        voice::phone(c).1 * (82 + 14 * stress) / 100
                    };
                    result.push(s(c, ms, stress, if vowel { -8 } else { 0 }));
                }
                word.clear();
            }
            if matches!(ch, '?' | '!' | '.') {
                let target = if self.refinery.is_some() {
                    last_vowel.take().map(|i| &mut result[i])
                } else {
                    result
                        .iter_mut()
                        .rev()
                        .take_while(|p| p.symbol != '_')
                        .find(|p| VOWELS.contains(p.symbol))
                };
                if let Some(last) = target {
                    last.bend = if ch == '?' { 38 } else { -24 };
                    if ch == '!' {
                        last.stress = 2;
                    }
                }
            }
            if ch == ',' {
                last_vowel = None;
            }
            let pause = match ch {
                '\0' => 0,
                ',' => 145,
                '.' | '?' | '!' => 195,
                _ => 55,
            };
            if pause > 0 && !result.is_empty() {
                if let Some(last) = result.last_mut().filter(|p| p.symbol == '_') {
                    last.ms = last.ms.max(pause);
                } else {
                    result.push(s('_', pause, 0, 0));
                }
            }
        }
        result
    }

    fn segments(&self, path: &str) -> Result<Vec<Segment>> {
        let bad =
            |field: &str, message: &str| Error::new("voice", format!("{path}.{field}"), message);
        if self.pitch.is_some_and(|v| !(65..=260).contains(&v)) {
            return Err(bad(
                "pitch",
                "expected 65–260 Hz or null for character pitch",
            ));
        }
        if !(60..=180).contains(&self.speed) {
            return Err(bad("speed", "expected 60–180 percent"));
        }
        if let Some(r) = self.refinery {
            r.validate(path)?;
        }
        if self.radio > 100 {
            return Err(bad("radio", "expected 0–100 percent"));
        }
        if self.delivery != Delivery::Speech
            && (!self.text.is_empty() || !self.pronunciations.is_empty())
        {
            return Err(bad(
                "delivery",
                "cries require empty text and pronunciations",
            ));
        }
        if self.text.len() > 96
            || !self
                .text
                .bytes()
                .all(|b| b.is_ascii_alphabetic() || b" .,!?'-".contains(&b))
            || ((!self.text.is_empty() || self.phones.is_empty())
                && self.delivery == Delivery::Speech
                && !self.text.bytes().any(|b| b.is_ascii_alphabetic()))
        {
            return Err(bad(
                "text",
                "use 1–96 English letters, spaces or . , ! ? ' - or supply phones",
            ));
        }
        if self.pronunciations.len() > 32 {
            return Err(bad("pronunciations", "expected at most 32 overrides"));
        }
        for (key, value) in &self.pronunciations {
            if !(1..=32).contains(&key.len())
                || !key.bytes().all(|b| b.is_ascii_lowercase())
                || !(1..=48).contains(&value.len())
                || !value.chars().all(|c| SYMBOLS.contains(c))
                || value.trim_matches('_').is_empty()
            {
                return Err(bad(
                    &format!("pronunciations.{key}"),
                    "use a lowercase word and 1–48 phone symbols from voices",
                ));
            }
        }
        let segments = if self.phones.is_empty() {
            self.automatic()
        } else {
            self.phones.clone()
        };
        if !(1..=256).contains(&segments.len()) || segments.iter().all(|p| p.symbol == '_') {
            return Err(bad(
                "phones",
                "use 1–256 phones including at least one non-pause",
            ));
        }
        for (i, p) in segments.iter().enumerate() {
            let field = |name: &str, msg: &str| bad(&format!("phones[{i}].{name}"), msg);
            if !SYMBOLS.contains(p.symbol) {
                return Err(field("symbol", "unknown symbol, see voices"));
            }
            if !(10..=2000).contains(&p.ms) {
                return Err(field("ms", "expected 10–2000 ms"));
            }
            if p.stress > 2 {
                return Err(field("stress", "expected 0, 1 or 2"));
            }
            if !(-120..=120).contains(&p.bend) {
                return Err(field("bend", "expected -120 to 120 Hz"));
            }
        }
        Ok(segments)
    }
}

/// Materialize the editable timing without changing the plan or the PCM.
pub fn freeze(r: &Recipe) -> Result<Recipe> {
    crate::plan(r)?;
    let mut result = r.clone();
    for cue in &mut result.cues {
        if let Sound::Conductor(s) = &mut cue.sound {
            let run = s.schedule(cue.at, cue.seed ^ result.seed.rotate_left(13))?;
            s.frozen = Some(crate::FrozenRun {
                schedule_sha256: run.schedule_sha256,
                decisions: run.decisions,
            });
        }
        if let Sound::Spectral(s) = &mut cue.sound {
            s.freeze(cue.seed ^ result.seed.rotate_left(13))?;
        }
        if let Sound::Noise(s) = &mut cue.sound {
            s.expand();
        }
        if let Sound::Voice(v) = &mut cue.sound {
            if v.phones.is_empty() {
                v.phones = v.automatic();
            }
        }
    }
    if crate::compact(&result).len() > MAX_INPUT - 256 {
        return Err(Error::new(
            "budget",
            "cues",
            "frozen recipe too large, freeze fewer cues",
        ));
    }
    Ok(result)
}

#[derive(Debug, Clone, Copy, Serialize)]
pub(crate) struct Vocal {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) transition: Option<refinery::Transition>,
    symbol: char,
    ms: u32,
    stress: u32,
    bend: i32,
    pitch: u32,
    end_pitch: u32,
    formants: [u32; 3],
    noise: i32,
    breath: i32,
    radio: i32,
    metallic: bool,
}

pub(crate) fn sequence(v: &Voice, path: &str, start: u32, events: &mut Vec<Event>) -> Result<u32> {
    let segments = v.segments(path)?;
    let (base, scale, breath) = v.character.profile();
    let metallic = matches!(v.character, Character::Droid);
    let mut at = start;
    for (i, p) in segments.iter().enumerate() {
        let (mut f, _, noise) = voice::phone(p.symbol);
        let vowel = VOWELS.contains(p.symbol);
        match v.accent {
            Accent::Broad if vowel => {
                f[0] = f[0] * 113 / 100;
                f[1] = f[1] * 93 / 100;
            }
            Accent::Rhotic if vowel => {
                f[1] = f[1] * 104 / 100;
                if segments.get(i + 1).is_some_and(|n| n.symbol == 'r') {
                    f[2] = 1550;
                }
            }
            Accent::Rhotic if p.symbol == 'r' => f[2] = 1360,
            _ => {}
        }
        let settings = v.refinery.unwrap_or_default();
        let formants = f.map(|hz| hz * scale * settings.formant_pct / 10000);
        let emphasis = if metallic { 4 } else { 18 };
        let pitch =
            v.pitch.unwrap_or(base) * (10000 + p.stress * emphasis * settings.expression) / 10000;
        let end_pitch =
            (pitch as i32 + p.bend * settings.expression as i32 / 100).clamp(50, 480) as u32;
        let frames = p.ms * 4800 / v.speed;
        events.push(Event {
            at,
            frames,
            source: Source::Vocal(Vocal {
                transition: v.refinery.map(|r| r.transition(&segments, i, frames)),
                symbol: p.symbol,
                ms: p.ms,
                stress: p.stress,
                bend: p.bend,
                pitch,
                end_pitch,
                formants,
                noise,
                breath: breath + if v.delivery != Delivery::Speech { 6 } else { 0 },
                radio: v.radio as i32,
                metallic,
            }),
        });
        at += frames;
    }
    Ok(at - start)
}

// Parabolic sine, Q16 cycles. Reset the damped formant bank on each glottal
// pulse. Bounded integer arithmetic keeps the same waveform in native and WASM.
fn sine(phase: u32) -> i32 {
    let x = (phase & 32767) as i32;
    let y = x * (32768 - x) / 8192;
    if phase & 32768 == 0 {
        y
    } else {
        -y
    }
}

#[derive(Default)]
pub(crate) struct Throat {
    phase: u32,
    age: u32,
    low: i32,
    dc: i32,
    previous: i32,
}
impl Throat {
    pub fn sample(&mut self, v: Vocal, t: u32, n: u32, air: i32) -> i32 {
        if v.symbol == '_' {
            return 0;
        }
        let hz = (v.pitch * (n - t) + v.end_pitch * t) / n;
        let wave = |f: u32| sine(self.age * (f * 65536 / RATE));
        let [a, b, c] = v.formants;
        let pulse = (wave(a) * 6 + wave(b) * 4 + wave(c) * 2) / 12;
        let mut body = pulse * (RATE - self.phase) as i32 / RATE as i32;
        if v.metallic {
            body = (body * 2 + crate::dsp::triangle(t, hz * 2)) / 3;
        }
        self.phase += hz;
        self.age += 1;
        if self.phase >= RATE {
            self.phase -= RATE;
            self.age = 0;
        }
        let hiss = if "stSz".contains(v.symbol) {
            air - self.previous
        } else {
            air + self.previous
        };
        self.previous = air;
        let aspiration = air * v.breath / 64;
        let mut x = ((body + aspiration) * (16 - v.noise) + hiss / 4 * v.noise) / 16;
        x = x * (76 + v.stress as i32 * 12) / 110;
        if v.radio > 0 {
            // High-pass, low-pass, saturate, then reduce resolution and add static.
            self.dc += (x - self.dc) / 24;
            self.low += (x - self.dc - self.low) / 3;
            let wet = (self.low * 3).clamp(-16500, 16500) / 384 * 384 + air / 48;
            x = (x * (100 - v.radio) + wet * v.radio) / 100;
        }
        x
    }
}
