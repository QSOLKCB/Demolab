//! Optional post-room processing. Keep one filter history per stem and
//! channel, but derive one dynamics gain from the complete stereo sum.
use super::{bound, peak, percent, Compressor, Result, Stereo, DB, UNITY};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Master {
    pub bypass: bool,
    pub frequency_hz: u32,
    pub q_tenths: u32,
    pub gain_db: i32,
    pub width: u32,
    pub trim_db: i32,
    pub compressor: Compressor,
    pub release_ms: u32,
}
impl Default for Master {
    fn default() -> Self {
        Self {
            bypass: false,
            frequency_hz: 2000,
            q_tenths: 10,
            gain_db: 0,
            width: 100,
            trim_db: 0,
            compressor: Compressor::default(),
            release_ms: 80,
        }
    }
}
impl Master {
    pub(super) fn validate(self) -> Result<()> {
        bound("mixer.master.frequency_hz", self.frequency_hz, 40, 18000)?;
        bound("mixer.master.q_tenths", self.q_tenths, 3, 80)?;
        bound("mixer.master.gain_db", self.gain_db, -12, 12)?;
        bound("mixer.master.width", self.width, 0, 200)?;
        bound("mixer.master.trim_db", self.trim_db, -12, 12)?;
        bound("mixer.master.release_ms", self.release_ms, 0, 3000)?;
        self.compressor.validate("mixer.master")
    }
}

struct Bell {
    b0: f64,
    b1: f64,
    b2: f64,
    a2: f64,
    delay: [[[f64; 2]; 2]; 3],
}
impl Bell {
    fn new(m: Master) -> Self {
        // Unit-normalise the repository's interpolated sine/cosine pair.
        // No platform trigonometry or logarithms in the renderer.
        let phase = ((u64::from(m.frequency_hz) << 32) / 48000) as u32;
        let s = crate::oscillator::sin(phase) as f64;
        let c = crate::oscillator::sin(phase + (1 << 30)) as f64;
        let radius = (s * s + c * c).sqrt();
        let a = (DB[(m.gain_db + 12) as usize] as f64 / 4096.).sqrt();
        let alpha = 5. * s / (radius * f64::from(m.q_tenths));
        let norm = 1. + alpha / a;
        Self {
            b0: (1. + alpha * a) / norm,
            b1: -2. * c / radius / norm,
            b2: (1. - alpha * a) / norm,
            a2: (1. - alpha / a) / norm,
            delay: Default::default(),
        }
    }
    fn filter(&mut self, stems: &mut [Stereo; 3]) {
        for (stereo, pair) in stems.iter_mut().zip(&mut self.delay) {
            for (sample, z) in stereo.iter_mut().zip(pair) {
                let x = *sample as f64;
                let y = self.b0 * x + z[0];
                *z = [self.b1 * (x - y) + z[1], self.b2 * x - self.a2 * y];
                if z[0].abs().max(z[1].abs()) < 1e-18 {
                    *z = [0.; 2];
                }
                *sample = y.round() as i64;
            }
        }
    }
}

const WINDOW: usize = 19200;
pub(super) struct Stage {
    cfg: Master,
    eq: Option<Bell>,
    reduction: i64,
    max_reduction: i64,
    before: i64,
    limited: u32,
    dot: i64,
    window: i64,
    levels: Vec<i64>,
    loudness: Loudness,
}
impl Stage {
    pub(super) fn new(cfg: Master) -> Self {
        Self {
            cfg,
            eq: (!cfg.bypass && cfg.gain_db != 0).then(|| Bell::new(cfg)),
            reduction: 0,
            max_reduction: 0,
            before: 0,
            limited: 0,
            dot: 0,
            window: 0,
            levels: Vec::with_capacity(75),
            loudness: Loudness::default(),
        }
    }
    pub(super) fn apply(&mut self, stems: &mut [Stereo; 3]) {
        if self.cfg.bypass {
            return;
        }
        if let Some(eq) = &mut self.eq {
            eq.filter(stems)
        }
        let mut sum = [0; 2];
        for pair in stems.iter_mut() {
            let [l, r] = *pair;
            let mid = (l + r) * 100;
            let side = (l - r) * i64::from(self.cfg.width);
            *pair = [(mid + side) / 200, (mid - side) / 200];
            sum[0] += pair[0];
            sum[1] += pair[1];
        }
        self.reduction = self.cfg.compressor.next(self.reduction, peak(sum));
        self.max_reduction = self.max_reduction.max(self.reduction);
        let trim = DB[(self.cfg.trim_db + 12) as usize];
        for pair in stems {
            *pair = pair.map(|x| (x * (UNITY - self.reduction) / UNITY) * trim / 4096);
        }
    }
    pub(super) fn observe(&mut self, pre: i64, limiter: i64, [l, r]: Stereo, t: usize, n: usize) {
        self.before = self.before.max(pre);
        self.limited += u32::from(limiter > 0);
        self.loudness.push([l, r], t);
        self.dot += l * r;
        self.window += l * l + r * r;
        let count = t % WINDOW + 1;
        if count == WINDOW || t + 1 == n {
            self.levels.push((self.window / (2 * count as i64)).isqrt());
            self.window = 0;
        }
    }
    pub(super) fn report(&self, m: &super::Meter, n: usize) -> Value {
        let [l, r] = m.squares;
        let denom = (i128::from(l) * i128::from(r) * 1_000_000).isqrt();
        let corr = (denom != 0)
            .then(|| (i128::from(self.dot) * 1_000_000 / denom).clamp(-1000, 1000) as i64);
        let rms = |energy: i64| (energy / (4 * n as i64)).isqrt();
        json!({"profile":"demolab.master.v1","estimated_loudness_centi_db":self.loudness.estimate(),"compression_pct":percent(self.max_reduction),
        "pre_limiter_peak":self.before,"limited_frames":self.limited,
        "headroom":32768-peak(m.peaks),"correlation_milli":corr,
        "mid_rms":rms(l+r+2*self.dot),"side_rms":rms(l+r-2*self.dot),
        "window_frames":WINDOW,"stereo_rms":self.levels})
    }
}

