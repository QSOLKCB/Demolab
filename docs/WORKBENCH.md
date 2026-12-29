# DML-R006 · The Spectral Workbench

Baseline `11d1c06210dd2336c90c885bedafff650815869c` includes PR #17. The workbench extends the existing Spectrum panel. It measures exported stereo PCM16 at 48 kHz, before the browser resamples or plays anything. There is no microphone input, external analysis library or new audio format.

![Switchyard in the offline studio with stereo waveform, spectrogram, range meters and eight harmonic probes](workbench.png)

## Inspect a join

1. Select **Switchyard**, open **Spectrum** and choose **Workbench**. Click a plot to move the analysis cursor. The upper traces are left and right. The map below shows time horizontally and frequency vertically. The vertical frequency scale changes spacing at 375, 1500 and 5625 Hz.
2. Set Start to 157424, End excl. to 157905, Cursor to 157664 and Probe MIDI to 74. Press **Measure**. Hover over the waveform to inspect the samples. **Largest step** centres up to 481 frames on the largest channel step. **Zoom ×4** narrows the current interval around the cursor. **Full range** restores the entire take.
3. Save **Report JSON** with the recipe. Pin A, change the bell or rail instrument and compare the largest absolute FFT power change at the same frame. The comparison uses A's saved bus selection. Compare like buses. The exported report describes the current take. Save each take separately.
4. **Edit harmonics** opens a separate four-row additive tracker patch. Edit H1–H8 and compare the result with A. **Sonify RMS** opens a spectral recipe whose values trace the selected range. Shape the points, try a different mapping or hand the result to the tracker. Each transfer pins the source if A is free. Save the source first if A already holds another take. Playback is user controlled.

## Reproduce

From the source checkout, with frozen dependencies available, use a fresh output directory. The extracted Linux bundle includes the scripts. Skip the build there and use `./demolab`.

```sh
cargo build --release --bin demolab --lib --frozen
target/release/demolab inspect examples/switchyard.json --at 157664 --workbench '{"start":157424,"end":157905,"midi":74}' > join.json
target/release/demolab inspect examples/oscillator.json --at 12000 --workbench '{"midi":93}' > tone.json
uv run --no-project python -c 'import json; print(json.dumps(json.load(open("tone.json"))["result"]["workbench"]["patch"]))' > patch.json
target/release/demolab check patch.json
uv run --no-project python tools/workbench.py out/R006
(cd out/R006 && sha256sum -c SHA256SUMS)
```

The [comparison script](../tools/workbench.py) creates six verified render directories with recipes, plans, WAVs, receipts and inspection results. Two quiet copies, measurements and a listening sheet bring the manifest to 34 files. The script uses the repository's [table probe](../examples/oscillator.json) and [Switchyard](../examples/switchyard.json).

## Report contract

