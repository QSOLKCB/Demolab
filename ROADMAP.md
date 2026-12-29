# Demolab roadmap

The offline recipe is the handoff between a game developer, an agent, the studio and the build. Keep each version reproducible and maintain explicit adapters when the sound changes.

## The refinement phase · After v0.9.0

**Start with the gap between two engine sounds.** A loop can repeat cleanly and still click when the player changes throttle. Use the [existing engine patches](examples/engine.json) to improve that transition, then test the same idea in an interactive mix. The following work is proposed.

### First · Audition throttle changes

1. Freeze one [Noise Foundry](docs/NOISE.md) engine recipe. Hold seed, variation, duration and gain fixed. Render at 0%, 40% and 100% throttle.
2. Capture three cases at 48 kHz. Repeat one loop, switch directly between two loads and crossfade the same pair over a short, stated interval. Try both acceleration and lift-off. Include a change halfway through an audio block.
3. For each channel, measure the sample step at the join against the largest nearby step. Record peak, clipped samples and any level dip during the fade. Save a short waveform and a level-matched listening pair.
4. Listen for a click, a doubled pitch or a delayed response. Keep the simplest transition that improves the audible change without clipping or masking the next effect. If listeners disagree, retain both takes and their settings.

Keep approved recipes reproducible. Introduce any sound-changing behaviour explicitly and retain the old render path for earlier takes. Check the [native and browser outputs](tests/parity.mjs) and locate the first changed stereo frame.

### Next · Make a moving sound easier to place

| Existing material | Proposed experiment | What to keep |
| --- | --- | --- |
| [Airlock](examples/airlock.json) | Mirror only the flyby path, then repeat indoors and outdoors. Hold the voice and score fixed. | Export aligned stems and left/right levels. Check direction on headphones, fold to mono and note which words become hard to hear. |
| [Surface test](examples/steps.json) | Switch between two surfaces in one recorded walk. Compare close and distant steps with the same footfall timing. | Save cue IDs, seeds and distances. Check whether listeners can distinguish the surfaces on small speakers. |
| [Midnight intercept](examples/chase-trace.json) | Cross a state threshold, reverse immediately and hold steady. Compare a short and a long fade. | Inspect the frozen [Conductor schedule](docs/CONDUCTOR.md) for doubled stingers or missing layers. Record the time between the input and the audible transition. |

### Then · Check the game handoff

- [x] Reproduce the [Relay Run bank and event log](docs/CARTRIDGE.md) before changing the mixer. Keep the 2,008-byte cartridge and its 1,704,768 bytes of decoded PCM as separate measurements.
- [x] Replay the original 28 commands with 128- and 317-frame blocks. Add a separate fixture that starts, stops and reuses a voice at a block edge. Compare the same ordered commands in Rust, C99 and WASM, including the last frame.
- [ ] Interrupt playback by hiding the tab, then resume. Check for stale events, clicks and duplicated voices. Measure preparation time, working memory and late audio blocks on a named device. Keep saved replay and live device observations separate.

For a release, include the recipe, event log, tool version, hashes and reproduction steps. Attach listening notes with the output device and any untested cases. A matching WAV answers the replay question. The listening comparison decides whether to change the sound.

## DML-R012 · THE FINAL QUALIFICATION

**Development implementation.** The [qualification report and checklist](docs/QUALIFICATION.md) cover R001–R011, 594 pinned outputs, 23 preset WAVs, independent DSP checks, allocation and timing probes, browser interruption recovery and an offline listening sheet. The Linux workflow builds the evidence pack. The macOS and Windows jobs run a native subset.

**Open qualification.** This host has no physical audio device. Listen on named headphones and speakers, measure device latency and missed deadlines under load, and interrupt real playback. The new visibility tests simulate delayed resumes. Their results cannot establish driver recovery or audibility. Full non-Linux SDK and browser qualification, long-session memory behaviour, broad alias rejection and independent loudness validation remain open. Preserve the unresolved items below for the release review. v1.0.0 remains proposed.

