# The Spectral Engine

Turn a short sequence of game measurements into a music cue. A `spectral` cue maps each integer to one tracker row. Use the same data with different mappings to hear level, change or rank. The spectrum inspector also works on speech, effects, tracker scores and mixed scenes.

Demolab borrows the idea of independent composition streams, inspectable mappings and source lineage from [SPECTRAL](https://github.com/QSOLKCB/SPECTRAL/tree/e916f25c48faad9700cfcdc0e05dde3e4ee10e52). The integer mappings, fixed-point FFT and instrument bank are original to Demolab. The included [Ion trail series](../examples/orbit.json) is synthetic. The pitches are a creative interpretation of the data.

## Run the comparison

```sh
demolab spectral orbit > level.json
demolab spectral flux > change.json
demolab diff level.json change.json --select music
demolab freeze level.json > level-frozen.json
demolab freeze change.json > change-frozen.json
demolab render level-frozen.json --out level
demolab render change-frozen.json --out change
demolab verify level
demolab verify change
demolab inspect level-frozen.json > level-spectrum.json
demolab inspect change-frozen.json > change-spectrum.json
```

Both take 320,000 stereo frames at 144 BPM and schedule 136 notes. Compare the two `plan.json` files. The same 64 values, lane seeds and gates produce different degrees and pitches. Compare the lineage entries in the receipts. Both have data SHA-256 `d9c6d88a9896ea35bf9543d4acad04d4c81663946e6033f94ca716cf15a286ec`.

| Preset | Mapping | Strongest bin | Whole-render centroid | WAV SHA-256 prefix |
| --- | --- | ---: | ---: | --- |
| `orbit` | linear | 105.469 Hz | 301.569 Hz | `1f96e123aa44` |
| `flux` | delta | 128.906 Hz | 297.891 Hz | `8318143f93ea` |

In the studio, play **Ion trail**, select **Pin A**, then change **Map** to **Delta**. The current take remains editable while **Play A** auditions the original. The green curve shows the original values scaled to their range. Violet bars show mapped degrees. Hover over the plot to see the exact row, value and degree. Click to seek. The four stream strips show note starts, including drum events.

## Supply your own data

```sh
demolab spectral orbit --values '[-7,2,6,6,23,10,3,1]' --source torque --revision run-3 --mapping rank --root 41 --bpm 126 --seed 51 > motor.json
demolab set motor.json /cues/0/sound/streams/drums/density 0 > no-drums.json
demolab inspect no-drums.json --at 12000 > snapshot.json
```

`demolab spectral orbit|flux` prints a recipe or renders immediately with `--out NEW_DIR` and optional `--stems`. Supplying `--values` resets the source ID and revision to `custom` and `1` unless overridden. In the studio use **Edit data** and paste a JSON array or comma-separated integers. Give a revised series a new revision ID. **Apply data** records the preceding source hash as the parent when the source changes.

The [JSON Lines API](API.md) accepts a complete recipe per job. Try these two lines with `demolab api`. Use `demolab api --out bank` with a render job to write audio.

```jsonl
{"id":"maps","op":"mappings"}
{"id":"lap","op":"inspect","select":"music","at":5000,"recipe":{"format":"demolab.v1","name":"Lap speed","seed":51,"cues":[{"id":"speed","sound":{"kind":"spectral","bpm":144,"root":38,"mapping":"linear","source":{"id":"speed","revision":"lap-1","values":[12,18,31,8,2,5,9,15]},"streams":{"lead":{"seed":44,"density":90},"drums":{"density":0}}}}]}}
```

## Mapping contract

`source.id` and `source.revision` each use 1–40 ASCII letters, digits, hyphens or underscores. `source.values` contains 1–64 integers between −1,000,000 and 1,000,000. Optional `source.parent_sha256` contains a declared parent source hash as 64 lowercase hexadecimal digits. Use `bpm` 60–220 and MIDI `root` 36–60. The [tracker clock](TRACKER.md#data-and-timing) has four rows per beat. Row *i* starts at `cue.at + floor(i × 720000 / bpm)`.

For a value *v*, let *R* be maximum minus minimum and *x* be *(v − minimum) / R*. Each map produces a fraction. Multiply by 10 and round half up with integer arithmetic to get a degree from 0 to 10. A constant or single-value series always maps to degree 5.

| Map | Fraction | What to listen for |
| --- | --- | --- |
| `linear` | *x* | Relative level across the full range |
| `quadratic` | *x²* | More separation among the high readings |
| `delta` | *(R + v − previous) / (2R)* | Upward or downward motion around the midpoint. The first difference is zero. |
| `rank` | *(count below + (count tied − 1) / 2) / (length − 1)* | Average zero-based position among sorted values, reducing the influence of extreme values |

Degrees select semitones from `[0,3,5,7,10,12,15,17,19,22,24]`. The lead uses the root plus one octave and the selected interval. Bass uses its pitch class on even rows. Harmony uses two degrees above the selection, capped at degree 10, on beat boundaries. Drums alternate kick and snare with hats between them. Notes stop inside the source duration. The six wavetable instruments share the existing music bus. The streams are composition controls, so `--stems` still exports music, speech and SFX.

### Independent streams

Each of `streams.lead`, `bass`, `harmony` and `drums` accepts a 32-bit unsigned `seed` (default 0) and `density` from 0 to 100 (default 100). At 0 the lane is muted. At 100 every eligible event passes the gate. The master and cue seeds combine as in the [API contract](API.md#recipe-rules).

The lane seed is the first four bytes, read little-endian, of SHA-256 over the compact JSON array `["demolab.spectral.v1",combined_seed,role,lane_seed]`. Each lane draws gate, accent and variation once per source row in that order, even when silent. Noise is keyed by resolved lane seed, instrument ID and row. Mapping and density changes leave the random sequences in place. A global or cue seed change deliberately affects every lane.

### Source lineage and freezing

Each spectral track stores the complete source, mapping settings, resolved seeds and `degrees` in `track.spectral`. A scheduled event's `row` identifies its input sample. Inspect `track.tracker.instruments` for the actual waveform definitions. `check`, `plan`, `render`, `inspect` and export receipts include a compact `lineage` entry per spectral cue.

| SHA-256 field | Input |
| --- | --- |
| `data_sha256` | Compact ordered array of signed integers |
| `source_sha256` | Source object in field order id, revision, values and optional parent_sha256 |
| `mapping_sha256` | Array of profile, source hash, mapping, root, BPM, combined seed, normalized streams and SHA-256 of the embedded instrument bank bytes |
| `notes_sha256` | Ordered list of generated note cells, before cue placement and gain |

Hash inputs use the compiler's compact UTF-8 serialization. Source labels and parent references are supplied by the author. Verification checks reproducibility and integrity against the saved inputs. It cannot authenticate a measurement or prove that a claimed parent exists.

`demolab freeze` and **Save frozen** retain the source and add a `frozen` snapshot containing the mapping hash and resolved notes. The compiler regenerates and checks both fields on every load. A mismatch fails at the cue's `sound.frozen` path. The frozen recipe has a new recipe hash and preserves the event plan and audio. To make a new mapping, edit the original or remove `frozen` first. The studio's mapping, source and lane controls do this for the edited copy. Save a fresh snapshot after changing it. Keep the plan, recipe, WAV and receipt together.

## Spectral inspection

Use **Spectrum** on any scene. **Whole render** measures the currently exported mix or solo bus. For a local measurement choose **At cursor** and click the waveform. **Report JSON** saves the result object. The CLI wraps it in the usual API envelope. The WAV hash covers the complete selected audio in either mode.

- A 4,096-point integer FFT uses a periodic Hann window. Left and right powers are averaged, preserving signals with opposite stereo polarity.
- Whole-render centres start at frame 0, advance by 2,048 frames and end on the first hop boundary at or after the last sample. Samples outside the render are zero. `--at FRAME` centres one window on a valid zero-based frame.
- `power_q20` contains 2,049 bins from DC to 24 kHz. Bin *k* is *k × 11.71875* Hz. Divide each integer by 1,048,576 to obtain mean squared FFT magnitude in PCM counts squared, with the FFT divided by 4,096. There is no one-sided power doubling or window gain correction.
- The inspector reports up to eight strongest local maxima and a power-weighted centroid over all bins. Frequencies use millihertz. Silent spectra have no peaks and a null centroid. Bin centres are discrete measurements. They do not establish an exact musical fundamental.
- The studio uses a logarithmic frequency axis starting at the first non-DC bin. Power is plotted relative to the strongest bin with a −72 dB floor. Hover to read individual bins. Use the JSON report for exact integers including DC.

The analyzer uses the renderer's PCM before playback, resampling or speaker processing. The 30-second duration, active-voice, note and JSON budgets apply to every request.
