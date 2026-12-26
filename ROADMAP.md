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
| DML-007 · THE MIXING DESK | Implemented | [Three-bus desk](docs/MIXER.md), sidechain ducking, compression, limiter, filters, editable EQ, reverb and stereo positioning | Compare [Airlock](examples/airlock.json) indoors and outdoors. Solo the ducked score, drag the flyby and export the two measured spectra. Listen for dialogue clarity in both takes. |
| DML-008 · THE CARTRIDGE | Implemented | [DMLB v1, Rust, C99 and WASM SDKs](docs/CARTRIDGE.md), verified loading, runtime voices and event replay | Load the same [six-asset bank](examples/relay-bank.json) in the native 2D terminal game and browser racer. Replay the [same 28 events](examples/relay-events.json) and compare PCM. |

## Current handoff

DML-008 completes the original eight implementation missions. [Relay Run](https://qsolkcb.github.io/Demolab/#cartridge) demonstrates the handoff from authored audio to a game. The 2,008-byte cartridge prepares 1,704,768 bytes of stereo PCM at load time. Both hosts drive the same Rust block mixer on a 48 kHz frame clock. Store the exact bank alongside the event log. Checksums verify consistency. Approval of a mix remains a listening decision.

A running game can keep submitting commands and pulling blocks. Each captured log has a 30-second replay budget. The runtime loops and mixes prepared assets. Streaming long tracks from disk, live graph changes and platform-specific device backends are outside v1.

DML-007 prints the spatial cues, room returns and gain changes into aligned stems. Start from `demolab new indoor`, use `mix` to change room settings, then inspect `meters` and verify the stem export. The browser and native client share the Rust processing path. The measured EQ comparison from DML-005A is available on any bus in the desk.

DML-006 schedules layer gains and musical stingers on an absolute frame clock. Use `demolab conductor chase --out intercept` for the stock score or **Perform live** to capture a new trace. A game can supply one sample every tick or only changes. Browser scheduling depends on the device. Saved inputs and render receipts are the replay boundary.

## Planned editing follow-up · DML-005A

Make the **Source mapping** panel directly editable. Today **Edit data** accepts a numeric series and the stream controls change seeds and densities. The graphs and note strips show the results.

- Draw or drag individual source points, enter exact values and undo edits. Retain the parent source hash and allow A/B comparison with the original mapping.
- Open the generated notes in the Demoscene tracker, edit pitch, duration and velocity, then save a derived score with its source lineage. Keep the original frozen take available for replay.
- Check the round trip from an edited studio take to a CLI render and compare both the audio and the recorded edit history.

## Design commitments

- Keep browser editing and unattended builds on the same recipe schema and renderer.
- Preserve event plans separately from PCM. A timing change and a timbre change are different findings.
- Prefer short, inspectable fixtures, original patches and stable seeds. Document source revisions and licences for reused material.
- Report observed replay results for specific targets. Keep listening assessments separate from automated byte checks.
