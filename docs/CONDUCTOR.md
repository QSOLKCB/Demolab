# The Conductor

Turn a gameplay trace into a soundtrack that can be replayed from the same inputs. One `conductor` cue runs four phase-aligned layers. Changes in intensity select a state with four gain targets. Stingers are short musical phrases scheduled above those layers. The Rust scheduler drives the CLI, JSON Lines API and WASM studio.

## Perform Signal crossing

Use `demolab conductor living` or choose **Signal crossing** in the development studio. Pin a take before switching modes. **Classic** removes the optional settings. Switching back to **Living** installs the preset values. Undo restores previous edits. The trace editor, live pads and frozen export work in either mode.

```json
{"living":{"hysteresis":5,"duck":45,"stinger_gain":85}}
```

Add this field to a conductor sound to select cubic fades. All three integers are required and range from 0 to 100.

- **Hysteresis** counts intensity points. Rising inputs enter at the existing minimum. Falling from Chase with minimum 50 and margin 5 holds through 45 and drops at 44. Each lower threshold is checked in turn. The band stops above the next lower state's minimum so its live pad always works.
- **Duck** is the maximum percentage reduction of the four backing layers when a stinger wins. The reduction builds over 5 ms and releases by one beat or the next grid line, whichever comes first. This follows the event even at zero stinger gain.
- **Stinger** sets the phrase level as a percentage. It leaves arbitration unchanged. A phrase may outlast its dip. The graph shows approximate backing levels and marks each winning event.

[Engineering report and replay checks](LIVING-SCORE.md). Omit `living` to keep the original linear fades, immediate state selection and schedule hash. A zero row fade still cuts in either mode.

## Hear Midnight intercept

```sh
demolab conductor chase > chase.json
demolab conductor patrol > patrol.json
demolab conduct chase.json > schedule.json
demolab diff patrol.json chase.json --select music
demolab freeze chase.json > chase-frozen.json
demolab render chase-frozen.json --out intercept --stems
demolab verify intercept
```

[Midnight intercept](../examples/chase.json) uses a synthetic 60 Hz pursuit trace. The two presets share the same 150 BPM industrial score, root, seed and eight bars. Patrol starts with an empty trace. Chase adds 12 inputs, producing 11 decisions and six stingers over 614,400 frames (12.8 seconds).

| Game tick | Scheduled time | What happens |
| ---: | ---: | --- |
| 0 | 0.0 s | Cruise opens with bass and arpeggio. |
| 81 | 1.6 s | Alert brings in drums and the Spot signal. |
| 149 and 164 | 2.8 s | The later intensity wins and Chase introduces the lead. |
| 238 | 4.0 s | Redline reaches full strength over two rows. Boost plays on the boundary. |
| 311 | 5.2 s | Hit sounds without changing intensity. |
| 350 and 407 | 6.0 and 6.8 s | The mix drops back through Chase to Alert. |
| 461 and 545 | 8.0 and 9.2 s | A second sighting and boost build back to Redline. |
| 642 and 704 | 10.8 and 12.0 s | Chase falls to Cruise with the Clear phrase. |

The stock Chase WAV has SHA-256 `54531467b94b1355af55ea46583b71d025639ee093d714ef27f6d8bfcd56b27f`. The layer renderer keeps the music clock running even while a part is silent. Bringing the lead back in at bar six plays the notes that belong at bar six.

## Use the studio

- Click the layer chart to seek. The four lines show target levels and ramps. Diamonds show stinger starts. Choose a trace entry to see its requested tick, actual frame and whether it won.
- **Apply** edits the selected entry. **Insert** adds the entered tick in chronological order. **Remove** deletes the selection. Blank intensity holds the current state. A zero explicitly requests the first state.
- **State thresholds & layer levels** edits the minimum intensity for each state and its four gains. The first threshold stays at zero. Use the recipe editor to add, rename or remove states.
- **Load trace** imports a local array. **Save trace** exports the current cue's inputs. **Decisions JSON** saves its schedule. **Save frozen** captures the entire recipe with checked decisions. The mix and Solo WAV controls use the current recipe.
- Select **Pin A** before starting **Perform live** if you want to compare takes. A live take starts with an empty trace and auditions the selected cue in isolation. State pads submit the state's minimum intensity. Stinger pads submit a one-shot request. **Keep take** replaces the trace and returns to the full scene. **Discard** or Escape keeps the previous take.

Live input uses the audio context clock. A press is assigned to the next 60 Hz tick plus six ticks (100 ms) of scheduling lead. The engine renders the new take locally and switches buffers at the Rust deadline, at the corresponding playback offset. Inputs in the same capture tick share a record. The last pad of each kind sets its field. If the next boundary is outside the cue or less than 12 ms away after rendering, the studio reports the missed change and retains the previous trace. Hiding the page stops the audition and leaves the choice to keep or discard it.

The exported trace is the replay input. Device latency, browser scheduling, resampling and physical button timing can vary. This is a bounded preview and asset compiler. Use [The Cartridge](CARTRIDGE.md) to preload the rendered score as a game asset. The runtime plays the prepared arrangement. Changing its gameplay trace requires a fresh render.

## Capture a trace from a game

Use a JSON array of input records in the format of [chase-trace.json](../examples/chase-trace.json). The following commands submit the same gameplay to two grids.

```sh
demolab conductor patrol --trace examples/chase-trace.json --grid beat > beat.json
demolab conductor patrol --trace examples/chase-trace.json --grid bar --fade-rows 4 > bar.json
demolab conduct bar.json > bar-schedule.json
demolab diff beat.json bar.json --select music
printf '%s\n' '[{"tick":30,"intensity":60},{"tick":51,"stinger":"boost"}]' | demolab conductor patrol --trace - --out quick
```

