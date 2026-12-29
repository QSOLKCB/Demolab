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

In the studio, play **Ion trail**, select **Pin A**, then change **Map** to **Delta**. The current take remains editable while **Play A** auditions the original. The green curve shows the current values scaled to their range. Violet bars show mapped degrees. Hover over the plot to see the exact row, value and degree. Click to seek. The four stream strips show note starts, including drum events.

## Edit a curve and its notes

Open [Ion trail in the editor](https://qsolkcb.github.io/Demolab/#curve). In **Point** mode, press anywhere in a row and drag vertically. A click without a drag selects the row and seeks the transport. **Draw** paints the rows crossed by one stroke and interpolates skipped rows, including when moving left. Escape or a cancelled pointer discards the preview. The vertical range stays fixed during a gesture. A flat signal starts with 50 units of headroom on either side where the input limits allow.

- Focus the curve and press ← or → to select a row and ↑ or ↓ to nudge it. Shift changes the step to ten. For values outside the visible range, type in **Value** and press Enter. The legal range is −1,000,000 through 1,000,000.
- Rust calculates the violet degrees during the gesture, then regenerates the notes, audio and spectrum on release. A change to one extreme can change degrees across the whole score. When the original and edited sources have equal length, a dashed trace shows the original readings on the current scale.
- **Undo** steps back one gesture, including a whole stroke, a pasted series or a mapping or stream change. **Redo** reapplies it in this session. Ctrl/Cmd+Z and Ctrl/Cmd+Shift+Z work outside text and number fields. **Play original** auditions the first mapping in the current mix. **Pin A** preserves a complete mix for comparison across other changes.
- **Edit notes** opens the selected row on the lead. Clicking a coloured stream event opens its specific row and instrument, including kick, snare or hat. Tab to a stream, use ← or → to step between its notes and press Enter to open one. Set pitch (MIDI 24–99), length in rows and velocity (0–100). Clear a following onset before extending a note into it. A held cell selects the starting row. **Undo note** rewinds the most recent edit to the generated pattern.
- **Save score** preserves the complete recipe. **Source lineage** provides **Save original** and **Save frozen mapping**. **Edit curve** returns to the mapping from which you derived the score. Use **Return to score** immediately to switch back. Save before making a new branch. Redo is local to the current editing session.

![Derived Ion trail tracker with the selected bass note, pitch, length, velocity and instrument.](derived.jpg)

### Replay the handoff

```sh
demolab freeze examples/orbit.json > a.json
demolab curve a.json '{"points":[{"row":0,"value":87},{"row":1,"value":61}]}' > b.json
demolab curve b.json '{"mapping":"delta","bpm":156}' > c.json
demolab derive c.json > generated.json
demolab diff c.json generated.json
demolab cell generated.json series 0 bass 50 --length 2 --velocity 62 > edited.json
demolab undo edited.json > before-note.json
demolab remap edited.json > c-frozen.json
demolab original edited.json > first.json
demolab diff a.json first.json
demolab render edited.json --out score
demolab verify score
```

Both diffs should report `identical_pcm: true`. Compare `score/recipe.json` with the saved recipe as JSON objects. Check the `lineage` entry in `score/receipt.json` against `demolab check edited.json`. One can change history while arriving at identical audio.

| Operation | Effect on the selected cue |
| --- | --- |
| `curve FILE JSON` | Apply one change to a validated spectral cue. Supply distinct zero-based `points` with `row` and `value`, or a replacement `values` array. Optional fields are `id`, `revision`, `mapping`, `root`, `bpm` and `streams`. A supplied streams object replaces all four settings with the usual defaults for omitted lanes. Empty or unchanged edits fail. |
| `cell FILE series ROW INSTRUMENT interpolate --field velocity --to-row END` | Record one [interpolation](TRACKER.md#pattern-automation) edit. Undo restores the previous notes and preserves pattern automation. |
| `derive FILE` | Freeze the current spectral mapping and place its notes in a tracker pattern named `series`. Keep per-lane noise seeds and all cue settings. |
| `cell FILE series ROW INSTRUMENT MIDI\|off` | Write or clear an onset through the [tracker API](TRACKER.md). The ordered edits live in `sound.origin.edits`. |
| `undo FILE` | Pop one curve change, or one series note edit in tracker mode. A saved recipe retains undo history. |
| `remap FILE` | Extract the frozen spectral take at handoff, including the curve history, from a derived tracker. |
| `original FILE` | Rebuild the first mapping as a frozen spectral take, before any logged changes. Keep the current mix, placement and all other cues. |

Use `--cue ID` when several cues qualify. All operations return new recipes. The [JSON Lines API](API.md#editing-a-mapped-score) accepts the same operation names. Pass the change object as `curve` and the recipe as `recipe`.

### What the file preserves

A spectral revision carries `sound.history` with the starting source, settings, mapping SHA-256 and ordered gestures. The compiler checks the starting hash under the current seeds, replays every gesture and requires the resulting source and settings to match. Changes to ID, revision or values put the preceding source hash in `parent_sha256`. A mapping-only edit keeps that link intact. After the first revision use `curve` for further changes to these fields.

A derived tracker stores the revised source in `sound.origin.take`, with its checked `frozen` note snapshot. The compiler replays the note log and checks the stored `series` pattern. Use `cell` to edit that pattern. Other patterns, order changes and instrument designs are normal tracker data and outside the note undo log. The generated lanes retain their independent seeds. New instrument IDs use the tracker's row and instrument seed with a zero base. The master and cue seeds are bound to the source. To change them, begin a fresh mapping from the source inputs.

The plan and receipt add an `edition` object to the spectral lineage. It contains the original mapping hash, both edit counts and `history_sha256` over the compact array of current mapping hash, curve history (or null) and ordered series note edits. `notes_sha256` continues to describe the generated notes. The derived `score_sha256` covers the current tracker BPM, instruments, patterns and order as an array. Each log holds at most 256 changes within the recipe and request byte budgets. Source editing commands and derived cell changes reserve 512 bytes for requests, leaving up to 65,024 bytes for a compact recipe. Keep separate files for different branches.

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

`demolab freeze` and **Save frozen** retain the source and add a `frozen` snapshot containing the mapping hash and resolved notes. The compiler regenerates and checks both fields on every load. A mismatch fails at the cue's `sound.frozen` path. The frozen recipe has a new recipe hash and preserves the event plan and audio. Use `curve` or the studio controls to check the frozen take and start a new revision from it. Save a fresh snapshot after changing it. Keep the plan, recipe, WAV and receipt together.

## Spectral inspection

Choose **Workbench** for the [stereo waveform, spectrogram and harmonic controls](WORKBENCH.md). The RMS handoff creates a separate spectral recipe with 1–64 linear measurements. The Curve Editor can reshape those values and record mapping revisions.

Use **Spectrum** on any scene. **Whole render** measures the currently exported mix or solo bus. For a local measurement choose **At cursor** and click the waveform. **Report JSON** saves the result object. The CLI wraps it in the usual API envelope. The WAV hash covers the complete selected audio in either mode.

- A 4,096-point integer FFT uses a periodic Hann window. Left and right powers are averaged, preserving signals with opposite stereo polarity.
- Whole-render centres start at frame 0, advance by 2,048 frames and end on the first hop boundary at or after the last sample. Samples outside the render are zero. `--at FRAME` centres one window on a valid zero-based frame.
- `power_q20` contains 2,049 bins from DC to 24 kHz. Bin *k* is *k × 11.71875* Hz. Divide each integer by 1,048,576 to obtain mean squared FFT magnitude in PCM counts squared, with the FFT divided by 4,096. There is no one-sided power doubling or window gain correction.
- The inspector reports up to eight strongest local maxima and a power-weighted centroid over all bins. Frequencies use millihertz. Silent spectra have no peaks and a null centroid. Bin centres are discrete measurements. They do not establish an exact musical fundamental.
- The studio uses a logarithmic frequency axis starting at the first non-DC bin. Power is plotted relative to the strongest bin with a −72 dB floor. Hover to read individual bins. Use the JSON report for exact integers including DC.

The analyzer uses the renderer's PCM before playback, resampling or speaker processing. The 30-second duration, active-voice, note and JSON budgets apply to every request.
