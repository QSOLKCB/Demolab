# DML-R007 · The Living Score

Baseline `5b7a84a8b33872198d9a685b7e43bd3510cccc4c` (PR #18). Rust implementation `2a0fbdfd5c1558896731d7df8e4b78d39e94a5b8`.

At tick 143 the player crosses into Chase. Two ticks later intensity falls from 51 to 49. Should the lead disappear on the next beat? The [Signal crossing recipe](../examples/living.json) lets you hear the difference using an original six-bar performance of Demolab's procedural demoscene score.

![Signal crossing showing the sustained lead and four stinger dips](living.png)

## Replay the experiment

Build the release CLI from the checkout or enter the extracted Linux package. Use a fresh output directory.

```sh
uv run --no-project python tools/living.py out/R007
(cd out/R007 && sha256sum -c SHA256SUMS)
demolab conductor living --trace out/R007/trace.json > crossing.json
demolab conduct crossing.json > decisions.json
demolab verify out/R007/living
```

Use the built executable path if needed. [The generator](../tools/living.py) saves frozen recipes, plans, receipts, spectra, original WAVs and quieter copies matched to 15% of the lowest whole-take RMS. All share a 60 Hz trace, cue gain 60, seed 7007, root 36 and 150 BPM clock. Each render contains 460,800 stereo frames at 48 kHz. The 1,208-byte bank stores the unfrozen recipe. Its single play command reproduced the frozen WAV hash with blocks of 1, 64, 127, 128, 256, 317, 512 and 1,024 frames.

## What changed

The [scheduler](../src/conductor.rs) still takes the last intensity and highest priority signal independently at each grid point. Tick 275 contributes intensity 80 and tick 286 wins with Hit at frame 230,400. Losing Boost creates no second dip. No future input can revise an earlier beat. The notes and seeded noise continue while muted.

In the optional `living` mode a state with threshold T and predecessor P releases below max(T − hysteresis, P + 1). Test each crossed edge on a large drop. The level can fall to 45 and keep Chase. At 44 the lead fades away. This reduces reversals but can hold a higher state indefinitely if intensity stays in the band. Lower the margin to zero for exact threshold following.

Each ramp blends old and new layer percentages by 3x² − 2x³, where x is elapsed frames divided by the absolute row-derived duration. Rust floors x to Q16 and rounds the polynomial to nearest with 64-bit intermediates. Zero rows switch immediately. At a winning stinger the same curve takes the backing attenuation from zero to the requested depth in 240 frames. The reverse curve returns it to zero by the earlier of one beat and the next grid point. The two gains multiply before sample truncation toward zero. Stinger samples have their own percentage before pan. The chart approximates these curves in floating point.

The new schedule hashes the compact JSON tuple of profile, living settings and the original hash calculation over the resolved decisions and inputs. Editing even just duck depth invalidates a frozen run. Without the field the existing hash format and linear PCM path remain intact. Rust struct literals for Conductor and Run need a new `living: None` field for classic mode. The [API](API.md), [live capture](CONDUCTOR.md) and DMLB playback keep their existing timing models.

## Automated measurements

| Take | State changes | Stingers | Peak | Stereo RMS | Centroid Hz | First frame differing from classic |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| classic · linear | 8 | 4 | 15505 | 2125.60 | 731.490 | — |
| smooth · cubic only | 8 | 4 | 15731 | 2129.33 | 733.293 | 76808 |
| held · add 5 points | 6 | 4 | 15731 | 2193.70 | 738.197 | 76808 |
| living · add 45% duck and 85% stingers | 6 | 4 | 11531 | 2080.16 | 739.451 | 76801 |
| short · one row | 6 | 4 | 11531 | 2095.87 | 743.587 | 76801 |
| cut · zero rows | 6 | 4 | 11572 | 2102.18 | 741.991 | 76801 |
| bar · four rows on a bar grid | 4 | 3 | 12530 | 2090.81 | 767.220 | 76801 |

The default comparison uses four rows on a beat grid. Bar quantisation loses a signal to arbitration and raises the longest wait to a target from 18,400 to 63,200 frames. These include superseded requests. The preset retains the beat grid. Cubic interpolation alone slightly increased the observed peak. No take clipped. The living comparison combines two stinger controls so the peak reduction cannot be attributed to ducking alone.

Peak and RMS use PCM counts. [Stereo FFT](SPECTRAL.md) centroids use whole-render power with a periodic Hann and 11.71875 Hz bins. At frame 76,800 the step was zero on both channels for classic and living. Largest other steps within ±240 frames were 3217/4240 and 2730/3597 respectively. See `measurements.json` for 25-frame waveforms and neighbouring steps at every subsequent decision. These values cannot establish audible clicks.

Living WAV SHA-256 `0793e79e42c64f6a6f6c58afe9fa11abfcbc3654b7d031eb6fb66674b1f4c96d`. [Tests](../tests/conductor.rs) include 1,000 seeded traces, an independent floating-point fade and duck reference, unchanged prefix checks and stale freeze rejection.

## Local cost and outstanding listening

Ubuntu 26.04.1, Ryzen 9 5950X, Rust 1.90.0 release, Chrome 159.0.8154.107. For each frozen recipe send 11 sequential render requests to one fresh JSON Lines process without an output directory. Wall times include pipe transport, planning, rendering and hashing. Classic first / warm median / warm maximum were 61.50 / 62.56 / 68.73 ms. Living took 69.27 / 67.97 / 74.42 ms. Concurrent regression work may affect these timings. Live replacement still renders the complete preview and can miss its deadline. Device callback performance remains unmeasured.

Standalone HTML grew from 2,285,758 to 2,303,353 bytes, WASM from 1,539,222 to 1,550,911 and CLI from 1,606,736 to 1,617,232.

Start quietly with the matched copies. Compare lead stability from 2.4 to 4 seconds, Hit clarity at 4.8 seconds, and the return to Cruise at 8 seconds. Try cut, short and living for response and pumping. Record device, volume, clicks, stereo balance, fatigue and gameplay preference separately in `listening.txt`. Physical listening and audible onset measurements are pending.
