# DML-R012 · The Final Qualification

**[Demolab v2.0.0 — THE SOUND OF INDEPENDENCE](https://github.com/QSOLKCB/Demolab/releases/tag/v2.0.0)** includes this qualification pass. [CI on the tagged commit](https://github.com/QSOLKCB/Demolab/actions/runs/52473157279) passed. Physical listening and device qualification remain open. R012 corrected browser playback cancellation and added verification tooling. The PCM renderer, recipes, DMLB format, SDK and licences stayed unchanged from R011.

The source reference is merged PR #23 at `8564202555572ff16bac578294c1e42d8f70b753`. The interruption fix is `607d6af`, DSP tests and benchmark are `0acd358`, and the initial evidence generator is `4119065e3ca4b9ca4452671dd4b9a7dab5a9707b`. Fixtures use only the repository’s procedural sounds and original scores.

## Reproduce the evidence

Build with the pinned Rust toolchain and a populated dependency cache. Use a fresh output path. The example below reserves `out/qualification` for this run.

```sh
cargo fmt --all -- --check
cargo test --frozen
cargo build --release --bin demolab --lib --frozen
cargo build --release --example relay_run --frozen
cargo build --release --example cartridge_bench --frozen
cargo build --release --lib --target wasm32-unknown-unknown --frozen
uv run --no-project python tools/build.py
uv run --no-project python tools/qualify.py out/qualification
uv run --no-project python tools/qualify.py --verify out/qualification
uv run --no-project --with playwright==1.55.0 python tests/listening.py out/qualification
```

From the extracted Linux bundle, run the two `tools/qualify.py` commands in the directory containing `demolab`. The [workflow](../.github/workflows/check.yml) also runs the CLI, C99, Bun, studio and variation tests. The generator alone covers the refinement packs. It does not certify every CI job. For an identical Pages bundle, use the same toolchain and cargo path as the Linux runner. Embedded build paths can change the WASM hash.

The [generator](../tools/qualify.py) invokes the existing ten listening generators and checks each file against its generated inventory. It then compiles and verifies the R011 batch and compares the first cue with a separate render. It checks **594 independently pinned files** from the merged baseline, including 246 WAVs, six cartridges, 341 JSON files and one JSON Lines file. The [pinned list](../tools/qualification.sha256) was collected from the prior R011 regression outputs. A freshly generated checksum list alone would accept a consistent renderer regression.

- `automated.json` records baseline matches and the pending hardware checks.
- `observations.json` records the local platform, binary hashes and sizes, offline timing samples summarized by percentile, and generation times for R001–R010. Generation times include file access.
- `SHA256SUMS` covers the complete output tree except itself. Verify before adding files. Save listening notes elsewhere. Timing and build metadata vary by host. The inventory is unsigned. Use a trusted checkout for the baseline and compare release artifacts separately.
- `listening/` is a portable subset. Keep its WAVs beside index.html. The full artifact includes the source recipes, plans and traces for investigating differences.

A mismatch should identify the affected mission and file. Compare the input, resolved plan, WAV length and first differing stereo frame. A deliberate sound change needs a versioned comparison and an explicit path to the older sound. Preserve the reference list during diagnosis.

## What was checked

| Mission | Pinned files | Listening task and engineering evidence |
| --- | ---: | --- |
| [R001](REFINEMENT.md) | 111 | Direct and continuous throttle, sample steps and response |
| [R002](SPATIAL.md) | 72 | Mirrored indoor flyby, fixed dialogue and music |
| [R003](OSCILLATORS.md) | 70 | Triangle and band-limited triangle, high-frequency images |
| [R004](REFINERY.md) | 78 | Classic and connected speech, phone joins |
| [R005](TRACKER-REFINERY.md) | 42 | Static and automated tracker, interpolation |
| [R006](WORKBENCH.md) | 26 | Harmonic edit, FFT and waveform inspection |
| [R007](LIVING-SCORE.md) | 37 | Cut and smooth score changes, recorded trace |
| [R008](MASTERING.md) | 66 | Indoor and mastered mix, levels and masking |
| [R009](CARTRIDGE-REFINERY.md) | 5 | Shared and independent storage, identical audio control |
| [R010](DESIGNER.md) | 82 | Soft and hard roof strikes, unchanged timing |
| [R011](AGENT.md) | 5 | Batch and individual render, identical audio control |

All 23 advertised presets matched [complete WAV hashes](../tests/presets.sha256) across native Rust and two passes of the WASM instance. The original reference contains 7,662,614 stereo frames with zero reported clipped samples. The two WASM passes ended at 344 linear memory pages each. This short check cannot exclude long-session growth. Linux checks also cover native CLI, C99, JSON Lines, Bun and offline Chrome. The macOS and Windows CI jobs cover Rust engine, agent, preset, FFT, scheduling and allocation tests. Consult the specific workflow run for those platforms.

[FFT and event checks](../tests/qualification.rs) use independent arithmetic. With a 4,096-frame periodic Hann window, sum the reported Q20 bin powers divided by 2²⁰, doubling interior bins only. Compare with mean squared windowed PCM for opposite-polarity stereo cosines at bins 0, 1, 19.5, 900, 2047 and 2048. Maximum observed relative energy error was 0.000002655 rounded up, below the 0.0001 bound. This tests energy accounting at 11.71875 Hz spacing. It provides no guarantee of alias rejection or standards-compliant loudness.

A scalar reference reconstructs each slot from its absolute start frame. It applies integer gain and pan per voice, sums in 64 bits and clamps to PCM16. All 1,000 serialized and reloaded logs matched through the last frame. They include 16 simultaneous starts, looping and expiring aliases, replacement, gain changes, cancellation and events adjacent to block and simulation boundaries. The deliberately overloaded fixture produced 328,344 saturated samples. Never audition that stress fixture. The [package tests](../tests/listening.py) change a stereo step and shift a take by one frame independently. Both alterations fail the pinned comparison.

Relay Run retained the 2,008-byte bank, 1,704,768 decoded bytes, 28 events, 768 ticks and 614,400 frames. The [allocation probe](../tests/pull_allocations.rs) observed zero Rust heap allocations or frees on the calling thread during prepared pulls at 1, 64, 127, 128, 256, 317, 512, 1024 and 4096 frames. Setup, control commands, error handling and browser scheduling are outside that measurement.

## Interruption defect

With a pending AudioContext resume, press **Perform live**, hide the page, restore it and then allow resume to resolve. The old Conductor opened a stale performance after cancellation. It checked the current visibility only. A late rejected resume in the studio or cartridge could also stop a newer take. The fix compares the transport generation or active run before acting on completion. The [muted Chrome tests](../tests/browser.py) defer resolution or rejection, simulate visibility changes and verify the modal, transport, recorded log and restart. The Conductor modal opened before the fix and stayed closed after it. Physical tab suspension, driver loss and audible restart quality remain unverified.

## Offline performance

One local run used Ubuntu 26.04.1 x86-64, AMD Ryzen 9 5950X, Rust 1.90.0 release, Python 3.13.14, Chrome 159.0.8154.107 and Bun 1.4.5. The [cartridge benchmark](../examples/cartridge_bench.rs) loaded eight motor aliases in 7.479 ms on first load. Median of ten reloads was 7.6915 ms. Each row summarizes 20,000 pulls after 100 warmups. Units are microseconds for 128 stereo frames at 48 kHz.

| Voices | p50 | p95 | p99 | Maximum | Over 2.667 ms |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 0 | 0.10 | 0.27 | 0.28 | 7.20 | 0 |
| 1 | 0.62 | 0.64 | 0.65 | 31.73 | 0 |
| 4 | 1.94 | 3.03 | 3.27 | 26.71 | 0 |
| 16 | 4.82 | 7.31 | 9.01 | 43.43 | 0 |

Run `cargo run --release --example revs_bench --frozen` for a separate synthesis and encoding breakdown. On this host, warm median rendering took 6.521 ms for two seconds of changing throttle and 51.277 ms for five seconds of Airlock. Median encoding took 0.153 and 0.368 ms respectively. Sixteen continuously controlled motors took 120.77 µs median and 347.041 µs maximum per 128 frames. GNU time reported 10,340 KiB maximum resident memory for that benchmark process. Each EngineVoice occupied 552 bytes. These are offline wall-clock observations under shared load. Keep the earlier R009 6.03 ms outlier in the risk assessment.

The standalone page grew from 2,434,698 to 2,434,861 bytes. Local WASM remained 1,637,122 bytes and the CLI 1,684,952 bytes. The setup lacks `/dev/snd`. No end-to-end latency or device underrun result is available.

## Listening and release checklist

![Offline listening form with pair selector and notes](listening.png)

1. Download the **Demolab-qualification** artifact from the workflow or regenerate it locally. Open `listening/index.html` from disk. Set low device volume before starting. No autoplay. Each pair uses a random presentation order that lasts until reload. A and B restart at zero.
2. Each preview targets 15% of the lower whole-take stereo RMS, reduced further if either peak would exceed 4,096 counts. The tests allow one count of RMS difference after rounding. RMS matching cannot equalize perceived loudness. No standards loudness or true-peak claim is made.
3. Record the output device, volume, environment, browser and observed problems for each pair. Use separate sessions for headphones and small speakers. Export observations before leaving the page. The JSON maps labels to the exact sources and preview hashes. The order is concealed during playback. This is an informal comparison with two identical controls.
4. On real hardware test focus loss, background and resume, rapid restarts, loop boundaries, stale commands and duplicated voices. Record device sample rate, callback size, preparation time, late blocks, latency and measurement method under representative load. Keep subjective reports separate from measurements.
5. Review CI and all open items in the [roadmap](../ROADMAP.md), recheck clean builds and extracted SDK examples, archive trusted hashes and listening evidence, and decide whether remaining limitations are acceptable. The current run neither approves nor publishes a release.
