# DML-R003 · The Oscillator Foundry

Baseline `89edcbcfd6fb0af7b51ef917aa95b508de133ad3` includes PR #14. This development build keeps 48 kHz stereo, the linear tracker and every stock layer as the default paths. Choose a new source explicitly. Older builds cannot read the new settings. Rust callers constructing `Synth` literals add `oscillator: None` and `cutoff_hz: None`, and exhaustive matches on `Wave` need the new variants. The C99 ABI, DMLB layout and event clocks are unchanged.

## Try the comparison

Use the [tracker](TRACKER.md) in the standalone studio. Pin A before changing the instrument. Compare the harmonic bars with the measured spectrum, then Restore A. Play instrument reduces preview gain to 20% and fades the edges over 5 ms. WAV exports retain the recipe levels.

From a checkout with the frozen dependencies available, use a fresh output directory. In the extracted Linux bundle skip the build and use `./demolab`.

```sh
cargo build --release --bin demolab --lib --frozen
uv run --no-project python tools/oscillators.py out/R003
(cd out/R003 && sha256sum -c SHA256SUMS)
target/release/demolab diff out/R003/linear/recipe.json examples/oscillator.json
target/release/demolab plan examples/oscillator.json
```

The [generator](../tools/oscillators.py) produces 15 verified takes, their recipes, plans, WAVs, receipts and spectra, a measurement report, listening sheet and SHA-256 manifest. It uses repository material only. The two engine renders use the same [throttle trace](../examples/revs.json). The title comparisons change only instrument zero in the existing title arrangement.

## Instrument controls

Keep all 16 wave points for round trips. Omit `oscillator` or use null for the original linear interpolation. Otherwise set one object per instrument.

| Example | Operation |
| --- | --- |
| `{"kind":"table"}` | Reconstruct the wave using harmonics 1–8. Remove DC and count the eighth cosine only once. A constant wave becomes silent. |
| `{"kind":"additive","partials":[65,-20,10,0,5,0,0,0]}` | Eight signed sine levels from −100 to 100. Negative values invert that harmonic. |
| `{"kind":"fm","ratio":2,"depth":80}` | Frequency modulation with sinusoidal deviation up to the carrier frequency. |
| `{"kind":"pm","ratio":3,"depth":45}` | Phase modulation with deviation up to π radians. |

For carrier phase θ, integer ratio r from 1 to 8 and d = depth / 100 from 0 to 1, FM uses sin(θ − d cos(rθ)/r). Its instantaneous frequency is f × (1 + d sin(rθ)). PM uses sin(θ + π d sin(rθ)). Integer ratios close the cycle. The compiler samples 256 phases and projects onto harmonics 1–24. This approximation discards upper sidebands. Depth zero gives a sine.

For subtractive synthesis set the sibling field `cutoff_hz` to 20–20000, or clear it for bypass. Two cascaded one-pole stages start at zero per note after noise mixing and before the envelope. Each moves a fraction k ≈ 6283f / (48000000 + 6283f) toward the input in Q16. The control specifies the pole parameter. The combined response rolls off earlier than a single pole.

The [Rust compiler](../src/oscillator.rs) uses signed sine and cosine counts. It scales tracker coefficients once by 32767 divided by the larger of 32767 and the sum of integer magnitudes rounded down plus one per pair. This conservative bound can reduce level. Removing upper harmonics never boosts the remaining components. The plan exposes `tracker.spectra` or layer `spectrum` with `partials` triples [harmonic, sine, cosine] and `pitch_scale_q16`. Bars show these source magnitudes before pitch limits, noise, filtering, envelopes and mixing.

## Noise Foundry

Set a [layer source](NOISE.md) to `sine`, `band_triangle`, `band_square`, `band_saw` or `band_motor`. The saw uses −16384/h sine coefficients, the square uses 32767/h on odd harmonics and the triangle uses −26560/h² cosine on odd harmonics through h ≤ 24. The motor combines sine counts 16383 and 9830 with third cosine −6553. The finite series changes low-note brightness and can ring near edges. At 9 kHz the square and sine agree because the next odd harmonic lies outside the band. Loops keep integer cycle counts. Driven layers share the continuous phase and throttle ramps.

## Pitch and motion

One turn spans 2³² phase units. A quarter-wave table supplies a 4096-step sine with linear interpolation. For each frame, scale the phase increment by the pitch allowance and harmonic index. Fade each term linearly from full at 20 kHz to zero at 24 kHz. Skip all subsequent terms. Products and sums use 64-bit integers, division truncates toward zero and the oscillator clamps to ±32767 counts. This approach handles arbitrary harmonic sets without detecting waveform edges or oversampling every voice.