## DML-R011 · THE AGENT AUDIO WORKBENCH

**Development implementation.** [Batch compiler and verification](docs/AGENT.md) for Rust, C99, WebAssembly, JSON Lines and the offline Recipe editor. Preflight checks each job. Compilation keeps valid assets and reports errors by line. The native CLI rebuilds browser exports from their jobs and checks the report and WAVs.

**Open qualification.** Batches are synchronous and bounded to 32 lines and 60 seconds of successful output. The escaped JSON envelope must fit 65,536 bytes. Large collections still use the streaming API. Verification covers consistency, with hardware listening, broader platform coverage and device timing outstanding.

## DML-R010 · THE SOUND DESIGNER

**Development implementation.** [Dockyard at dusk](docs/DESIGNER.md) combines seeded resonances, new materials and five patches in Noise Foundry. The seven cue assets replay the full scene exactly at nine block sizes.

**Open qualification.** Strike lifetimes are bounded. Sample imports and particles inside driven layers remain outside this implementation. Export the periodic beds separately. The whole scene and driven launch have nonzero edges and need playback fades. Physical listening for material identity, masking, seams and response remains pending.

## DML-R009 · THE CARTRIDGE REFINERY

[Development implementation and benchmarks](docs/CARTRIDGE-REFINERY.md). Prepared banks reuse identical PCM. The runtime mixes active voices in contiguous spans, reserves free slots on request and accepts bounded event pages. The studio estimates storage savings and checks slot use. [Rebuild the comparisons](tools/cartridges.py) with the unchanged DMLB v1 layout.

**Open qualification.** Streaming covers commands for preloaded clips. Disk and network audio streaming, larger bank formats, priority stealing and device callback qualification remain open. PCM payload measurements exclude metadata and synthesis working memory. A concurrent offline run observed one 6.03 ms maximum at 16 voices for a 2.67 ms block. Isolate host scheduling and repeat under device load before real-time qualification. Hardware listening and measured device latency remain pending.

## DML-R008 · THE MASTERING ROOM

[Development implementation and measured comparisons](docs/MASTERING.md). The optional master stage adds a parametric bell, stereo width, linked compression, trim, limiter release and complete mix meters. [Rebuild eight Airlock takes](tools/mastering.py) to verify stems, sample ceilings and prepared cartridge replay.

**Open qualification.** The gated K-weighted estimate has a limited FFmpeg comparison. Independent standards validation, true-peak analysis, hardware playback, listening and live device performance remain open.

## DML-R007 · THE LIVING SCORE

[Development implementation and measurements](docs/LIVING-SCORE.md). The optional Conductor profile adds threshold hysteresis, eased layer transitions and stinger gain and ducking. [Signal crossing](examples/living.json) and the [comparison generator](tools/living.py) exercise reversals, event collisions, short and long fades and frozen cartridge replay.

**Open qualification.** Listening on physical hardware, audible onset, device latency and live scheduling under load remain unverified. The cartridge plays a prepared score. Streaming score synthesis and independent event grids remain open.

## DML-R006 · THE SPECTRAL WORKBENCH

[Development implementation and numerical checks](docs/WORKBENCH.md). The optional workbench adds range meters, sample inspection, a spectrogram, eight harmonic probes, pinned FFT comparison, additive instrument editing and RMS sonification. [Generate the measurements](tools/workbench.py) from the existing oscillator and Switchyard recipes. The standard FFT report remains compatible.

**Open qualification.** Physical listening and device measurements are pending. The probe requires a supplied MIDI pitch. Harmonic editing creates an additive approximation without phase or temporal detail. Arbitrary FFT-bin edits with inverse reconstruction, automatic fundamental tracking, live analysis and validated loudness measurements remain open.

## DML-R005 · THE TRACKER REFINERY

