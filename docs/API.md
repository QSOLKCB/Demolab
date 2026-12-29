# Demolab API v1

The CLI, the native Rust library and the browser use one compiler. Input is UTF-8 JSON. There is no HTTP service or background process.

## Protocol

`demolab api` reads one request per line until EOF. Each response is a complete JSON line, flushed immediately. Pass `--out DIRECTORY` on the command line to enable exports. A request cannot choose an arbitrary destination. The job ID becomes a child directory name for renders. Use 1–40 ASCII letters, digits, hyphens or underscores. Give each exported render a fresh ID.

```jsonl
{"id":"discover","op":"describe"}
{"id":"sample","op":"example","preset":"relay"}
{"id":"door","op":"render","recipe":{"format":"demolab.v1","name":"Latch","cues":[{"id":"lock","sound":{"kind":"sfx","patch":"lock","duration_ms":250}}]}}
{"id":"broken","op":"check","recipe":{"format":"demolab.v1","name":"Bad","cues":[]}}
```

| Operation | Inputs in addition to op and optional id | result |
| --- | --- | --- |
| preflight | jsonl | Validate a string of render jobs and return per-line costs and diagnostics |
| batch | jsonl | Compile those jobs and return a report with byte offsets into the SDK audio buffer |
| describe | None | Profile, rate, budget, operations, schema and example request |
| schema | None | Recipe JSON Schema |
| example | preset | Editable recipe for indoor, outdoor, master, chase, patrol, living, orbit, flux, suite, title, stage, boss, dockyard, foundry, steps, engine, rollcall, cries, relay, pursuit, orbital or launch |
| mixer | None | Default desk, bus names, presets, order and units |
| mix | recipe, preset | Normalized recipe with a replacement neutral, indoor, outdoor or master desk |
| meters | recipe | Full mix hash, levels, clip counts and gain reduction without writing WAVs |
| cartridge | None | Bank and log formats, limits, command names and a complete example manifest |
| pack | manifest | Verified asset list, sizes, SHA-256 and lowercase `bank_hex` for a binary DMLB file |
| replay | manifest, log, optional block | Bound log and WAV hashes, counts, frame length and peak. The library and WASM reply also contains WAV bytes |
| conduct | recipe | One sample-timed schedule per conductor cue, including the target frame of every trace input and the winning ticks |
| mappings | None | Spectral mapping names, roles, scale, bounds and FFT size |
| inspect | recipe, optional select, at and workbench | Selected WAV hash and metering, spectrum and any spectral source lineage. No WAV or directory is written |
| curve | recipe, curve, optional cue | Revised spectral recipe with one gesture appended to the checked source history |
| derive | recipe, optional cue | Tracker recipe with a generated `series` pattern and frozen spectral origin |
| undo | recipe, optional cue | Rewind one curve gesture on a spectral cue or one recorded series edit on a derived tracker |
| original | recipe, optional cue | Recover the first mapping of the selected cue as a frozen spectral recipe |
| remap | recipe, optional cue | Recover the frozen mapping used at the tracker handoff |
| cell | recipe, cell | Validated recipe after editing an onset or interpolating a tracker column |
| patches | None | Noise Foundry patches, loop flags, default durations, surfaces, sources and limits |
| variants | recipe, count | Consecutive render requests in `jobs` for one noise cue and 1–32 takes |
| voices | None | Character profiles, accents, deliveries, phone alphabet and segment example |
| freeze | recipe | Recipe with generated voice phones, noise layers, checked spectral notes and conductor decisions materialised for editing |
| check | recipe | Normalized recipe, frames, event count and hashes |
| edit | recipe, changes | Validated recipe with all requested replacements |
| plan | recipe | Timing, identities and the resolved event plan |
| render | recipe, optional select and monitor | WAV hash, frame count, peak, clipping, silence and any export metadata |
| diff | recipe, other, optional select | PCM identity and first differing frame and channel, or nulls if equal |

Responses use `{"api":"demolab.api.v1","id":"sample","ok":true,"result":...}` on success. An error has a stable category, a location and a diagnostic. For the last request above the response is