// Experimental stereo programme estimate. ITU-R BS.1770-5 Annex 1,
// 48 kHz tables 1 and 2. The meter never feeds back into the audio.
#[derive(Default)]
struct Loudness {
    state: [[[f64; 2]; 2]; 2],
    quarters: [f64; 4],
    blocks: Vec<f64>,
}
impl Loudness {
    fn push(&mut self, pair: Stereo, t: usize) {
        const HOP: usize = WINDOW / 4;
        const K: [[f64; 5]; 2] = [
            [
                1.53512485958697,
                -2.69169618940638,
                1.19839281085285,
                -1.69065929318241,
                0.73248077421585,
            ],
            [1., -2., 1., -1.99004745483398, 0.99007225036621],
        ];
        for (sample, filters) in pair.into_iter().zip(&mut self.state) {
            let mut x = sample as f64 / 32768.;
            for ([b0, b1, b2, a1, a2], z) in K.into_iter().zip(filters) {
                let y = b0 * x + z[0];
                *z = [b1 * x - a1 * y + z[1], b2 * x - a2 * y];
                if z[0].abs().max(z[1].abs()) < 1e-18 {
                    *z = [0.; 2];
                }
                x = y;
            }
            self.quarters[3] += x * x;
        }
        if (t + 1) % HOP == 0 {
            if t + 1 >= WINDOW {
                self.blocks
                    .push(self.quarters.iter().sum::<f64>() / WINDOW as f64);
            }
            self.quarters.rotate_left(1);
            self.quarters[3] = 0.;
        }
    }
    fn estimate(&self) -> Option<i32> {
        let mean = |gate: f64| {
            let mut n = 0;
            let mut sum = 0.;
            for &power in &self.blocks {
                if power > gate {
                    sum += power;
                    n += 1;
                }
            }
            (n > 0).then(|| sum / f64::from(n))
        };
        let absolute = 10f64.powf((-70. + 0.691) / 10.);
        let relative = mean(absolute)? / 10.;
        let power = mean(absolute.max(relative))?;
        Some((100. * (-0.691 + 10. * power.log10())).round() as i32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;
    #[test]
    fn bell_matches_centre_gain_and_decays_at_extremes() {
        for frequency_hz in [40, 2400, 18000] {
            for q_tenths in [3, 80] {
                for gain_db in [-12, 12] {
                    let mut bell = Bell::new(Master {
                        frequency_hz,
                        q_tenths,
                        gain_db,
                        ..Master::default()
                    });
                    let mut power = 0.;
                    for t in 0..192000 {
                        let mut v = [[0; 2]; 3];
                        if t < 96000 {
                            v[0][0] = (4000.
                                * (TAU * f64::from(frequency_hz) * f64::from(t) / 48000.).sin())
                            .round() as i64;
                        }
                        bell.filter(&mut v);
                        if (48000..96000).contains(&t) {
                            power += (v[0][0] as f64).powi(2);
                        }
                        if t >= 191000 {
                            assert_eq!(v, [[0; 2]; 3]);
                        }
                    }
                    let gain = 10. * (power / (48000. * 8e6)).log10();
                    assert!((gain - f64::from(gain_db)).abs() < 0.05, "{gain}");
                }
            }
        }
    }
    #[test]
    fn opposite_phase_silence_partial_windows_and_gating() {
        let mut stage = Stage::new(Master::default());
        let mut meter = super::super::Meter::default();
        let n = WINDOW * 3 + 1;
        for t in 0..n {
            let x = if t < WINDOW {
                (10000. * (TAU * 1000. * t as f64 / 48000.).sin()).round() as i64
            } else {
                0
            };
            stage.observe(0, 0, meter.print([x, -x]), t, n);
            if t + 1 < WINDOW {
                assert!(stage.loudness.estimate().is_none())
            }
            if t + 1 == WINDOW {
                assert!((stage.loudness.estimate().unwrap() + 1030).abs() < 5);
            }
        }
        let info = stage.report(&meter, n);
        assert_eq!(info["correlation_milli"], -1000);
        assert_eq!(info["mid_rms"], 0);
        assert_eq!(info["stereo_rms"], json!([7071, 0, 0, 0]));
        assert_eq!(stage.loudness.blocks.len(), 9);
        let mut l = Loudness {
            blocks: vec![0., 1e-9],
            ..Default::default()
        };
        assert_eq!(l.estimate(), None);
        l.blocks.extend([1., 0.001]);
        assert_eq!(l.estimate(), Some(-69));
    }
}
