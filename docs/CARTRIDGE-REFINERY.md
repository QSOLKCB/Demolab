# DML-R009 · The Cartridge Refinery

Baseline `3ba65dda0fbdbf10f55791e008eccb76f516ae52` after PR #20. Rust and SDK implementation `134a1b403b3dd7ca4e66bf4ade2dd736c4887a6d`.

How many copies of the same motor does a game need when 16 vehicles play at once? One prepared stereo buffer suffices. Each slot holds its own playback offset and gain. The [comparison generator](../tools/cartridges.py) uses only the existing [Relay Run motor](../examples/relay-bank.json).

![Offline voice report for the original Relay Run](cartridge-refinery.png)

## Reproduce

Build the release CLI and run from the checkout or extracted Linux package. Choose a fresh destination. No playback starts automatically.

```sh
uv run --no-project python tools/cartridges.py out/R009
(cd out/R009 && sha256sum -c SHA256SUMS)
cmp out/R009/single.wav out/R009/shared.wav
cargo run --release --example cartridge_bench --frozen
```

The last command uses the source tree. In the extracted Linux package use `./cartridge_bench`. Import the generated shared bank and its matching event log in **Cartridge**. Choose **Check voices** to inspect the run without starting an audio context. Start listening quietly with `quiet.wav`. Record device, volume, stereo movement, clicks around the replacement and the stop/restart, and any device dropouts. No physical listening or device timing is claimed.

## Storage and replay

| Fixture | IDs | DMLB bytes | Logical PCM bytes | Stored PCM bytes | Render calls | Peak slots |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Relay Run | 6 | 2008 | 1704768 | 1704768 | 6 | 3 |
| Single motor | 1 | 413 | 384000 | 384000 | 1 | 16 |
| Shared motor | 8 | 2599 | 3072000 | 384000 | 2 | 16 |

The 16 starts have staggered offsets and independent gains and balances. Two slots stop before the first seam. One asset plays once and another recipe has a different name in the shared bank. Frame 96,000 changes gain and pan. Frame 96,001 replaces a playing voice. Frame 128,000 stops everything and immediately reuses slot 0. The final frame is silent. Both 23-command logs produce the same 192,001-frame WAV with peak 3,186, zero clipping and SHA-256 `e546ebc1e2bd81560b197a78eefe1e25f68383f378705c640c6d5e7a9f44b734` at block sizes 1, 64, 127, 128, 256, 317, 512, 1024 and 4096. Their bank hashes differ. Use the correct log for each.

[Relay Run](CARTRIDGE.md#first-run) retains its original bank, WAV and raw PCM hashes. The original 28 events span 614,400 frames. All six assets are unique, so there is no PCM saving for this bank. The shared motor fixture saves 2,688,000 bytes (87.5%) of retained samples. The single-ID version also saves 2,186 file bytes versus the shared bank when the game can use one loop policy.

## Implementation

- The [compiler](../src/cartridge.rs) validates every entry and applies the 60-second total budget before reuse. It compares normalized recipe bytes and selection to skip redundant renders. Other prints share sample storage only after matching both WAV digests and exact PCM. Each entry keeps its own clipping metadata. The first matching ID in canonical order becomes the PCM source. Header plus 4 KiB chunks feed the WAV digest, avoiding a complete extra WAV allocation. The v1 manifest and digest table stay unchanged.
- Payload counts exclude vector capacity, bank metadata, synthesis intermediates, hash buffers, the device queue and allocator overhead. Loading still verifies the entire bank before installation. Rust players can share an immutable prepared bank. Separate WASM instances retain separate memories.
- The [device](CARTRIDGE.md#queue-a-page-or-request-a-slot) accepts bounded pages of absolute commands. Failed submissions truncate only the newly appended tail. The optional allocator projects slot occupancy forward using each remaining sample count and queued commands. It records an ordinary play event, so replay uses no allocation policy. There is no automatic stealing.
- Each pull stops a span at the next event or 128 frames, whichever comes first. A 16-bit mask selects voices. Each voice accumulates contiguous samples up to the seam or span end, wrapping only for loops. Cached integer channel scales preserve per-voice truncation toward zero. Even 16 simultaneous full-scale voices fit in i32. The final clamp happens once. The stack accumulator holds 1,024 bytes. Successful pulls perform no heap allocation, synthesis or file access.
- [Rust regressions](../tests/cartridge.rs) compare 1,000 seeded gain, pan and restart cases to direct scalar arithmetic, check 1,000 block partitions, and feed 3,000 events through the bounded queue with rejection after wrap. The [JS host](../tests/runtime.mjs) streams the original log in 317-frame intervals and compares raw PCM. The [C99 test](../tests/device.c) exercises both new controls under DML_TEST_RELAY.

## Local timing

Ubuntu 26.04.1, Ryzen 9 5950X, Rust 1.90.0, 48 kHz PCM16 stereo. Chrome 159.0.8154.107 for the separate offline UI checks. The [benchmark](../examples/cartridge_bench.rs) was compiled against each release library using rustc with edition 2021, size optimization, LTO, overflow checks and panic abort. Same host, baseline followed by R009. Each workload pulls 100 warm-up blocks then times 20,000 128-frame pulls with Instant. Measurements include timing overhead and OS scheduling. They exclude file access, output encoding and device playback.

| Voices | Baseline median / p95 / p99 / max ns | R009 median / p95 / p99 / max ns |
| ---: | ---: | ---: |
| 0 | 980 / 1650 / 2000 / 12100 | 90 / 90 / 90 / 4620 |
| 1 | 1400 / 1680 / 2030 / 27020 | 510 / 980 / 1090 / 11400 |
| 4 | 3020 / 5350 / 6340 / 26780 | 1150 / 1200 / 1210 / 9240 |
| 16 | 7940 / 10850 / 12470 / 34440 | 3670 / 3880 / 3930 / 22850 |

An initial per-frame active mask still took 8,520 ns median at 16 voices in one trial. Moving the mask walk outside the frame loop reduced repeated lookups. The separate load test uses eight identical looping recipes, unlike the renamed comparison asset. First in-memory load / upper median of ten subsequent loads took 51,919 / 53,594 µs before and 7,090 / 7,010 µs after. Compilation of the source bank and disposal are outside the load timer. A separate extracted-package run during other tests recorded a 609,580 ns maximum at four voices despite a 1,480 ns median. Another run concurrent with browser qualification reached 6,034,062 ns at 16 voices (median 6,370 ns), exceeding the 2.667 ms represented by a 128-frame block. Wall time includes any scheduling stalls. No cause was isolated. These offline observations do not qualify a real-time device.

Standalone HTML grew from 2,343,060 to 2,373,845 bytes, WASM from 1,577,302 to 1,597,960 and the native CLI from 1,636,184 to 1,641,640. Streaming currently covers commands only. Asset data must be prepared before playback. Peak process memory, sustained device load, interruption recovery and streaming from disk remain future investigations.
