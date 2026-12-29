# DML-R011 · The Agent Audio Workbench

Can a game build reproduce a set of sounds delivered by the browser, including the failures? The workbench accepts existing JSON Lines render requests and records which assets succeeded. The CLI can rebuild the delivery from the original jobs on a disconnected machine.

Baseline `46cc90622779f8ca51f6054de587045dc879c10e` after PR #22. Rust compiler `a5fef75dc525e554479beb6bed50cd51c6b2b636`, SDK `ec71f3e`, studio `d1bfd8c`. The renderer, frame clock, recipe schema and DMLB format are unchanged. All measurements below use repository fixtures.

## Build and verify

```sh
cargo build --release --bin demolab --lib --frozen
target/release/demolab preflight examples/bank.jsonl
target/release/demolab batch examples/bank.jsonl --out takes
target/release/demolab verify-batch takes
```

Use a fresh destination. Substitute `-` for the input to read stdin. Without an output directory, batch computes the report in memory. Preflight resolves the plans and checks the selected buses without rendering. A plan can be valid and produce silence or clipping. Check those fields after rendering.

Open **Recipe → Agent Audio Workbench** offline. **Add recipe** queues the JSON currently in the editor under the chosen ID and bus. **Open JSONL** replaces the queue. **Save JSONL** preserves the queue before closing the page. **Build ZIP** uses fixed timestamps and includes the original job text as shown in the editor, report.json and each successful WAV. Extract it and run the same verification command. Browser text inputs normalize line endings to LF, so a CRLF input can acquire a new input hash.

![Offline recipe editor showing the three batch results](agent.png)

## Contract and recovery

The [compiler](../src/agent.rs) accepts 1–32 lines, up to 65,536 UTF-8 bytes and 2,880,000 stereo frames across accepted rows. Each line is a [render request](API.md) with an ID, recipe and optional select. Monitoring and nested batches are excluded. Use 1–40 ASCII letters, digits, underscores or hyphens. Accepted IDs reserve their names case-insensitively to avoid file collisions on extraction. Invalid rows consume neither an ID nor frames. A final newline is optional. Blank lines produce errors. Split larger jobs into independent batches or use the existing streaming `demolab api`.

The JSON operations `preflight` and `batch` take the string field `jsonl`. Wrapping and escaping count toward the existing 65,536-byte request limit. The direct CLI can read a document too large to wrap. The operation name and limits appear in `demolab describe`. The streaming CLI writes only the reply JSON for these operations. Use the dedicated batch command to write the directory.

- A rejected document has `ok: false`. A processed document has `ok: true`. Check `result.failed` and each entry of `result.jobs`. The direct commands return exit 3 for a processed batch with failed rows, including a successful reproduction of a partial delivery. The streaming API uses exit 3 for failed outer requests.
- The `demolab.batch.v1` report records exact input SHA-256, profile, rate, mode, aggregate frames, audio bytes and successful and failed counts. Rows retain one-based line numbers. Errors carry code, path and message. An invalid ID can be null.
- Successful rows record selected bus, frame and event counts and normalized recipe and plan hashes. Compilation adds the full WAV hash, byte offset and length, file name, sample peak, clipped count and silence flag. `same_audio_as` points to the first matching WAV hash. Identical takes still own separate files. Review intentional repeats and silent stems in context.
- Native export writes jobs.jsonl, the WAV files and finally compact report.json. An interrupted write may leave an incomplete directory. Verification reruns the original jobs and checks generated file names and bytes including the exact report. It ignores unrelated files. It never follows file names from a supplied report. These unsigned checks establish reproducibility. Retain a separate trusted hash for approved inputs.

## Embed the compiler

Rust clients call `demolab_core::agent::compile(jsonl, preflight)` or use `demolab_core::handle` with an API request. The typed call returns a Batch with `report` and `audio`. The API places the same bytes in `Reply.wav`. Existing code using exhaustive Request literals needs `jsonl: None`. Prefer `Request::new`. See [Rust examples in tests](../tests/agent.rs).

