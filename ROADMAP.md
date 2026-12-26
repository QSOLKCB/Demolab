# Demolab roadmap

The offline recipe is the handoff between a game developer, an agent, the studio and the build. Keep each version reproducible and maintain explicit adapters when the sound changes.

| Mission | Status | Scope | Demonstration |
| --- | --- | --- | --- |
| DML-000 · THE SOUNDCHECK | Reference study | JavaScript listening experiment with Gmakyr, VANILLAJS and Circuit Overdrive | Three aligned stems in four scenes. The JS reference remains separate from the Rust profile. |
| DML-001 · THE SOUND ENGINE | Implemented | Rust library, CLI, schema, JSON Lines, bounded plans, speech, eight effects, seeded scores and WASM studio | Render a bank, reconstruct the mixes and compare one-shot native and browser exports. |
| DML-002 · THE VOICE FACTORY | Implemented | Phoneme editor, pronunciation overrides, stress, accent controls, battle cries and radio colouring | Audition [four characters](examples/rollcall.json) and [four cries](examples/cries.json). Freeze, edit and replay a [phone timeline](docs/VOICE.md). |
| DML-003 · THE NOISE FOUNDRY | Implemented | [Eight layered patches](docs/NOISE.md) with editable envelopes, pitch sweeps, pan, modulation and deterministic variations | Export [footsteps on four surfaces](examples/steps.json) and [engine loops](examples/engine.json) at different throttle settings. Rebuild browser WAV banks from JSON Lines. |
| DML-004 · THE DEMOSCENE | Implemented | [Tracker editor](docs/TRACKER.md), custom wavetable instruments, pattern order, repeats, transposition, cuts, gaps and crossfades | [Night relay](examples/suite.json) uses one bank for a title cue, stage loop and boss theme. Export each section or play the complete arrangement. |
| DML-005 · THE SPECTRAL ENGINE | Implemented | [Four integer mappings](docs/SPECTRAL.md), independent lead, bass, harmony and drum streams, stereo FFT and source lineage inspired by SPECTRAL | Compare [Ion trail](examples/orbit.json) with Flux. Inspect the same 64 values mapped by level and by change, then replay both frozen plans. |
| DML-006 · THE CONDUCTOR | Implemented | [Live performance and 60 Hz replay](docs/CONDUCTOR.md), four continuous score layers, custom state thresholds, quantized fades and stingers | Perform [Midnight intercept](examples/chase.json), export its [game trace](examples/chase-trace.json), freeze the schedule and reproduce the WAV from the CLI. |
| DML-007 · THE MIXING DESK | Planned | Buses, sidechain ducking, dynamics, filtering, reverb and spatial processing | Compare the same scene indoors and outdoors with the dialogue still intelligible. |
| DML-008 · THE CARTRIDGE | Planned | Compact versioned soundbanks, SDKs, runtime API, native and WASM game integration | Load a signed-off bank in a 2D game and a 3D game, measure size and replay the same event log. |

## Current handoff

DML-006 schedules layer gains and musical stingers on an absolute frame clock. Use `demolab conductor chase --out intercept` for the stock score or **Perform live** to capture a new trace. A game can supply one sample every tick or only changes. Browser scheduling depends on the device. Saved inputs and render receipts are the replay boundary.

DML-007 is next. The Mixing Desk will add bus processing, dialogue ducking and room effects. The Conductor’s four layers currently share the music bus. Streaming integration and the game SDK remain DML-008.

## Planned editing follow-up · DML-005A

Make the **Source mapping** panel directly editable. Today **Edit data** accepts a numeric series and the stream controls change seeds and densities. The graphs and note strips show the results.

- Draw or drag individual source points, enter exact values and undo edits. Retain the parent source hash and allow A/B comparison with the original mapping.
- Open the generated notes in the Demoscene tracker, edit pitch, duration and velocity, then save a derived score with its source lineage. Keep the original frozen take available for replay.
- With DML-007, overlay an editable EQ curve on the measured spectrum. Recompute the before and after FFT from the rendered audio so the displayed bins remain verifiable.
- Check the round trip from an edited studio take to a CLI render and compare both the audio and the recorded edit history.

## Design commitments

- Keep browser editing and unattended builds on the same recipe schema and renderer.
- Preserve event plans separately from PCM. A timing change and a timbre change are different findings.
- Prefer short, inspectable fixtures, original patches and stable seeds. Document source revisions and licences for reused material.
- Report observed replay results for specific targets. Keep listening assessments separate from automated byte checks.
