//! Bounded offline measurements over the exported stereo PCM. The range
//! controls waveform and meter coverage. Hann windows retain render context.
use super::{accumulate, twiddles, windowed, Pair, N};
use crate::{dsp::note_step, oscillator::sin, Audio, Error, Result, MAX_FRAMES, RATE};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Workbench {
    pub start: u32,
    pub end: Option<u32>,
    pub midi: u32,
}
impl Default for Workbench {
    fn default() -> Self {
        Self {
            start: 0,
            end: None,
            midi: 69,
        }
    }
}

// Use integer boundaries so the last frame belongs to exactly one bucket.
fn partitions(start: usize, end: usize, limit: usize) -> impl Iterator<Item = (usize, usize)> {
    let count = limit.min(end - start);
    let edge = move |i| start + (end - start) * i / count;
    (0..count).map(move |i| (edge(i), edge(i + 1)))
}

fn meters(audio: &Audio, start: usize, end: usize) -> Value {
    let sample = |i: usize, ch: usize| i64::from(audio.samples[2 * i + ch]);
    let n = (end - start) as i64;
    let mut sum = [0i64; 2];
    let mut energy = [0i64; 2];
    let mut peak = [0i64; 2];
    let mut rails = [0u32; 2];
    let mut step = [0i64; 2];
    let mut at = [None; 2];
    let mut dot = 0i64;
    let mut wave = Vec::new();
    for (a, b) in partitions(start, end, 512) {
        let mut lo = [32767; 2];
        let mut hi = [-32768; 2];
        for i in a..b {
            dot += sample(i, 0) * sample(i, 1);
            for ch in 0..2 {
                let x = sample(i, ch);
                lo[ch] = lo[ch].min(x);
                hi[ch] = hi[ch].max(x);
                peak[ch] = peak[ch].max(x.abs());
                rails[ch] += u32::from(x == 32767 || x == -32768);
                sum[ch] += x;
                energy[ch] += x * x;
                if i > start {
                    let delta = (x - sample(i - 1, ch)).abs();
                    if at[ch].is_none() || delta > step[ch] {
                        step[ch] = delta;
                        at[ch] = Some(i);
                    }
                }
            }
        }
        wave.push([a as i64, b as i64, lo[0], hi[0], lo[1], hi[1]]);
    }
    let channels = [0, 1].map(|ch| {
        let adjacent = at[ch].and_then(|t| {
            (t.saturating_sub(240).max(start + 1)..end.min(t + 241))
                .filter(|&i| i != t)
                .map(|i| (sample(i, ch) - sample(i - 1, ch)).abs())
                .max()
        });
        json!({"peak":peak[ch],"rail_samples":rails[ch],"dc_milli":sum[ch]*1000/n,
            "rms_milli":(i128::from(energy[ch])*1_000_000/i128::from(n)).isqrt() as i64,
            "max_step":step[ch],"step_frame":at[ch],"near_step":adjacent,
            "seam":(sample(start,ch)-sample(end-1,ch)).abs()})
    });
    // Normalized dot product includes DC. Scale before taking the square root
    // to retain precision for quiet, short intervals.
    let product = i128::from(energy[0]) * i128::from(energy[1]);
    let shift = ((product.leading_zeros() - 1) / 2).min(32);
    let denom = (product << (2 * shift)).isqrt();
    let correlation = ((i128::from(dot) * 1_000_000) << shift)
        .checked_div(denom)
        .map(|v| v as i64);
    json!({"wave":wave,"channels":channels,"correlation_ppm":correlation})
}

// Four sets of 32 bands with widths 1, 3, 11 and 49 FFT bins. Include
// Nyquist in the top band. Retain the strongest stereo bin in each cell.
fn map(audio: &Audio, start: usize, end: usize, table: &[Pair]) -> (Value, Vec<u32>) {
    let mut edges = vec![0usize];
    for width in [1, 3, 11, 49] {
        for _ in 0..32 {
            edges.push(edges.last().unwrap() + width);
        }
    }
    edges[128] += 1;
    let mut buf = vec![(0, 0); N];
    let mut power = vec![0u64; N / 2 + 1];
    let mut columns = Vec::new();
    let mut envelope = Vec::new();
    for (a, b) in partitions(start, end, 64) {
        let mut bands = [0u64; 128];
        let mut centers = Vec::new();
        let count = (b - a).div_ceil(N / 2);
        for (l, r) in partitions(a, b, count) {
            let center = (l + r) / 2;
            centers.push(center);
            power.fill(0);
            accumulate(audio, center, table, &mut buf, &mut power);
            for (v, e) in bands.iter_mut().zip(edges.windows(2)) {
                let highest = *power[e[0]..e[1]].iter().max().unwrap();
                *v = (*v).max(highest / 32);
            }
        }
        let energy = audio.samples[2 * a..2 * b]
            .iter()
            .map(|&x| i64::from(x).pow(2))
            .sum::<i64>();
        envelope.push((energy / (2 * (b - a)) as i64).isqrt() as u32);
        columns.push(json!({"start":a,"end":b,"centers":centers,"power_q20":bands.as_slice()}));
    }
    (json!({"bin_edges":edges,"columns":columns}), envelope)
}