[Development implementation and evidence](docs/TRACKER-REFINERY.md). Interpolate existing note pitches or velocities, automate gain, pan and cutoff on the pattern clock, move sections and transform 16-sample instrument waves. The original [Switchyard score](examples/switchyard.json) exercises repeats, overlap and a gap. [Rebuild the listening pairs and cartridge](tools/tracker.py).

**Open qualification.** Listening on hardware remains open, especially abrupt hold steps, stereo movement, crossfades and filter sweeps. Sample editing covers the existing single-cycle tables. Imported PCM instruments, arbitrary sample slicing, live automation recording, spline curves and device deadlines remain outside this pass.

## DML-R004 · THE VOICE REFINERY

[Development implementation and measurements](docs/REFINERY.md). Voice Factory now offers connected phones, moving formants, expressive pitch contours, additional game pronunciations and a tunable radio channel. Compare the [dispatch](examples/refinery.json), cast, cries and Airlock mix with the [listening generator](tools/voices.py). Original voices remain available unchanged.

**Open qualification.** Physical listening, pronunciation and consonant recognition, short-phone timing, fatigue and dialogue masking remain open. Join durations are experimental. The small English dictionary, phrase resets at pauses and stylised pulse source limit naturalness. Hardware latency and live streaming synthesis remain unqualified.

## DML-R003 · THE OSCILLATOR FOUNDRY

[Development implementation and measurements](docs/OSCILLATORS.md). The tracker offers optional harmonic table reconstruction, additive synthesis, FM, PM and subtractive filtering. Noise Foundry adds five periodic sources. The new harmonic limits account for sweeps, throttle and approaching sources. Existing recipes retain their synthesis paths.

**Open qualification.** Two high-frequency probes establish reductions at specific image frequencies. Broadband modulation, fractional spatial resampling, low-note brightness, device playback and listening preference need separate evaluation. The 24-partial limit trades brightness for bounded work. [Generate matched pairs](tools/oscillators.py) before choosing a new sound.

## DML-R002 · THE SPATIAL ENGINE

[Development implementation and measurements](docs/SPATIAL.md). Enable 3D propagation per cue in the Mixing Desk for source height, listener position and cardinal orientation, travel time, Doppler, changing occlusion and two early reflections feeding the existing room processing. The original horizontal path remains the default. [Rebuild the comparisons](tools/spatial.py) for mirrored Airlock, a two-surface walk and a one-tick Conductor reversal.

**Open qualification.** Headphone direction, dialogue masking, small-speaker surface recognition and perceived score timing need physical listening. Linear fractional resampling can alias high frequencies on fast approaches. This version bounds source speed, keeps the listener stationary per cue and uses a stereo approximation. Measured HRTFs, geometry-derived reflections, unrestricted rotation, live listener updates, device latency and an anti-aliasing study remain open.

## DML-R001 · BETWEEN THE REVS

[Development implementation and evidence](docs/REFINEMENT.md). The optional Noise Foundry trace supports a direct reference and continuous rate and level changes. Compare them in Engine loop. The [edge log](examples/relay-edges.json) complements the unchanged Relay Run reference. The handoff checklist above remains the acceptance record.

**Open qualification.** No physical listening device was evaluated. The 10 ms starting value remains provisional. Verify the matched files, interrupted playback, doubled pitch, fatigue and dialogue masking on real devices. Headless hide and restart checks cannot establish driver recovery or callback deadlines. Browser allocation growth over long sessions, hardware startup and underruns, full-band alias rejection and cross-device resampling remain unqualified. Dynamic controls currently target a dry Rust voice. The browser and C99 play prepared audio. AudioWorklet, live DMLB parameters, new vehicle families and a physical drivetrain model remain future work.

## Proposed release programme · v1.0.0 — THE SOUND OF INDEPENDENCE

These proposed missions build on the refinement priorities above. Each needs independent evidence before acceptance.

