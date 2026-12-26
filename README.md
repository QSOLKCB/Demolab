# Demolab

**DML-002 · THE VOICE FACTORY** · v0.2.0 · QSOL-IMC · [Apache 2.0](LICENSE)

Write a game sound as JSON, listen to it in an offline browser studio and render it again from the command line. The native CLI and WebAssembly studio compile the same Rust code. One stereo frame is 1/48,000 second. One game tick at 60 Hz is exactly 800 frames.

[Open the studio](https://qsolkcb.github.io/Demolab/) · [Voice guide](docs/VOICE.md) · [Agent guide](AGENTS.md) · [JSON API](docs/API.md) · [Recipe schema](recipe.schema.json) · [Examples](examples/) · [Roadmap](ROADMAP.md) · [Source notes](NOTICE)

![Voice roll call in Chrome with four takes, the speech waveform and the editable phone timeline.](docs/studio.jpg)

## Try the studio

Open [Demolab on GitHub Pages](https://qsolkcb.github.io/Demolab/). Select **Save offline studio** to keep a copy, or download **Demolab-studio** from a passing [Sound engine run](https://github.com/QSOLKCB/Demolab/actions/workflows/check.yml), extract it and open `index.html`. The single file includes the WASM module. It works offline without a server, build tools, accounts or a model.

1. Press **Play mix** in **Voice roll call** to hear Pilot, Scout, Warden and Droid read the same line. Use **Play cue** to isolate one take or **Cue WAV** to save it. Enter a new line and select **Compare all four**.
2. Select a vowel and change its stress, timing or pitch bend. The first edit freezes the phones. **Reset to script** regenerates the line. Choose **Battle cries** for charge, hurt, fall and victory.
3. Open **Relay station**. Click the timeline to seek. Pin A, change the speech pitch from 119 to 120 Hz and look for the first difference at frame **31,220**. Restore A to undo the experiment.
4. Choose **Highway pursuit**, solo Music and switch **Arp** off. The 160 BPM score continues on the same timeline. **Export WAV** saves the selected bus. Click Solo again for the mix.
5. Open **Recipe** to exchange editable JSON with an agent. Select **Save plan** to inspect the resolved notes and speech phones. **Verify replay** compares every byte of a second WASM render. Save your edits before closing the tab.

| Scene | Duration | Try changing |
| --- | ---: | --- |
| [Voice roll call](examples/rollcall.json) | 5.573 s | Character, accent, stress and radio mix |
| [Battle cries](examples/cries.json) | 3.679 s | Cry contour, speed and seed |
| [Relay station](examples/relay.json) | 8 s | The callout and lock timing |
| [Highway pursuit](examples/pursuit.json) | 6 s | The siren tone and four music parts |
| [Orbital sprint](examples/orbital.json) | 5⅓ s | The 180 BPM score seed |
| [Launch bay](examples/launch.json) | 6⅔ s | The countdown and ignition cue |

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

The new `voice` cue runs on the speech bus. It uses seeded breath, integer formant synthesis and an optional radio filter. Accents are stylised vowel and r-colouring controls. The built-in English dictionary is small. Use pronunciation overrides for unusual words and listen to each line before shipping. Existing `speech` recipes retain their DML-001 audio. See the [phone alphabet and JSON examples](docs/VOICE.md).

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
- Eight effects covering laser, explosion, pickup, patrol siren, lock, ignition, hit and jump.
- Demoscene, industrial, drift and disco score generators with independent bass, lead, arpeggio and drum switches. An optional 16-step lead overrides the generated melody.
- Up to 32 cues, 30 seconds of stereo PCM16 and 180 seconds of aggregate event work per recipe. This is an offline asset compiler. Streaming, long arrangements and spatial processing are future missions.

The project builds on ideas from Circuit Overdrive, Gmakyr, VANILLAJS and SPECTRAL. The original JavaScript Soundcheck study has a separate format. The new Rust renderer uses integer audio arithmetic and the profile `demolab.pcm.v1`. Its WAVs have new reference hashes. Device playback and resampling can vary.

## Missions

| Mission | Workshop | Goal |
| --- | --- | --- |
| DML-000 | The Soundcheck | Original JavaScript listening study |
| DML-001 | The Sound Engine | Rust core, CLI, API and WASM studio |
| DML-002 | **The Voice Factory** | Editable phonemes, accents, callouts and battle cries |
| DML-003 | The Noise Foundry | Layered effects, vehicles and environments |
| DML-004 | The Demoscene | Tracker patterns and custom instruments |
| DML-005 | The Spectral Engine | Mathematical synthesis and analysis |
| DML-006 | The Conductor | Gameplay-driven music and transitions |
| DML-007 | The Mixing Desk | Spatial audio, dynamics and room effects |
| DML-008 | The Cartridge | Compact soundbanks, SDKs and game integration |

DML-001 and DML-002 are implemented. DML-003 through DML-008 are planned. The [roadmap](ROADMAP.md) gives each mission a playable or audible demonstration.

## Verification

```sh
cargo fmt --all -- --check
cargo test --frozen
cargo build --release --bin demolab --frozen
uv run --offline --no-project python tests/cli.py
uv run --offline --no-project python tools/build.py
bun tests/parity.mjs "$(mktemp -d)/bank"
```

The browser test uses Chrome and Python Playwright. With the dependencies available, run `uv run --no-project --with playwright==1.55.0 python tests/browser.py`. See the [workflow](.github/workflows/check.yml) for the pinned build and test sequence.

Tests cover six reference hashes, aligned stem sums, 1,000 seeded effect replays and 1,000 voice replays, corrupt output, blocked overwrites, invalid JSON Lines records, native/WASM comparisons and real browser downloads. Musical quality and intelligibility still need listening tests.
