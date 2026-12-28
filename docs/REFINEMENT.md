# DML-R001 · Between the Revs

## Starting audit

Synced main at `d3b623503b255aef8a95f87e914ae95a2a002936`. Only README and ROADMAP differ from tag v0.9.0 (`eab6966f6b700ee472c9a9c8ec29489d184dd9aa`). No release or profile change.

Before changing Rust, froze [Engine loop](../examples/engine.json) with seed 1983, variation 0, gain 80, 96,000 frames. Only throttle varied.

| % | Absolute peak | WAV SHA-256 |
|---|---:|---|
|0|12610|`9b4ddd1ae109c81759d21cb817637d4579ea7ba9da463146ebbe5a7804718eb8`|
|40|15601|`30a8a9371f39cbbee8ece98236f9bbaab2683c83352488f8358d8f44d7fc6887`|
|100|19136|`6f98242108ee39e4f42a25d44779a8dec87bf0329bceefcde4fa8ad943a250c6`|

**Reproduction and cause.** Repeating 40% gives |Δ| of 189 and 199 against neighbouring maxima of 385 and 400. Replace the suffix at frame 24000 (64 into a 128-frame block) with the same absolute frames of 100%. Instead of continuing from the current phase, the new loop evaluates a different cycle count from frame zero. Steps rise to 4336 and 4003 against 934 and 924. These are PCM observations. No listener verdict.

**Relay Run.** Six assets, 2008 bytes packed, 1704768 bytes decoded. Bank `2f6e985f9c002457a48e35f0de16b888bff2dcc5509fe5726e942c598bdf045b`. The 28 events span a 768-tick capture (614400 frames, 12.8 seconds). WAV `21f3ad034ebf5d075f4291f257d05522e09a6b823e4db67e06cc61e86f0fb9de`, 2457644 bytes, peak 20968, zero clips. Reproduced before editing.

| Mission | Inspection and constraints |
|---|---|
|001|model.rs bounds aggregate voice work. dsp.rs uses integer envelopes, linear pan, stem then master saturation. A stem can clip even when the master cancels. main.rs and wasm.rs dispatch to the same compiler. Copy WASM results before another request.|
|002|factory.rs tracks excitation and formants across segments. Legacy voice.rs remains separate. Phone boundary intelligibility requires listening.|
|003|foundry.rs uses exact whole-loop cycle counts, Q16 phase and seeded interpolated noise. Integer Hz truncation precedes nearest-cycle rounding. Parabolic and triangle harmonics are unbandlimited. Custom motor layers at 16 kHz can fold the second and third harmonics.|
|004|tracker.rs interpolates a 16-point table with 16 fractional bits. Interpolation alone cannot remove above-Nyquist content. Check cuts separately from row fades.|
|005 and 005A|spectral.rs compiles mapped notes, edition.rs preserves edit history. inspect.rs measures stereo power without mono cancellation. Keep source edits separate from engine events.|
|006|conductor.rs keeps notes running behind quantized level changes. Reuse the principle of preserving state, without imposing a row grid on the motor.|
|007|mixer.rs uses bounded integer poles, delayed crossfeed, distance gain, filtered returns and dynamics. Spatial interpolation changes delay. It does not model a complete Doppler path. Monitor mono and DC before proposing filters.|
|008|cartridge.rs verifies recipes and PCM before playback. Play replaces a fixed slot immediately. Set changes gain and pan without restarting. Control parsing and queue preparation can allocate. Successful pulls use prepared storage. game_abi.rs shares the C99 and WASM device. web/cartridge.js schedules about four ticks ahead, cancels on hide. web/desk.js pre-renders buffers. Device resampling and late timers remain outside saved PCM.|

## Related source inspection

Read-only local QSOLKCB checkouts by QSOL-IMC and respective contributors. Apache-2.0 except SPECTRAL (MIT, Trent Slade). No code, patches or recordings copied or modified from these sources.

| Repository and revision | File | Integration observation |
|---|---|---|
|VANILLAJS `ce4dbdf87586abd0bf74005e687de9568bb7d53a`|modules/chip-audio/index.js, api/audio/index.js|CHIP-AUDIO-001 indexes PCM by sample. Soundtrack resync separates device time from ticks.|
|GameTricks `9a8d2742f16c91d1fa16cfec4a841f9ff1184f81`|src/app.js|Frame seek controls. No audio implementation found in tracked source search.|
|2DLab `9a14a1ea246cd2029a80756ff2ab83617852b3a4`|src/app.mjs|Simulation events trigger gesture-enabled sound.|
|3DLab `8a10591297df119e1b2c1824e6af903c1ef55577`|site/src/audio.js|Embeds Demolab and supplies static throttle. Older embedded modules need updating before using traces.|
|RailShooterLab `f3cfdb8e45644ef490a27aa9febc0728641d1df0`|site/src/audio.js|Triggered tones with exponential releases.|
|Outruin3D `45e51d7d9cab14cd90cfb1d0f5726ab7b9a0826e`|src/audio.js|Gear and speed drive rate, gas affects blend, wind and slip have distinct loops. Gain and rate use 55 and 46 ms time constants.|
|PhaseOne `ef4878c1a17a3562379dc45ac30e4d7e9429f608`|src/web/sound.js|Persistent wind with smoothed level.|
|BlackSector `6dc9d1eb3ccb7d05cc3de028a9505c9271a73c27`|src/app.js|Authoritative shot events select weapon tones.|
|Vehicular-Warfare `1c1085ba2edae2e78cb77f67794c1e110da3e08c`|game/vehicle-audio.js|Continuous motor frequency follows speed with a 120 ms time constant.|
|CorpoWars3d `5701949e4ef7047b715db808b777450c3bf49d53`|src/audio.js|Separate music gain and transient envelopes.|
|SPECTRAL `e3d6ae585be96d6f1cd5ca772d66c80f6b1e4843`|APP/js/audio/dsp.js|Strict integer phase steps and PCM conversion separate from float synthesis.|

**Build reproducibility.** First local rebuild yielded 1926149 HTML bytes instead of 1926181. Rust embeds dependency paths in WASM, including the Cargo home. With Rust 1.90.0 and the standard crates.io cache, running `RUSTFLAGS="--remap-path-prefix=$HOME/.cargo=/home/runner/.cargo" uv run --no-project python tools/build.py` then `cmp dist/index.html index.html` reproduced the original exactly. Use the same prefix for local Pages builds. CI already builds under /home/runner. Baseline module 1295175 bytes, Linux CLI 1404288 bytes.
