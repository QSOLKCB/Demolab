# DML-R005 · The Tracker Refinery

The baseline is `9823acac970face3a84bfd6329ccfc07c97c9322`, the merge of PR #16. This pass addresses a distinction in the existing Demoscene tracker. Editing a velocity changes one attack. Moving a held sound across the stereo field or opening its filter requires a control that advances between attacks.

[Switchyard](../examples/switchyard.json) is an original 137 BPM score written for this experiment. It uses an FM bell, a filtered 16-sample rail wave and a fixed-pitch noise tick. Two passes of east lead into west with a two-row crossfade. One silent row separates west from a transposed reprise. The arrangement has 42 onsets, 63 rows and 331,094 stereo frames. All audio comes from the local Rust renderer.

## Reproduce

Open the standalone studio and follow [pattern automation](TRACKER.md#pattern-automation). For the complete fixture set use a fresh directory. From the extracted Linux package skip the build and replace the binary path with `./demolab`.

```sh
cargo build --release --bin demolab --lib --frozen
uv run --no-project python tools/tracker.py out/R005
(cd out/R005 && sha256sum -c SHA256SUMS)
target/release/demolab diff out/R005/static/recipe.json examples/switchyard.json
target/release/demolab replay out/R005/score.dmlb out/R005/events.json --block 317
```

The [generator](../tools/tracker.py) writes eight verified render directories with normalized recipes, plans, WAVs, receipts and spectra, eight quieter WAVs, a listening sheet, measurements, a cartridge and an event log. The manifest covers 52 files. The forward reference duplicates the automated score so each pair can use its own matching gain.

## Timing and arithmetic

[The compiler](../src/tracker/automation.rs) resolves a point at local row r on a pass starting at arrangement row s to frame

```text
cue.at + floor((s + r) × 720000 / bpm)
```

Adding rounded pattern durations would accumulate error. At 137 BPM the first two 16-row passes start at 0 and 84087. Two separately rounded 16-row lengths sum to 168174 while the absolute row 32 falls at 168175. The overlapping pass starts at 157664 and the last pass at 247007.

Each span carries independent absolute targets. A cursor per active parameter advances monotonically through the points, including when a note starts in the middle of a ramp. An incoming hold takes effect on its target frame. For a linear segment between frames a and b with values A and B, the signed Q16 control at frame t is

```text
A × 65536 + trunc((B − A) × 65536 × (t − a) / (b − a))
```

The nearest outside value extends to each edge. Explicit end points on the exclusive boundary let a linear ramp span a whole pattern. A final hold there never plays. Gain multiplies the level before the envelope and arrangement fade. Pan replaces the instrument offset before cue pan and clamping. Filter targets truncate to whole Hz and feed the two existing one-pole stages with per-note state. All three use 64-bit intermediates. Curves require increasing unique rows, one per parameter and instrument, with at most 4096 points after order expansion per tracker. The render loop allocates no curve buffers.

The separate [cell edit](../src/tracker.rs) interpolates pitch or velocity only at existing intermediate onsets. It rounds a positive weighted mean by adding half the row distance before integer division. Holding a note creates no new onset. A derived series records a single interpolation command. Previous undo code replaced the entire generated pattern. It now restores just its notes so automation survives undo. The [regression](../tests/edition.rs) verifies the complete recipe round trip.

## Scene offset regression

With Switchyard at frame 48000, the first implementation displayed frame zero for the opening pan point. The isolated planning copy reset the cue offset and only restored it on the span. The studio now reads absolute Rust plan targets and resets the offset solely for isolated auditions and pattern exports. The [browser regression](../tests/browser.py) checks rows 0 and 9 at frames 48000 and 95299, verifies the isolated pattern stays byte-identical and compares the shifted full WAV with the CLI.

## Automated observations

Measurements use signed 16-bit stereo PCM. The [FFT inspector](SPECTRAL.md) averages stereo power over overlapping 4096-point periodic Hann windows with 2048-frame hops and 11.71875 Hz bin spacing. Whole-file centroid cannot identify the instantaneous filter setting.

| Pair | First differing frame | Peak before → after | RMS before → after | Centroid Hz before → after |
| --- | ---: | ---: | ---: | ---: |
| Static → Switchyard | 1 | 12785 → 12348 | 4935.57 → 4735.59 | 186.57 → 155.35 |
| Hold → velocity fill | 15768 | 12785 → 12785 | 4345.59 → 4347.74 | 156.63 → 156.88 |
| Rail only → cutoff sweep | 2 | 6675 → 6728 | 4435.84 → 4427.26 | 85.51 → 85.70 |
| Forward → reversed instrument table | 16 | 12348 → 12557 | 4735.59 → 4732.12 | 155.35 → 155.41 |

No take clipped. At the start of the crossfade, left samples from frames 157661–157667 were −15, 249, 465, 639, 775, 883, 969 for the static mix and −187, 77, 295, 468, 605, 714, 799 for Switchyard. In the automated mix the absolute step was 173 left and 122 right. The largest other steps within ±240 frames were 593 and 430 respectively. This comparison cannot establish whether a click is audible.

[Tracker tests](../tests/tracker.rs) compare the pan of a constant held signal and a linear gain ramp against independent floating-point calculations with a 1.01-count tolerance. They also exercise exact hold boundaries, invalid points and expansion limits, neutral controls, 1,000 seeded serialization replays and the approved Night relay renders. The local suite included 86 Rust tests and 219 native/WASM queries. The existing browser suite exercises offline editing, phone-sized layout, WAV parity and project-relative HTTP paths.

The 3376-byte [cartridge](CARTRIDGE.md) contains the score recipe. One play at frame zero reproduces the full 1,324,420-byte WAV at blocks of 1, 64, 127, 128, 256, 317, 512 and 1024 frames. SHA-256 is `a79d3722c46308d29110d0b6bef8fc4244a40f8ff74f346345ff58d57068d6cb`. Automation is rendered at asset preparation. No extra device commands are needed.

## Cost and limitations

Ubuntu 26.04.1, Ryzen 9 5950X, Rust 1.90.0 release, Bun 1.4.5 and Chrome 159.0.8154.107. Timings use one CLI process per take and 11 identical JSON Lines render requests. The monotonic interval includes pipe transfer, planning, rendering and hashing without audio file I/O. The first request can include startup. Warm observations use the next ten requests.

| Take | First ms | Warm median ms | Warm maximum ms |
| --- | ---: | ---: | ---: |
| Static | 40.23 | 39.41 | 41.42 |
| Automated | 43.52 | 39.83 | 43.50 |
| Hold | 40.86 | 37.46 | 41.50 |
| Rail | 29.62 | 27.61 | 28.62 |
| Sweep | 31.08 | 27.95 | 30.42 |

Standalone HTML grew from 2,141,529 to 2,215,214 bytes, WASM from 1,444,262 to 1,493,667 and CLI from 1,527,328 to 1,573,520. These offline timings establish no real-time guarantee.

Empty automation is omitted from normalized patterns and plans. Rust callers constructing Pattern literals add `automation: Vec::new()` and exhaustive CellValue matches need the Interpolate arm. New curves and interpolation history require a current compiler. Prior recipe paths, C99 calls and DMLB layout remain unchanged. Table editing covers existing periodic wave samples. Imported recordings, live controller capture and interpolation between arbitrary PCM samples remain outside this pass.

## Listening record

Hardware listening remains open. Start at low volume using the quiet pairs in the listening sheet. Within each pair both files target 15% of the lower RMS before rounding. Compare the stereo movement over both east passes, the step changes in Hold and the attack of the reversed rail wave. Try mono as well. Record device, level, transition clarity, perceived timing, fatigue and preference separately from automated results.
