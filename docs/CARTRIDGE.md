# DML-008 · The Cartridge

A bank contains recipes, stable asset IDs and expected WAV hashes. Build it once, load it before a level starts, and queue commands on a 48,000 Hz stereo frame clock. Each device holds up to 16 live voices. Its Rust mixer pulls any block size from 1 to 4,096 frames without allocating on a successful pull.

The [qualification report](QUALIFICATION.md) covers allocation instrumentation, offline block timings and interrupted browser playback. Run `cartridge_bench --json` for machine-readable observations. Device latency and hardware underruns require separate measurement.

## First run

```sh
demolab pack examples/relay-bank.json --out game.dmlb
demolab bank game.dmlb
demolab unpack game.dmlb > recovered.json
demolab pack recovered.json --out second.dmlb
cmp game.dmlb second.dmlb
demolab replay game.dmlb examples/relay-events.json --block 128 --out run.wav
demolab replay second.dmlb examples/relay-events.json --block 317
```

Files are created exclusively. Use a fresh path on another run. `bank` verifies the header, contents and each rendered clip. `unpack` requires a valid bank and prints its normalized manifest. The second replay reports the same WAV hash without writing a file.

| Relay Run reference | Value |
| --- | --- |
| Bank | 2,008 bytes, six assets |
| Decoded payload | 1,704,768 bytes of interleaved PCM16, plus runtime and synthesis working memory |
| Bank SHA-256 | `2f6e985f9c002457a48e35f0de16b888bff2dcc5509fe5726e942c598bdf045b` |
| Demo | 28 events, 768 game ticks, 614,400 stereo frames, 12.8 s |
| WAV SHA-256 | `21f3ad034ebf5d075f4291f257d05522e09a6b823e4db67e06cc61e86f0fb9de` |
| Raw PCM SHA-256 | `4dbdab3942c230d8f0555fdf45cee2c49070b9ebae01fb965ac1254baaa35a67` |
| Peak and clipping | 20,968 PCM counts and zero clipped samples |

Bank size excludes the shared engine. The ratio compares the compact instructions with the resulting PCM for this bank. Arbitrary recorded audio is outside this format. The renderer prepares clips once on load, so budget CPU and temporary memory for that step.

## Drive the same course in two hosts

