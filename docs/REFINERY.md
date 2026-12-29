# DML-R004 · The Voice Refinery

Baseline `d6ff376bec8fe83d5837109b030c288cf76aed5a` includes PR #15. The question was whether a voice could change vowels without closing its throat between them. The [Voice Factory](VOICE.md#connected-speech) now offers a connected renderer per cue. It uses the existing phone inventory, character profiles, event clock and seeded noise. All comparison audio comes from Demolab recipes.

## Reproduce

From a source checkout with dependencies available, build the native renderer and use fresh destinations. The extracted Linux package includes the scripts. Run them from the package root and use `./demolab` for the CLI.

```sh
cargo build --release --bin demolab --lib --frozen
uv run --no-project python tools/voices.py out/R004
(cd out/R004 && sha256sum -c SHA256SUMS)
target/release/demolab voice "Airlock?" --refinery '{"expression":150}' > question.json
target/release/demolab plan question.json
target/release/demolab freeze examples/refinery.json > frozen.json
target/release/demolab diff examples/refinery.json frozen.json
```

The [generator](../tools/voices.py) creates 17 verified renders with normalized recipes, plans, spectra, receipts and WAVs, five pairs of quiet copies, a measurement report and a listening sheet. Keep observations separate from the generated files. The manifest covers 97 files.

## Synthesis

DML-002 restarts its pulse, noise history and radio filter on each phone. Its attack and release reach zero at every junction. Keeping those fades while carrying phase would still interrupt the vowel. The new [phrase renderer](../src/factory/refinery.rs) carries one state per cue. Only phrase edges use the 160-frame attack and 240-frame release. A pause resets the state and contributes zero samples. This preserves stop closures. Each phone still gets a reproducible noise stream from its cue seed and frame offset.

The glottal phase and three formant phases use wrapping unsigned 32-bit turns. Each sample advances by floor(f × 2³² / 48000). A glottal wrap restarts the damped formant pulse. The R003 sine lookup supplies the three components in proportion 3, 2, 1. The droid also mixes a double-rate triangle tied to glottal phase. A steady, dry droid vowel split at 137 ms reproduces the unsplit 300 ms PCM exactly. Breathy phones can differ after a split because their noise stream restarts.

At a connected boundary interpolate the last pitch into the receiving phone’s moving bend. Interpolate formant increments, stress level, aspiration mix and consonant colour with the same weight. For N = min(48 × join_ms, floor(receiving frames / 2)) and u = t / (N − 1), use 3u² − 2u³ in Q15. The first sample takes the previous target and the last takes the current one. N = 0 switches targets immediately. No event moves or overlaps. The transition is causal, so long joins postpone the new target. The radio path subtracts a 300 Hz low-pass estimate, applies two adjustable low-pass stages, saturates with 60000x / (20000 + 3|x|), adds seeded static and blends by radio percentage. These are nominal pole settings. No physical receiver response is implied.

**Pronunciation regression.** In classic automatic speech a stop closure could prevent a final question from reaching its vowel. Try “Airlock?” with the override `airlock=erlok`. The reverse search stops at the inserted pause before k. Connected speech remembers the last vowel through closures, clearing the target at clause punctuation. At 150% expression the pilot's final o ends at 179 Hz (122 + 57). Eighteen additional game words are available in [the compiler](../src/factory.rs). Explicit pronunciations take priority. Freeze materializes the segments and keeps synthesis controls editable.

## Automated measurements

The dry droid probe holds pitch at 137 Hz and plays a, i and U for 137 ms each. The first join is at stereo frame 6576. The columns below show absolute sample steps in PCM16 counts and the maximum other step within ±240 frames. Both channels agree. RMS covers 48 frames on each side, including both channels.

| Mode | Join step | Nearby maximum | Local RMS | Whole peak |
| --- | ---: | ---: | ---: | ---: |
| Classic | 0 | 1758 | 665 | 10337 |
| Connected 0 ms | 515 | 2416 | 3854 | 10209 |
| 1 ms | 515 | 2416 | 3739 | 10209 |
| 5 ms | 515 | 2345 | 3743 | 10209 |
| 10 ms | 515 | 2325 | 3744 | 12828 |
| 16 ms | 515 | 2320 | 3744 | 10559 |
| 20 ms | 515 | 2319 | 3744 | 11516 |
| 50 ms | 515 | 2317 | 3744 | 12487 |

