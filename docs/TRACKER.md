# The Demoscene · Tracker guide

A `tracker` cue owns its instruments, patterns and playback order. Rust expands the order into a timed plan, then renders the notes on the music bus. The offline studio uses that same compiler for edits, previews and WAV downloads.

From [Spectral Workbench](WORKBENCH.md), **Edit harmonics** opens a separate four-row additive instrument at the selected probe pitch. Edit the H1–H8 controls, export the recipe or compare the new render with A.

## Pattern automation

Load [Switchyard](../examples/switchyard.json) or select it from the studio presets. Choose an instrument and control. Click or drag on the graph and release to write a point. To edit precisely, enter a row and value then press **Set point**. The frame display refers to the first pass of the selected order. **Remove point** drops the chosen row. **Clear curve** removes just that control for this instrument in the shared pattern.

Each pattern can include an `automation` array. Use at most one curve per instrument and parameter. The points must have strictly increasing integer rows from zero through the pattern length. The last row boundary is an exclusive endpoint for a ramp. A hold point there affects no sample. Each curve takes 1–65 points, with at most 4096 expanded points per tracker cue including repeats.

| Parameter | Values | Effect |
| --- | --- | --- |
| `gain` | 0–100 | Percentage of note level after velocity. Zero silences the signal while phase advances. |
| `pan` | −100…100 | Replace instrument pan, add cue pan and clamp. Negative favours left. |
| `cutoff_hz` | 20–20000 | Engage both low-pass stages and replace the instrument cutoff. Remove the curve to restore the instrument setting. |

The first and last values extend to the pattern edges. `linear` (default) interpolates in stereo frames. `hold` switches on the exact target frame. Curves restart on each pass. An overlapping pass keeps its own controls. The plan gives absolute `at` values under `tracker.spans[].automation[].points`.

```sh
demolab tracker switchyard > yard.json
demolab cell yard.json east 0 bell interpolate --field velocity --to-row 12 > filled.json
demolab set filled.json /cues/0/sound/patterns/0/automation '[{"instrument":"bell","parameter":"pan","points":[{"row":0,"value":-80},{"row":16,"value":80}]}]' > pan.json
demolab plan pan.json
demolab diff yard.json filled.json
```

The `set` command replaces every curve in that pattern. Use `[]` to clear all of them. For one existing point target its array index. The studio edits one control at a time.

**Fill between** uses the selected note and a later onset in the same column. It interpolates either velocity or MIDI pitch by row distance, rounding ties upward. Both endpoints stay intact. At least one intermediate onset is required. Rests, durations and the other attribute stay intact. The example changes velocities 48, 70, 64, 82, 96 to 48, 60, 68, 84, 96. In JSON Lines use `"cell":{"cue":"score","pattern":"east","row":0,"instrument":"bell","note":{"interpolate":"velocity","end_row":12}}` with the full recipe and `"op":"cell"`. Use `"midi"` for pitch. One fill is one recorded edit in a derived series.

**Earlier** and **Later** swap adjacent pattern references with their repeat and transpose settings. Each transition remains at its order position. Invalid overlaps and pitches reject the change. **Rotate** shifts one table sample with wrap, **Reverse** swaps the sample order and **Invert** negates all 16 values. These operations affect every use of the instrument in table modes. Pin A before editing. See [the measurements](TRACKER-REFINERY.md).

## Audition Night relay

[The score](../examples/suite.json) has six patterns and seven instruments. Each preset keeps every pattern and the full instrument bank. The standalone versions select the relevant order entries and start with a cut.

| CLI preset | At 150 BPM | Frames | Played notes | Use |
| --- | ---: | ---: | ---: | --- |
| `suite` | 17.4 s | 835,200 | 438 | Complete arrangement |
| `title` | 3.2 s | 153,600 | 46 | Title cue |
| `stage` | 6.4 s | 307,200 | 150 | Repeating game loop |
| `boss` | 8 s | 384,000 | 242 | Boss theme |

In the suite, the stage starts at 2.8 seconds, overlapping the last beat of the title. It ends at 9.2 seconds. The boss enters at 9.4 seconds. Use the standalone stage WAV for looping so the title and boss transitions stay out of the loop.