In [Cartridge](https://qsolkcb.github.io/Demolab/#cartridge), choose **Play demo** to hear the reference run or **Drive** for live input. A, S and D choose left, middle and right. Arrow keys and touch are available. Toggle between the overhead and perspective views. Choose **Save JSON** to keep the commands from a completed or stopped run. **Open log** verifies the bank hash. **Run WAV** renders the saved commands through the SDK.

[Native Relay Run](../examples/relay_run.rs) uses the Rust SDK. The terminal displays an overhead lane grid. Output is raw PCM16LE on stdout. On Linux with ALSA utilities, use the following commands inside the extracted Linux bundle.

```sh
./relay_run relay.dmlb --log drive.json | aplay -q -t raw -f S16_LE -c 2 -r 48000
./demolab replay relay.dmlb drive.json --out drive.wav
```

Type A, S or D and press Enter to steer. A star marks the cell. X marks a barrier. The native game keeps terminal input in standard line mode. Run the automated drive without an audio device using `./relay_run relay.dmlb --demo --log auto.json > auto.pcm`. It uses [the same course and input trace](../examples/relay-course.json) as the browser, including two missed gates. The [reference log](../examples/relay-events.json) records audio commands, so other games can play it without the course simulation.

## Make a bank

Start with the [manifest schema](../bank.schema.json). Each asset contains a complete [recipe](../recipe.schema.json). The optional `select` prints a specific stem using all mixer inputs. The default is `mix`. Set `looped` to true for whole-clip looping. The default is a one-shot. The player concatenates whole prepared clips at their exact boundaries. Check the seam, including any reverb tail, before approving a loop.

```json
{
  "format": "demolab.bank.v1",
  "name": "Door",
  "assets": [
    {
      "id": "unlock",
      "recipe": {
        "format": "demolab.v1",
        "name": "Latch",
        "cues": [{"id":"latch","sound":{"kind":"sfx","patch":"lock","duration_ms":200}}]
      }
    }
  ]
}
```

The bank admits 1–32 assets. IDs contain 1–40 ASCII letters, digits, hyphens or underscores and must be unique. The compiler sorts them by ID and materializes recipe defaults. The decoded budget is 2,880,000 stereo frames across the bank, including explicit padding. The ordinary 30-second per-recipe limit still applies. The entire binary must fit in 65,536 bytes.

In the studio, **Use take only** replaces the bank with the current mix or solo selection. **+ Studio take** appends an asset under a fresh ID. Select an asset to audition it for one pass. **Edit selected take in Studio** opens its recipe. Save the bank before resetting or importing another one. To replace an existing ID, edit the exported manifest and reopen it. The demo game needs the six named assets in the [stock manifest](../examples/relay-bank.json) to play. Other banks support auditions, log playback and WAV export.

## Inspect storage and slot use

The studio shows unique clips versus asset count, stored PCM, logical PCM and the bytes saved. The arrow from an ID to its PCM source indicates shared samples. Each ID retains its loop flag, selection and recipe. Choose **Check voices** to pull the current log silently. The history samples active slots at up to 96 intervals, after all frames in each interval. A short effect can start and end between snapshots. The exact peak counts occupancy after each command, including same-frame actions. Select a bar to inspect its frame, bitmask and remaining queue. **Report JSON** includes the bank report, log, snapshots and final statistics.

For the smallest v1 bank, reference the same ID in several plays when the recipe, selection and loop policy are identical. Shared PCM saves decoded storage while separate manifest entries still consume file space and count against the logical frame budget. See [the measurements](CARTRIDGE-REFINERY.md).

## Version 1 layout

All integers are unsigned little-endian. The hash table contains raw digest bytes. The bank digest in a log covers the entire file.

| Offset | Bytes | Field |
| ---: | ---: | --- |
| 0 | 4 | ASCII `DMLB` |
| 4 | 2 | Version 1 |
| 6 | 2 | Asset count N |
| 8 | 4 | Sample rate 48,000 |
| 12 | 4 | Payload length P |
| 16 | 32 | SHA-256 of the P payload bytes |
| 48 | P − 32N | UTF-8 compact normalized manifest in Rust serialization order |
| 48 + P − 32N | 32N | One SHA-256 per complete rendered WAV, in asset order |

The decoder checks exact size, magic, version, count, sample rate and checksum. It rebuilds the bank from its manifest and requires byte equality, including all expected WAV hashes. Unknown versions and renderer drift fail loading. Preserve the matching engine and original manifest for long-lived assets. These hashes check integrity. They do not authenticate a publisher. Compare the file hash against a trusted release record before distribution.

## Runtime commands

The [event schema](../events.schema.json) describes recorded logs. Set `format` to `demolab.events.v1`, `bank_sha256` to the loaded bank hash and `frames` to the exact number of frames to output. Put commands in `events` in nondecreasing frame order. A 60 Hz tick is 800 frames.

```json
{"frame":800,"command":{"op":"play","slot":3,"asset":"cell","gain":75,"pan":-20}}
```

| Command | Effect before mixing its frame |
| --- | --- |
| `play` | Start asset at offset zero. Replace any voice on that slot. Gain defaults to 100 and pan to 0. |
| `set` | Set both gain and pan on an active slot without rewinding it. An empty slot stays empty. |
| `stop` | Silence one slot. |
| `stop_all` | Silence all voices. Later queued commands still run. |

Use slots 0–15. Gain is 0–100 percent. Pan is −100 to 100 and attenuates the opposite channel. The mixer sums voices in a wider integer and saturates each output sample to PCM16. There is no automatic voice stealing, fade or runtime normalization. Reserve headroom for overlapping voices.

A rejected command leaves the queue intact. Commands for one frame execute in submission order. Each device can have up to 1,024 pending events. Live calls may keep queuing beyond the 30-second log limit. The next frame must be at least the current cursor and at least the last queued frame. Recorded logs support up to 1,024 events and 1–1,440,000 frames with every event strictly before the end. A successful `schedule` resets the player and installs the validated queue. A failed schedule or load preserves playback. Pull exactly the recorded duration for replay. A scheduled device can continue beyond the capture and still play loops until stopped.

Keep each JSON request including its envelope within 65,536 bytes. JSON Lines `pack` takes a manifest and returns `bank_hex` plus the size and hash report. `replay` takes the manifest, log and optional `block` (default 512). Reports include the hash of the normalized log, including materialized play defaults. See [API details](API.md#runtime-and-cartridge-operations).

## Rust SDK

Use a local Cargo path dependency on package `demolab`, whose library is `demolab_core`. For example, use `demolab_core = { package = "demolab", path = "../Demolab" }` in your game’s dependencies.

```rust
use demolab_core::cartridge::{Bank, Command, Event, Runtime};

fn first_tick(bytes: &[u8]) -> demolab_core::Result<[i16; 1600]> {
    let mut player = Runtime::new(Bank::load(bytes)?);
    player.queue(&Event {
        frame: 0,
        command: Command::Play { slot: 0, asset: "motor".into(), gain: 60, pan: 0 },
    })?;
    let mut pcm = [0i16; 1600];
    player.pull(&mut pcm)?;
    Ok(pcm)
}
```

Retain the runtime across callbacks in a game. Queue events at a safe boundary. The Rust player owns its state, so independent players can run on different threads. `Runtime::frame()` returns the next stereo frame. `stats()` returns active voices, queue depth, peak and clip count since reset. Keep control parsing, validation and statistics off hard real-time callback paths.

Rust hosts can call `Runtime::from_shared(Arc::clone(&bank))` with a `std::sync::Arc<Bank>` to give multiple players independent queues and clocks over the same immutable bank. Create and drop players outside the audio callback.

## Queue a page or request a slot

Use the R009 library and SDK together. Older ABI v1 binaries support the original calls. New device requests go through `dml_send` and preserve ABI version 1.

```jsonl
{"op":"queue_batch","events":[{"frame":0,"command":{"op":"play","asset":"motor","slot":0,"gain":35}},{"frame":800,"command":{"op":"set","slot":0,"gain":42,"pan":10}}]}
{"op":"queue_auto","frame":800,"asset":"cell","gain":40,"pan":0}
```

On a reset Relay Run device this assigns the cell to slot 1. The response result is the explicit v1 event. Record it once. The call has already queued it. Use Rust `queue_auto(frame, asset, gain, pan)` or JS `queueAuto(frame, asset, gain, pan)`. All four JSON control fields are required. JS defaults gain to 100 and pan to zero. The allocator picks the lowest slot free after all earlier queued commands, including those at the same frame. It accounts for one-shot completion. Loops and zero-gain voices keep their slots. Exhaustion fails without stealing. Later explicit plays still replace a slot.

Pass ordered slices to Rust `queue_batch(&events)` or arrays to JS `queueBatch(events)`. A page appends to the current device clock and returns success in Rust or statistics through the device ABI. A rejected page queues nothing. Use `queue_free` and the 65,536-byte request limit to size each submission. Queue changes before pulling their frames. For long runs refill at control boundaries and keep each recorded log within the original limits. Submission order across pages matters. A successful schedule replaces pending pages.

Statistics include `active_mask` (bit 0 for slot 0), `max_active`, `replacements` (play over an occupied slot) and `queue_free`. Reset and successful schedule clear the counters. Commands waiting at the cursor apply on the next pull.

## JavaScript and WASM SDK

Use [the ES module](../sdk/demolab.js) with the compiled WASM bytes. No package manager or server is required when the files are embedded. A browser game can supply its own loading mechanism.

```js
import {createCartridge} from './sdk/demolab.js';

const device = await createCartridge(wasmBytes);
const report = device.load(bankBytes); // Uint8Array
device.queue({frame:0, command:{op:'play', slot:0, asset:'motor'}});
const pcm = new Int16Array(1600);
device.pull(800, pcm);
```

`pack(manifest)` returns bank bytes. `load(bytes)` returns the verified report and normalized manifest. `pull(frames)` returns a copied Int16Array or fills a provided array of exactly twice that length. Each call to `createCartridge` uses a fresh WASM instance. The API also exposes `schedule(log)`, `stats()`, `reset()` and `unload()`. The [browser example](../web/cartridge.js) queues a short lookahead and sends the resulting samples to Web Audio. Device scheduling and resampling vary by host. The logged PCM is the replay reference.

## C99 SDK

Use [demolab.h](../sdk/demolab.h) with `libdemolab_core.so`. Call `dml_version()` and require 1. Each native owner thread has one device. Use all of its calls on that thread. Copy at most 65,536 bytes to `dml_input()`. Submit a binary bank with `dml_load(length)` or a UTF-8 control request with `dml_send(length)`. Both return the exact JSON byte count at `dml_response()`. Check the `ok` field and consume the reply before the next submission. The buffer has no trailing NUL.

Alongside the R009 extensions, control requests use `op` values `pack` with `manifest`, `queue` with `event`, `schedule` with `log`, `reset` or `stats`. `dml_pull(frames)` returns a borrowed stereo pointer valid until the next pull on this thread. An unloaded device or invalid count returns NULL. Never free pointers owned by the device. `dml_unload()` drops the prepared bank and queue. See [the C host test](../tests/device.c) for a complete loader and playback loop.

```sh
cargo build --release --lib --frozen
cc -std=c99 -Isdk tests/device.c -Ltarget/release -ldemolab_core \
  -Wl,-rpath,"$PWD/target/release" -o target/device
target/device game.dmlb examples/relay-events.json > c.pcm
```

The test host uses the reference duration and writes host-endian signed samples. The packaged Linux x86-64 build is little-endian.

## Continuous engine control

At 48 kHz use 800 stereo frames per 60 Hz tick or 400 per 120 Hz tick. [Relay edges](../examples/relay-edges.json) uses the original bank and deliberately changes slots at 127, 128, 129 and the final frame 318.

For C99 and WASM, render [a recorded engine trace](../examples/revs.json) into an asset with the updated compiler and load it with the matching runtime. Keep moving takes one-shot unless the seam has been tested. DMLB v1 commands and the C99 ABI are unchanged. They cannot change the synthesis rate of a prepared clip.

Rust hosts can also use a dry voice alongside the cartridge. Prepare the plan outside the callback. Use an empty points array for live-only input. Apply changes before generating the target frame and record each change for offline replay.

```rust
let plan = demolab_core::plan(&recipe)?;
let mut motor = plan.engine_voice("motor").unwrap();
assert!(motor.control(75, Some(90)));
let [left, right] = motor.next_frame();
```

Start the voice at the cue offset. It includes gain and pan and returns unclamped i32 PCM counts before spatial and bus processing. Accumulate in a wide bus and saturate once. The host owns stopping and release. The last target persists past the cue duration. At coincident frames the saved point wins. Invalid controls return false. Existing Rust struct literals for Noise need `drive: None`.

## Propagated assets

The [3D path](MIXER.md#3d-propagation) is printed into prepared stereo PCM. Use the matching renderer when loading the bank. Schedule play at emission time and check `plan` for listener arrival and decoded length. Delays count toward the bank frame budget. Recheck any loop seam. C99 and WASM slot pan and gain still operate on the prepared signal. There is no listener command or DMLB layout change.
