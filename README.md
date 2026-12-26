# Demolab

**DML-001 · THE SOUND ENGINE** · QSOL-IMC · [Apache 2.0](LICENSE)

Write a game sound as JSON, listen to it in an offline browser studio and render it again from the command line. The native CLI and WebAssembly studio compile the same Rust code. One stereo frame is 1/48,000 second. One game tick at 60 Hz is exactly 800 frames.

[Agent guide](AGENTS.md) · [JSON API](docs/API.md) · [Recipe schema](recipe.schema.json) · [Examples](examples/) · [Roadmap](ROADMAP.md) · [Source notes](NOTICE)

![Demolab running Relay station in Chrome. Three aligned waveforms show radio speech, a lock sequence and a four-part demoscene score.](docs/studio.jpg)

## Try the studio

Download **Demolab-studio** from a passing [Sound engine run](https://github.com/QSOLKCB/Demolab/actions/workflows/check.yml), extract it and open `index.html`. The single file includes the WASM module. It works offline without a server, build tools, accounts or a model.

1. Press **Play mix** in **Relay station**. Click the timeline to seek. Pin A, change the speech pitch from 119 to 120 Hz and look for the first difference at frame **31,220**. Restore A to undo the experiment.
2. Choose **Highway pursuit**, solo Music and switch **Arp** off. The 160 BPM score continues on the same timeline. **Export WAV** saves the selected bus. Click Solo again for the mix.
3. Open **Recipe** to exchange editable JSON with an agent. Select **Save plan** to inspect the resolved notes and speech phones. **Verify replay** compares every byte of a second WASM render. Save your edits before closing the tab.

| Scene | Duration | Try changing |
| --- | ---: | --- |
| [Relay station](examples/relay.json) | 8 s | The callout and lock timing |
| [Highway pursuit](examples/pursuit.json) | 6 s | The siren tone and four music parts |
| [Orbital sprint](examples/orbital.json) | 5⅓ s | The 180 BPM score seed |
| [Launch bay](examples/launch.json) | 6⅔ s | The countdown and ignition cue |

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

## What DML-001 covers

- Mechanical English speech using a small pronunciation dictionary, voiced formants and seeded consonants. Unknown words use approximate letter rules.
- Eight effects covering laser, explosion, pickup, patrol siren, lock, ignition, hit and jump.
- Demoscene, industrial, drift and disco score generators with independent bass, lead, arpeggio and drum switches. An optional 16-step lead overrides the generated melody.
- Up to 32 cues, 30 seconds of stereo PCM16 and 180 seconds of aggregate event work per recipe. This is an offline asset compiler. Streaming, long arrangements and spatial processing are future missions.

The project builds on ideas from Circuit Overdrive, Gmakyr, VANILLAJS and SPECTRAL. The original JavaScript Soundcheck study has a separate format. The new Rust renderer uses integer audio arithmetic and the profile `demolab.pcm.v1`. Its WAVs have new reference hashes. Device playback and resampling can vary.

## Missions

| Mission | Workshop | Goal |
| --- | --- | --- |
| DML-000 | The Soundcheck | Original JavaScript listening study |
| DML-001 | **The Sound Engine** | Current Rust core, CLI, API and WASM studio |
| DML-002 | The Voice Factory | Editable phonemes, accents, callouts and battle cries |
| DML-003 | The Noise Foundry | Layered effects, vehicles and environments |
| DML-004 | The Demoscene | Tracker patterns and custom instruments |
| DML-005 | The Spectral Engine | Mathematical synthesis and analysis |
| DML-006 | The Conductor | Gameplay-driven music and transitions |
| DML-007 | The Mixing Desk | Spatial audio, dynamics and room effects |
| DML-008 | The Cartridge | Compact soundbanks, SDKs and game integration |

DML-002 through DML-008 are planned. The [roadmap](ROADMAP.md) gives each mission a playable or audible demonstration.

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

Tests cover four reference hashes, aligned stem sums, 1,000 short seeded replays, corrupt output, blocked overwrites, invalid JSON Lines records, native/WASM comparisons and real browser downloads. Musical quality and intelligibility still need listening tests.
