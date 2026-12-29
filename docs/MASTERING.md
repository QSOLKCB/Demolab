# DML-R008 · The Mastering Room

Baseline `ce7e93d7ef653baec8767f962a4aea6ff142ab68` after PR #19. Rust implementation `5b6c90bf7d04788cebaf21a8840854d1d29b3dec`.

Can a game change its overall tone and stereo image while keeping separately exported dialogue, effects and music in sync? [Airlock](../examples/airlock.json) supplies the same seven cues to eight renders. The loudest master sample before limiting reached 39,540 counts. The final peak was 26,998. All three stems summed exactly to that mix throughout the scene.

![Airlock master controls and stereo RMS history](mastering.png)

## Reproduce the experiment

Build the release CLI first or enter the extracted Linux package. Use a fresh destination.

```sh
uv run --no-project python tools/mastering.py out/R008
(cd out/R008 && sha256sum -c SHA256SUMS)
demolab verify out/R008/master
demolab meters out/R008/master/recipe.json
```

Use the built executable path if needed. [The generator](../tools/mastering.py) prints each recipe, plan, receipt, WAV and aligned stems, checks every sample, saves spectra and waveform excerpts, and makes quiet copies matched to 15% of the lowest take RMS. The 2,568-byte cartridge replays the prepared master at block sizes 1, 64, 127, 128, 256, 317, 512 and 1,024 with WAV SHA-256 `8f2db529f3b52ce33b07d84598c2b006428264f601fb05f48e6808fb91c37568`.

## Controls and signal path

Attach `mixer.master` to an existing desk. The object accepts sparse settings. Omission or null preserves the previous serialization and audio path. Rust callers using exhaustive Mixer literals need `master: None`. The new preset replaces the desk like the other [room presets](MIXER.md).

| Field | Bounds | Default |
| --- | --- | ---: |
| bypass | Boolean, retain measurement and the original limiter | false |
| frequency_hz | 40–18000 | 2000 |
| q_tenths | 3–80, divide by 10 for Q | 10 |
| gain_db | −12 to +12, zero skips the bell | 0 |
| width | 0–200%, mono through double side | 100 |
| compressor | Same threshold, ratio and times as the bus compressor | 8000, 1, 5 ms, 100 ms |
| trim_db | −12 to +12 | 0 |
| release_ms | Limiter release 0–3000 ms | 80 |

1. After reverb and ducking each stem has its own two-channel peaking biquad. For angular frequency w, A is the square root of the desk's table gain and α = sin(w)/(2Q). Divide numerator [1 + αA, −2cos(w), 1 − αA] and denominator [1 + α/A, −2cos(w), 1 − α/A] by the leading denominator coefficient. The [implementation](../src/mixer/master.rs) normalizes the interpolated oscillator sine and cosine pair, uses binary64 transposed direct form II, clears negligible states below 1e−18 and rounds the result to nearest count, ties away from zero.
2. Form (L+R)/2 ± width × (L−R)/200 with a single truncation toward zero. The linked compressor detects the larger absolute channel of the summed stems. Apply its Q20 gain to all stems followed by Q12 trim, truncating after each. Ratio 1 bypasses compression.
3. The shared limiter sees both the stems and their sum. It reserves two counts for rounding. Changing release affects all stems together. Setting the desk ceiling to zero disables protection. Check stem clipping as well as the final peak when cancellation is possible.

A narrow low-frequency boost can outlast the source. At 40 Hz, Q 8 and +12 dB the decay test still saw two counts after one second of silence. The final 1,000 frames of a two-second decay were zero. Reserve tail time where needed. The tests compare steady-state centre gain to the requested dB within 0.05 dB at 40, 2400 and 18000 Hz for both Q and gain extremes.

## Full mix measurements

`meters.master` uses profile `demolab.master.v1`. The summed peak before limiting is `pre_limiter_peak`. The maximum master compressor reduction is `compression_pct`. The count of frames with nonzero limiter reduction includes release. Other measurements use the final stereo PCM even when exporting a solo.

