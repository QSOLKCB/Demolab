# DML-R001 · Between the Revs

## Starting audit

Synced main at `d3b623503b255aef8a95f87e914ae95a2a002936`. Only README and ROADMAP differ from tag v0.9.0 (`eab6966f6b700ee472c9a9c8ec29489d184dd9aa`). No release or profile change.

Before changing Rust, froze [Engine loop](../examples/engine.json) with seed 1983, variation 0, gain 80, 96,000 frames. Only throttle varied.

| % | Absolute peak | WAV SHA-256 |
|---|---:|---|
|0|12610|`9b4ddd1ae109c81759d21cb817637d4579ea7ba9da463146ebbe5a7804718eb8`|
|40|15601|`30a8a9371f39cbbee8ece98236f9bbaab2683c83352488f8358d8f44d7fc6887`|
|100|19136|`6f98242108ee39e4f42a25d44779a8dec87bf0329bceefcde4fa8ad943a250c6`|

**Reproduction and cause.** Repeating 40% gives absolute steps of 189 and 199 against neighbouring maxima of 385 and 400. Replace the suffix at frame 24000 (64 into a 128-frame block) with the same absolute frames of 100%. Instead of continuing from the current phase, the new loop evaluates a different cycle count from frame zero. Steps rise to 4336 and 4003 against 934 and 924. These are PCM observations. No listener verdict.

**Relay Run.** Six assets, 2008 bytes packed, 1704768 bytes decoded. Bank `2f6e985f9c002457a48e35f0de16b888bff2dcc5509fe5726e942c598bdf045b`. The 28 events span a 768-tick capture (614400 frames, 12.8 seconds). WAV `21f3ad034ebf5d075f4291f257d05522e09a6b823e4db67e06cc61e86f0fb9de`, 2457644 bytes, peak 20968, zero clips. Reproduced before editing.

| Mission | Inspection and constraints |
|---|---|
|001|model.rs bounds aggregate voice work. dsp.rs uses integer envelopes, linear pan, stem then master saturation. A stem can clip even when the master cancels. main.rs and wasm.rs dispatch to the same compiler. Copy WASM results before another request.|
|002|factory.rs tracks excitation and formants across segments. Legacy voice.rs remains separate. Phone boundary intelligibility requires listening.|
|003|foundry.rs uses exact whole-loop cycle counts, Q16 phase and seeded interpolated noise. Integer Hz truncation precedes nearest-cycle rounding. Parabolic and triangle harmonics are unbandlimited. Custom motor layers at 16 kHz can fold the second and third harmonics.|
|004|tracker.rs interpolates a 16-point table with 16 fractional bits. Interpolation alone cannot remove above-Nyquist content. Check cuts separately from row fades.|
|005 and 005A|spectral.rs compiles mapped notes, edition.rs preserves edit history. inspect.rs measures stereo power without mono cancellation. Keep source edits separate from engine events.|
|006|conductor.rs keeps notes running behind quantized level changes. Reuse the principle of preserving state, without imposing a row grid on the motor.|
|007|mixer.rs uses bounded integer poles, delayed crossfeed, distance gain, filtered returns and dynamics. Spatial interpolation changes delay. It does not model a complete Doppler path. Monitor mono and DC before proposing filters.|
|008|cartridge.rs verifies recipes and PCM before playback. Play replaces a fixed slot immediately. Set changes gain and pan without restarting. Control parsing and queue preparation can allocate. Successful pulls use prepared storage. game_abi.rs shares the C99 and WASM device. web/cartridge.js schedules about four ticks ahead, cancels on hide. web/desk.js pre-renders buffers. Device resampling and late timers remain outside saved PCM.|

## Related source inspection

Read-only local QSOLKCB checkouts by QSOL-IMC and respective contributors. Apache-2.0 except SPECTRAL (MIT, Trent Slade). No code, patches or recordings copied or modified from these sources.