The guard follows the tracker’s 60 ms sweep and changing layer rates. For [3D propagation](SPATIAL.md), distance along a straight path is convex. The greatest closing speed occurs at the start. Use the larger approach of the two ears, scaling the guard by c / (c − approach) rounded up in Q16, with unity for recession. Actual travel time still controls pitch. This can remove a harmonic early or keep it muted after the pass. An initial implementation lost a fixed-point factor in the radial projection. The mirrored 6960 to 100 cm approach in [the regression](../tests/oscillator.rs) now checks that the eighth harmonic of MIDI 99 is suppressed in both directions.

## Automated observations

The [table probe](../examples/oscillator.json) plays MIDI 93. The triangle probe uses one 9 kHz layer. Each lasts 24,000 frames. Measure the left channel over frames [6000,18000) with a rectangular window and single-bin amplitude 2|Σ x[n] exp(−i2πfn/48000)| / 12000. The nominal tones fit whole cycles at 4 Hz resolution. Phase quantization and integer rounding remain. Image dB uses 20 log₁₀(image / fundamental).

| Source | Fundamental counts | Image counts | Image dB | Peak | Stereo RMS |
| --- | ---: | ---: | ---: | ---: | ---: |
| Triangle | 6385.31 | 722.95 | −18.92 | 7523 | 4549.74 |
| Band triangle | 6373.17 | 0.65 | −79.82 | 6359 | 4506.51 |
| Linear | 7701.92 | 34.31 | −47.02 | 7802 | 5347.07 |
| Harmonic table | 7801.61 | 0.028 | −109.06 | 7802 | 5416.20 |

The 27 kHz third harmonic folds to 21 kHz. The 16-point linear table’s 15th image at 26.4 kHz folds to 21.6 kHz. The generator requires each image ratio to fall below 5% of its reference while retaining over 90% of fundamental amplitude. The separate [studio FFT](SPECTRAL.md) uses a 4096-point periodic Hann at frame 12000, 11.71875 Hz spacing and averaged stereo power. Bin leakage and window gain make its values different from these coherent projections.

| Waveform | First differing stereo frame | Left samples starting at frame 6000 |
| --- | ---: | --- |
| Triangle | reference | −5557, −4272, 1624, 7523, 2306, −3591 |
| Band triangle | 0 | −5709, −4803, 2032, 6359, 2833, −4189 |
| Linear | reference | 0, 1765, 3447, 4924, 6104, 7077 |
| Harmonic table | 3 | 0, 1794, 3497, 4995, 6209, 7107 |

No generated take clipped. Title peak changed from 22876 to 21967 with the table, first difference at frame 1. The drive peak changed from 19282 to 18574 at a first difference of frame 0. Adding a 1500 Hz filter to the PM instrument reduced whole-title RMS from 4837.21 to 4763.52 counts.

## Cost and verification

Ubuntu 26.04.1, Ryzen 9 5950X, Rust 1.90.0 release build. Each row starts one persistent `demolab api` process. Time one normalized render request through its response with a monotonic clock, then repeat ten times. Milliseconds include JSON, pipes, rendering and hashing without writing audio. First request includes any remaining startup. These are offline observations.

| Take | Audio seconds | First ms | Warm median ms | Warm max ms |
| --- | ---: | ---: | ---: | ---: |
| Title original | 3.2 | 12.70 | 10.58 | 10.97 |
| Title table | 3.2 | 15.61 | 14.24 | 16.46 |
| Title FM | 3.2 | 15.38 | 13.71 | 13.84 |
| Title PM | 3.2 | 20.73 | 15.47 | 17.46 |
| Drive original | 2 | 8.98 | 7.17 | 8.47 |
| Drive band | 2 | 13.52 | 12.41 | 14.45 |

Standalone HTML grew from 2,028,124 to 2,116,676 bytes, WASM from 1,363,693 to 1,427,127 and CLI from 1,455,184 to 1,509,576. Local checks covered 75 Rust tests including 1,000 seeded sweep replays, floating reference calculations, 202 native/WASM comparisons with Bun 1.4.5, C99 Relay Run, the 6,500 stock variations, HTTP project paths and offline Chromium 159.0.8154.107. Two image measurements cannot bound all alias energy. Modulation, envelopes, noise and spatial interpolation still warrant independent broadband testing.

## Listening record

Physical listening remains open. Start quietly with the title and drive pairs ending in `-quiet.wav`. Each pair targets 15% of the quieter RMS before rounding. This is an amplitude match only. Avoid turning up high-frequency probes. Record device, level, brightness, pitch, unwanted tones, attacks, fatigue and preference in a copy of the listening sheet. No callback deadlines, hardware recovery or perceptual improvement have been established.