- `headroom` equals 32768 minus the larger absolute sample peak. The UI shows its dB equivalent relative to 32768. Intersample peaks are unmeasured.
- `correlation_milli` approximates 1000 × ΣLR / √(ΣL² ΣR²) without subtracting DC. A silent channel returns null. Mid and side RMS use half the channel sum and difference. Integer RMS values round down.
- `stereo_rms` contains pooled stereo RMS in successive 19,200-frame windows including any short last window. The 400 ms history is unweighted.
- `estimated_loudness_centi_db` is a separate experimental K-weighted programme estimate in hundredths of a decibel. It follows [ITU-R BS.1770-5, Annex 1, tables 1 and 2](https://www.itu.int/rec/R-REC-BS.1770-5-202311-I/en) for 48 kHz stereo. Filter each normalized channel, sum powers in complete 400 ms blocks every 100 ms, exclude blocks at or below −70 and apply a second gate 10 dB below the first surviving mean power in dB. Report −0.691 + 10 log₁₀(mean retained power), or null without an eligible block. No standards certification, true-peak or loudness compliance claim is made.

| Take | Peak | RMS | L/R correlation | Limited frames | K estimate dB | FFmpeg display |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| indoor | 29240 | 3567.3 | — | — | — | −14.9 |
| bypass | 26998 | 3555.7 | .859 | 13986 | −14.93 | −14.9 |
| bell | 26998 | 3894.4 | .860 | 17029 | −13.76 | −13.8 |
| compressed | 26998 | 3417.4 | .843 | 16287 | −15.08 | −15.1 |
| master | 26998 | 4296.6 | .777 | 40071 | −13.14 | −13.1 |
| mono | 26997 | 4134.6 | 1.000 | 31796 | −13.49 | −13.5 |
| wide | 26998 | 4583.7 | .496 | 48213 | −12.64 | −12.6 |
| instant | 26998 | 4377.7 | .785 | 38 | −12.94 | −12.9 |

Indoor retains the original 30,000 ceiling. Other takes use 27,000. Bypass holds the desk at that ceiling. Bell adds +3 dB at 2400 Hz, Q 1. Compressed adds 3:1 compression above 10,000 with 4/120 ms attack/release. Master adds 120% width, +2 dB trim and 150 ms limiter release. Mono and wide change only width to 0 and 200%. Instant changes only limiter release to zero. The optional external comparison used FFmpeg 8.0.1 on each mix, for example `ffmpeg -i out/R008/master/mix.wav -af ebur128 -f null -`. These seven comparisons cover one scene and one reference implementation.

Each take spans 273,600 frames (5.7 s) without clipping. At the first radio onset, frame 28,000, indoor steps L/R were 147/295 versus neighbouring maxima 3570/3369 within ±240 frames. Master steps were 352/381 versus 4999/4455. Whole-render [spectral centroids](SPECTRAL.md) were 2190.272 and 2073.402 Hz. First changed frame was 1. These measurements cannot establish masking or audible clicks.

## Cost and listening

Ubuntu 26.04.1, AMD Ryzen 9 5950X, Rust 1.90.0 release, Chrome 159.0.8154.107. Eleven sequential JSON Lines render requests per fresh process included pipe transport, rendering, meters and hashing without disk export. Indoor first / warm median / warm maximum took 98.23 / 96.87 / 102.12 ms. Master took 117.02 / 113.43 / 119.22 ms. Other tests ran concurrently. These are offline timings. HTML grew from 2,303,353 to 2,343,060 bytes, WASM from 1,550,911 to 1,577,302 and CLI from 1,617,232 to 1,636,184.

Start with quiet copies and record device, volume and fatigue in `listening.txt`. Compare the radio calls through bypass, bell and compression. Check placement in mono and wide, then listen for pumping with instant and normal release. Physical listening and device qualification remain pending.