| Repository and revision | File | Integration observation |
|---|---|---|
|VANILLAJS `ce4dbdf87586abd0bf74005e687de9568bb7d53a`|modules/chip-audio/index.js, api/audio/index.js|CHIP-AUDIO-001 indexes PCM by sample. Soundtrack resync separates device time from ticks.|
|GameTricks `9a8d2742f16c91d1fa16cfec4a841f9ff1184f81`|src/app.js|Frame seek controls. No audio implementation found in tracked source search.|
|2DLab `9a14a1ea246cd2029a80756ff2ab83617852b3a4`|src/app.mjs|Simulation events trigger gesture-enabled sound.|
|3DLab `8a10591297df119e1b2c1824e6af903c1ef55577`|site/src/audio.js|Embeds Demolab and supplies static throttle. Older embedded modules need updating before using traces.|
|RailShooterLab `f3cfdb8e45644ef490a27aa9febc0728641d1df0`|site/src/audio.js|Triggered tones with exponential releases.|
|Outruin3D `45e51d7d9cab14cd90cfb1d0f5726ab7b9a0826e`|src/audio.js|Gear and speed drive rate, gas affects blend, wind and slip have distinct loops. Gain and rate use 55 and 46 ms time constants.|
|PhaseOne `ef4878c1a17a3562379dc45ac30e4d7e9429f608`|src/web/sound.js|Persistent wind with smoothed level.|
|BlackSector `6dc9d1eb3ccb7d05cc3de028a9505c9271a73c27`|src/app.js|Authoritative shot events select weapon tones.|
|Vehicular-Warfare `1c1085ba2edae2e78cb77f67794c1e110da3e08c`|game/vehicle-audio.js|Continuous motor frequency follows speed with a 120 ms time constant.|
|CorpoWars3d `5701949e4ef7047b715db808b777450c3bf49d53`|src/audio.js|Separate music gain and transient envelopes.|
|SPECTRAL `e3d6ae585be96d6f1cd5ca772d66c80f6b1e4843`|APP/js/audio/dsp.js|Strict integer phase steps and PCM conversion separate from float synthesis.|

## Build reproducibility

First local rebuild yielded 1926149 HTML bytes instead of 1926181. Rust embeds dependency paths in WASM, including the Cargo home. With Rust 1.90.0 and the standard crates.io cache, running `RUSTFLAGS="--remap-path-prefix=$HOME/.cargo=/home/runner/.cargo" uv run --no-project python tools/build.py` then `cmp dist/index.html index.html` reproduced the original exactly. Use the same prefix for local Pages builds. CI already builds under /home/runner. Baseline module 1295175 bytes, Linux CLI 1404288 bytes.

## Reproduce the experiment

Build from this branch. Use a fresh output directory.

```sh
cargo build --release --bin demolab --lib --frozen
target/release/demolab check examples/revs.json
target/release/demolab plan examples/revs.json
target/release/demolab inspect examples/revs.json --at 24000
uv run --no-project python tools/revs.py out/R001
(cd out/R001 && sha256sum -c SHA256SUMS)
target/release/demolab diff out/R001/direct/recipe.json out/R001/continuous-10/recipe.json
cargo run --release --frozen --example revs_bench
```

From the extracted Linux bundle use `./demolab` and run the Python command at the bundle root. The native Relay Run example and compiled C99 host produced identical PCM after extraction.

[Generator](../tools/revs.py) outputs 127 checksummed files in this run. Each Rust take has a normalized recipe, plan and verified WAV receipt. The points in the recipe are the trace. The script derives repeat and crossfade WAVs from the three frozen loops at the direct trace times. Those are analytical references. They have no separate synthesis recipe. See measurements.json for both channels, join waveforms, DC, RMS, correlation, peaks, clip counts and fade levels. The cycle fixture starts at idle, rises at 24000 and returns at 48000. Its final 4800 frames match idle exactly. Seam steps 29/27 versus neighbouring maxima 139/153. Other traces may not close.

## State and signal path

The [drive module](../src/foundry/drive.rs) adds an optional stateful path inside Noise Foundry. Untraced recipes still use absolute periodic positions. The direct reference switches among those positions at a common time origin. Continuous mode keeps one phase per layer and a separate pulse phase. This avoids overlapping two pitched beds and preserves the current random interpolation segment. The intake knot sequence wraps at its initial length, even as its traversal speed changes. Each target uses the original integer tuning and level quantisation.