The [C99 example](../examples/agent.c) accepts one API request on stdin. It sends JSON to stderr and binary data to stdout. Inspect the envelope for application errors. This example’s process status covers I/O.

```sh
cc -std=c99 -Wall -Wextra -Werror -Isdk examples/agent.c -Ltarget/release -ldemolab_core -Wl,-rpath,"$PWD/target/release" -o agent
head -n 1 examples/bank.jsonl | ./agent > confirm.wav 2> response.json
cmp confirm.wav takes/asset-confirm.wav
```

In an extracted Linux bundle, replace both occurrences of `target/release` with `sdk`. Use [dml_agent_input](../sdk/demolab.h) on a single owner thread, copy one request and pass its byte length to dml_agent_run. Copy the returned number of JSON bytes from dml_agent_response. Copy dml_agent_audio_len bytes from dml_agent_audio before the next request. The compiler has a separate buffer from the device SDK. No caller allocation is transferred.

In a JavaScript module with WASM bytes and the job text already in memory, use the [SDK](../sdk/demolab.js).

```js
import {createAgent} from './sdk/demolab.js';
const agent = await createAgent(wasmBytes);
const check = agent.preflight(jobText);
if (!check.ok) throw Error(check.error.message);
if (check.result.failed) console.table(check.result.jobs);
const {json, files} = agent.batch(jobText);
if (!json.ok) throw Error(json.error.message);
for (const row of json.result.jobs) {
  if (row.ok) console.log(row.id, files.get(row.file).length, row.wav_sha256);
  else console.warn(row.line, row.error.path, row.error.message);
}
```

The SDK copies the WASM result before returning views onto its owned audio buffer. Use `agent.request(query)` for individual operations. For raw batch responses, slice each successful WAV at [offset, offset + bytes). The maximum combined output is 11,521,408 bytes including 32 WAV headers. Planning, synthesis, hashing and ZIP creation require additional working memory. Keep synchronous work off the device callback. The studio may pause during long builds.

## Measurements and qualification

| Source | WAVs | Stereo frames | WAV bytes |
| --- | ---: | ---: | ---: |
| [Bank](../examples/bank.jsonl) | 3 | 408096 | 1632516 |
| [Speech](../examples/voice-bank.jsonl) | 3 | 105408 | 421764 |
| [Effects](../examples/noise-bank.jsonl) | 11 | 917760 | 3671524 |

The first fixture’s 1,489-byte report has SHA-256 `d0b11499ee764ed1fda62b0abf342de8b525632fb7f3bcaeb7061c913680892b`. The offline Chrome ZIP was 1,635,067 bytes. Its five extracted files matched native output byte for byte. Individual render replies for the three jobs matched the pre-change baseline. Sample peaks were 16,703, 26,215 and 18,853 with no clipping.

Ubuntu 26.04.1, Ryzen 9 5950X, Rust 1.90.0 release, Chrome 159.0.8154.107, Bun 1.4.5. In a fresh CLI process per operation, send the three-job fixture to `api` 11 times. Time each pipe write through the matching reply line with a monotonic clock. First, warm median and warm maximum were 0.91, 0.16 and 0.24 ms for preflight and 24.09, 20.40 and 23.75 ms for batch. These observations include pipe overhead during concurrent testing and exclude disk export and playback. Standalone HTML grew from 2,405,164 to 2,434,698 bytes, WASM from 1,619,163 to 1,637,122 and Linux CLI from 1,664,744 to 1,684,952.

Run `cargo test --frozen --test agent`, `uv run --no-project python tests/agent.py`, `bun tests/runtime.mjs` and the [browser suite](../tests/browser.py) after building the CLI, library and offline studio. Tests cover size limits, ID collisions, malformed rows, partial recovery, exact audio extraction and changes to inputs, reports and WAVs. Windows and macOS hosts, hardware listening and audio device timing remain untested here.