// Direct complex projections at the actual MIDI oscillator rates. Correct
// for Hann coherent gain and the negative-frequency half of a real tone.
fn harmonics(audio: &Audio, center: usize, midi: u32, table: &[Pair]) -> (Value, [u32; 8]) {
    let mut rows = Vec::new();
    let mut amplitudes = [0u32; 8];
    for (j, amp) in amplitudes.iter_mut().enumerate() {
        let step = note_step(midi) * (j as u32 + 1);
        let mut sine = [0i64; 2];
        let mut cosine = [0i64; 2];
        for k in 0..N {
            let phase = step.wrapping_mul(k as u32);
            let (s, c) = (sin(phase), sin(phase.wrapping_add(1 << 30)));
            for ch in 0..2 {
                let x = windowed(audio, center, k, ch, table);
                sine[ch] += s * x;
                cosine[ch] += c * x;
            }
        }
        let energy = [0, 1].map(|i| i128::from(sine[i]).pow(2) + i128::from(cosine[i]).pow(2));
        let amplitude = |v: i128| ((v * 1_000_000).isqrt() * 4 / (N as i128 * 32768)) as u32;
        *amp = amplitude((energy[0] + energy[1]) / 2);
        let mhz = (u64::from(step) * u64::from(RATE) * 1000 + (1 << 31)) >> 32;
        rows.push(json!({"harmonic":j+1,"millihz":mhz,"amplitude_milli":energy.map(amplitude),"stereo_milli":*amp}));
    }
    (json!(rows), amplitudes)
}

pub fn workbench(audio: &Audio, at: Option<u32>, options: &Workbench) -> Result<Value> {
    let frames = audio.samples.len() / 2;
    if audio.samples.len() % 2 != 0 || frames == 0 || frames > MAX_FRAMES as usize {
        return Err(Error::new(
            "range",
            "audio",
            "expected 1–1440000 complete stereo frames",
        ));
    }
    let start = options.start as usize;
    let end = options.end.map_or(frames, |n| n as usize);
    if start >= end || end > frames {
        return Err(Error::new(
            "range",
            "workbench",
            "expected 0 <= start < end <= render frames",
        ));
    }
    let center = at.map_or((start + end) / 2, |n| n as usize);
    if !(start..end).contains(&center) {
        return Err(Error::new(
            "range",
            "at",
            "choose a frame inside the workbench range",
        ));
    }
    let midi = options.midi;
    if !(24..=99).contains(&midi) {
        return Err(Error::new("range", "workbench.midi", "expected MIDI 24–99"));
    }
    let table = twiddles();
    let (spectrogram, values) = map(audio, start, end, &table);
    let (partials, levels) = harmonics(audio, center, midi, &table);
    let max = *levels.iter().max().unwrap();
    // A coherent amplitude estimate can exceed a single PCM sample.
    let peak = u64::from(max);
    let weights = levels.map(|v| ((u64::from(v) * 100 + peak / 2) / peak.max(1)) as u32);
    let patch = json!({"format":crate::FORMAT,"name":"Measured harmonics","cues":[{"id":"tone","gain":50,
        "sound":{"kind":"tracker","bpm":120,"instruments":[{"id":"partials","wave":[0,49,90,117,127,117,90,49,0,-49,-90,-117,-127,-117,-90,-49],
        "oscillator":{"kind":"additive","partials":weights},"level":20}],
        "patterns":[{"id":"probe","rows":4,"notes":[{"row":0,"instrument":"partials","midi":midi,"length":4}]}],"order":[{"pattern":"probe"}]}}]});
    let series = json!({"format":crate::FORMAT,"name":"Measured envelope","cues":[{"id":"signal","gain":40,
        "sound":{"kind":"spectral","source":{"id":"pcm-rms","revision":format!("f{start}-{end}"),"values":values},
        "mapping":"linear","root":38,"bpm":144}}]});
    Ok(
        json!({"profile":"demolab.workbench.v1","start":start,"end":end,"center_frame":center,"midi":midi,
        "signal":meters(audio,start,end),"spectrogram":spectrogram,"harmonics":partials,
        "patch":patch,"envelope":series}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn thousand_seeded_stereo_ranges() {
        let mut stream = crate::dsp::Stream(1983);
        let a = Audio {
            peak: 0,
            clipped: 0,
            samples: (0..4096).map(|_| stream.noise() as i16).collect(),
        };
        for _ in 0..1000 {
            let start = stream.pick(1024);
            let end = start + 1 + stream.pick(1024);
            let report = meters(&a, start, end);
            let mut xy = 0.0;
            let (mut xx, mut yy) = (0.0, 0.0);
            for v in a.samples[2 * start..2 * end].chunks_exact(2) {
                let (x, y) = (v[0] as f64, v[1] as f64);
                xy += x * y;
                xx += x * x;
                yy += y * y;
            }
            let corr = xy / (xx * yy).sqrt();
            assert!((report["correlation_ppm"].as_f64().unwrap() - corr * 1e6).abs() < 1.001);
            let wave = report["wave"].as_array().unwrap();
            assert_eq!(wave[0][0], start);
            assert_eq!(wave.last().unwrap()[1], end);
            for column in wave {
                let a0 = column[0].as_u64().unwrap() as usize;
                let b = column[1].as_u64().unwrap() as usize;
                for ch in 0..2 {
                    let values = (a0..b).map(|i| a.samples[2 * i + ch]);
                    assert_eq!(column[2 + 2 * ch], values.clone().min().unwrap());
                    assert_eq!(column[3 + 2 * ch], values.max().unwrap());
                }
            }
        }
    }
}
