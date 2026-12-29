//! A periodic source is compiled to a small set of signed Fourier pairs.
//! Rendering only needs integer phase, table reads and a Nyquist guard.
use crate::{Error, Result, Wave};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Oscillator {
    Table {},
    Additive { partials: [i32; 8] },
    Fm { ratio: u32, depth: u32 },
    Pm { ratio: u32, depth: u32 },
}

impl Oscillator {
    pub(crate) fn validate(self, path: &str) -> Result<()> {
        let bad = |key: &str, msg: &str| {
            Error::new("oscillator", format!("{path}.oscillator.{key}"), msg)
        };
        match self {
            Self::Table {} => {}
            Self::Additive { partials } => {
                for (i, p) in partials.iter().enumerate() {
                    if !(-100..=100).contains(p) {
                        return Err(bad(&format!("partials[{i}]"), "expected -100 to 100"));
                    }
                }
            }
            Self::Fm { ratio, depth } | Self::Pm { ratio, depth } => {
                if !(1..=8).contains(&ratio) {
                    return Err(bad("ratio", "expected 1 to 8"));
                }
                if depth > 100 {
                    return Err(bad("depth", "expected 0 to 100"));
                }
            }
        }
        Ok(())
    }
}

// Q30 rotation by 2π/4096, the same constants as the stereo FFT.
// Mirror one quadrant, including its exact endpoints. Q32 turns in, Q15 out.
const fn quadrant() -> [i32; 1025] {
    let mut table = [0; 1025];
    let (mut x, mut y) = (1i64 << 30, 0i64);
    let mut i = 0;
    while i < 1024 {
        table[i] = ((y + (1 << 14)) >> 15) as i32;
        (x, y) = (
            (x * 1_073_740_561 - y * 1_647_099 + (1 << 29)) >> 30,
            (x * 1_647_099 + y * 1_073_740_561 + (1 << 29)) >> 30,
        );
        i += 1;
    }
    table[1024] = 32768;
    table
}
static SINE: [i32; 1025] = quadrant();
const QUARTER: u32 = 1 << 30;

pub(crate) fn sin(p: u32) -> i64 {
    let mut x = p & (QUARTER - 1);
    if p & QUARTER != 0 {
        x = QUARTER - x;
    }
    let i = (x >> 20) as usize;
    let v = if i == 1024 {
        32768
    } else {
        let f = i64::from(x & 0xfffff);
        i64::from(SINE[i]) + (i64::from(SINE[i + 1] - SINE[i]) * f + (1 << 19)) / (1 << 20)
    };
    if p >> 31 == 0 {
        v
    } else {
        -v
    }
}

#[derive(Debug, Serialize)]
pub(crate) struct Spectrum {
    partials: Vec<(u32, i64, i64)>,
    pub(crate) pitch_scale_q16: u32,
}

impl Spectrum {
    fn new(partials: Vec<(u32, i64, i64)>) -> Self {
        Self {
            partials,
            pitch_scale_q16: 65536,
        }
    }

    // Skip DC. The last bin of a real even-length DFT has no conjugate partner.
    fn analyze(wave: &[i32]) -> Self {
        let n = wave.len();
        let mut pairs = Vec::new();
        for h in 1..=(n / 2).min(24) {
            let (mut s, mut c) = (0, 0);
            for (i, &v) in wave.iter().enumerate() {
                let p = ((((i * h) as u64) << 32) / n as u64) as u32;
                s += i64::from(v) * sin(p);
                c += i64::from(v) * sin(p.wrapping_add(QUARTER));
            }
            let div = 32768 * n as i64 / if h == n / 2 { 1 } else { 2 };
            pairs.push((h as u32, s / div, c / div));
        }
        Self::bounded(pairs)
    }

    // Normalize once, never as partials enter or leave the audible band.
    fn bounded(mut pairs: Vec<(u32, i64, i64)>) -> Self {
        let bound = pairs
            .iter()
            .map(|&(_, s, c)| (s * s + c * c).isqrt() + 1)
            .sum::<i64>()
            .max(32767);
        for (_, s, c) in &mut pairs {
            *s = *s * 32767 / bound;
            *c = *c * 32767 / bound;
        }
        pairs.retain(|&(_, s, c)| s != 0 || c != 0);
        Self::new(pairs)
    }

    pub(crate) fn tracker(mode: Oscillator, table: &[i32; 16]) -> Self {
        match mode {
            Oscillator::Table {} => Self::analyze(&table.map(|v| v * 256)),
            Oscillator::Additive { partials } => Self::bounded(
                partials
                    .into_iter()
                    .enumerate()
                    .map(|(i, v)| (i as u32 + 1, i64::from(v) * 32767 / 100, 0))
                    .collect(),
            ),
            Oscillator::Fm { ratio, depth } | Oscillator::Pm { ratio, depth } => {
                // Integer ratios close exactly over one carrier cycle. Integrate
                // sinusoidal frequency deviation analytically in carrier phase.
                let mut cycle = [0; 256];
                for (i, v) in cycle.iter_mut().enumerate() {
                    let p = (i as u32) << 24;
                    let m = p.wrapping_mul(ratio);
                    let delta = match mode {
                        // round(2^32 / (2π)) = 683565276 turns in Q32.
                        Oscillator::Fm { .. } => {
                            -sin(m.wrapping_add(QUARTER)) * 683565276 * i64::from(depth)
                                / (32768 * 100 * i64::from(ratio))
                        }
                        _ => sin(m) * 65536 * i64::from(depth) / 100,
                    };
                    *v = sin(p.wrapping_add(delta as u32)) as i32;
                }
                Self::analyze(&cycle)
            }
        }
    }

