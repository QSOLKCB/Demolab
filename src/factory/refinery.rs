//! Connected speech. State lives on one cue and is cleared at every closure.
use super::{Segment, Vocal};
use crate::{
    dsp::Stream,
    mixer::{pole, Low},
    model::{Event, Track},
    oscillator::sin,
    Error, Result, RATE,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Refinery {
    pub join_ms: u32,
    pub formant_pct: u32,
    pub expression: u32,
    pub band_hz: u32,
}
impl Default for Refinery {
    fn default() -> Self {
        Self {
            join_ms: 16,
            formant_pct: 100,
            expression: 100,
            band_hz: 3400,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize)]
pub(crate) struct Transition {
    connected: bool,
    continues: bool,
    frames: u32,
    band_hz: u32,
}

impl Refinery {
    pub(super) fn validate(self, path: &str) -> Result<()> {
        for (key, value, min, max) in [
            ("join_ms", self.join_ms, 0, 50),
            ("formant_pct", self.formant_pct, 80, 120),
            ("expression", self.expression, 0, 150),
            ("band_hz", self.band_hz, 1800, 6000),
        ] {
            if !(min..=max).contains(&value) {
                return Err(Error::new(
                    "voice",
                    format!("{path}.refinery.{key}"),
                    format!("expected {min}–{max}"),
                ));
            }
        }
        Ok(())
    }
    pub(super) fn transition(self, phones: &[Segment], i: usize, n: u32) -> Transition {
        let sounds = phones[i].symbol != '_';
        let connected = sounds && i > 0 && phones[i - 1].symbol != '_';
        Transition {
            connected,
            continues: sounds && phones.get(i + 1).is_some_and(|p| p.symbol != '_'),
            frames: if connected {
                (self.join_ms * 48).min(n / 2)
            } else {
                0
            },
            band_hz: self.band_hz,
        }
    }
}

#[derive(Default)]
pub(crate) struct Phrase {
    previous: Option<Vocal>,
    glottis: u32,
    formants: [u32; 3],
    air: i64,
    dc: Low,
    radio: [Low; 2],
}

// Cubic smoothstep, Q15. First and last transition samples hit their targets.
fn blend(t: u32, n: u32) -> i64 {
    if n < 2 || t >= n - 1 {
        return 32768;
    }
    let x = i64::from(t) * 32768 / i64::from(n - 1);
    x * x * (98304 - 2 * x) / (1 << 30)
}
fn step(hz: i64) -> u32 {
    ((hz << 32) / i64::from(RATE)) as u32
}

impl Phrase {
    pub(crate) fn render(
        &mut self,
        v: Vocal,
        join: Transition,
        e: &Event,
        seed: u32,
        track: &Track,
        out: &mut [i32],
    ) {
        if v.symbol == '_' {
            *self = Self::default();
            return;
        }
        let before = self.previous.replace(v).unwrap_or(v);
        let mut rng = Stream(seed);
        let n = e.frames;
        let bright = |symbol| i64::from("stSz".contains(symbol));
        let low = pole(join.band_hz);
        let at = e.at as usize * 2;
        for (t, pair) in out[at..at + n as usize * 2].chunks_exact_mut(2).enumerate() {
            let t = t as u32;
            let weight = blend(t, join.frames);
            let mix = |a: i64, b: i64| a + (b - a) * weight / 32768;
            // Integrate each instantaneous frequency, including the pitch bend.
            let pitch = step(v.pitch.into()) as i64;
            let end = step(v.end_pitch.into()) as i64;
            let bend = pitch + (end - pitch) * i64::from(t) / i64::from(n - 1);
            let advance = mix(step(before.end_pitch.into()).into(), bend) as u32;
            let mut pulse = 0;
            for (j, phase) in self.formants.iter_mut().enumerate() {
                pulse += sin(*phase) * (3 - j as i64);
                let inc = mix(
                    step(before.formants[j].into()).into(),
                    step(v.formants[j].into()).into(),
                );
                *phase = phase.wrapping_add(inc as u32);
            }
            let mut body = pulse * (65536 - i64::from(self.glottis >> 16)) / (6 * 65536);
            if v.metallic {
                let tri = 32767 - 2 * (i64::from(self.glottis.wrapping_mul(2) >> 16) - 32768).abs();
                body = (2 * body + tri) / 3;
            }
            self.glottis = self.glottis.wrapping_add(advance);
            if self.glottis < advance {
                self.formants = [0; 3];
            }

            let air = i64::from(rng.noise());
            let hiss = |s| (air + self.air * (1 - 2 * bright(s))) / 4;
            let hiss = mix(hiss(before.symbol), hiss(v.symbol));
            self.air = air;
            let noise = mix(i64::from(before.noise) * 1024, i64::from(v.noise) * 1024);
            let mut x = body + air * i64::from(v.breath) / 64;
            x += (hiss - x) * noise / 16384;
            let level = mix(
                i64::from(before.stress) * 12288,
                i64::from(v.stress) * 12288,
            );
            x = x * (76 * 1024 + level) / (110 * 1024);
            if v.radio > 0 {
                let mut wet = x - self.dc.tick(x, pole(300));
                for filter in &mut self.radio {
                    wet = filter.tick(wet, low);
                }
                // Bounded rational saturation followed by seeded receiver noise.
                wet = wet * 3 * 20000 / (20000 + wet.abs() * 3) + air / 96;
                x += (wet - x) * i64::from(v.radio) / 100;
            }
            let attack = if join.connected { 32768 } else { blend(t, 161) };
            let release = if join.continues {
                32768
            } else {
                blend(n - 1 - t, 241)
            };
            x = x * i64::from(track.gain) * attack.min(release) / (100 * 32768);
            pair[0] += x as i32 * (100 - track.pan.max(0)) / 100;
            pair[1] += x as i32 * (100 + track.pan.min(0)) / 100;
        }
    }
}