```sh
demolab tracker stage --out loop
demolab verify loop
demolab tracker suite --bpm 150 --seed 1983 > original.json
demolab cell original.json title 0 lead 72 --length 2 --velocity 90 > melody.json
demolab set melody.json /cues/0/sound/instruments/0/wave/7 -100 > tone.json
demolab diff original.json tone.json --select music
demolab plan tone.json > timeline.json
demolab render tone.json --out soundtrack --stems
demolab verify soundtrack
```

`demolab new suite` returns the same recipe as `demolab tracker suite`. The tracker shortcut also accepts `--bpm`, `--seed`, `--out` and `--stems`. A tempo change affects the total duration. The compiler rejects arrangements over 30 seconds. The seed controls percussion and other noise. Pitched notes come from the pattern.

## Studio controls

- Select a numbered order entry. **Plays** sets the repeat count for that entry. **Repeat** adds a linked entry after it. **Clone** inserts a new pattern with the same notes and independent edits. **Remove** deletes the order entry and keeps its pattern available in the menu.
- Select a cell or move with the arrow keys. A dot is empty and a horizontal line is a held note. Selecting a hold takes you to its start. **Set note** writes pitch, length and velocity together. **Clear** or Delete removes the note.
- Drag the wave points, or select **Point** and type an exact **Value**. Instrument edits affect all patterns in this cue, including clones. **Duplicate** copies the instrument into a new, empty column. Use this to layer a chord or design another sound.
- **Play instrument** auditions a four-row note at the chosen pitch. **Play pattern** and **Pattern WAV** use one pass with the entry's transposition and no transition. **Play mix** and **Export WAV** use the whole timeline and respect Solo. **Recipe** lets you save or load the complete score.

## A small score from scratch

Save this as `pulse.json` and run `demolab render pulse.json --out pulse`. The second entry overlaps the end of the second pass by two rows. At 120 BPM this gives 22 rows, 132,000 frames and a duration of 2.75 seconds.

```json
{
  "format": "demolab.v1",
  "name": "Pulse",
  "cues": [{
    "id": "score",
    "sound": {
      "kind": "tracker",
      "bpm": 120,
      "instruments": [
        {"id": "reed", "wave": [0,62,116,127,92,38,19,40,0,-62,-116,-127,-92,-38,-19,-40],
         "attack_ms": 5, "decay_ms": 85, "sustain": 55, "release_ms": 40}
      ],
      "patterns": [
        {"id": "a", "rows": 8, "notes": [
          {"row": 0, "instrument": "reed", "midi": 57, "length": 3},
          {"row": 4, "instrument": "reed", "midi": 64, "length": 4, "velocity": 75}
        ]}
      ],
      "order": [
        {"pattern": "a", "repeat": 2},
        {"pattern": "a", "transpose": 7, "transition": "crossfade", "transition_rows": 2}
      ]
    }
  }]
}
```

## Data and timing

Use integer values. IDs are case-sensitive strings of 1–40 ASCII letters, digits, underscores or hyphens. Instrument IDs must be unique within the bank and pattern IDs within the pattern list.

- **Clock** · `bpm` is 60–220. There are four rows per beat. Absolute row *r* begins at `cue.at + floor(r × 720000 / bpm)` stereo frames. Durations are differences of boundaries. At tempos with fractional frames per row, successive passes can differ by one frame. At the stock 150 BPM each row spans exactly 4,800 frames.
- **Patterns** · Supply 1–32 patterns. Each has an `id`, 1–64 `rows` and a sparse `notes` array. An empty list is a rest. Each onset has a zero-based `row`, an `instrument` ID and a `midi` pitch from 24 to 99. Optional `length` defaults to one row and `velocity` to 100 percent (0–100). Notes stay inside the pattern. Only one note can occupy a given row of a column. Every pattern is validated, including unused ones.
- **Order** · Supply 1–32 entries. Each references a `pattern`. Optional `repeat` is 1–16 total plays, default 1. Optional `transpose` is −24 to +24 semitones, default 0. Resolved notes must still be in MIDI range. The transition happens once on entry, before any repeats.
- **Bounds** · A recipe can expand to at most 2,048 tracker notes across all cues. The [API budgets](API.md) also apply, including 180 seconds of summed event durations and 65,280 bytes for a compact normalized tracker recipe.