Classic samples at frames 6573–6579 were 55, 25, 0, 0, −18, −12, 9. At 16 ms they were 6968, 6433, 5899, 5384, 4905, 4472, 4092. The connected source avoids the forced dip. The first step is independent of the new rate because the accumulated phase is read before advancement. The second join at frame 13152 had step 81 against 2413 nearby at 16 ms. These steps cannot establish audibility. Peak changes were non-monotonic. The 16 ms starting point is provisional.

| Comparison | First changed frame | Peak before → after | Stereo RMS before → after | Spectral centroid Hz before → after |
| --- | ---: | ---: | ---: | ---: |
| Voice roll call | 1 | 20870 → 20301 | 4317 → 3801 | 964 → 949 |
| Cries | 1 | 23129 → 22237 | 5281 → 5164 | 2363 → 2442 |
| Airlock mix | 28001 | 30262 → 27855 | 4477 → 4387 | 1542 → 1558 |
| Dispatch dry → 75% radio | 1058 | 15501 → 11282 | 3885 → 3870 | 2102 → 952 |

No take clipped. Airlock holds music and effects fixed. Its measurements include the full mix. The [spectrum](SPECTRAL.md) uses overlapping 4096-point periodic Hann windows at 48 kHz with 2048-frame hops, 11.71875 Hz bins and mean stereo power. A centroid change cannot establish intelligibility or locate a particular formant.

## Cost and verification

Ubuntu 26.04.1, Ryzen 9 5950X, Rust 1.90.0 release. Time a normalized JSON Lines render with a monotonic clock from pipe write to response. Each take uses one fresh CLI process and ten warmed repeats. Values include serialization through the pipes, compilation of the plan, synthesis, mixing and hashing. No audio files are written during timing. Other tests ran concurrently.

| Take | First ms | Warm median ms | Warm maximum ms |
| --- | ---: | ---: | ---: |
| Roll call classic | 13.18 | 10.12 | 11.25 |
| Roll call connected | 14.64 | 12.41 | 12.75 |
| Cries classic | 8.69 | 6.41 | 6.56 |
| Cries connected | 11.12 | 8.73 | 10.56 |
| Airlock classic | 60.41 | 55.02 | 58.19 |
| Airlock connected | 59.64 | 57.52 | 60.78 |
| Dispatch | 4.93 | 3.99 | 4.47 |

Standalone HTML grew from 2,116,676 to 2,141,529 bytes, WASM from 1,427,127 to 1,444,262 and Linux CLI from 1,509,576 to 1,527,328. Local checks included 80 Rust tests, 1,000 additional seeded transition replays, 211 native/WASM requests with Bun 1.4.5, HTTP and offline Chrome 159.0.8154.107 controls and exports, and the Relay Run SDK reference.

The [dispatch](../examples/refinery.json) and its frozen version produced 71,424 stereo frames, WAV SHA-256 `e394523711589b0ea0630984e40c72ee98d3d82fa1dd7e1c56a4b92b08a8785d`. A one-asset bank named Radio with asset dispatch reproduced the same WAV with one play at frame zero, unity gain and blocks of 1, 64, 127, 128, 256, 317, 512 and 1024 frames.

## Compatibility and listening

Omitted or null `refinery` retains classic voice rendering and plan shape. DML-001 speech remains separate. Rust callers constructing a Voice literal add `refinery: None`. New settings require an updated compiler. Keep the original recipe for older deployments. The DMLB layout and C99 calls remain unchanged. The renderer prepares assets offline. The timings above cannot predict device deadlines.

Physical listening is pending. Begin quietly with the roll-call pair ending in `-quiet.wav`. Each pair targets 15% of the quieter RMS before rounding. Randomize order and transcribe before reading the script. Compare the dry and radio dispatch, then try the Airlock lines under the score and flyby. Record device, level, missing consonants, phrasing, perceived urgency, fatigue and preference. The phone table remains stylised. Rapid transitions, pulse resets and nonlinear radio processing can introduce spectral artifacts. Hardware playback, listener agreement and broadband alias rejection remain open.
