# Demolab

**DML-004 · THE DEMOSCENE** · v0.4.0 · QSOL-IMC · [Apache 2.0](LICENSE)

Write a game sound as JSON, listen to it in an offline browser studio and render it again from the command line. The native CLI and WebAssembly studio compile the same Rust code. One stereo frame is 1/48,000 second. One game tick at 60 Hz is exactly 800 frames.

[Open the studio](https://qsolkcb.github.io/Demolab/) · [Tracker guide](docs/TRACKER.md) · [Noise Foundry](docs/NOISE.md) · [Voice guide](docs/VOICE.md) · [Agent guide](AGENTS.md) · [JSON API](docs/API.md) · [Recipe schema](recipe.schema.json) · [Examples](examples/) · [Roadmap](ROADMAP.md) · [Source notes](NOTICE)

![Night relay in the offline studio with its pattern order, seven instrument columns and editable lead wavetable.](docs/studio.jpg)

## Try the studio

Open [Demolab on GitHub Pages](https://qsolkcb.github.io/Demolab/). Select **Save offline studio** to keep a copy, or download **Demolab-studio** from a passing [Sound engine run](https://github.com/QSOLKCB/Demolab/actions/workflows/check.yml), extract it and open `index.html`. The single file includes the WASM module. It works offline without a server, build tools, accounts or a model.

1. Press **Play mix** in **Night relay**. Listen for the four-row crossfade into the stage at 2.8 seconds and the two-row pause before the boss at 9.4 seconds. Click the waveform to seek.
2. **Pin A** to keep the original. Choose order 03, select the first lead note and change its pitch with **Set note**. **Play pattern** auditions one pass. The change also plays in order 05, five semitones higher.
3. **Clone** inserts an independent copy of the selected pattern. **Repeat** inserts another reference to it. Drag the wavetable points and press **Play instrument** to hear how a change to the shared bank will sound.
4. Use **Pattern WAV** to save one pass or **Export WAV** to save the mix or solo bus. Choose **Night relay · Stage** from the scene menu and enable **Loop** to audition the game loop.
5. Open **Recipe** to exchange editable JSON with an agent. **Save plan** captures resolved notes, transitions and speech phones. **Verify replay** compares every byte of a second WASM render. Save your edits before closing the tab.

For effects, try **Play layer** in **Foundry floor** or **Bank ZIP** in **Surface test**. For dialogue, use **Compare all four** in **Voice roll call**. Change a vowel's stress, timing or pitch bend to freeze the phones. **Reset to script** regenerates the line.

| Scene | Duration | Try changing |
| --- | ---: | --- |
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

## Write a soundtrack

```sh
demolab tracker suite > song.json
demolab cell song.json title 0 lead 72 --length 2 --velocity 90 > take.json
demolab diff song.json take.json --select music
demolab render take.json --out theme --stems
demolab verify theme
demolab tracker stage --bpm 150 --out stage-loop
```

The [original score](examples/suite.json) uses six patterns and seven instruments. Each of the four presets keeps the same bank. Edit a note by pattern, row and instrument ID, or use `demolab set` to change the waveform, envelope or order. The [tracker guide](docs/TRACKER.md) includes a minimal recipe, JSON Lines requests, timing rules and the limits for custom scores.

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

## Build and run

With rustup installed, the repository selects Rust 1.90.0, rustfmt and `wasm32-unknown-unknown`. The initial toolchain installation and dependency fetch need network access unless already cached. After provisioning, builds use the lockfile and stay offline.

```sh
cargo fetch --locked
cargo build --frozen --release --bin demolab
export PATH="$PWD/target/release:$PATH"
uv run --offline --no-project python tools/build.py
xdg-open dist/index.html
```

Only the browser build script needs Python. Plain `python3 tools/build.py` works too. The Linux x86-64 Actions bundle also contains a ready-to-run CLI. Extract the inner tar archive and run `./demolab --help` inside its Demolab directory.

### GitHub Pages

The site serves the generated root `index.html` directly. It contains the WASM module, styles, scripts, licence and presets. Make edits in `web/` and the Rust sources. Run `python3 tools/build.py && cp dist/index.html index.html` after changing the studio, embedded examples, schema, notices or engine. Commit the refreshed file with the source. CI compares it byte for byte with a fresh build and tests the site at the project path `/Demolab/`. The unbundled HTML in `web/` is a template.

## Make a soundbank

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

- Mechanical English speech using a small pronunciation dictionary, voiced formants and seeded consonants. Unknown words use approximate letter rules.
- Eight classic effects covering laser, explosion, pickup, patrol siren, lock, ignition, hit and jump.
- Tracker scores with up to 12 wavetable instruments, 32 patterns and 32 order entries. Each entry can repeat or transpose a pattern and arrive by cut, gap or crossfade.
- Demoscene, industrial, drift and disco score generators with independent bass, lead, arpeggio and drum switches. An optional 16-step lead overrides the generated melody.
- Up to 32 cues, 30 seconds of stereo PCM16 and 180 seconds of aggregate event work per recipe. This is an offline asset compiler. Streaming, long arrangements and spatial processing are future missions.

The project builds on ideas from Circuit Overdrive, Gmakyr, VANILLAJS and SPECTRAL. The original JavaScript Soundcheck study has a separate format. The new Rust renderer uses integer audio arithmetic and the profile `demolab.pcm.v1`. Its WAVs have new reference hashes. Device playback and resampling can vary.

## Missions

| Mission | Workshop | Goal |
| --- | --- | --- |
| DML-000 | The Soundcheck | Original JavaScript listening study |
| DML-001 | The Sound Engine | Rust core, CLI, API and WASM studio |
| DML-002 | The Voice Factory | Editable phonemes, accents, callouts and battle cries |
| DML-003 | The Noise Foundry | Layered patches, looping textures and reproducible sound families |
| DML-004 | **The Demoscene** | Tracker patterns, custom wavetable instruments and arrangement transitions |
| DML-005 | The Spectral Engine | Mathematical synthesis and analysis |
| DML-006 | The Conductor | Gameplay-driven music and transitions |
| DML-007 | The Mixing Desk | Spatial audio, dynamics and room effects |
| DML-008 | The Cartridge | Compact soundbanks, SDKs and game integration |

DML-001 through DML-004 are implemented. DML-005 through DML-008 are planned. The [roadmap](ROADMAP.md) gives each mission a playable or audible demonstration.

## Verification

```sh
cargo fmt --all -- --check
cargo test --frozen
cargo build --release --bin demolab --frozen
uv run --offline --no-project python tests/cli.py
uv run --offline --no-project python tests/sweep.py
uv run --offline --no-project python tools/build.py
bun tests/parity.mjs "$(mktemp -d)/bank"
```

The browser test uses Chrome and Python Playwright. With the dependencies available, run `uv run --no-project --with playwright==1.55.0 python tests/browser.py`. See the [workflow](.github/workflows/check.yml) for the pinned build and test sequence.

Tests cover 13 reference WAV hashes, aligned stem sums, gap and crossfade timing, loop boundaries, 1,000 seeded replays each for classic effects, voices, footsteps and tracker percussion, ZIP bank reconstruction, corrupt output, blocked overwrites, invalid JSON Lines records, native/WASM comparisons and real browser downloads. The stock sweep checks 6,500 variations at seed 1983 for silent audio, clipping and duplicate WAVs within each group. Listening is still needed to judge quality and intelligibility.