For throttle T and load L, target Hz = min(16000, floor(base Hz × (100 + 4T) / 100)). Gain percent = floor(base level × (70 + floor(30L / 100)) / 100). L defaults to T. Thus a game can keep the firing rate high while easing the load. Exhaust uses weights 5, 3 and 2 for its first three components. Block, intake and whine remain separately editable. The stock exhaust moves from 32 through 83 to 160 Hz. The second component reaches 320 Hz and the triangle component 480 Hz, with additional partials from waveform shape. There is no cylinder, gear, turbo, electric drive or tyre simulation. Vehicle speed need not enter the trace. A game can compute targets from its own gear and acceleration state and use other cues for wind or surfaces.

For n frames and f Hz, the steady target is round(fn/48000) cycles, at least one when active. Phase accumulates Q16 cycles per loop in a u64 numerator. Divide by n before extracting the knot and Q16 fraction. Modulo bounds the accumulator below 576000 × 192000 × 65536, well inside u64. For each remaining ramp frame r, advance each rate and level after sampling by trunc((target − current)/r) in Q16. A 10 ms ramp starts at the old value and reaches target at t + 480. A new point retargets from current state. Repeated commands can extend settling time. Send changes only. With zero ramp, level changes immediately and the new rate advances the next phase. Rust uses integer arithmetic throughout. Signed division truncates toward zero. The wide dry bus feeds existing PCM16 saturation and optional desk processing. No added resampling, nonlinear stage, global DC removal or gain correction. The comparison script alone uses host floating point for diagnostic fades and analysis, rounding ties to even before saturation. Use its local checksums for those derived WAVs.

## Join measurements

All counts below are absolute differences ending at the event, followed by the largest other step ending within ±240 frames on the same channel. Each cell gives left then right. All generator takes had zero clips.

| Change | Direct | Continuous, 0 ms | Continuous, 10 ms |
|---|---|---|---|
|24000 · 40 to 100|4336/934 · 4003/924|301/830 · 475/895|102/541 · 96/588|
|48000 · 100 to 0|2006/966 · 2375/1033|774/808 · 593/812|212/982 · 205/1001|
|72000 · 0 to 40|944/424 · 2020/433|111/305 · 230/295|74/203 · 72/220|

First differing stereo frame between direct and 10 ms is 24000. Left PCM from frame 23997 through 24003 follows.

```text
Direct       -144  -25   84 | 4420 4440 4517 4650
Phase only   -144  -25   84 |  385  513  596  635
10 ms        -144  -25   84 |  186  244  295  336
```

| Duration | Linear RMS | Equal-power RMS | Continuous RMS | Continuous peak over take | Centroid Hz |
|---:|---:|---:|---:|---:|---:|
|1 ms|1746|2457|5393|19252|264.315|
|5 ms|4718|5457|5203|19224|254.383|
|10 ms|5000|5742|7437|19282|241.819|
|20 ms|4390|5340|6869|19214|215.373|
|50 ms|5222|6384|6875|19185|185.877|
|100 ms|5985|7460|6969|18974|176.271|

RMS here spans both channels over the first ramp alone. Different durations cover different fractions of a cycle. Linear uses (1−u, u), equal power uses (cos(πu/2), sin(πu/2)) with u = elapsed frames / ramp frames. Across all three joins, one 1 ms slice of the 50 ms linear fade fell to 4% of the quieter aligned input RMS. A slice of the 100 ms equal-power fade reached 136% of the louder input. Correlated sources can add or cancel. Both methods also sustain two firing rates while overlapping. Short-window ratios depend heavily on phase and do not measure perceived loudness. Continuous synthesis has its own troughs. At 10 ms its whole-take peak increased from 19136 to 19282 and mean L/R changed from 12.43/14.48 to 30.46/35.64. Stereo correlation remained high (0.9973 to 0.9974).

