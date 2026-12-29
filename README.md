[![Demolab — deterministic game audio for speech, sound effects and music](docs/demolab.svg)](https://qsolkcb.github.io/Demolab/)

[![Demolab v2.0.1](https://img.shields.io/badge/Demolab-v2.0.1-d4fa85?style=flat-square)](RELEASE_NOTES-v2.0.1.md)
[![Sound engine CI on main](https://github.com/QSOLKCB/Demolab/actions/workflows/check.yml/badge.svg?branch=main)](https://github.com/QSOLKCB/Demolab/actions/workflows/check.yml?query=branch%3Amain)
[![Offline studio · single HTML file](https://img.shields.io/badge/offline-single_HTML-64efcb?style=flat-square)](#try-the-studio)
[![48 kHz stereo PCM](https://img.shields.io/badge/PCM-48_kHz_stereo-b9a4ff?style=flat-square)](docs/API.md)
[![Apache 2.0 licence](https://img.shields.io/badge/licence-Apache_2.0-dce1e6?style=flat-square)](LICENSE)

# Demolab v2.0.1 — THE SOUND OF INDEPENDENCE

**[Open the studio](https://qsolkcb.github.io/Demolab/) · [Edit Ion trail](https://qsolkcb.github.io/Demolab/#curve) · [Play Relay Run](https://qsolkcb.github.io/Demolab/#cartridge) · [Downloads](https://github.com/QSOLKCB/Demolab/releases) · [Verify the files](#verify-the-downloads)**

Demolab turns JSON recipes into speech, sound effects and music for games. Shape a sound in the browser, hand the recipe to a developer or AI agent, and reproduce the WAV from the command line. The WebAssembly studio and native CLI share one Rust renderer. Both work offline.

Try **Dockyard at dusk** in Noise Foundry. Change the hardness of the roof and listen to the same hailstones hit at exactly the same times. Then take the recipe into the [Agent Audio Workbench](#the-agent-audio-workbench) and reproduce the result from the CLI.

QSOL-IMC · [Release notes](RELEASE_NOTES-v2.0.1.md) · [Linux quick start](#linux-quick-start) · [Qualification report](docs/QUALIFICATION.md) · [Roadmap](ROADMAP.md) · [Source notes](NOTICE)

| Start with | Where to go |
| --- | --- |
| A voice line or sound effect | [Voice Factory](docs/VOICE.md) · [Noise Foundry](docs/NOISE.md) |
| A soundtrack or gameplay trace | [Tracker](docs/TRACKER.md) · [Spectral Engine](docs/SPECTRAL.md) · [Conductor](docs/CONDUCTOR.md) |
| A game integration | [Mixing Desk](docs/MIXER.md) · [Cartridge SDKs](docs/CARTRIDGE.md) · [Examples](examples/) |
| A script or AI agent | [Linux CLI](#linux-quick-start) · [Build from source](#build-and-run) · [Agent guide](AGENTS.md) · [JSON Lines API](docs/API.md) · [Recipe schema](recipe.schema.json) |

## Verify the downloads

Version 2.0.1 aligns the command line, browser title and offline filename with the Cargo package. The renderer still uses `demolab.pcm.v1` and DMLB v1. The [original v2.0.0 archive](https://github.com/QSOLKCB/Demolab/releases/tag/v2.0.0) retains its historical package metadata.

Keep the three v2.0.1 downloads and `SHA256SUMS` together. On Linux, run `sha256sum --check SHA256SUMS` before extracting. The manifest verifies the exact distribution files. Builds on other hosts may have different hashes.

| File | What to open |
| --- | --- |
| `Demolab-v2.0.1.html` | Open the studio directly in a browser, even offline. |
| `Demolab-v2.0.1-linux-x86_64.tar.gz` | Extract into an empty directory and run `./demolab --version` inside `Demolab/`. |
| `Demolab-v2.0.1-qualification.zip` | Extract to a separate empty directory and open `listening/index.html` at low volume. Keep the WAVs beside the page. |

See the [release notes](RELEASE_NOTES-v2.0.1.md) for offline verification of the evidence with the Linux bundle.

## What's new in v2.0.0

The twelve refinements below build on [v0.9.0 — The Curve Editor](https://github.com/QSOLKCB/Demolab/releases/tag/v0.9.0). Open the studio online or [run the studio offline](#try-the-studio) to follow along.

### Between the Revs

Choose **Engine loop** and expand **Between the Revs** in Noise Foundry. Choose **Direct switch**, **Pin A**, then **Continuous**. Listen A and Listen B use reduced preview levels. Inspect a join, save both WAVs and export the report. Existing steady loops retain their sound.

Use [the recorded trace](examples/revs.json) with the [Linux CLI](#linux-quick-start). See [controls](docs/NOISE.md#between-the-revs), [measurements and listening set](docs/REFINEMENT.md) and the [Rust integration](docs/CARTRIDGE.md#continuous-engine-control).

### The Spatial Engine

Select the **flyby** cue in Airlock’s Listener panel. Enable **3D propagation**, then **Pin A** and **Mirror path**. Compare **Stereo** and **Mono** at reduced preview level. Change the source height, listener location or facing and inspect the arrival frames. Try both room presets.

[Spatial controls](docs/MIXER.md#3d-propagation) · [Measured comparisons and listening files](docs/SPATIAL.md) · [Rebuild all takes](tools/spatial.py)

### The Oscillator Foundry

Load a tracker score. Pin A, select an instrument and switch **Linear table** to **Band-limited table**. Inspect the harmonics, play the instrument quietly and compare the rendered spectrum. Try signed additive partials, FM, PM or a low-pass filter. **Restore A** brings back the original recipe. [Reproduce the measurements and listening pairs](docs/OSCILLATORS.md).

### The Voice Refinery

Choose **Voice roll call**, then **Pin A** and switch **Voice engine** to **Voice Refinery**. Select the second phone and use **Play join** to hear the transition. Adjust the join time, formants and expression, then compare all four characters. Try the [radio dispatch](examples/refinery.json) or [rebuild the listening comparisons](docs/REFINERY.md). Classic remains the default.

### The Tracker Refinery

Select **Switchyard**. Pin A, choose the **bell** instrument and select **Pan** under Automation. Click the graph to set a point or enter an exact row and value. Change the curve from Linear to Hold, play the pattern quietly and compare with A. **Fill between** reshapes pitch or velocity across existing notes. [Follow the tracker guide](docs/TRACKER.md#pattern-automation) or [rebuild the comparisons](docs/TRACKER-REFINERY.md).

### The Spectral Workbench

Select **Switchyard**, open **Spectrum** and change **Whole render** to **Workbench**. Click the spectrogram to move the analysis cursor or use **Largest step** to zoom into the stereo waveform. Choose a MIDI pitch to measure its first eight harmonics. **Edit harmonics** transfers relative levels to the tracker. **Sonify RMS** opens the measured envelope in the Curve Editor. [See the workbench and reproduce the measurements](docs/WORKBENCH.md).

### The Living Score

Choose **Signal crossing**. Select tick **145** to see why the lead keeps playing when intensity dips below 50. Pin A, switch **Transitions** to **Classic** and compare bars two and three. Try **Perform live** to record a new trace. [Reproduce the seven takes](docs/LIVING-SCORE.md).

### The Mastering Room

Choose **Airlock · master**. Pin A and toggle **Bypass** to compare the master processing at the same limiter ceiling. Set **Width %** to zero to check the mono fold. Click a stereo RMS bar to seek. [Rebuild the eight comparison takes and check every stem](docs/MASTERING.md).

### The Cartridge Refinery

Open **Cartridge** and choose **Check voices**. Inspect which slots remain active, then save **Report JSON**. Add a Studio take twice under different IDs to see the shared PCM storage. Game hosts can submit event batches and request the first free slot at a future frame. [Rebuild the 16-voice replay and benchmark](docs/CARTRIDGE-REFINERY.md).

### The Sound Designer

Choose **Dockyard at dusk**. Select the roof cue in Noise Foundry and vary hardness to change the ring of each hailstone. Click a bar to inspect a cluster of strikes. Try the snow and water footsteps, hydraulic press, breaking glass, reactor and turbine. [Rebuild the 16 takes and replay the scene from a cartridge](docs/DESIGNER.md).

### The Agent Audio Workbench

Open **Recipe → Agent Audio Workbench**. Queue recipes or load [three example jobs](examples/bank.jsonl). **Preflight** checks the plans without synthesizing audio. **Build ZIP** keeps the successful WAVs, the jobs and a report for every line. Unpack the ZIP and run `demolab verify-batch DIRECTORY` to reproduce it. See the [CLI and SDK guide](docs/AGENT.md).

### The Final Qualification

[The checks for the tagged commit](https://github.com/QSOLKCB/Demolab/actions/runs/52473157279) passed on Linux, with native subsets on macOS and Windows. The suite compared 262 native/WASM cases, swept 7,500 variations and reproduced 594 pinned files from the eleven refinement packs.

[Rebuild the evidence](docs/QUALIFICATION.md) or extract the **Demolab-qualification** workflow artifact while available. Open `listening/index.html` at low volume for eleven randomised A/B comparisons. Export your notes outside the verified directory. Physical listening, device latency and underruns under load remain [open](ROADMAP.md#next-checks).

## Turn a curve into a tracker score

[Open Ion trail](https://qsolkcb.github.io/Demolab/#curve) and press **Play mix**. The mint line shows 64 synthetic reactor readings. The violet bars show the scale degrees Rust assigns to them. The banner above uses the first 32 readings and their four generated note lanes.

1. **Change a point.** Select **Pin A** to keep the original mix. With **Point** selected, drag the first point up or set **Row** to `0` and **Value** to `76`. Press Enter. The first bass note changes from D2 to A2.
2. **Draw a phrase.** Choose **Draw** and sweep across rows 8–22. **Undo** reverses the entire stroke. **Redo** brings it back. Compare **Play original** with **Play mix**.
3. **Edit a generated note.** Click the first coloured block in the **Bass** lane. The tracker opens on row 0 with the same audio. Choose **F3 · 53**, set **Length** to `1` and **Velocity** to `46`, then click **Set note**.
4. **Check the result.** Select **Save score** and **Export WAV**. Reopen the score with **Recipe → Open JSON → Apply recipe**. **Verify replay** should report **Identical WAV**. The score keeps the original data, frozen mapping and undo history. Redo lasts for the current session.

![Ion trail with a reshaped source curve, mapped degrees, measured spectrum and four clickable note lanes.](docs/spectral.jpg)

<details>
<summary>See the generated tracker and its note controls</summary>

![The first bass note selected in the tracker with F3, one row and velocity 46.](docs/derived.jpg)

Use Tab to reach a note lane, ← and → to move between notes and Enter to open one. **Source lineage** lets you save the original take or the frozen mapping. Save your edited score before changing the curve again.

</details>

### Reproduce a studio export

Put the [Linux CLI](#linux-quick-start) or [your own build](#build-and-run) on your PATH. Run these commands in the directory containing the two downloads. Use the mix with no solo bus selected.

```sh
demolab render ion-trail-mix.score.json --out replay
demolab verify replay
cmp ion-trail-mix.wav replay/mix.wav
```

A successful `cmp` prints nothing. The [editing contract](docs/SPECTRAL.md#edit-a-curve-and-its-notes) explains the source, history and score hashes recorded in `replay/receipt.json`.

### Edit from the command line

To try the point and bass edits without drawing the intervening stroke, run this example from the extracted `Demolab` directory or the repository root.

```sh
demolab curve examples/orbit.json '{"points":[{"row":0,"value":76}]}' > shaped.json
demolab derive shaped.json > tracker.json
demolab diff shaped.json tracker.json
demolab cell tracker.json series 0 bass 53 --length 1 --velocity 46 > score.json
demolab original score.json > original.json
demolab diff original.json score.json
demolab render score.json --out scored
demolab verify scored
```

The first diff reports identical PCM, including the seeded drums. The second compares the edited score with the original. At 48 kHz, one stereo frame lasts 1/48,000 second and a 60 Hz game tick spans 800 frames.

## Run a soundbank in a game

![Relay Run cartridge workshop with a 3D driving game, six assets, packed size and active event lanes.](docs/cartridge.jpg)

Open **Cartridge** and choose **Play demo**. Switch between 2D and 3D while the engine and score loop. Choose **Drive** to record a run. Use A, S and D for the left, centre and right lanes, the arrow keys or the on-screen controls. Collect the green cells and avoid orange barriers. **Save .dmlb** and **Save JSON** keep the bank and log together. **Run WAV** prints the recorded mix.

The [Relay Run bank](examples/relay-bank.json) stores six assets in **2,008 bytes**. Loading it prepares 1,704,768 bytes of PCM. The bank size excludes the shared engine. The [recorded run](examples/relay-events.json) triggers 28 events over 614,400 frames. It scores 10 of 12 cells and leaves two audible collisions to compare.

```sh
demolab cartridge
demolab pack examples/relay-bank.json --out relay.dmlb
demolab bank relay.dmlb
demolab unpack relay.dmlb > manifest.json
demolab replay relay.dmlb examples/relay-events.json --block 128 --out run.wav
```

The [Rust, C99 and JavaScript SDKs](docs/CARTRIDGE.md) provide 16 playback slots, frame-timed events and stereo block output. [Native Relay Run](examples/relay_run.rs) plays in a terminal. The [browser game](web/cartridge.js) uses WASM and Web Audio. Both use the same course, bank and event format.

To build your own bank, edit a mix or solo a stem in **Studio**. In **Cartridge**, enter an asset ID and choose **Use take only** for a new bank or **+ Studio take** to append it. **Manifest** exports editable JSON. **Open bank** accepts either the manifest or a packed bank.

## Try the studio

![The Airlock scene with three bus strips, draggable EQ over two measured spectra and a stereo listener map.](docs/studio.jpg)

Open [Demolab on GitHub Pages](https://qsolkcb.github.io/Demolab/) and select **Save offline studio** to keep the current build. For v2.0.1 open `Demolab-v2.0.1.html` or the top-level `index.html` in the corresponding source tree. The single file includes the WASM module and works offline without a server or build tools.

1. Play **Airlock · indoor**. Listen for the flyby moving left to right and the score dropping under the two radio calls. Use **Solo** on Music to hear the gain changes in isolation.
2. **Pin A**, then choose **Outdoor** in the desk. The same seven cues now play with shorter reflections and a brighter effects bus. **Play A** recalls the original. **Restore A** brings its settings back.
3. Drag an EQ point or enter a gain in dB. **FFT pair** saves the flat and processed bus measurements. Move the start or end of the flyby on the listener map and change **Block %** to hear occlusion.
4. **Meters JSON** reports channel peaks, RMS, clipping and gain reduction. **Recipe** saves the settings, **Export WAV** saves the selected audio and **Verify replay** compares a second render. Select **Mixer** on any earlier scene to add a neutral desk.

### Perform an adaptive score

1. Select **Midnight intercept**. The score starts in Cruise. The first sighting at tick 81 brings in drums and the Spot stinger at 1.6 seconds. Click the layer chart to seek.
2. Select **Pin A**, then change **Grid** from Beat to Bar. Audition the new take against the original. Select a tick to see when its input landed and whether a later input superseded it.
3. Choose **Perform live**. Tap states to change the intensity and trigger Spot, Boost, Hit or Clear. **Keep take** replaces the selected trace. **Discard** leaves it unchanged.
4. Change a tick, intensity or stinger and choose **Apply**. **Insert** adds a new tick. Expand **State thresholds & layer levels** to change the mix for each state.
5. **Save trace** downloads the gameplay inputs. **Save frozen** captures the recipe and checked decisions. **Export WAV** saves the mix or solo bus. Use **Recipe** to exchange JSON with an agent and **Verify replay** to check a second WASM render.

### Explore the other scenes

For data sonification, choose **Ion trail** and compare Linear with Delta. **Edit data** accepts an integer series. **Spectrum** on any scene measures the rendered audio. Choose **At cursor**, click the waveform and use **Report JSON** for all 2,049 bins, peak frequencies, centroid and WAV hash.

In **Night relay**, choose order 03 and change the first lead note with **Set note**. Order 05 plays the same edit five semitones higher. **Repeat** links a pattern, **Clone** inserts an independent copy and **Pattern WAV** saves one pass. Use **Night relay · Stage** with **Loop** to audition the game loop.

For effects, try **Play layer** in **Foundry floor** or **Bank ZIP** in **Surface test**. For dialogue, use **Compare all four** in **Voice roll call**. Change a vowel's stress, timing or pitch bend to freeze the phones. **Reset to script** regenerates the line.

| Scene | Duration | Try changing |
| --- | ---: | --- |
| [Airlock](examples/airlock.json) · indoor | 5.7 s | Speech key, music ducking and reverb sends |
| Airlock · outdoor | 5.7 s | Listener positions, motion, occlusion and bus EQ |
| [Midnight intercept](examples/chase.json) | 12.8 s | 60 Hz pursuit trace, layer gains, transition grid and stingers |
| Midnight intercept · Patrol | 12.8 s | Start a live take or import a game trace |
| [Ion trail](examples/orbit.json) | 6⅔ s | Reactor readings, editable curve, tracker handoff and lane density |
| Ion trail · Flux | 6⅔ s | Signed changes from the same readings |
| [Switchyard](examples/switchyard.json) | 6.898 s | Gain, pan and filter automation, repeated phrases, crossfade and gap |
| [Night relay](examples/suite.json) | 17.4 s | Pattern chain, crossfade into the stage and gap before the boss |
| Night relay · Title | 3.2 s | Lead wavetable and halo release |
| Night relay · Stage | 6.4 s | Loop tempo and transposition |
| Night relay · Boss | 8 s | Kick sweep, snare noise and fills |
| [Foundry floor](examples/foundry.json) | 5.18 s | Blaster, impact and thunder layers |
| [Surface test](examples/steps.json) | 3.675 s | Material and footstep variation |
| [Engine loop](examples/engine.json) | 2 s | Throttle, exhaust and intake |
| [Voice roll call](examples/rollcall.json) | 5.573 s | Character, accent, stress and radio mix |
| [Battle cries](examples/cries.json) | 3.679 s | Cry contour, speed and seed |
| [Relay station](examples/relay.json) | 8 s | The callout and lock timing |
| [Highway pursuit](examples/pursuit.json) | 6 s | The siren tone and four music parts |
| [Orbital sprint](examples/orbital.json) | 5⅓ s | The 180 BPM score seed |
| [Launch bay](examples/launch.json) | 6⅔ s | The countdown and ignition cue |

## Mix a game scene

```sh
demolab mixer
demolab new indoor > hall.json
demolab mix hall.json --preset outdoor > yard.json
demolab set yard.json /mixer/music/duck 85 > radio.json
demolab meters radio.json
demolab diff yard.json radio.json --select music
demolab render radio.json --out airlock --stems
demolab verify airlock
```

The [Mixing Desk](docs/MIXER.md) routes each cue to speech, SFX or music. A stereo compressor, filters and EQ shape each bus. The sidechain follows a chosen bus, with separate duck amounts for the other two. A damped room adds reflections. The linked limiter keeps stem exports aligned with the master. The spatial model uses distance, stereo delay and filtering. Both room presets reserve 700 ms for decay within the 30-second budget.

## Conduct an adaptive score

```sh
demolab conductor patrol --trace examples/chase-trace.json > run.json
demolab conduct run.json > decisions.json
demolab set run.json /cues/0/sound/grid '"bar"' > bars.json
demolab diff run.json bars.json --select music
demolab freeze run.json > locked-run.json
demolab render locked-run.json --out chase-score --stems
demolab verify chase-score
```

The [Conductor](docs/CONDUCTOR.md) reads intensity changes and musical triggers on a 60 Hz game clock. Bass, lead, arpeggio and drums stay in time while their levels change at half-beat, beat or bar boundaries. The [example trace](examples/chase-trace.json) includes two intensity changes that compete for the same beat. Inspect their target frames and winning ticks in the schedule.

## Turn game data into sound

```sh
demolab mappings
demolab spectral orbit --values '[5,9,15,8,23,21,15,3]' --source speed --revision lap-1 > speed.json
demolab set speed.json /cues/0/sound/mapping '"delta"' > changes.json
demolab diff speed.json changes.json --select music
demolab freeze changes.json > locked.json
demolab render locked.json --out lap-audio
demolab inspect locked.json --select music --at 5000 > spectrum.json
demolab verify lap-audio
```

The [Spectral Engine](docs/SPECTRAL.md) uses linear, quadratic, delta or rank mapping and separate lead, bass, harmony and drum streams. Lineage in the plan and receipt connects source values to the selected mapping and scheduled notes. Inspection measures the rendered 48 kHz stereo PCM. All processing runs locally.

## Write a soundtrack

```sh
demolab tracker suite > song.json
demolab cell song.json title 0 lead 72 --length 2 --velocity 90 > take.json
demolab diff song.json take.json --select music
demolab render take.json --out theme --stems
demolab verify theme
demolab tracker stage --bpm 150 --out stage-loop
```

The [original score](examples/suite.json) uses six patterns and seven instruments. The four Night relay presets share that bank. Switchyard has its own three instruments. Edit a note by pattern, row and instrument ID, or use `demolab set` to change the waveform, envelope or order. The [tracker guide](docs/TRACKER.md) includes a minimal recipe, JSON Lines requests, timing rules and the limits for custom scores.

## Make effects for a game

```sh
demolab patches
demolab noise footstep --surface gravel --seed 1983 --count 8 --out boots
demolab verify boots/footstep-gravel-v0000
demolab noise engine --throttle 75 --out fast
demolab noise blaster --variation 4 | demolab freeze - > blaster.json
demolab set blaster.json /cues/0/sound/layers/1/hz 1700 > bright.json
demolab variants bright.json --count 4 | demolab api --out shots
demolab api --out game-fx < examples/noise-bank.jsonl
```

Each `noise` cue mixes up to eight layers on the SFX bus. The stock patches cover footsteps, engines, blasters, impacts, rain, wind, thunder and machinery. The [Noise Foundry guide](docs/NOISE.md) covers custom layers, loop boundaries, bank IDs and the JSON API. The original eight `sfx` patches keep their existing renderer.

## Make a game voice

```sh
demolab voices
demolab voice "QSOL online!" --character scout --pronounce qsol=kUsOl --radio 60 > line.json
demolab freeze line.json > take.json
demolab set take.json /cues/0/sound/phones/2/stress 2 > urgent.json
demolab diff take.json urgent.json
demolab render urgent.json --out urgent
demolab verify urgent
demolab cry fall --character warden --seed 42 --out falling
demolab api --out dialogue < examples/voice-bank.jsonl
```

The `voice` cue runs on the speech bus. It uses seeded breath, integer formant synthesis and an optional radio filter. Accents are stylised vowel and r-colouring controls. The built-in English dictionary is small. Use pronunciation overrides for unusual words and listen to each line before shipping. Existing `speech` recipes retain their DML-001 audio. See the [phone alphabet and JSON examples](docs/VOICE.md).

## Linux quick start

From the repository root with rustup installed, build the CLI and render **Ion trail** into a fresh directory. The first two commands provision the pinned dependencies and build with the lockfile.

```sh
cargo fetch --locked
cargo build --release --bin demolab --frozen
export PATH="$PWD/target/release:$PATH"
demolab --version
demolab render examples/orbit.json --out ion-trail
demolab verify ion-trail
```

Listen to `ion-trail/mix.wav` and inspect `ion-trail/receipt.json`. Keep the exported path for the remaining examples.

**Which version should I see?** This checkout reports `demolab 2.0.1 demolab.pcm.v1`. The [v2.0.0 tag](https://github.com/QSOLKCB/Demolab/tree/v2.0.0) predates the package metadata correction, so compiling that exact archive reports `demolab 0.9.0 demolab.pcm.v1`. Both use the same PCM profile and DMLB v1 format.

For a prebuilt Linux x86-64 bundle, open a successful [Sound engine run on main](https://github.com/QSOLKCB/Demolab/actions/workflows/check.yml?query=branch%3Amain) and select **Demolab-linux-x86_64** while its artifacts are available. Sign in to GitHub, check the run's commit, unzip the artifact and compare `sha256sum Demolab-linux-x86_64.tar.gz` with the digest in **Package native CLI and examples**. After a match, extract the archive and run `./demolab --version` inside `Demolab/`.

## Build and run

With rustup installed, the repository selects Rust 1.90.0, rustfmt and `wasm32-unknown-unknown`. The initial toolchain installation and dependency fetch need network access unless already cached. After provisioning, builds use the lockfile and stay offline.

```sh
cargo fetch --locked
cargo build --frozen --release --bin demolab --lib
cargo build --frozen --release --example relay_run
export PATH="$PWD/target/release:$PATH"
uv run --offline --no-project python tools/build.py
xdg-open dist/index.html
```

The studio build and version checks use Python 3.11 or newer for the standard library TOML reader. Plain `python3 tools/build.py` works too.

### GitHub Pages

For a local Cargo home different from CI, follow the [build path instructions](docs/REFINEMENT.md#build-reproducibility) when refreshing Pages. The site serves the generated root `index.html` directly. It contains the WASM module, styles, scripts, licence and presets. Make edits in `web/`, `sdk/`, `examples/` and the Rust sources. Run `python3 tools/build.py && cp dist/index.html index.html` after changing the package version, studio, embedded examples, schema, notices or engine. Commit the refreshed file with the source. CI compares it byte for byte with a fresh build and tests the site at the project path `/Demolab/`. The unbundled HTML in `web/` is a template.

## Render a directory of WAVs

Start in an empty output location. Rendering creates a fresh directory and refuses to replace an existing one.

```sh
demolab describe
demolab new pursuit > chase.json
demolab set chase.json /cues/0/sound/bpm 168 > faster.json
demolab check faster.json
demolab diff chase.json faster.json --select music
demolab render faster.json --out chase-audio --stems
demolab verify chase-audio/receipt.json
```

The folder holds `mix.wav`, `speech.wav`, `sfx.wav`, `music.wav`, the normalized recipe, event plan and SHA-256 receipt. Stems include gain and panning with their timeline intact. Verify recompiles the saved recipe and reports the first differing file and sample position.

For individual game assets, each shortcut produces a recipe on stdout. Supply `--out` to render immediately.

```sh
demolab speech "Warning. Reactor failure." --voice industrial --out radio
demolab sfx explosion --seed 1983 --duration-ms 900 --out blast
demolab music --style demoscene --bpm 160 --seed 42 --out score
demolab api --out bank < examples/bank.jsonl
```

The final command renders three jobs into their own directories. Every input line gets one JSON response. A failed job leaves later jobs runnable.

## Sound Engine features

- Compact, versioned DMLB soundbanks with waveform verification, polyphonic runtime playback, gain and pan updates, loops and replayable command logs.
- Mechanical English speech using a small pronunciation dictionary, voiced formants and seeded consonants. Unknown words use approximate letter rules.
- Eight classic effects covering laser, explosion, pickup, patrol siren, lock, ignition, hit and jump.
- Adaptive scores with up to eight editable intensity states, four continuous layers, quantized fades, stingers and deterministic trace replay.
- Editable data curves with four integer mappings, independent seeds for each lane and a checked history of source and note edits.
- Tracker scores with up to 12 wavetable instruments, 32 patterns and 32 order entries. Each entry can repeat or transpose a pattern and arrive by cut, gap or crossfade.
- Demoscene, industrial, drift and disco score generators with independent bass, lead, arpeggio and drum switches. An optional 16-step lead overrides the generated melody.
- Up to 32 cues, 30 seconds of stereo PCM16 and 180 seconds of aggregate event work per recipe. This is an offline asset compiler. Each bus supports EQ, filters, compression, reverb sends and ducking. Spatial cues use listener-relative centimetres. The runtime streams prepared samples in blocks and keeps the entire bank in memory.

The project builds on ideas from Circuit Overdrive, Gmakyr, VANILLAJS and SPECTRAL. The original JavaScript Soundcheck study has a separate format. The Rust renderer uses integer audio arithmetic and the profile `demolab.pcm.v1`. See the [reference WAV hashes](tests/presets.sha256). Device playback and resampling can vary.

## Missions

| Mission | Workshop | Goal |
| --- | --- | --- |
| DML-000 | The Soundcheck | Original JavaScript listening study |
| DML-001 | The Sound Engine | Rust core, CLI, API and WASM studio |
| DML-002 | The Voice Factory | Editable phonemes, accents, callouts and battle cries |
| DML-003 | The Noise Foundry | Layered patches, looping textures and reproducible sound families |
| DML-004 | The Demoscene | Tracker patterns, custom wavetable instruments and arrangement transitions |
| DML-005 | The Spectral Engine | Data sonification, independent seeded lanes, stereo spectrum and source lineage |
| DML-005A | **The Curve Editor** | Direct drawing, precise row edits, undo, generated tracker notes and checked source history |
| DML-006 | The Conductor | Live performance, 60 Hz traces, adaptive layers, quantized transitions and stingers |
| DML-007 | The Mixing Desk | Routing, sidechain ducking, dynamics, filters, EQ, reverb and spatial audio |
| DML-008 | The Cartridge | Verified banks, Rust, C99 and WASM playback, 2D and 3D game integrations |

The [roadmap](ROADMAP.md) connects these original missions to the twelve v2.0.0 refinements and lists the remaining device checks.

## Verification

```sh
cargo fmt --all -- --check
cargo test --frozen
cargo build --release --bin demolab --lib --frozen
cargo build --release --example relay_run --frozen
cargo build --release --example cartridge_bench --frozen
uv run --offline --no-project python tests/cli.py
uv run --offline --no-project python tests/cartridge.py
uv run --offline --no-project python tests/agent.py
uv run --offline --no-project python tests/sweep.py
uv run --offline --no-project python tools/build.py
bun tests/parity.mjs "$(mktemp -d)/bank"
bun tests/runtime.mjs
uv run --offline --no-project python tools/qualify.py out/R012
uv run --offline --no-project python tools/qualify.py --verify out/R012
```

The native cartridge test uses a C99 compiler and the Linux shared library. The browser test uses Chrome and Python Playwright. With the dependencies available, run `uv run --no-project --with playwright==1.55.0 python tests/browser.py`. See the [workflow](.github/workflows/check.yml) for the pinned build and test sequence.

Tests cover reference WAV hashes, 1,000 automated tracker replays, cartridge corruption and replay, 1,000 runtime block sizes, 1,000 short mixer replays, sidechain timing, bounded reverb tails, spatial motion, stem reconstruction under limiting, 1,000 conductor timing cases, dense and sparse chase replay, live performance export, frozen spectral plans, pointer and keyboard curve edits, recorded tracker revisions, browser-to-CLI history and WAV comparisons, independent stream edits, a known-frequency stereo test, aligned stem sums, gap and crossfade timing, loop boundaries, 1,000 seeded replays each for classic effects, voices, footsteps and tracker percussion, 1,000 seeded spectral plans, ZIP bank reconstruction, corrupt output, blocked overwrites, invalid JSON Lines records, native/WASM comparisons and real browser downloads. The stock sweep checks 6,500 original and 1,000 Sound Designer variations at seed 1983 for silent audio, clipping and duplicate WAVs within each group. Listening is still needed to judge quality and intelligibility.
