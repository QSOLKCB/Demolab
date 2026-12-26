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

## Edit a character voice

Use `demolab voices` for the current alphabet and cast. For a new game line start with `demolab voice "QSOL online!" --pronounce qsol=kUsOl --character pilot`. Use `demolab cry hurt --character scout` for a nonverbal reaction. Keep the older `speech` kind when replaying approved DML-001 takes.

1. Run `freeze` on the recipe to materialise its phone sequence. Verify that `diff` reports identical PCM. Inspect the plan for absolute frames.
2. Target the exact segment, for example `/cues/0/sound/phones/2/stress`. Stress accepts 0, 1 or 2. Bend is the change in Hz across that segment.
3. To re-transcribe a frozen line, send an `edit` with both the new text and `/cues/0/sound/phones` set to `[]`. To add an override, replace the entire `pronunciations` map.
4. Check the `speech` bus, save the recipe and verify the export. Use [the bank example](examples/voice-bank.jsonl) for one WAV per asset and [the voice guide](docs/VOICE.md) for all fields.

## Many assets in one process

```sh
demolab api --out game-audio < examples/bank.jsonl > results.jsonl
```

Each line carries a stable job ID and a full request. Capture stdout even on exit 3. Match responses by ID, inspect `ok`, and repair only the failed jobs using `error.path` and `error.message`. An existing job directory is never overwritten. Reuse the verified result or give the new variation another ID.

Ask for `op: "check"` before expensive renders. A job without an output root can compute the WAV hash, peak and clip count without touching disk. Evaluate silence and clipping in context. Keep successful recipes, receipts and listening notes together. A byte match establishes replay for that input. Only listening can establish that a line is understandable or a loop suits the game.

See [the API contract](docs/API.md) for request examples and limits.
