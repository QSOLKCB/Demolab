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
| DML-006 · THE CONDUCTOR | Planned | Game-state inputs, adaptive layers, beat-quantized transitions and stingers | Replay a 60 Hz chase trace and reproduce every musical transition. |
| DML-007 · THE MIXING DESK | Planned | Buses, sidechain ducking, dynamics, filtering, reverb and spatial processing | Compare the same scene indoors and outdoors with the dialogue still intelligible. |
| DML-008 · THE CARTRIDGE | Planned | Compact versioned soundbanks, SDKs, runtime API, native and WASM game integration | Load a signed-off bank in a 2D game and a 3D game, measure size and replay the same event log. |

## Current handoff

DML-005 compiles bounded data series into the existing tracker and measures any exported bus. Run `demolab spectral orbit --out level` and `demolab spectral flux --out change`. Both receipts identify the same source. Their mapping, notes and WAV hashes differ. Use `demolab inspect level/recipe.json` for the whole render or add `--at 48000` for a window centred one second in.

DML-006 is next. The Conductor will use gameplay traces to make repeatable decisions about layer changes, quantized transitions and stingers. DML-004 transitions and DML-005 source mappings are fixed at compile time. Until then, games can switch between exported sections and blend [fixed throttle loops](examples/noise-bank.jsonl) at runtime.

## Design commitments

- Keep browser editing and unattended builds on the same recipe schema and renderer.
- Preserve event plans separately from PCM. A timing change and a timbre change are different findings.
- Prefer short, inspectable fixtures, original patches and stable seeds. Document source revisions and licences for reused material.
- Report observed replay results for specific targets. Keep listening assessments separate from automated byte checks.
