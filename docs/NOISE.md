# Noise Foundry · DML-003

A `noise` cue layers up to eight synthetic sources on the existing `sfx` bus. Voices, music and DML-001 `sfx` patches can share the same scene. There are no sampled effects, audio services or runtime downloads.

## Make a footstep family

```sh
demolab patches
demolab noise footstep --surface gravel --seed 1983 --variation 12 > step.json
demolab freeze step.json > layers.json
demolab diff step.json layers.json
demolab set layers.json /cues/0/sound/layers/0/level 29 > soft.json
demolab variants soft.json --count 4 > steps.jsonl
demolab api --out steps < steps.jsonl
demolab verify steps/footstep-gravel-v0012
```

The first diff returns identical PCM. The edit reduces the heel, preserving the sole and stone noise. Variation 12 is the first take in this family. To reproduce any member, set `variation` to its number in the same edited recipe. Each export includes the normalized recipe, resolved layer plan, WAV and SHA-256 receipt.

For a stock family use a single command.

```sh
demolab noise footstep --surface metal --seed 42 --variation 7 --count 8 --out metal
demolab noise engine --throttle 0 --out idle
demolab noise engine --throttle 100 --out redline
demolab api --out effects < examples/noise-bank.jsonl
```

Without `--out`, a single `noise` prints one recipe. With `--count`, both `noise` and `variants FILE` print one complete render job per line. With `--out` as well, they export to a directory per ID and print the corresponding replies. Existing directories are never replaced. Batch failures return exit code 3. Use a fresh output root for another seed or design with the same IDs.

## Browser workflow

1. Select **Foundry floor**, **Surface test** or **Engine loop**. The cue buttons select which effect to edit. **Play cue** and **Cue WAV** isolate that cue from frame zero, preserving the mix settings and seed.
2. Choose a layer. The bars show its envelope across the cue. **Play layer** isolates it. Edit the level, pitch sweep, pulse or pan. Duplicate a layer for another independent source. The first edit materialises the preset layers. **Reset layers** or selecting another patch discards custom layers. Reset before choosing a new footstep surface.
3. **Next variation** advances one ID. **Bank ZIP** takes the current ID and the next consecutive IDs for a total of 2, 4 or 8 WAVs. Extract the accompanying `jobs.jsonl` and run `demolab api --out rebuilt < jobs.jsonl` to reproduce them. The WAVs in the ZIP match each reconstructed `mix.wav`.
4. For a running engine choose **Engine loop**, enable **Loop**, then play. Change throttle and replay to audition the new load. Use **Export WAV** for the complete mix or solo bus. A longer scene can include silence after an individual loop, so choose **Cue WAV** for a loop asset.

## Patch reference

| Patch | Default duration | Behaviour |
| --- | ---: | --- |
| `footstep` | 280 ms | Heel, sole and material detail. Choose concrete, gravel, metal, wood, snow or water. |
| `engine` | 2 s | Periodic exhaust, block, intake and whine. Throttle raises layer rates and levels. |
| `blaster` | 410 ms | Crack, descending arc and recoil. |
| `impact` | 640 ms | Strike, low mass, scattered debris and resonance. |
| `rain` | 4 s | Stereo rain bed, mist and individual drops. Periodic. |
| `wind` | 4 s | Two gust rates and a thin wire tone. Periodic. |
| `thunder` | 2.8 s | Initial split, boom, delayed echo and roll. |
| `machinery` | 2 s | Shaft, gear teeth, belt and bearing. Periodic. |
| `hail` | 4 s | Periodic roof strikes and weather bed. |
| `reactor` | 4 s | Periodic industrial ambience with scattered sparks. |
| `press` | 850 ms | Hydraulic machinery hit. |
| `shatter` | 1.1 s | Breaking glass and ringing fragments. |
| `turbine` | 2 s | Periodic motor with optional drive trace. |

`kind` is `noise`. Supply `patch` and optionally the following values.

| Field | Contract |
| --- | --- |
| `duration_ms` | 20–12,000 ms for hits or 250–12,000 ms for loops. Null or omitted selects the patch default. |
| `variation` | Unsigned 32-bit number, default 0. Separate from cue and scene seeds. |
| `surface` | Footsteps only. Defaults to `concrete`. Used to expand a preset. With explicit layers, clear `layers` to regenerate the material. |
| `throttle` | Engine or turbine, 0–100, default 40. Remains live after layer expansion. |
| `layers` | Omit or use `[]` for the preset. An explicit array replaces it completely. |

### Editable layers

```json
{
  "format": "demolab.v1",
  "name": "Panel knock",
  "seed": 1983,
  "cues": [{
    "id": "panel",
    "sound": {
      "kind": "noise", "patch": "impact", "duration_ms": 350,
      "layers": [
        {"id":"tap","source":"grit","hz":3600,"end_hz":310,"level":48,"span_pct":40,"attack_pct":2,"release_pct":98},
        {"id":"shell","source":"tone","hz":420,"end_hz":390,"level":35,"attack_pct":1,"release_pct":99}
      ]
    }
  }]
}
```

