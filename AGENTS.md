# Using Demolab from an agent

The shortest route from a brief to a game asset is a recipe, a plan and a checked render. Use the same renderer as the studio. All commands work offline after the build. Replace `demolab` with `./demolab` in the Linux bundle or the path to the built binary.

## First request

- Run `demolab describe` to discover formats, schema, styles, effects and bounds. To save context, keep the schema locally and pass only the relevant branch to the model.
- Use `demolab new pursuit` for a complete scene or a single-cue shortcut such as `demolab sfx laser --seed 7`. With no output directory, both print editable JSON.
- Emit one recipe object without Markdown fences. Include `format`, `name` and `cues`. Express times in stereo frames. Multiply milliseconds by 48 or a 60 Hz tick by 800.
- Choose stable cue IDs. Give variations distinct seeds. Voices using only voiced vowels and tonal effects may ignore noise seeds. Change pitch, tone or rhythm for a deliberate variation.

## Iterate without losing the take

```sh
demolab new relay > take-a.json
demolab set take-a.json /cues/1/sound/pitch 120 > take-b.json
demolab check take-b.json
demolab plan take-b.json
demolab diff take-a.json take-b.json
demolab render take-b.json --out take-b --stems
demolab verify take-b/receipt.json
```

The first change in this experiment occurs at stereo frame 31,220. The requested edit affects only speech. Run the diff again with `--select music` to confirm the score is unchanged.

For a string change, the last argument is JSON. For example, use `demolab set take-b.json /cues/1/sound/text '"Access granted."'`. Use a new destination for shell redirection. Redirecting into the input file truncates it before the program starts.

## Hand audio to a game

Check `resident_pcm_bytes` against `pcm_bytes` and inspect each `pcm_source`. Keep one ID for repeated plays with the same recipe, selection and loop policy where possible. For live allocation, record the explicit event returned by `queue_auto`. Review `max_active` and `replacements` before assigning fixed slots. See [The Cartridge Refinery](docs/CARTRIDGE-REFINERY.md).

1. Run `demolab cartridge` for the limits and an example. Prepare a [manifest](bank.schema.json) with stable asset IDs and one complete recipe per entry. Select a bus explicitly for a printed stem. Use `looped` only after checking the seam.
2. Run `demolab pack examples/relay-bank.json --out demo.dmlb` and `demolab bank demo.dmlb`. Keep the whole-bank SHA-256 with the approved artifact. Inspect the clip counts and peaks before shipping.
3. Address slots 0–15 with absolute stereo frames. A 60 Hz game tick equals 800 frames. Record the commands and the exact bank hash in a [log](events.schema.json). Run `demolab replay demo.dmlb examples/relay-events.json --block 128` for the reference.
4. Use the [SDK guide](docs/CARTRIDGE.md) for device integration. Load before gameplay and pull audio in blocks. Reserve a separate slot for each sound that needs to overlap.

## Mix a scene

For [mastering](docs/MASTERING.md), use `demolab new master` or set `/mixer/master` to `{}` on a recipe with a desk. Compare `meters.master` with bypass on and off at the same ceiling. Check individual stem clipping, correlation and mono. Keep experimental K estimates separate from RMS and listening notes.

1. Run `demolab mixer` for neutral defaults. Use `demolab mix scene.json --preset indoor > hall.json` or attach a sparse `mixer` object. Applying a preset replaces desk settings. Preserve the source recipe.
2. Set `/cues/0/bus` to route a cue or `/cues/0/spatial` to place it in centimetres. Compare `meters`, `inspect` and `diff` for the same bus. The key is post-mute. Check `keyed_frames` before increasing duck depth.
3. Export with `--stems` and verify the directory. Use the same recipe for every stem so the detector and limiter see the same inputs. Leave space for `tail_ms` inside explicit frame counts.

See the [mixing guide](docs/MIXER.md) for units, defaults, room settings and spatial limits.

For spatial comparisons start from `demolab new indoor`. Set `/cues/0/spatial/acoustics` to `{"reflections":35}` and inspect `result.arrivals` before setting an explicit frame count. Mirror only the chosen cue, keep both room profiles and verify stems. Use [the spatial guide](docs/SPATIAL.md) to generate the walk and reversal controls. Leave listening judgments for the owner.

## Score gameplay

For threshold reversals, start with `demolab conductor living`. Compare the same trace with `living.hysteresis` set to zero, then remove the entire `living` object for classic transitions. Keep the frozen recipe alongside the trace. [Rebuild the listening set](docs/LIVING-SCORE.md).

