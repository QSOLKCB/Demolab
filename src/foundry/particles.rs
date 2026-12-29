//! A seeded train of short, damped resonances. The same bounded lookup
//! covers the middle and the seam of a periodic layer.
use super::{cycles, scramble};
use crate::{oscillator::sin, RATE};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Particles {
    pub density: u32,
    pub decay_ms: u32,
    pub scatter: u32,
    pub hardness: u32,
}
impl Default for Particles {
    fn default() -> Self {
        Self {
            density: 24,
            decay_ms: 60,
            scatter: 70,
            hardness: 50,
        }
    }
}
impl Particles {
    pub(super) fn invalid(self) -> Option<(&'static str, &'static str)> {
        if !(1..=96).contains(&self.density) {
            return Some(("particles.density", "expected 1–96"));
        }
        if !(2..=250).contains(&self.decay_ms) {
            return Some(("particles.decay_ms", "expected 2–250"));
        }
        if self.scatter > 100 {
            return Some(("particles.scatter", "expected 0–100"));
        }
        if self.hardness > 100 {
            return Some(("particles.hardness", "expected 0–100"));
        }
        None
    }
}

#[derive(Debug)]
struct Strike {
    start: u32,
    strength: i32,
    hz: u32,
}
#[derive(Debug, Serialize)]
pub(crate) struct Cloud {
    settings: Particles,
    pub(super) count: u32,
    life_frames: u32,
    onset_bins: Vec<u32>,
    #[serde(skip)]
    strikes: Vec<Strike>,
    pub(crate) pitch_scale_q16: u32,
}

impl Cloud {
    pub(super) fn new(settings: Particles, seed: u32, n: u32, hz: u32, end: u32) -> Self {
        let count = cycles(settings.density, n);
        let life_frames = (settings.decay_ms * 48).min(2 * (n / count)).min(n);
        let mut onset_bins = vec![0; 48];
        let mut strikes = Vec::with_capacity(count as usize);
        for i in 0..count {
            let random = scramble(seed.wrapping_add(i));
            let jitter = (random & 255) * settings.scatter;
            let start = i * n / count + (n / count) * jitter / 51000;
            let pitch = (u64::from(hz) * u64::from(n - start) + u64::from(end) * u64::from(start))
                / u64::from(n);
            let detune = ((random >> 8) % 101) as i32 - 50;
            let ratio = 10000 + detune * settings.scatter as i32;
            let hz = (pitch as u32 * ratio as u32 / 10000).max(1);
            let strength = 55 + ((random >> 16) % 46) as i32;
            onset_bins[(start * 48 / n) as usize] += 1;
            strikes.push(Strike {
                start,
                strength,
                hz,
            });
        }
        Self {
            settings,
            count,
            life_frames,
            onset_bins,
            strikes,
            pitch_scale_q16: 65536,
        }
    }
    pub(super) fn sample(&self, t: u32, n: u32, looped: bool) -> i32 {
        let t = t % n;
        // Inverse of floor(i*n/count). A strike starts within the first
        // half of its cell and lasts at most two cells.
        let cell = ((t + 1) * self.count - 1) / n;
        let mut sum = 0i64;
        for back in 0..self.count.min(3) {
            if !looped && back > cell {
                break;
            }
            let i = (cell + self.count - back) % self.count;
            let s = &self.strikes[i as usize];
            if !looped && s.start > t {
                continue;
            }
            let age = (t + n - s.start) % n;
            if age >= self.life_frames {
                continue;
            }
            let mode = |hz: u32| {
                let rate = u64::from(hz) * u64::from(self.pitch_scale_q16) >> 16;
                let guard = 24000u64.saturating_sub(rate).min(4000);
                if guard == 0 {
                    return 0;
                }
                let step = (u64::from(hz) << 32) / u64::from(RATE);
                sin(age.wrapping_mul(step as u32)) * guard as i64 / 4000
            };
            let hard = i64::from(self.settings.hardness);
            let value = mode(s.hz) * (200 - hard) + mode(s.hz * 271 / 100) * hard;
            let attack = (self.life_frames / 4).clamp(1, 48);
            let rise = age.min(attack) * 1024 / attack;
            let fall = (self.life_frames - 1 - age) * 1024 / self.life_frames;
            let env = i64::from(rise) * i64::from(fall).pow(2);
            sum += value * i64::from(s.strength) * env / (200 * 100 * 1024i64.pow(3));
        }
        // Two voices at most at full strength, older tails below 1/4.
        (sum / 2).clamp(-32767, 32767) as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    // Sum every scheduled strike using floating sine, independently of
    // the three-cell search, phase accumulator and integer gain rounding.
    fn reference(c: &Cloud, n: u32, t: u32, looped: bool) -> f64 {
        let mut sum = 0.;
        for s in &c.strikes {
            if !looped && t < s.start {
                continue;
            }
            let age = (t + n - s.start) % n;
            if age >= c.life_frames {
                continue;
            }
            let mode = |hz: u32| {
                let guard = ((24000. - f64::from(hz)) / 4000.).clamp(0., 1.);
                (TAU * f64::from(hz) * f64::from(age) / 48000.).sin() * guard
            };
            let hard = f64::from(c.settings.hardness) / 200.;
            let value = mode(s.hz) * (1. - hard) + mode(s.hz * 271 / 100) * hard;
            let attack = f64::from((c.life_frames / 4).clamp(1, 48));
            let rise = (f64::from(age) / attack).min(1.);
            let fall = f64::from(c.life_frames - 1 - age) / f64::from(c.life_frames);
            sum += value * f64::from(s.strength) / 100. * rise * fall * fall;
        }
        (sum * 16384.).clamp(-32767., 32767.)
    }

    #[test]
    fn seeded_clouds_match_all_strike_reference() {
        let mut seed = 10u32;
        let mut draw = |bound| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            seed % bound
        };
        for i in 0..1000 {
            let n = match i % 5 {
                0 => 9,
                1 => 576000,
                2 => 12000,
                _ => 960 + draw(120000),
            };
            let cfg = Particles {
                density: 1 + draw(96),
                decay_ms: 2 + draw(249),
                scatter: draw(101),
                hardness: draw(101),
            };
            let c = Cloud::new(cfg, draw(u32::MAX), n, 10 + draw(9991), 10 + draw(9991));
            assert_eq!(c.onset_bins.iter().sum::<u32>(), c.count);
            assert!(c.strikes.windows(2).all(|w| w[0].start < w[1].start));
            for t in [0, 1, n - 1, n - 2, draw(n), draw(n), draw(n)] {
                for looped in [false, true] {
                    let actual = f64::from(c.sample(t, n, looped));
                    let expected = reference(&c, n, t, looped);
                    assert!(
                        (actual - expected).abs() < 50.,
                        "trial {i} at {t}: {actual} vs {expected}"
                    );
                }
            }
        }
    }
    #[test]
    fn above_nyquist_mode_is_removed() {
        let mut cloud = Cloud::new(
            Particles {
                scatter: 0,
                hardness: 0,
                ..Default::default()
            },
            11,
            48000,
            10000,
            10000,
        );
        let mut softer = vec![];
        for t in 0..2000 {
            softer.push(cloud.sample(t, 48000, false));
        }
        cloud.settings.hardness = 100;
        assert!(softer.iter().any(|x| x.abs() > 5000));
        for (t, x) in softer.iter().enumerate() {
            assert!((2 * cloud.sample(t as u32, 48000, false) - x).abs() <= 1);
        }
    }
}