At 60 Hz, each tick represents exactly 800 stereo frames. Record changes only or supply one reading per tick. A stinger is an edge event. Submit it once when it happens. To match the example from a dense stream, carry forward the last intensity and preserve each stinger only on its original tick.

| Field | Contract |
| --- | --- |
| `style` | `industrial`, `demoscene`, `drift` or `disco` |
| `bpm`, `bars`, `root` | 60–220 BPM, 1–16 bars in 4/4 and MIDI 28–55. The full cue must end within 30 seconds. |
| `grid` | `half_beat` (2 rows), `beat` (4, default) or `bar` (16) |
| `fade_rows` | 0 for an immediate change, otherwise 1 through the grid width. Default 2. |
| `states` | 1–8 entries with unique IDs and strictly increasing integer `min` thresholds from 0 to 100. Each `layers` object supplies integer percentages for `bass`, `lead`, `arp` and `drums`. |
| `trace` | Required. Use an empty array for a steady opening state. Up to 1,800 records in strictly increasing tick order. The normal recipe size budget still applies. |
| `trace[].tick` | Zero-based game tick relative to this cue. The input frame must lie inside the cue. |
| `trace[].intensity` | Optional integer 0–100. The state with the highest eligible threshold wins. |
| `trace[].stinger` | Optional `spot`, `boost`, `hit` or `clear`. Each record must include intensity, a stinger or both. |

Omit `states` for the stock mix. Layer levels are percentages of each instrument's existing audio level.

| State | Minimum | Bass | Lead | Arp | Drums |
| --- | ---: | ---: | ---: | ---: | ---: |
| cruise | 0 | 80 | 0 | 42 | 0 |
| alert | 25 | 90 | 0 | 75 | 64 |
| chase | 50 | 98 | 90 | 45 | 88 |
| redline | 75 | 100 | 100 | 100 | 100 |

## Timing and arbitration

Row *r* starts at `cue.at + floor(r × 720000 / bpm)`. The scheduler chooses the first grid boundary at or after the input frame. A tick exactly on a boundary is eligible immediately. Absolute integer row timing avoids accumulated rounding error. At 150 BPM a beat lasts 24 game ticks. Tick 81 resolves to tick 96, or frame 76,800.

1. Read all inputs through the boundary. The latest supplied intensity wins. If none arrived, keep the preceding value. The initial value is zero.
2. Select at most one new stinger. Priority from highest to lowest is Clear, Hit, Spot, Boost. The latest request breaks ties. Stinger selection is independent of the intensity winner.
3. Start at the selected level on row zero. Later changes use cubic fades in Living mode. Classic changes ramp linearly from the previous levels over the specified rows. The end frame comes from the same absolute row clock. Stingers bypass these four gains, share cue gain and pan, and end no later than the cue end. A preceding phrase can ring over the following boundary.
4. The last playable grid point is strictly before the cue end. Valid inputs after it have a null target and no effect. They never wrap or trigger early. With the stock trace on a bar grid, tick 704 misses the last boundary at tick 672.

## JSON Lines and replay

Send a request per line to `demolab api`. The first example resolves a schedule without rendering PCM. The second uses the same trace to produce a mix. Supply `demolab api --out bank` to write it to disk.

```jsonl
{"id":"timing","op":"conduct","recipe":{"format":"demolab.v1","name":"Alarm","cues":[{"id":"score","sound":{"kind":"conductor","style":"industrial","bpm":150,"bars":2,"root":38,"trace":[{"tick":81,"intensity":80,"stinger":"spot"}]}}]}}
{"id":"alarm","op":"render","recipe":{"format":"demolab.v1","name":"Alarm","cues":[{"id":"score","sound":{"kind":"conductor","style":"industrial","bpm":150,"bars":2,"root":38,"trace":[{"tick":81,"intensity":80,"stinger":"spot"}]}}]}}
```

- `describe` exposes defaults and limits under `result.conductor`. The CLI accepts `--style`, `--bpm`, `--bars`, `--root`, `--grid`, `--fade-rows`, `--trace`, `--seed`, `--out` and `--stems`. For an existing recipe use `edit` to replace `/cues/0/sound/trace` or change state levels by array index.
- `conduct` returns `result.schedules[]` keyed by cue ID. Each `schedule.targets[i]` gives the absolute target frame for input *i*. Check `intensity_tick` and `stinger_tick` in the corresponding decision to identify each winner. The initial decision is always present. The `plan` operation places the schedule in `track.conductor` alongside the continuous notes and separate `stinger` events.
- Rust callers can use `Conductor::schedule(at, seed)` with the absolute cue start and combined cue seed. Use `plan` for full recipe checks. All layers and stingers share the music bus. The normal three output stems remain aligned.
- `runs` in the report and receipt records the trace and schedule SHA-256 values, decision and stinger counts and number of late inputs. Trace hashes cover normalized inputs. The schedule hash binds the profile, placement, combined seed, musical settings, state definitions, trace hash and decisions. A dense and sparse trace can have different hashes and still produce identical PCM.
- `freeze` saves the schedule hash and decisions. A stale snapshot fails validation. For deliberate edits, remove `sound.frozen` or start from the unfrozen recipe. The studio's conductor controls do this for the edited take. Verify each export against the saved recipe, plan, WAV and receipt as described in the [API guide](API.md).