```json
{"api":"demolab.api.v1","id":"broken","ok":false,"error":{"code":"budget","path":"cues","message":"expected 1–32 cues"}}
```

A malformed or oversized input can lose its ID. Preserve record order as a fallback. The API rejects extra fields. Omitted optional request values and null mean absent. The input budget is 65,536 bytes per request, excluding the line terminator. Even an oversized line produces just one error before the next job.

CLI exit codes are **0** for success, **1** for I/O or a verification mismatch, **2** for an invalid command or input and **3** after a stream with any failed records. A successful diff may report different audio. Inspect `identical_pcm`. Diagnostics are returned on stdout as JSON. The single-command shortcuts, new, cell, freeze, set and schema print their raw documents on success for use in pipes. Help and version are plain text.

## Recipe rules

Use the [machine-readable schema](../recipe.schema.json) for structure and `check` for cross-field constraints. The compiler accepts one to 32 cues. Cue IDs must be unique. An optional explicit frame count sets the full render length and must accommodate the last cue and requested mixer tail. For propagated cues the cue end includes travel and early reflections. Without explicit frames, the latest cue end plus the tail determines the length. Maximum duration is 1,440,000 frames (30 s). The sum of all event lengths, including concurrent notes, cannot exceed 8,640,000 frames.

| Field | Meaning |
| --- | --- |
| format, name | `demolab.v1` and a printable nonblank title of 1–64 characters |
| seed | Global unsigned 32-bit seed, default 0 |
| cues[].at | Absolute start frame, default 0. Frame 0 starts the file |
| cues[].seed | Unsigned 32-bit cue seed. Combined with the global seed rotated left by 13 bits using XOR |
| cues[].gain | Linear percentage 0–100, default 80 |
| cues[].pan | −100 to 100, default centre. Instrument pan offsets are added and clamped |
| mixer | Optional [mixing desk](MIXER.md) with speech, sfx, music, sidechain, room, tail_ms, ceiling and optional master |
| cues[].bus | Optional destination override, one of speech, sfx or music |
| cues[].spatial | Optional starting point, destination, occlusion and [3D propagation](MIXER.md#3d-propagation) |
| cues[].sound | Exactly one conductor, spectral, tracker, noise, voice, speech, sfx or music definition |

Normalized recipes containing a mixer, routing, spatial settings, conductor, spectral, tracker, noise or voice cues must fit within 65,280 bytes.

These bus assignments are defaults. A cue may override its destination.

**Conductor** uses the music bus. Supply `style`, `bpm`, `root`, `bars` and an ordered `trace` of 60 Hz game inputs. Customize `grid`, `fade_rows` and `states` as needed. Optional `living` selects `demolab.conductor.living.v1` and requires integer `hysteresis`, `duck` and `stinger_gain` from 0 to 100. Try `{"op":"example","preset":"living"}`. `describe` exposes defaults under `result.conductor`. The `conduct` operation resolves the timeline without generating PCM. Reports and receipts include `runs` with trace and schedule SHA-256 values. See the [Conductor contract](CONDUCTOR.md) for performance recording, state arbitration and JSON Lines examples.

**Spectral** maps a versioned integer series onto the music bus. Use `mappings` for discovery and `freeze` for a checked note snapshot. `result.lineage` accompanies spectral recipes in check, plan, render, inspect and export receipts. Each track's `spectral` object in the plan carries its source, per-row scale degrees and resolved lane seeds. See the [Spectral Engine contract](SPECTRAL.md).

**Tracker** uses the music bus. Supply `bpm`, `instruments`, `patterns` and `order`. Discover limits and a sample cell via `describe` → `result.tracker`. Use `cell` to address an onset by cue ID, pattern ID, zero-based row and instrument ID. Set `note` to a pitch object, `"off"` or `{"interpolate":"velocity","end_row":12}`. See [pattern automation](TRACKER.md#pattern-automation) for continuous controls and the MIDI option. The [tracker contract](TRACKER.md) covers waveform values, row timing, transitions and plan fields.

**Noise** uses the SFX bus. Use `patches` for discovery, `freeze` to expand layer definitions and `variants` to enumerate render jobs. Nonempty layers override preset expansion. Patch entries flag throttle support with `motor`. The `particles` defaults apply to the matching source. Try `{"op":"example","preset":"dockyard"}` and inspect the [strike plan](DESIGNER.md). See the [Noise Foundry contract](NOISE.md) for types, rates, envelope units and periodic sources. The CLI shortcuts `variants FILE --count N` and `noise PATCH --count N` emit raw JSON Lines jobs, or one render reply per take when passed `--out`.

**Voice** accepts a line, a battle cry or an explicit phone sequence. It shares the speech bus. Use `voices` for discovery, `freeze` for editable phones, and `plan` for resolved frame positions. Nonempty `phones` take priority over `text`. See the [Voice Factory contract](VOICE.md) for presets, ranges, overrides, radio, pitch curves and JSON Lines examples.

**Speech** takes `text`, optional `pitch` (65–260 Hz, default 118) and `speed` (60–180%, default 100). The dictionary handles common callouts. The plan lists phonetic symbols, inferred pitch, pauses and timing. A plosive may have a gap before the event. CLI voice presets radio and industrial select 118 and 83 Hz respectively. Use an explicit pitch to override them.

**SFX** takes `patch` (laser, explosion, pickup, siren, lock, ignition, hit or jump), optional `duration_ms` (20–8000, default 600) and `tone` (50–200%, default 100).

**Music** takes `style` (demoscene, industrial, drift or disco). Options include `bpm` (60–220, default 144), `bars` (1–16, default 4), `root` (MIDI 28–55, default 36) and `parts` (0–15, default 15). Add 1 for bass, 2 for lead, 4 for arp and 8 for drums. Zero gives a silent timeline. Supply `lead` as 16 absolute MIDI pitches (24–96) or null rests, repeated each bar. Omit the whole array for generated notes.

Every bar contains 16 steps. Step k begins at `at + floor(k * 720000 / bpm)`. Every event uses an absolute start frame and a duration in frames. The plan sorts tracks by start frame then ID. Events are ordered within each track. Changing cue order leaves the plan and PCM unchanged. Adding another cue cannot consume the first cue's random stream.

## Bus processing

`render` and `inspect` include `result.meters` on recipes with a mixer or spatial cues. Use `meters` for any recipe. With `mixer.master`, `result.meters.master` describes the whole printed mix even for a stem request. See [master meter units and nulls](MASTERING.md). A mixer adds `mixer_sha256` to reports and receipts. Supplying `"monitor":true` to `render` also returns each bus’s `envelope`, up to 1,024 pairs of signed stereo minima and maxima. Frame *t* goes to bin `floor(t × bins / frames)`. This display option leaves the PCM and receipt unchanged. See [Mixing Desk](MIXER.md) for solo, limiter, EQ and time semantics.

## Inspecting audio

`demolab inspect FILE [--select mix|music|speech|sfx] [--at FRAME]` and `op: "inspect"` measure the rendered audio for any recipe. Omit `at` for the mean power across overlapping windows or supply an absolute frame inside the file. The result adds `spectrum` to the render metadata. `spectrum.power_q20[k]` represents bin *k* at `k × 48000 / 4096` Hz. Peak and centroid frequencies use millihertz. An all-zero spectrum has no peaks and a null centroid. See [measurement details](SPECTRAL.md#spectral-inspection).

### Workbench option

Add `--workbench '{}'` or JSON Lines field `"workbench":{}` to `inspect`. Optional integer fields are `start` (default 0), `end` (exclusive, default render length) and `midi` (24–99, default 69). Supply `at` outside the options object. It must fall inside the nonempty range. Without it, the standard spectrum still covers the render and harmonic analysis uses the range midpoint. Only `inspect` accepts the option. Discover bounds and an example with `describe` and see the [report fields](WORKBENCH.md#report-contract).

```jsonl
{"op":"inspect","select":"sfx","at":2400,"workbench":{"start":1200,"end":3600,"midi":69},"recipe":{"format":"demolab.v1","name":"Probe","cues":[{"id":"hit","sound":{"kind":"sfx","patch":"laser","duration_ms":150,"tone":100}}]}}
```

## Editing a mapped score

Use the [curve and score contract](SPECTRAL.md#edit-a-curve-and-its-notes) for the change object and replay rules. The five source operations return whole recipes. Give `cue` as a top-level ID when several cues qualify. For `cell`, continue to put the ID inside `cell.cue`. Pass the preceding result as the next recipe. The API keeps no session state.

```jsonl
{"op":"curve","cue":"speed","curve":{"points":[{"row":1,"value":9}]},"recipe":{"format":"demolab.v1","name":"Lap","cues":[{"id":"speed","sound":{"kind":"spectral","bpm":140,"root":40,"mapping":"rank","source":{"id":"lap","revision":"a","values":[1,2,3,4]}}}]}}
```

## Editing a recipe

```json
{
  "id":"take_2",
  "op":"edit",
  "recipe":{"format":"demolab.v1","name":"Alert","cues":[{"id":"voice","sound":{"kind":"speech","text":"Warning."}}]},
  "changes":{"/cues/0/sound/pitch":96,"/cues/0/at":1600}
}
```

The compiler applies one to 32 disjoint JSON Pointer replacements to a normalized copy. Pointers reference existing fields, with nine optional destinations that may be set directly even when absent — `/mixer`, `/mixer/master` (requires a desk), `/cues/N/bus`, `/cues/N/spatial`, `/cues/N/spatial/acoustics` (requires a spatial object), `/cues/N/sound/refinery` (requires a [voice](VOICE.md#connected-speech)), `/cues/N/sound/patterns/P/automation` (requires an existing pattern), `/cues/N/sound/instruments/I/oscillator` and `/cues/N/sound/instruments/I/cutoff_hz` (require an existing [tracker instrument](TRACKER.md#instruments)). Clear automation with `[]`. Set any of the other eight to null to restore the default. Use plain keys and numeric array indices. Escapes, overlapping paths, insertion and removal are excluded. Replace the containing sound object or the cues array to introduce an optional field. The result is returned only after validation. The source document stays intact.

## Files and verification

For `render`, select `mix` (default), `speech`, `sfx` or `music`. The CLI writes a fresh directory containing `recipe.json`, `plan.json`, the selected WAV and `receipt.json`. With mix and `--stems` it adds all three bus WAVs, including any silent ones. The parent directory must exist for a single render. Batch mode creates the parent if needed. The receipt is written last. Ignore unfinished directories without a valid receipt. Extra unrelated files are outside verification.

The profile `demolab.pcm.v1` uses 48 kHz interleaved stereo signed 16-bit little-endian PCM, a 44-byte WAV header, explicit integer synthesis, seeded 32-bit generators and saturation. Individual stems are clamped before their sum is clamped to the master. `peak` is the largest absolute sample in the selected WAV. `clipped` counts saturation operations, including those at the constituent buses. An all-zero result is flagged by `silent`.

SHA-256 covers complete WAV bytes, including the header. Recipe and plan hashes cover the exact compact Rust-serialized files in the export directory. Object key order and whitespace in pretty-printed output can differ. For verification use `demolab verify DIRECTORY` or the path to its receipt. The verifier regenerates the expected files and reports the first mismatch, with zero-based frame and channel for PCM. Receipts establish consistency with the saved inputs. They are unsigned.

## Runtime and cartridge operations

R009 adds `unique_clips`, `renders`, `resident_pcm_bytes` and `saved_pcm_bytes` to bank reports and `pcm_source` to each asset. The original `pcm_bytes` still counts all logical entries. Replay adds `max_active` and `replacements`. These fields leave the binary and log formats unchanged. The [device controls](CARTRIDGE.md#queue-a-page-or-request-a-slot) `queue_batch` and `queue_auto` belong to stateful SDK devices. Offline JSON Lines replay consumes the resulting explicit log.

The [cartridge guide](CARTRIDGE.md) defines the [manifest](../bank.schema.json), [recorded log](../events.schema.json), device controls and binary layout. JSON Lines `pack` and `replay` operate on values and never interpret a caller-supplied path. Both ignore the batch export root. The `bank_hex` reply can exceed the input byte limit. Decode it into binary before loading. Use the standalone `pack`, `bank`, `unpack` and `replay` commands for files. CLI `unpack` returns a raw normalized manifest.

## Bounded delivery

```jsonl
{"id":"check-bank","op":"preflight","jsonl":"{\"id\":\"one\",\"op\":\"render\",\"recipe\":{\"format\":\"demolab.v1\",\"name\":\"Tap\",\"cues\":[{\"id\":\"tap\",\"sound\":{\"kind\":\"sfx\",\"patch\":\"hit\"}}]}}"}
```

Use `op: "batch"` for measured output. Both operations return `result.failed` for row errors. A processed document can have `ok: true` and failed rows. The streaming API returns metadata for batch requests even with `--out`. Use `demolab batch FILE --out NEW_DIR` to save all successful WAVs and `demolab verify-batch DIR` to check them. See [the workbench guide](AGENT.md) for SDK examples and limits.

## Embedding

Native callers can use `demolab_core::decode::<Recipe>`, `plan`, `render` and `Audio::wav` or pass request bytes to `demolab_core::handle` for the same JSON contract. The reply owns the JSON value and any WAV bytes. A caller should inspect `ok` before using the audio. For batch output use each successful row’s offset and byte length to extract one WAV. The [C99 header](../sdk/demolab.h) exposes the same protocol through `dml_agent_*` functions.

In JavaScript import `soundEngine` from [web/engine.js](../web/engine.js), pass the WASM bytes once, and call the returned function with an API object. It returns `{json, wav}`. The adapter copies input to `input()`, calls `run(length)` and copies the JSON at `response()` and the WAV at `audio()` before the next call. The ABI uses one synchronous staging area per instance. Do not retain memory views across calls. The studio embeds the module for offline use.

## Arrival frames

`mixer` returns `acoustics` defaults, axis order, propagation speed and the speed limit. For cues using this option, `check`, `plan`, `render`, `meters` and `inspect` include `result.arrivals[]` keyed by cue ID. The same `arrival` object appears on each affected plan track. Track `at` and `frames` still describe emission.

```jsonl
{"op":"plan","id":"pass","recipe":{"name":"Pass","format":"demolab.v1","cues":[{"id":"flyby","spatial":{"x_cm":-300,"z_cm":95,"to":[300,95],"acoustics":{"y_cm":75,"to_y_cm":25,"end_occlusion":50,"reflections":35}},"sound":{"kind":"sfx","patch":"siren","duration_ms":1800}}]}}
```

Absolute `first_frame_lr` and `direct_end_exclusive_lr` bound the direct signal per ear. Fractional arrivals can affect the preceding whole frame through interpolation. `reflection_offsets` are delays relative to the direct signal, zero when disabled. `end_exclusive` includes both taps and excludes the desk tail. These bounds do not predict the first nonzero or audible sample.

## Engine traces

The optional `drive` field on a Noise Foundry engine works with the existing operations. To add it to a steady recipe replace the containing sound object. See [revs.json](../examples/revs.json).

```jsonl
{"id":"motor","op":"render","recipe":{"format":"demolab.v1","name":"Revs","seed":1983,"cues":[{"id":"motor","sound":{"kind":"noise","patch":"engine","drive":{"mode":"continuous","ramp_ms":10,"points":[{"frame":24000,"throttle":100,"load":80}]}}}]}}
```

Use `direct` with zero ramp for the aligned switch reference. Use `continuous` with integer `ramp_ms` 0–100 for phase continuity. Zero makes the rate and level changes immediate. Supply 0–512 points with strictly increasing cue-local stereo frames in [0, duration_ms × 48). Throttle and optional load are integer percentages. Omitted or null load follows the point’s throttle. At frame zero the initial state comes from the engine patch before any point is applied. Each point restarts the ramp from its current value. Keep within the normal JSON budget.

The plan stores the trace on the track. Layer rates and levels describe the starting state, with unscaled parameters in `base`. Freeze expands layers and retains the trace. Omit drive for old readers. A pre-R001 reader will reject this new field.