| transition | transition_rows | Effect |
| --- | --- | --- |
| `cut` (default) | 0 (default) | Start immediately after the previous pass. Required for the first entry. |
| `gap` | 1–64 | Insert silent rows in this cue. |
| `crossfade` | 1–64 | Overlap the outgoing and incoming passes with linear gain ramps. The overlap must fit both patterns. Incoming and outgoing fades on the same pass cannot overlap. |

### Instruments

Supply 1–12 instruments. Each needs an `id` and a `wave` of exactly 16 signed integers between −127 and 127. The table describes one cycle. A 32-bit phase accumulator advances at the note frequency. By default the renderer interpolates adjacent values, including the wrap from point 15 back to point 0.

| Optional field | Range | Default | Meaning |
| --- | --- | --- | --- |
| `oscillator` | Object or null | null | Linear table when absent. See [mode parameters](OSCILLATORS.md#instrument-controls). |
| `cutoff_hz` | 20–20,000 or null | null | Two low-pass stages per note after noise mixing. Clear to bypass. |
| `level` | 0–100 | 20 | Percent before cue gain and note velocity |
| `pan` | −100…100 | 0 | Offset added to cue pan, clamped to the stereo range |
| `attack_ms`, `decay_ms`, `release_ms` | 0–2,000 each | 3, 0, 24 | Attack to peak, decay to sustain and fade to zero inside the note |
| `sustain` | 0–100 | 100 | Percentage held after decay |
| `noise` | 0–100 | 0 | Percent seeded noise mixed with the waveform |
| `sweep_pct` | 0–400 | 0 | Extra starting frequency in percent, settling over 60 ms. A value of 100 starts an octave high. |
| `fixed_pitch` | Boolean | false | Ignore entry transposition, useful for drums |

Attack and release each use at least one frame so the endpoints are zero. Short notes can enter release before decay finishes. Each noise stream uses the combined seed, instrument ID and local row. A repeat reuses that stream. Renaming an instrument can change its noise.

## JSON Lines and event plans

Send one request per line to `demolab api`. Each job is independent. In a client, pass the recipe returned in `result` into the next request's `recipe` field. This example inserts a note into a silent pattern.

```jsonl
{"id":"get","op":"example","preset":"stage"}
{"id":"put","op":"cell","recipe":{"format":"demolab.v1","name":"Tick","cues":[{"id":"score","sound":{"kind":"tracker","bpm":150,"instruments":[{"id":"tap","wave":[0,32,64,96,127,96,64,32,0,-32,-64,-96,-127,-96,-64,-32]}],"patterns":[{"id":"a","rows":4,"notes":[]}],"order":[{"pattern":"a"}]}}]},"cell":{"cue":"score","pattern":"a","row":0,"instrument":"tap","note":{"midi":72,"length":2,"velocity":80}}}
```

The key is `cue` + `pattern` + `row` + `instrument`. A note object inserts or replaces the entire onset. Omitted length and velocity take their defaults. Use `"note":"off"` to remove an existing onset. Clearing an empty or held cell is an error. The CLI infers the cue when exactly one tracker exists. Otherwise supply `--cue ID`.

For a tracker, `result.plan.tracks[]` carries `tracker.bpm`, `tracker.instruments` and `tracker.spans`. With any new oscillator, `tracker.spectra` lists one entry per instrument in bank order. Linear lanes have null entries. Each span records the pattern, zero-based order and iteration, transposition, first arrangement row, row count, absolute start frame, duration and fade lengths in frames. A `tracker_note` event carries its span index, local row, lane index, instrument ID, resolved MIDI pitch, velocity, noise seed, absolute start and frame count. The studio numbers order buttons from 01. Plan indices and grid rows start at 0.

Use the existing `edit` operation for bulk changes such as replacing `/cues/0/sound/order` in one validated request. Run `check`, inspect `plan`, then `render` and verify the exported receipt. The `music` bus also accepts the original generated score format. Its renderer and reference audio remain unchanged.