The [CLI and JSON Lines API](API.md#workbench-option) wrap the result in `result`. Browser exports contain that result directly. The [Rust entry point](../src/inspect/workbench.rs) takes an Audio buffer, optional absolute frame and Workbench options. The separate `workbench` object uses profile `demolab.workbench.v1`.

- **Scope.** Start is inclusive and end exclusive. Choose a nonempty interval within the render. The default is all frames. If supplied, `at` must lie inside the interval. Otherwise the harmonic probe uses the integer midpoint. The standard `spectrum` still follows the original [FFT conventions](SPECTRAL.md#spectral-inspection), including whole-render averaging when `at` is absent. Top-level peak, clipping and WAV hash always describe the whole selected export.
- **Waveform.** Each entry in `signal.wave` gives [start, end, left minimum, left maximum, right minimum, right maximum]. At most 512 buckets partition the range using integer edge positions. At 512 frames or fewer each bucket holds a single stereo frame. Extrema preserve isolated peaks without sampling just the first value.
- **Meters.** `signal.channels` lists left then right. Divide `rms_milli` and `dc_milli` by 1000 for RMS and signed mean in PCM counts. Peak is absolute. `rail_samples` counts samples at −32768 or +32767, including legitimate endpoints. Only renderer clipping metadata records saturation. `seam` is the absolute difference between the first and last samples. `max_step` is the largest absolute successive difference within the selection. `step_frame` is the earliest later frame attaining it, null for one frame. `near_step` excludes that step and searches ±240 frames within the selection. Null means there was no other step.
- **Stereo.** Divide `signal.correlation_ppm` by one million for the normalized dot product ΣLR / √(ΣL² × ΣR²). This includes DC. A silent channel makes it undefined, represented by null. The implementation uses a scaled 128-bit integer square root.
- **Map.** Up to 64 time columns partition the interval. Each column divides into equal-as-possible subintervals of at most 2048 frames. Their midpoints are the stored FFT centres. Each transform uses a 4096-frame periodic Hann with a 48,000 / 4096 = 11.71875 Hz bin spacing. Windows use neighbouring render samples, including outside the selected interval, and zero pad beyond the file. A tight zoom cannot increase frequency resolution.
- **Power.** Average squared FFT magnitudes from the two channels after division of the transform by 4096. Store power multiplied by 2²⁰ without one-sided doubling or Hann compensation. Each map cell takes the maximum across its bins and window centres. The 129 exclusive-boundary indices in `bin_edges` define 128 bands in groups of 32 spanning 1, 3, 11 and 49 bins each, with Nyquist added to the top band. The display uses 10 log₁₀(power / map maximum) down to −84 dB. Maxima retain brief events but cannot be summed to obtain energy.
- **Harmonics.** Choose MIDI 24–99, default 69. The eight direct complex projections use the tracker’s Q32 phase increments at h times the supplied frequency. For each channel the estimated sinusoidal peak is 4|Σ w[n]x[n]exp(−i2πhfn/48000)| / 4096. The factor four compensates for the real tone's negative-frequency component and the Hann coherent gain. Divide `amplitude_milli` and `stereo_milli` by 1000 for PCM counts. Stereo combines squared channel magnitudes before taking the root. Frequencies are in millihertz. A supplied pitch is a hypothesis. Nearby tones, transients, low frequencies, edge padding and pitch changes bias these estimates.
- **Editing.** `patch` normalizes the eight stereo amplitudes to the largest, rounds to 0–100 and uses a conservative instrument level. Silence yields zero weights. A weak off-pitch projection can normalize leakage. The patch discards phase, stereo position, nonharmonic energy and time variation. This is editable additive resynthesis. No inverse FFT writes into the source.
- **Sonification.** `envelope` is an ordinary [spectral recipe](SPECTRAL.md). Each source integer is the floor of RMS across both channels in one time column. The Curve Editor maps values to score rows at 144 BPM. This changes the time scale. Even a flat series can produce music. Keep the parent report with the derived recipe to retain the measured WAV hash.

## Verification and observations

The [Rust regressions](../tests/workbench.rs) cover opposite stereo polarity, a full-scale square wave, a single frame, silence, malformed buffers, the final sample of a 30-second render and a change from FFT bin 16 to bin 256. Independent floating Hann sums agree within 0.5 PCM counts on the tested bins and harmonics. A separate 1,000 seeded interval test compares stereo dot products and every waveform bucket with direct calculations. The standard 1760 Hz cursor report matched the pre-change file byte for byte.

Across the six fixtures the largest observed difference between a channel projection and the independent Python reference was 0.06061 counts or less. These comparisons check numerical implementation for specific inputs. They do not establish pitch recognition or loudness accuracy.

| Take | Peak | Stereo RMS | H1 amplitude | H2 amplitude | Cursor centroid Hz |
| --- | ---: | ---: | ---: | ---: | ---: |
| Table probe, MIDI 93 | 7802 | 5416.20 | 7801.599 | 0.061 | 1760.048 |
| Transferred patch | 3275 | 2273.85 | 3275.322 | 0.017 | 1760.001 |
| Patch with H2 set to 42 | 2840 | 1736.74 | 2306.415 | 968.927 | 2024.014 |

The patch and edit first differ at stereo frame 1. H2/H1 is about 0.4201 after the edit. The [oscillator's headroom rule](OSCILLATORS.md#instrument-controls) also reduces H1. No fixture clipped.

At the Switchyard crossfade, frames 157663–157665 read [295, 468, 605] on the left and [−1062, −940, −837] on the right. The steps into 157664 are 173 and 122. The other steps in the 481-frame selection reach 593 and 430, both at 157498. Correlation is 0.9822. The whole and zoomed inspection reproduce the same WAV SHA-256 `a79d3722c46308d29110d0b6bef8fc4244a40f8ff74f346345ff58d57068d6cb`. Step size alone cannot diagnose an audible click.

## Cost and limits

Ubuntu 26.04.1, Ryzen 9 5950X, Rust 1.90.0 release, Bun 1.4.5 and Chrome 159.0.8154.107. Each row measures one persistent CLI process, timing JSON Lines pipe write through complete response with a monotonic clock. All requests include `at`. The first can include startup. Warm figures cover the next ten calls. Rendering, analysis, hashing, serialization and pipe transfer are included. No WAV is written. Other regression tests ran concurrently.

| Inspection | First ms | Warm median ms | Warm max ms | Response bytes |
| --- | ---: | ---: | ---: | ---: |
| Probe, standard | 2.53 | 2.35 | 4.12 | 6903 |
| Probe, full workbench | 20.67 | 16.05 | 24.66 | 64070 |
| Probe, 481 frames | 31.22 | 15.95 | 29.03 | 60987 |
| Switchyard, standard | 44.55 | 47.37 | 66.87 | 8668 |
| Switchyard, full workbench | 100.99 | 89.65 | 115.03 | 99400 |
| Switchyard, 481 frames | 58.24 | 64.09 | 76.95 | 88515 |

The standalone HTML grew from 2,215,214 to 2,285,758 bytes, WASM from 1,493,667 to 1,539,222 and CLI from 1,573,520 to 1,606,736. Local verification included 91 Rust tests and 225 native/WASM queries.

Workbench analysis runs synchronously on demand. A pinned comparison can require another render. Reports can exceed the 65,536-byte request limit. Pass just the extracted recipe back to the engine. The existing 48 kHz renderer, DMLB layout, C99 SDK and event logs are unchanged. Rust callers constructing Request literals add `workbench: None` or use `Request::new`.

## Listening record

No physical listening assessment was made. Begin quietly with the two files ending in `-quiet.wav`. Each targets 15% of the lower RMS before rounding. Record device, volume, attack, brightness, fatigue and preference separately from numerical results. Compare the timing of Switchyard and its RMS-derived score. Device playback, automatic pitch tracking, LUFS, true peak and live processing deadlines remain unqualified.