| Mission | Proposed scope |
|---|---|
| DML-R002 — THE SPATIAL ENGINE | [Development implementation](docs/SPATIAL.md) of moving sources, distance, Doppler, occlusion and early reflections with existing environmental reverb. Listening pending. |
| DML-R003 — THE OSCILLATOR FOUNDRY | [Development implementation](docs/OSCILLATORS.md) of band-limited sources, wavetable reconstruction, additive and subtractive synthesis, FM and phase modulation. Listening pending. |
| DML-R004 — THE VOICE REFINERY | [Development implementation](docs/REFINERY.md) of phoneme transitions, formants, pronunciation, prosody, expressive character voices and radio processing. Listening pending. |
| DML-R005 — THE TRACKER REFINERY | [Development implementation](docs/TRACKER-REFINERY.md) of pattern interpolation, instrument automation, arrangement editing, wavetable sample operations and an original score. Listening pending. |
| DML-R006 — THE SPECTRAL WORKBENCH | [Development implementation](docs/WORKBENCH.md) of FFT analysis, spectrograms, waveform inspection, harmonic projection and editing, data sonification and numerical validation. Listening pending. |
| DML-R007 — THE LIVING SCORE | [Development implementation](docs/LIVING-SCORE.md) of adaptive layers, eased transitions, quantised event cues and deterministic replay. Listening pending. |
| DML-R008 — THE MASTERING ROOM | [Development implementation](docs/MASTERING.md) of parametric EQ, dynamics, stereo imaging, experimental loudness estimation, headroom and stem checks. Listening pending. |
| DML-R009 — THE CARTRIDGE REFINERY | [Development implementation](docs/CARTRIDGE-REFINERY.md) of PCM reuse, slot allocation, runtime mixing, queued event pages and host integration. Hardware checks pending. |
| DML-R010 — THE SOUND DESIGNER | [Development implementation](docs/DESIGNER.md) of engines, machinery, weather, footsteps, impacts, ambience, industrial and science-fiction effects. Listening pending. |
| DML-R011 — THE AGENT AUDIO WORKBENCH | [Development implementation](docs/AGENT.md) of Rust, C99, WASM and JSON API batch generation, recipe validation and reproducible reports. |
| DML-R012 — THE FINAL QUALIFICATION | [Development implementation](docs/QUALIFICATION.md) of DSP, adversarial and cross-platform tests, performance benchmarks and release preparation. Hardware listening and device qualification pending. |

## Mission history

