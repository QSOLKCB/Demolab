# DML-R002 · The Spatial Engine

For approaching sources, [R003](OSCILLATORS.md#pitch-and-motion) adds a pitch allowance to optional oscillator spectra. The propagation algorithm below stays unchanged.

Baseline `b95ccce2f7d7404eb8faf623c102deb6908decbc` includes the merged R001 controls. This opt-in [Mixing Desk extension](MIXER.md#3d-propagation) uses the existing Rust renderer for native, JSON Lines and WASM output. It adds no runtime dependency, game or laboratory. The three demonstrations retain their original recipes.

## Rebuild the comparisons

```sh
cargo build --release --lib --bin demolab --frozen
cargo test --frozen --test spatial
uv run --no-project python tools/spatial.py out/R002
(cd out/R002 && sha256sum -c SHA256SUMS)
```

Use a fresh destination. In the extracted Linux bundle run the last two commands at its root. [The generator](../tools/spatial.py) also uses the WAV helpers in [revs.py](../tools/revs.py). Keep both scripts. It verifies each renderer export, saves normalized recipes and plans, adds paired mono folds and frozen decision schedules, and writes measurements.json and a separate listening sheet. All 76 file checksums reproduced on a second local run. Derived floating-point diagnostics may differ across hosts. The native/WASM parity check compares complete WAV bytes and JSON responses.

## Signal model

The [propagation module](../src/mixer/propagation.rs) subtracts the per-cue listener position, rotates to one of four headings and interpolates the source in three dimensions between the first and last emission frames. All coordinates are integer centimetres at input. Internal positions and arrival times have 12 fractional bits. Distance uses integer square root. The ears are 10 cm left and right of the listener center.

For emission frame t and ear distance d(t) in cm, arrival is t + d(t) × 48000 / 34300. The renderer interpolates between consecutive arrivals at whole output frames. Approaching sources compress the waveform. Receding sources stretch it. For constant radial velocity v, positive away, the reference frequency is f × 34300 / (34300 + v). Speed is bounded to one quarter of the modeled sound speed to keep arrival order and processing bounded. A 1000 Hz test at approximately ±34.3 m/s and at rest matched the reference within 0.05 Hz using positive zero crossings. A separate sweep checks 1000 paths against floating-point geometry.

The plan reserves each ear’s last fractional sample, both early taps and the existing room tail. At an exact integer delay there is no fractional sample to flush. The 343 cm test verifies this 480-frame boundary including a nonzero cue start. Explicit lengths that would truncate output fail planning. The regular 30-second scene limit still applies.

Center distance sets inverse-radius gain beyond 1 m. Lateral angle reduces the far ear by up to half. Rear direction and linearly varying occlusion drive a bounded one-pole low-pass, with a further 50% gain reduction at full blockage. Each ear keeps its input channel. The damped early return goes to the opposite channel at one quarter of room size and to the same channel at five eighths, scaled by one third and one fifth of the requested reflection amount. The existing bus send, four-delay room, ducking and linked limiter follow. Early reflections can be enabled independently of late reverb.

**Limits.** This is a stereo approximation. Height changes distance and direction, without measured elevation cues. The early taps model room scale without tracing walls. A listener is fixed for the cue. Source stereo width and prior pan can affect apparent position. Linear interpolation can attenuate treble and fast approaches can alias. High-frequency correction belongs in a separate measured DSP study. The opt-in path can change clip length and loop seams. Leave acoustics absent for approved assets.

## Airlock

Start from [Airlock](../examples/airlock.json) in each room. Add only `{"reflections":35}` under the flyby’s spatial acoustics. Negate only the flyby X endpoints for the second take. Hold every other cue fixed. Each mix spans 273600 frames. The first PCM difference from the corresponding legacy take was frame 8001. The new direct arrivals begin at frames 8427 and 8453 and swap on mirroring. These are signal bounds, distinct from the first nonzero sample.

| Room | Approach L / R | Mirrored L / R | Approach mono | Early offsets in frames | Mix peak |
|---|---:|---:|---:|---:|---:|
| Indoor | 2040.6 / 1438.0 | 1438.0 / 2040.6 | 1136.0 | 408, 1020 | 29240 |
| Outdoor | 1833.0 / 1256.4 | 1256.4 / 1833.0 | 935.4 | 912, 2280 | 29322 |

Approach values are SFX stem RMS in PCM counts over frames [8000, 51200). Mono uses (L + R) / 2. The mono WAV truncates toward zero and duplicates the folded sample on both channels. Music and speech stems matched byte for byte across directions within each room. Other effects did not move. No generator take clipped.

## Surface walk

Retain the first four [Surface test](../examples/steps.json) cues at frames 0, 18960, 48000 and 66960. Compare two concrete and two gravel steps at 1 m and 6 m with identical seeds and variations. Both walks occupy 96000 frames including padding. L/R RMS fell from 2645.0 / 2739.4 to 440.5 / 456.3. The events retain emission timing. The farther walk arrives later. The report includes cue IDs, positions, resolved seeds and arrival frames.

## Midnight intercept

Use two bars of [Midnight intercept](../examples/chase.json) and preserve the first Spot request at tick 81 from the [trace](../examples/chase-trace.json). Hold intensity at 49, cross to 50 on tick 96, reverse on 97 and hold. Compare against a control that stays at 49 and a second that stays at 50 after crossing. The frozen schedules have one Spot, with lead targets 0 → 90 → 0. All score inputs use the repository fixture.

| Fade | Fade frames | First difference from hold | First difference from sustained chase |
|---|---:|---:|---:|
| 1 row | 4800 | 76804 | 96003 |
| 4 rows | 19200 | 76804 | 96008 |

The crossing lands on the beat at 76800. The reversal waits 18400 frames for the next beat at 96000. These differences measure changed PCM, not device latency or human reaction.

## Local qualification

Ubuntu 26.04.1, AMD Ryzen 9 5950X, Rust 1.90.0 release, 48 kHz stereo. For each indoor recipe a separate persistent CLI API process received 11 render requests without file export. Elapsed time from writing one request through reading its response includes transport, synthesis, desk, WAV encoding and hashing. First / median of ten subsequent requests were 106.74 / 99.44 ms for legacy and 105.47 / 104.61 ms for propagation. This small sample cannot establish real-time performance. HTML grew from 1968109 to 2028124 bytes, WASM from 1321447 to 1363693 and the Linux CLI from 1425568 to 1455184.

**Owner listening pending.** Begin at reduced volume. Use headphones for direction and the mono files for cancellation. Record the words obscured in each Airlock take. Check material and distance on small speakers. Compare the two score reversals for repeated stingers and perceived delay. No physical listening, speaker calibration or hardware latency qualification was performed.