1. Read `result.conductor` from `demolab describe`. Start from `demolab conductor chase` or pipe an ordered array of 60 Hz inputs into `demolab conductor patrol --trace -`. Each tick can set intensity, request a stinger or do both.
2. Use `demolab conduct FILE` before rendering. Match the cue ID in `result.schedules`. Inspect `targets` for null deadlines and compare each decision’s winning ticks with the requested inputs. Use `grid` and `fade_rows` to change timing.
3. Compare like-for-like takes with the same root, style, tempo and seed. Use `freeze` on the chosen run and render into a fresh directory. Verify the result and keep the input trace, decision schedule and receipt together. Strip `sound.frozen` before deliberate schedule edits.

See the [Conductor guide](docs/CONDUCTOR.md) for the collision policy and the [chase trace](examples/chase-trace.json) for an example.

## Map and inspect game data

1. Run `demolab mappings` to discover scales, limits and lanes. Start with `demolab spectral orbit --values '[8,3,5,7,1,0]' --source speed --revision lap-1 > lap.json`. The input must contain 1–64 integers.
2. Keep a common source and seed when comparing mappings. Use `demolab set lap.json /cues/0/sound/mapping '"rank"' > ranked.json`. To vary only the bass, target `/cues/0/sound/streams/bass/seed`.
3. Compare `result.lineage` from `check` and the matching track in `result.plan.tracks` from `plan`. Keep the data and source hashes with your A/B listening notes. Use `demolab inspect lap.json --select music` for the actual stereo power spectrum.
4. Freeze the chosen take before handoff. A frozen score rejects stale source, seed, settings or notes. Remove its `frozen` field before deliberately remapping. Render into a new directory and verify the receipt.

For a recorded revision, use `demolab curve lap.json '{"points":[{"row":1,"value":8}]}' > shaped.json`. Group all rows in one gesture. Use `demolab derive shaped.json > score.json` and check `diff` for identical PCM before changing a note. Target the generated pattern `series` with `cell`. Use `original` to recover the first mapping, `remap` for the tracker handoff or `undo` to step back once. Keep each result in a fresh file. Compare `lineage[].edition.history_sha256` as well as the WAV hash on replay.

To inspect a region use `demolab inspect examples/oscillator.json --at 12000 --workbench '{"midi":93,"start":11760,"end":12241}' > analysis.json`. Keep the complete report with the selected WAV. Extract `result.workbench.patch` or `result.workbench.envelope` as a new recipe and validate it with `check`. Read the [workbench guide](docs/WORKBENCH.md) before interpreting the measurements.

See the [Spectral guide](docs/SPECTRAL.md) for exact units, hash inputs and JSON Lines requests.

## Edit a tracker score

1. Read `result.tracker` from `demolab describe`. Use `demolab tracker suite > song.json` for the full arrangement or select `title`, `stage` or `boss` to keep the bank and change the order.
2. Target a note by ID and zero-based row. For example, `demolab cell song.json title 0 lead 72 --length 2 --velocity 90 > take.json` replaces the whole note. Use `off` at its starting row to clear it. Supply `--cue ID` for multiple tracker cues.
3. Inspect `result.plan.tracks[].tracker.spans` from `demolab plan take.json` before editing a shared pattern. Each reference plays the edit. To vary one pass, copy the pattern with a fresh ID and point just that order entry at the copy.
4. Run `demolab diff song.json take.json --select music`, render and verify. Keep the normalized recipe with its WAV. A new seed changes noise, while new pitches and rhythms require a pattern edit.

