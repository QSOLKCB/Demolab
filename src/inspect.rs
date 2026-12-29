//! Fixed-point, stereo power spectrum of the actual interleaved PCM16 render.
//! No host libm, Web Audio analyser, or floating-point serialization.
use crate::{Audio, Error, Result, RATE};
use serde_json::{json, Value};

const N: usize = 4096;
const ONE: i64 = 1 << 30;
type Pair = (i64, i64);

fn rotate((x, y): Pair, (c, s): Pair) -> Pair {
    (
        (x * c - y * s + ONE / 2) >> 30,
        (y * c + x * s + ONE / 2) >> 30,
    )
}

fn fft(samples: &mut [Pair], twiddle: &[Pair]) {
    for i in 0..N {
        let j = i.reverse_bits() >> (usize::BITS - N.ilog2());
        if j > i {
            samples.swap(i, j)
        }
    }
    let mut half = 1;
    while half < N {
        let stride = N / (2 * half);
        for block in samples.chunks_exact_mut(half * 2) {
            for j in 0..half {
                let (a, b) = block[j];
                let (c, d) = rotate(block[j + half], twiddle[j * stride]);
                block[j] = (a + c, b + d);
                block[j + half] = (a - c, b - d);
            }
        }
        half *= 2;
    }
}

fn millihz(bin: usize) -> usize {
    ((bin as u64 * RATE as u64 * 1000 + N as u64 / 2) / N as u64) as usize
}

fn twiddles() -> Vec<Pair> {
    // cos(2π/N), -sin(2π/N), rounded to Q30. Mirror the first quadrant
    // so the cardinal points are exact on every target.
    let mut rot = (ONE, 0);
    let mut table = vec![(0, 0); N];
    for k in 0..N / 4 {
        let (x, y) = rot;
        table[k] = (x, y);
        table[k + N / 4] = (y, -x);
        table[k + N / 2] = (-x, -y);
        table[k + 3 * N / 4] = (-y, x);
        rot = rotate(rot, (1_073_740_561, -1_647_099));
    }
    table
}

fn windowed(audio: &Audio, center: usize, k: usize, ch: usize, table: &[Pair]) -> i64 {
    let i = (center + k).wrapping_sub(N / 2);
    if i >= audio.samples.len() / 2 {
        return 0;
    }
    let x = i64::from(audio.samples[i * 2 + ch]);
    (x * (ONE - table[k].0) + ONE) >> 31
}

fn accumulate(audio: &Audio, center: usize, table: &[Pair], buf: &mut [Pair], power: &mut [u64]) {
    for channel in 0..2 {
        for (k, entry) in buf.iter_mut().enumerate() {
            *entry = (windowed(audio, center, k, channel, table), 0);
        }
        fft(buf, table);
        for (p, &(x, y)) in power.iter_mut().zip(buf.iter()) {
            *p += (x * x + y * y) as u64;
        }
    }
}

mod workbench;
pub use workbench::{workbench, Workbench};

pub fn spectrum(audio: &Audio, at: Option<u32>) -> Result<Value> {
    let frames = audio.samples.len() / 2;
    if frames == 0 || at.is_some_and(|f| f as usize >= frames) {
        return Err(Error::new(
            "range",
            "at",
            "choose a frame inside the render",
        ));
    }
    let table = twiddles();
    let mut buf = vec![(0, 0); N];
    let mut power = vec![0u64; N / 2 + 1];
    let mut windows = 0u64;
    let hop = N / 2;
    let centers = match at {
        Some(frame) => frame as usize..=frame as usize,
        None => 0..=frames.saturating_sub(1).div_ceil(hop) * hop,
    };
    for center in centers.step_by(hop) {
        windows += 1;
        accumulate(audio, center, &table, &mut buf, &mut power);
    }
    // Mean squared |FFT/N|, in Q20 PCM-count². Sum powers, not waveforms,
    // so signals with opposite channel polarity remain visible.
    for v in &mut power {
        *v /= windows * 2 * 16;
    }
    let total = power.iter().map(|&v| u128::from(v)).sum::<u128>();
    let weighted = power
        .iter()
        .enumerate()
        .map(|(i, &v)| u128::from(v) * millihz(i) as u128)
        .sum::<u128>();
    let centroid = weighted.checked_div(total).map(|c| c as u32);
    let mut peaks: Vec<_> = (0..power.len())
        .filter(|&k| {
            power[k] > 0
                && (k == 0 || power[k] > power[k - 1])
                && (k + 1 == power.len() || power[k] >= power[k + 1])
        })
        .collect();
    peaks.sort_by_key(|&k| std::cmp::Reverse(power[k]));
    let peaks: Vec<_> = peaks
        .into_iter()
        .take(8)
        .map(|k| json!({"bin":k,"millihz":millihz(k),"power":power[k]}))
        .collect();
    Ok(
        json!({"profile":"demolab.spectrum.v1","fft_size":N,"window":"hann","hop":hop,
        "center_frame":at,"windows":windows,"centroid_millihz":centroid,"peaks":peaks,"power_q20":power}),
    )
}