**Spectral check.** Centered on frame 24000, centroid dropped from 264.557 to 241.819 Hz and power above 4 kHz (bins 342 onward divided by all bins) from 0.019854% to 0.002804%. The 4096-point periodic Hann FFT divides amplitudes by 4096, averages channel powers and applies neither window compensation nor one-sided doubling. Resolution 11.71875 Hz. See [FFT conventions](SPECTRAL.md#spectral-inspection). The 85.33 ms window captures different portions of long ramps. This does not isolate aliasing, identify exact fundamentals or establish click audibility. The intermediate 10 ms setting reduces the measured steps while settling within a 60 Hz tick. It remains a listening candidate. A 100 ms ramp occupies six ticks. No general oscillator replacement, oversampling, PolyBLEP, new filters or mastering changes were adopted without separate evidence.

## Airlock

Negate only flyby x endpoints. Over frames [8000,51200), SFX stem RMS L/R changed from 2020/1402 to 1402/2020 indoors and 1853/1255 to 1255/1853 outdoors. Master peaks remained 29240 and 29322 respectively. Speech and music WAVs were byte-identical between directions within each room. Late effects remain fixed. Next test listener orientation, mono fold-down, changing occlusion, Doppler and early reflections separately. Check dialogue masking by ear.

## Performance sample

Ubuntu 26.04.1 x86-64, Ryzen 9 5950X, Rust 1.90.0 release profile, 48 kHz. Wall-clock microseconds for 128 stereo frames, first call then nearest-rank statistics over 2000 warmed calls. Motor rows retarget every block and produce dry frames. DMLB rows mix prepared slots. No file access, device or scheduling in timed pulls.

| Work | First | Median | p95 | p99 | Worst |
|---|---:|---:|---:|---:|---:|
|1 motor|7.29|6.92|7.75|11.24|17.22|
|4 motors|28.04|27.66|40.24|43.64|51.26|
|16 motors|127.03|112.19|132.54|149.34|267.68|
|1 cartridge loop|2.11|1.67|1.81|2.61|8.78|
|16 cartridge loops|8.30|8.21|11.51|14.15|30.68|
|Pickup every 512 frames|2.44|8.76|9.12|12.41|15.37|

First / median of 20 further in-memory renders in ms, excluding planning and encoding, were steady 6.40 / 6.02, changing 5.97 / 5.94 and five-second Airlock 52.51 / 50.99. Changing motor median was 2.97 ms per second of output (0.00297× elapsed/audio). Median WAV encoding was 0.183 ms for the two-second trace. Relay load plus drop 23.28 / 22.77 ms. First call reflects process state, without flushing caches. EngineVoice occupies 552 bytes excluding borrowed plan. Peak RSS for the entire benchmark via `/usr/bin/time -v` was 10112 KiB. These observations cannot establish deadline safety. A separate run reached 324 µs for 16 motors.

## Verification and open listening

Local frozen Rust tests and builds, formatting, CLI, JSON Lines, C99, Bun 1.4.5 (175 native/WASM queries), Playwright 1.55.0 with headless Chrome 159.0.8154.107 and stock sweep passed. Offline file and HTTP project-path checks exercised the embedded module. The regenerated HTML is 1968109 bytes (+41928), WASM 1321447 (+26272), CLI 1425568 (+21280). New comparison tests initially tried exporting into a used directory. The CLI correctly refused it. The test now compares the restored WAV against the original file.

The [regressions](../tests/revs.rs) check 1000 seeded control and serialized replays, fixed-loop wrap, invalid points, gain boundaries, deliberate clipping and a one-frame timing fault. The generator checks an injected full-scale discontinuity, hot correlated overlap and the original hashes. [Edge log](../examples/relay-edges.json) covers simultaneous replacement, stop/reuse, a partial block and final-frame restart. Rust, CLI, C99 and WASM checks include 1, 64, 127, 128, 256, 317, 512 and 1024 frames. The ordinary log also passes JSON Lines and browser replay. Browser tests include attenuated A/B, synthetic visibility cancellation, manual restart, restored settings, downloads and mobile width. No physical device, actual OS interruption, long-session memory trace or browser startup benchmark. No AudioWorklet deployment.

**Listening sheet.** Start quietly with A.wav (direct) and B.wav (10 ms). Both are attenuated to 20% of the lower whole-take RMS. Compare the steady loop, cycle, acceleration, release, rapid and mixed pairs. The pickup begins 240 frames after the first switch. Record device and observations in listening.txt. Judge clicks, pitch doubling, response delay, mechanical character, stereo balance, fatigue, cue recognition and suitability for gameplay. No subjective findings have been entered.
