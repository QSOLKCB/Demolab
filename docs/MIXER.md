# DML-007 · The Mixing Desk

Use one recipe for every stem of a scene. The desk processes a full frame of all three buses before selecting an output. That keeps dialogue ducking audible on the isolated score and prints the same limiter gain into every export. The CLI, JSON Lines API and offline studio run the same Rust renderer.

## Master a complete scene

Choose **Airlock · master** for the indoor desk plus a 2.4 kHz bell, 120% width, linked compression, +2 dB trim and a 27,000-count sample ceiling. On an existing desk choose **Enable** to attach transparent controls and extra meters. **Bypass** keeps your settings, restores the standard 80 ms limiter release and leaves the ceiling in force. **Remove** deletes the master object. Changing a room preset replaces the whole desk.

```sh
demolab new master > print.json
demolab set print.json /mixer/master/bypass true > dry.json
demolab set print.json /mixer/master/width 0 > mono.json
demolab diff dry.json print.json
demolab meters print.json
demolab render print.json --stems --out printed
demolab verify printed
```

**Meters JSON** saves the report. Choose an RMS bar to seek to its first frame. The master meter continues to describe the full mix during solo playback. The earlier **Bus EQ** chart compares bus EQ settings with the master stage retained. See [Mastering Room](MASTERING.md) for ranges, measurement units, reproducible examples and limitations.

## Compare two rooms

```sh
demolab mixer
demolab mix examples/airlock.json --preset indoor > indoor.json
demolab mix examples/airlock.json --preset outdoor > outdoor.json
demolab diff indoor.json outdoor.json
demolab meters indoor.json
demolab render indoor.json --stems --out indoor
demolab verify indoor
```

Both profiles use the [same seven cues](../examples/airlock.json) and render 273,600 stereo frames (5.7 seconds). The siren travels from left to right. Two voices key the sidechain. The blaster, impact and gate exercise the room. Listen to both lines on headphones and small speakers to judge clarity.

| Profile | SFX low-pass | SFX send | Room size | Feedback | Damping | Master peak in PCM counts |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Indoor | 6,800 Hz | 65% | 34 ms | 68% | 43% | 29,240 |
| Outdoor | 16,000 Hz | 12% | 76 ms | 23% | 65% | 29,322 |

`new indoor` and `new outdoor` give each take its own title. `mix FILE --preset NAME` replaces the desk and preserves the name, cues, spatial paths and routing. The neutral preset resets bus effects and reserves no tail. A recipe without a desk retains its existing defaults. Remove spatial settings separately to audition unpositioned cues.

## Edit a scene

In the studio, **Mixer** attaches neutral controls. Choose **Pin A** before replacing a preset. The timeline shows the processed buses. The lower sound editors still group cues by generator. **Route to bus** in the listener panel changes the output destination. **Auto** restores its natural bus.

```sh
demolab set indoor.json /mixer/music/duck 90 > deep.json
demolab set deep.json /mixer/music/eq_db '[2,-4,3]' > bright.json
demolab set bright.json /cues/0/spatial '{"x_cm":-280,"z_cm":80,"to":[250,-70],"occlusion":15}' > pass.json
demolab inspect pass.json --select music > after.json
demolab set pass.json /mixer/music/eq_db '[0,0,0]' > flat.json
demolab inspect flat.json --select music > before.json
```

