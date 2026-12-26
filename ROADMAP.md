# Demolab roadmap

The offline recipe is the handoff between a game developer, an agent, the studio and the build. Keep each version reproducible and maintain explicit adapters when the sound changes.

| Mission | Status | Scope | Demonstration |
| --- | --- | --- | --- |
| DML-000 · THE SOUNDCHECK | Reference study | JavaScript listening experiment with Gmakyr, VANILLAJS and Circuit Overdrive | Three aligned stems in four scenes. The JS reference remains separate from the Rust profile. |
| DML-001 · THE SOUND ENGINE | Implemented | Rust library, CLI, schema, JSON Lines, bounded plans, speech, eight effects, seeded scores and WASM studio | Render a bank, reconstruct the mixes and compare one-shot native and browser exports. |
| DML-002 · THE VOICE FACTORY | Implemented | Phoneme editor, pronunciation overrides, stress, accent controls, battle cries and radio colouring | Audition [four characters](examples/rollcall.json) and [four cries](examples/cries.json). Freeze, edit and replay a [phone timeline](docs/VOICE.md). |
| DML-003 · THE NOISE FOUNDRY | Implemented | [Eight layered patches](docs/NOISE.md) with editable envelopes, pitch sweeps, pan, modulation and deterministic variations | Export [footsteps on four surfaces](examples/steps.json) and [engine loops](examples/engine.json) at different throttle settings. Rebuild browser WAV banks from JSON Lines. |
| DML-004 · THE DEMOSCENE | Planned | Tracker rows, custom instruments, wavetable synthesis, pattern chains and transitions | Build a title cue, stage loop and boss theme from one instrument bank. |
| DML-005 · THE SPECTRAL ENGINE | Planned | Mathematical mappings, independent seeded streams, spectral inspection and source lineage inspired by SPECTRAL | Compare two mappings from the same data and inspect their frozen event plans. |
| DML-006 · THE CONDUCTOR | Planned | Game-state inputs, adaptive layers, beat-quantized transitions and stingers | Replay a 60 Hz chase trace and reproduce every musical transition. |
| DML-007 · THE MIXING DESK | Planned | Buses, sidechain ducking, dynamics, filtering, reverb and spatial processing | Compare the same scene indoors and outdoors with the dialogue still intelligible. |
| DML-008 · THE CARTRIDGE | Planned | Compact versioned soundbanks, SDKs, runtime API, native and WASM game integration | Load a signed-off bank in a 2D game and a 3D game, measure size and replay the same event log. |

## Current handoff

DML-003 exports individual effects and reproducible banks from the CLI and the offline studio. Engine throttle is fixed per rendered take. For a game, export idle, cruise and full-load loops and blend between them at runtime. [The example bank](examples/noise-bank.jsonl) includes four throttle settings.

DML-004 is next. Its tracker and instrument work should preserve the current generated scores and use the same frame clock, recipe editing and replay checks.

## Design commitments

- Keep browser editing and unattended builds on the same recipe schema and renderer.
- Preserve event plans separately from PCM. A timing change and a timbre change are different findings.
- Prefer short, inspectable fixtures, original patches and stable seeds. Document source revisions and licences for reused material.
- Report observed replay results for specific targets. Keep listening assessments separate from automated byte checks.