| Field | Units and constraints |
| --- | --- |
| `id` | Unique within the cue, 1–40 ASCII letters, digits, underscores or hyphens. The ID keys the random stream. Renaming changes the sound. |
| `source` | `tone` (parabolic sine), `triangle`, `motor` (three harmonics), `noise` (interpolated random values), `grit` (stepped texture) `drops` (sparse impulses), `particles` (damped resonances), or [periodic sources](OSCILLATORS.md#noise-foundry) `sine`, `band_triangle`, `band_square`, `band_saw` and `band_motor`. |
| `hz`, `end_hz` | Initial oscillator frequency or random knot rate, 10–10,000 Hz. Nullable end rate defaults to the initial rate. Sweeps are linear. |
| `level`, `pan` | Linear percentage 0–100. Pan defaults to 0, adds to cue pan and clamps the sum to ±100. |
| `pulse_hz` | Optional amplitude modulation, 0–200 Hz. Zero disables it. |
| `start_pct`, `span_pct` | Integer percentages of cue length. Start defaults to 0 and span to 100. Span is positive and the sum cannot exceed 100. |
| `attack_pct`, `release_pct` | Percentages of layer length. For hits both are 1–99 and sum to at most 100. The unused portion sustains. Loops require 0 for both, 0 start, 100 span and a fixed rate. |

A hit uses a squared attack and release with zero endpoint samples. Its seeded detune scales each layer's rates by 94–106%. Engine throttle scales base rates by 1× to 5×, capped at 16 kHz, and layer levels from 70% to 100% of their settings. Rates and levels use integer arithmetic. By default the engine renders one steady setting per asset. Use the optional drive trace below for changes within a cue.

Periodic layers round the number of cycles to the nearest whole cycle for the chosen duration, with a minimum of one for an active oscillator. Random sources interpolate from the last knot to the first. The next sample after the loop wraps to frame zero. The final stored sample need not equal the first. Use `cycles × 48000 / frames` for the exact rate in Hz. Pulse cycles wrap independently. The resolved plan shows timing, initial and final rates, modulation cycles, gains and per-layer seeds.

## Design a strike layer

Choose **Dockyard at dusk** and select a roof layer. **Play layer** and **Play cue** preview at 20% gain. Each bar counts strike starts in one of 48 intervals. Click to seek to that interval on the scene timeline. Freeze before making JSON edits.

Only `source: "particles"` accepts a `particles` object. All settings are optional integers. Set `density` to 1–96 strikes per second (default 24), `decay_ms` to 2–250 (60), `scatter` to 0–100 (70) and `hardness` to 0–100 (50). The plan reports the actual lifetime capped at two strike intervals and the layer length. For these layers `cycles` on loops counts strikes. Pitch is sampled along the sweep at each onset. Scatter varies timing and pitch. Hardness mixes in a higher resonance. See [the measurements](DESIGNER.md).

Engine and turbine accept drive traces. Keep particles in a separate cue when using drive.

## Between the Revs

In **Engine loop**, expand **Between the Revs**. Select **Direct switch**, then **Pin A**. Select **Continuous** to replay the same points with a 10 ms ramp. The throttle slider sets the starting value. Each point targets a new rate. Set Load independently to change level at a fixed rate, or clear it to follow throttle. Insert adds a point halfway to the next point or the cue end. Edit the cue frame for precise timing.

**Listen A** and **Listen B** restart at zero with at most 20% gain, matching whole-take RMS by attenuation when both have signal. Preview includes 5 ms edge fades. Use low device volume. **A WAV** and **Export WAV** save the original PCM for A and B. **Restore A** reverts the edit. **Steady loop** removes the trace. Save JSON first to retain a copy.

Choose a point and channel to zoom into the waveform. Orange is A, mint is B. The marker is the selected B point on the absolute timeline. The report compares both takes there even if A has different timing. A dash indicates a missing preceding sample or a point outside the take. See [the experiment](REFINEMENT.md) before treating a large step as a click.

## JSON Lines

```jsonl
{"op":"patches","id":"inventory"}
{"op":"variants","id":"steps","count":4,"recipe":{"format":"demolab.v1","name":"Boot","seed":42,"cues":[{"id":"boot","sound":{"kind":"noise","patch":"footstep","surface":"wood","variation":7}}]}}
{"op":"render","id":"cruise","recipe":{"format":"demolab.v1","name":"Cruise","cues":[{"id":"engine","sound":{"kind":"noise","patch":"engine","throttle":52}}]}}
```

`variants` needs exactly one Noise Foundry cue and 1–32 takes. It returns `result.jobs` with ready-to-submit render requests, preserving timing and mix settings. Only render requests write files. A range that would overflow the variation number is rejected before any files are written. IDs identify a variant within a design. Keep the recipe and receipt for the full identity.

Use `freeze` to expand all automatic layers and voice phones. Keep `check`, `plan`, `edit`, `diff` and `render` together in one agent loop. See the [API contract](API.md) for input and scene limits.