For automation, try `demolab tracker switchyard > yard.json` and `demolab cell yard.json east 0 bell interpolate --field velocity --to-row 12 > filled.json`. Endpoints must start notes in the same instrument. Inspect `tracker.spans[].automation` for exact frame targets. Replace the entire pattern automation array via `set` or clear it with `[]`. See [pattern automation](docs/TRACKER.md#pattern-automation).

To compare oscillator modes, run `demolab tracker title > linear.json`, then `demolab set linear.json /cues/0/sound/instruments/0/oscillator '{"kind":"table"}' > limited.json`. Compare with `demolab diff linear.json limited.json`. Inspect the compiled partials in `tracker.spectra` and the rendered signal with `inspect`. Keep the original wave. See [oscillator comparisons](docs/OSCILLATORS.md).

See the [tracker guide](docs/TRACKER.md) for JSON Lines examples and the [suite](examples/suite.json) for the authored instrument bank.

## Design layered effects

1. Discover patch names, loop flags and sources with `demolab patches`. For one footstep try `demolab noise footstep --surface metal --seed 42 --variation 7`. Engine loops take `--throttle 0` through `--throttle 100`.
2. Use `freeze` before editing individual layers. Find the intended layer by ID, then use its array index for a JSON Pointer. To change material on a frozen footstep, replace `surface` and set `layers` to `[]` together. Use the plan to inspect the actual rates and timing.
3. For a family, pipe `demolab variants FILE --count 8` into `demolab api --out family`. To rebuild a studio ZIP, feed the extracted `jobs.jsonl` to that same API. Preserve the seed, ID, variation and recipe. Never infer the design from the filename alone.

For a texture study, freeze `demolab new dockyard` with `demolab freeze -`. Edit `/cues/0/sound/layers/0/particles/hardness` between 0 and 100. Keep the seed and variation fixed. Check the resolved strike count and `life_frames` in the plan. Use a separate cue for a driven turbine.

See [Noise Foundry](docs/NOISE.md) for the layer contract and [the example bank](examples/noise-bank.jsonl) for multiple materials and throttle settings.

For a changing motor start with `examples/revs.json`. Keep the points fixed and change `/cues/0/sound/drive/ramp_ms`. Use `diff`, then `inspect --at 24000` on both renders. Omit `drive` for steady assets. A moving trace needs its own seam check before looping. See [Between the Revs](docs/REFINEMENT.md).

## Edit a character voice

Use `demolab voices` for the current alphabet and cast. For a new game line start with `demolab voice "QSOL online!" --pronounce qsol=kUsOl --character pilot`. Use `demolab cry hurt --character scout` for a nonverbal reaction. Keep the older `speech` kind when replaying approved DML-001 takes.

1. Run `freeze` on the recipe to materialise its phone sequence. Verify that `diff` reports identical PCM. Inspect the plan for absolute frames.
2. Target the exact segment, for example `/cues/0/sound/phones/2/stress`. Stress accepts 0, 1 or 2. Bend is the change in Hz across that segment.
3. To re-transcribe a frozen line, send an `edit` with both the new text and `/cues/0/sound/phones` set to `[]`. To add an override, replace the entire `pronunciations` map.
4. Check the `speech` bus, save the recipe and verify the export. Use [the bank example](examples/voice-bank.jsonl) for one WAV per asset and [the voice guide](docs/VOICE.md) for all fields.

For connected speech, freeze the original first to compare identical phone timing. Use `demolab set phones.json /cues/0/sound/refinery '{}' > connected.json`. Inspect `transition.frames` and the adjacent formant targets in the plan. For new lines use `demolab voice "Airlock clear?" --refinery '{}'`. Automatic pronunciation can change the length, so check the timeline before packing. See [Voice Refinery](docs/REFINERY.md).

## Reproduce the qualification evidence

After building the native CLI, WASM, offline page and release cartridge benchmark, run `uv run --no-project python tools/qualify.py out/R012` with a new destination. Recheck it with `uv run --no-project python tools/qualify.py --verify out/R012`. See [the qualification guide](docs/QUALIFICATION.md). Keep listening notes outside the checked tree. Report the first differing file and investigate its recipe, plan and PCM before considering any reference change.

## Check a bounded asset delivery

```sh
demolab preflight examples/bank.jsonl
demolab batch examples/bank.jsonl --out game-takes
demolab verify-batch game-takes
```

Inspect `result.failed` even when `ok` is true. Match errors by one-based line and ID. Keep accepted IDs unique ignoring ASCII case. Check `silent`, `clipped` and `same_audio_as` before selecting takes. Retain jobs.jsonl and report.json with the WAVs. Repair failures in a new directory. See the [workbench contract](docs/AGENT.md) for partial success, SDK buffers and limits.

## Many assets in one process

```sh
demolab api --out game-audio < examples/bank.jsonl > results.jsonl
```

Each line carries a stable job ID and a full request. Capture stdout even on exit 3. Match responses by ID, inspect `ok`, and repair only the failed jobs using `error.path` and `error.message`. An existing job directory is never overwritten. Reuse the verified result or give the new variation another ID.

Ask for `op: "check"` before expensive renders. A job without an output root can compute the WAV hash, peak and clip count without touching disk. Evaluate silence and clipping in context. Keep successful recipes, receipts and listening notes together. A byte match establishes replay for that input. Only listening can establish that a line is understandable or a loop suits the game.

See [the API contract](docs/API.md) for request examples and limits.