| Mission | Status | Scope | Demonstration |
| --- | --- | --- | --- |
| DML-000 · THE SOUNDCHECK | Reference study | JavaScript listening experiment with Gmakyr, VANILLAJS and Circuit Overdrive | Three aligned stems in four scenes. The JS reference remains separate from the Rust profile. |
| DML-001 · THE SOUND ENGINE | Implemented | Rust library, CLI, schema, JSON Lines, bounded plans, speech, eight effects, seeded scores and WASM studio | Render a bank, reconstruct the mixes and compare one-shot native and browser exports. |
| DML-002 · THE VOICE FACTORY | Implemented | Phoneme editor, pronunciation overrides, stress, accent controls, battle cries and radio colouring | Audition [four characters](examples/rollcall.json) and [four cries](examples/cries.json). Freeze, edit and replay a [phone timeline](docs/VOICE.md). |
| DML-003 · THE NOISE FOUNDRY | Implemented | [Eight layered patches](docs/NOISE.md) with editable envelopes, pitch sweeps, pan, modulation and deterministic variations | Export [footsteps on four surfaces](examples/steps.json) and [engine loops](examples/engine.json) at different throttle settings. Rebuild browser WAV banks from JSON Lines. |
| DML-004 · THE DEMOSCENE | Implemented | [Tracker editor](docs/TRACKER.md), custom wavetable instruments, pattern order, repeats, transposition, cuts, gaps and crossfades | [Night relay](examples/suite.json) uses one bank for a title cue, stage loop and boss theme. Export each section or play the complete arrangement. |
| DML-005 · THE SPECTRAL ENGINE | Implemented | [Four integer mappings](docs/SPECTRAL.md), independent lead, bass, harmony and drum streams, stereo FFT and source lineage inspired by SPECTRAL | Compare [Ion trail](examples/orbit.json) with Flux. Inspect the same 64 values mapped by level and by change, then replay both frozen plans. |
| DML-005A · THE CURVE EDITOR | Implemented | [Source drawing and derived tracker scores](docs/SPECTRAL.md#edit-a-curve-and-its-notes), precise values, undo, A/B audition and checked edit history | [Reshape Ion trail](https://qsolkcb.github.io/Demolab/#curve), select a generated note and edit it. Compare the saved score and its recovered original on the CLI. |
| DML-006 · THE CONDUCTOR | Implemented | [Live performance and 60 Hz replay](docs/CONDUCTOR.md), four continuous score layers, custom state thresholds, quantized fades and stingers | Perform [Midnight intercept](examples/chase.json), export its [game trace](examples/chase-trace.json), freeze the schedule and reproduce the WAV from the CLI. |
| DML-007 · THE MIXING DESK | Implemented | [Three-bus desk](docs/MIXER.md), sidechain ducking, compression, limiter, filters, editable EQ, reverb and stereo positioning | Compare [Airlock](examples/airlock.json) indoors and outdoors. Solo the ducked score, drag the flyby and export the two measured spectra. Listen for dialogue clarity in both takes. |
| DML-008 · THE CARTRIDGE | Implemented | [DMLB v1, Rust, C99 and WASM SDKs](docs/CARTRIDGE.md), verified loading, runtime voices and event replay | Load the same [six-asset bank](examples/relay-bank.json) in the native 2D terminal game and browser racer. Replay the [same 28 events](examples/relay-events.json) and compare PCM. |

## Current handoff

DML-008 completes the original eight implementation missions. [Relay Run](https://qsolkcb.github.io/Demolab/#cartridge) demonstrates the handoff from authored audio to a game. The 2,008-byte cartridge prepares 1,704,768 bytes of stereo PCM at load time. Both hosts drive the same Rust block mixer on a 48 kHz frame clock. Store the exact bank alongside the event log. Checksums verify consistency. Approval of a mix remains a listening decision.

A running game can keep submitting commands and pulling blocks. Each captured log has a 30-second replay budget. The runtime loops and mixes prepared assets. Streaming long tracks from disk, live graph changes and platform-specific device backends are outside v1.

DML-007 prints the spatial cues, room returns and gain changes into aligned stems. Start from `demolab new indoor`, use `mix` to change room settings, then inspect `meters` and verify the stem export. The browser and native client share the Rust processing path. The measured EQ comparison from DML-005A is available on any bus in the desk.

DML-006 schedules layer gains and musical stingers on an absolute frame clock. Use `demolab conductor chase --out intercept` for the stock score or **Perform live** to capture a new trace. A game can supply one sample every tick or only changes. Browser scheduling depends on the device. Saved inputs and render receipts are the replay boundary.

## Editing follow-up · DML-005A

The source panel supports vertical point drags, freehand strokes with interpolation, exact integers and keyboard edits. A stroke commits one revision. Each changed source records its immediate parent hash. The mapping and the per-lane settings are replayable alongside those revisions.

**Edit notes** hands the six instruments and the generated pattern to the Demoscene tracker. A derived score retains the frozen mapping, its independent lane seeds and the edits to the generated pattern. **Play original** and **Save original** recover the first mapping. Save the score before branching from its source again.

The [browser test](tests/browser.py) saves a drawn and rescored take, reproduces it through the native API, checks the history hash and compares exported WAV bytes after reload. The tracker handoff also has a zero-change audio check across all four mappings. A/B listening remains the musical acceptance step.

## Design commitments

- Keep browser editing and unattended builds on the same recipe schema and renderer.
- Preserve event plans separately from PCM. A timing change and a timbre change are different findings.
- Prefer short, inspectable fixtures, original patches and stable seeds. Document source revisions and licences for reused material.
- Report observed replay results for specific targets. Keep listening assessments separate from automated byte checks.