Drag a low, mid or high point on **Bus EQ** or enter its gain in dB. The green curve interpolates the controls. Grey and mint traces show the actual flat and processed bus power on the same 72 dB scale, relative to the larger spectral peak. The two **FFT pair** reports use the whole render and keep all other processing in place. Each contains its own PCM-based WAV hash and 2,049 bins. Use **Spectrum** for the selected export at a particular frame. See [FFT conventions](SPECTRAL.md#spectral-inspection).

## Processing order and limits

All numeric inputs use integers. `demolab mixer` prints the complete neutral configuration. Fields may be omitted and the compiler rejects unknown keys. See the [schema](../recipe.schema.json) for individual bounds.

1. Synthesize each cue with its own gain and pan. Apply optional spatial processing, then sum into the resolved bus. Voice and speech default to `speech`, noise and effects to `sfx`, and scores to `music`. Set `cues[].bus` to any of the three. Conductor layers travel together.
2. Apply the high-pass and low-pass in sequence. Split the result into three complementary bands at nominal frequencies of 250 and 3,500 Hz. Apply the three EQ gains and recombine. Flat EQ bypasses this split.
3. Apply the stereo-linked compressor, fader, balance and mute. The detector measures the larger absolute channel sample. Above threshold, the target peak equals threshold plus excess divided by ratio. Attack and release smooth the gain reduction.
4. Detect the key on the post-fader signal before reverb. Either channel meeting the threshold activates it. Hold spans the specified number of frames after the last hit. Attack and release approach the target by a fraction of the remaining distance each frame, rounded up in fixed point. Zero milliseconds switches immediately.
5. Add a separate room return per bus. Four unequal delays share size, damping and feedback settings. Two cross-feed left and right. Duck the dry and wet signal together. A key never ducks itself. Muting it also disables its trigger.
6. When present, apply the master bell, width, stereo-linked compressor and trim to the aligned stems.
7. Limit all three stems with one gain derived from the largest absolute stem or sum sample. The limiter attacks immediately with a default 80 ms release and two counts of rounding headroom. It measures sample peaks. It does not estimate inter-sample peaks. Clamp stems to PCM16, add them, then clamp the master. With the ceiling enabled, summing the exported stems exactly reconstructs the master. With it disabled, saturate the sum to PCM16.

| Object | Controls |
| --- | --- |
| `mixer.speech`, `.sfx`, `.music` | `gain` 0–200% (100), `pan` −100 to 100 (0), `mute` false, `send` and `duck` 0–100% (0) |
| Each bus | `highpass_hz` and `lowpass_hz` 20–20,000 or 0 for bypass. When both are enabled the high-pass must be lower. `eq_db` has three gains from −12 to +12, default [0,0,0]. |
| Each bus’s `compressor` | `threshold` 1–32,767 PCM counts (8,000), `ratio` 1–20 (1 bypasses), `attack_ms` 0–500 (5), `release_ms` 0–3,000 (100) |
| `mixer.sidechain` | `key` defaults to speech. Threshold and time ranges match the compressor with defaults 600, 6 and 180. `hold_ms` 0–2,000 (85). |
| `mixer.room` | `size_ms` 15–90 (32), `feedback` 0–90% (55), `damping` 0–100% (45) |
| `mixer` | `ceiling` 1,000–32,767 PCM counts or 0 to bypass. `tail_ms` 0–3,000. Both default to 0. |

The render ends at the last cue end plus 48 frames per tail millisecond. An explicit `frames` fixes the total and must provide at least that much space. The entire scene must fit in 30 seconds. Effects process every remaining frame, including explicit padding. Feedback can still be audible at the boundary. Increase the tail or reduce feedback if the cut is audible. Room and dynamics state starts fresh on every render, so a processed loop may have a seam.

## Place a cue

`spatial` accepts `x_cm` and `z_cm` relative to the listener, each from −10,000 to 10,000. Positive X points right and positive Z points forward. The origin is the default. Optional `to: [x,z]` interpolates in a straight line from the first to the last cue frame. Drag the two map points or type exact centimetres. **Block %** sets `occlusion` from 0 to 100.

Distance attenuates by inverse radius beyond one metre. A source to one side attenuates and delays the far ear by up to 30 frames (0.625 ms). Rear sources lose high frequencies. Occlusion adds filtering and up to 50% level loss. This is a horizontal stereo approximation without elevation, measured HRTFs or scene geometry. Far-ear delays stay inside the cue. Individual generator auditions skip desk effects. Use **Play mix** or **Solo** for the processed result.

## 3D propagation

Add `acoustics: {}` inside a spatial object to opt in. Omit it or use null to recover the original horizontal renderer. Rust callers constructing `Spatial` literals can add `acoustics: None` or use the default. Use an updated renderer for new assets.

```sh
demolab new indoor > hall.json
demolab set hall.json /cues/0/spatial/acoustics '{"reflections":35}' > flight.json
demolab plan flight.json
demolab render flight.json --out flight --stems
demolab verify flight
demolab mix flight.json --preset outdoor > yard.json
```

| Acoustics field | Meaning |
|---|---|
| `y_cm`, `to_y_cm` | Start height defaults to 0. End height defaults to start. Omitting spatial `to` holds X and Z, allowing vertical travel. |
| `listener_cm` | Stationary [X,Y,Z] for this cue, default [0,0,0]. Coordinates are integers from −10000 through 10000 cm. Positive Y is up. |
| `facing` | `front` (+Z, default), `right` (+X), `back` (−Z), `left` (−X). |
| `end_occlusion` | Integer 0–100, interpolated from spatial `occlusion`. Defaults to the starting value. |
| `reflections` | Integer 0–100. Default 0. The studio enables 35 for the comparison. Room size sets tap spacing, damping shapes the returns. |

The map shows X/Z in world coordinates centered on the listener. Its arrow shows facing. **Motion** enables the end position. Drag the start and end or edit coordinates, including height, below the map. **Mirror path** changes only the current cue across the listener’s forward axis. **Stereo** and **Mono** audition the selected mix or solo at 20% with preview edge fades. Mono averages L and R. Export retains the original stereo PCM. The displayed last frame includes early reflections and excludes the late room tail.

The compiler rejects speeds over 8575 cm/s. Allow time after the final emission for propagation, early reflections and the desk tail. Inspect [arrival frames](API.md#arrival-frames) or leave the length automatic. See [the comparison report](SPATIAL.md) for limitations.

## JSON Lines and verification

```jsonl
{"id":"defaults","op":"mixer"}
{"id":"apply","op":"mix","preset":"outdoor","recipe":{"format":"demolab.v1","name":"Pass","cues":[{"id":"flyby","sound":{"kind":"sfx","patch":"siren"},"spatial":{"x_cm":-200,"z_cm":95,"to":[200,95]}}]}}
{"id":"levels","op":"meters","recipe":{"format":"demolab.v1","name":"Radio","mixer":{"music":{"duck":75},"ceiling":30000},"cues":[{"id":"line","sound":{"kind":"voice","text":"Relay online!"}},{"id":"score","sound":{"kind":"music","style":"drift","bars":1}}]}}
```

Each request stands alone. Submit the `mix` result as the next request’s `recipe`. The [API contract](API.md) explains editing, monitoring and export. `meters` never writes a WAV. It returns the mix hash, key, number of frames at or above threshold, maximum limiter reduction and per-output left/right peak and integer RMS in PCM counts. Bus records include pre-filter input peak and maximum compression and duck percentages. These percentages describe gain control even when a destination is silent. A solo report still describes the whole desk.

The receipt’s `mixer_sha256` covers the normalized desk. Cue routes and paths are part of the recipe and plan hashes. Keep all three hashes with the WAV hash. Verification recompiles the plan and checks every exported WAV. A matching hash establishes repeatability. It cannot decide whether a line is easy to understand.

## Mirrored flyby

The [R004 voice comparisons](REFINERY.md) keep the Airlock flyby, effects and score fixed while changing both spoken cues. Check the radio line in context before changing the speech bus.

[The R001 listening set](REFINEMENT.md#airlock) exports both room presets and aligned stems with only the flyby’s starting and ending x coordinates negated. Compare approach levels before the other effects enter. Check mono and listen to both radio lines. Identical speech stem bytes cannot establish intelligibility under masking.