    pub(crate) fn layer(source: Wave) -> Option<Self> {
        // Fixed Fourier amplitudes with room for overshoot at discontinuities.
        let mut pairs = Vec::new();
        match source {
            Wave::Sine => pairs.push((1, 32767, 0)),
            Wave::BandMotor => pairs.extend([(1, 16383, 0), (2, 9830, 0), (3, 0, -6553)]),
            Wave::BandSaw | Wave::BandSquare | Wave::BandTriangle => {
                for h in 1..=24 {
                    let k = i64::from(h);
                    match source {
                        Wave::BandSaw => pairs.push((h, -16384 / k, 0)),
                        Wave::BandSquare if h % 2 == 1 => pairs.push((h, 32767 / k, 0)),
                        Wave::BandTriangle if h % 2 == 1 => pairs.push((h, 0, -26560 / (k * k))),
                        _ => {}
                    }
                }
            }
            _ => return None,
        }
        Some(Self::new(pairs))
    }

    pub(crate) fn sample(&self, phase: u32, step: u32) -> i32 {
        const NYQUIST: u64 = 1 << 31;
        const WIDTH: u64 = NYQUIST / 6;
        let mut sum = 0;
        // Only the guard sees the listener's maximum pitch increase.
        let guard_step = (u64::from(step) * u64::from(self.pitch_scale_q16)) >> 16;
        for &(h, s, c) in &self.partials {
            let rate = guard_step * u64::from(h);
            if rate >= NYQUIST {
                break;
            }
            let p = phase.wrapping_mul(h);
            let mut term = if s == 0 { 0 } else { s * sin(p) };
            if c != 0 {
                term += c * sin(p.wrapping_add(QUARTER));
            }
            if rate > NYQUIST - WIDTH {
                term = term * (NYQUIST - rate) as i64 / WIDTH as i64;
            }
            sum += term;
        }
        (sum / 32768).clamp(-32767, 32767) as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    #[test]
    fn lookup_wrap_and_guard_follow_independent_reference() {
        for i in 0..65537u32 {
            let phase = i.wrapping_mul(65537);
            let exact = (f64::from(phase) * TAU / 4294967296.0).sin() * 32768.0;
            assert!((sin(phase) as f64 - exact).abs() < 1.1);
        }
        let h = Spectrum::new(vec![(2, 30000, 0)]);
        for (hz, expected) in [
            (9999, 30000),
            (11000, 15000),
            (11999, 15),
            (12000, 0),
            (16000, 0),
        ] {
            let step = ((hz as u64) << 32) / 48000;
            assert!((h.sample(QUARTER / 2, step as u32) - expected).abs() <= 1);
        }
    }

    #[test]
    fn modulation_matches_floating_point_series() {
        for ratio in [1, 2, 5, 8] {
            for depth in [0, 50, 100] {
                for mode in [
                    Oscillator::Fm { ratio, depth },
                    Oscillator::Pm { ratio, depth },
                ] {
                    let bank = Spectrum::tracker(mode, &[0; 16]);
                    // A denser grid than the compiler, including signed quadratures.
                    let mut reference = [[0.0; 2]; 24];
                    for i in 0..4096 {
                        let x = TAU * f64::from(i) / 4096.0;
                        let m = x * f64::from(ratio);
                        let d = f64::from(depth) / 100.0;
                        let value = match mode {
                            Oscillator::Fm { .. } => (x - d * m.cos() / f64::from(ratio)).sin(),
                            _ => (x + d * TAU / 2.0 * m.sin()).sin(),
                        };
                        for (j, sc) in reference.iter_mut().enumerate() {
                            let h = x * (j + 1) as f64;
                            sc[0] += value * h.sin() / 2048.0;
                            sc[1] += value * h.cos() / 2048.0;
                        }
                    }
                    let scale = 32767.0
                        / reference
                            .iter()
                            .map(|v| v[0].hypot(v[1]))
                            .sum::<f64>()
                            .max(1.0);
                    for (j, [a, b]) in reference.iter().enumerate() {
                        let (_, s, c) = bank
                            .partials
                            .iter()
                            .find(|p| p.0 == j as u32 + 1)
                            .copied()
                            .unwrap_or_default();
                        assert!(
                            (a * scale - s as f64).abs() < 30.0
                                && (b * scale - c as f64).abs() < 30.0,
                            "{mode:?} harmonic {}",
                            j + 1
                        );
                    }
                }
            }
        }
    }
}
