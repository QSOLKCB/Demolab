# DML-R010 · The Sound Designer

How much can we change a material while keeping the timing of every strike fixed? In **Dockyard at dusk**, select the roof, isolate its first layer and move hardness from 0 to 100. The same hailstones hit the roof at the same frames. The higher resonance takes a larger share of the signal. Click an onset bar to inspect that interval.

![Dockyard in Noise Foundry with strike controls and onset distribution](designer.png)

Built on `a15ae17a4df1c488b1b60273304dfaeb9cd20cb8` with renderer commit `a3c62b9e8c4308195a0b5dfdfc204862a135d893`. All effects are original procedural designs in [Noise Foundry](NOISE.md). They use the existing Rust sine oscillator, engine controls and cartridge mixer. No external samples or new dependencies.

## Reproduce the experiment

From the checkout, use a fresh output directory.

```sh
cargo build --release --bin demolab --lib --frozen
target/release/demolab new dockyard
target/release/demolab plan examples/dockyard.json
uv run --no-project python tools/designer.py out/R010
(cd out/R010 && sha256sum -c SHA256SUMS)
target/release/demolab replay out/R010/dockyard.dmlb out/R010/events.json --block 317
```

[Dockyard](../examples/dockyard.json) uses seed 1010. Two six-second beds cover the roof and reactor. Snow and water footsteps lead into a press hit and glass break. A turbine accelerates under independent load control with a 50 ms ramp and a mid-block update at frame 153617. Use the layer editor to change individual strikes as a group. Change variation to redraw their placement.

The [generator](../tools/designer.py) verifies 16 renders and saves recipes, spectra, receipts, measurements and checksums. Its 7,101-byte DMLB contains 16 assets with 9,264,000 bytes of decoded PCM. Playing only the seven isolated scene cues from their original offsets in separate slots reproduces the 288,000-frame stereo mix exactly at block sizes 1, 64, 127, 128, 256, 317, 512, 1024 and 4096. This equality depends on the chosen mix and levels. Shared nonlinear processing can change a sum of stems.

| Artifact | SHA-256 |
| --- | --- |
| Bank | `54316aab3862bb3e6ca33b4ebadbb65cfce96aadc8543d8509abbcbd17694bf6` |
| Dockyard WAV | `fd77989448e5213fa448b0e99c8a7c14fc60b16cbe766fdc01cc07d78f1d4ac0` |

## Synthesis and limits

[Particle planning and rendering](../src/foundry/particles.rs) use the existing layer seed. For N frames, round density × N / 48000 to the nearest integer C with a minimum of one and at most 1,152 strikes. Cell i begins at floor(iN/C). Scatter delays each onset by up to half a cell and detunes the interpolated onset frequency by up to ±50%. At zero scatter, strength still varies from 55 to 100%.

Life is the minimum of decay in frames, N and twice floor(N/C). Some initial preset decays exceeded this limit and produced identical results over part of the dial. The revised presets fit the bound and the UI shows the effective length. Only the current and two preceding cells can contribute. Loops wrap the search and ages across the seam. Hits exclude future cells. Strike storage is allocated during planning. The plan summarizes onsets in 48 equal bins.

Each strike mixes Q32 sine modes at f and floor(2.71f), assigning hardness / 200 to the second. Each mode fades linearly from 20 to 24 kHz accounting for spatial pitch scaling. This guard cannot remove all modulation sidebands. A Q10 linear rise over a quarter lifetime capped at 48 frames multiplies a squared decay. Integer accumulation halves the sum and clamps to ±32767 before the usual layer processing.

Particles require steady layers without a drive trace. Use separate cues for the changing motor and the surrounding texture. Earlier recipes retain their defaults and no cartridge or SDK wire format changes. Rust callers constructing Layer literals must add `particles: None` and exhaustive enum matches must cover the new variants.

## Automated measurements

Raw 48 kHz stereo PCM16. Seam entries compare the absolute last-to-first step with the largest nearby step within 240 frames in each channel. Dashes mark one-shot or nonperiodic takes. The [spectrum](SPECTRAL.md) uses stereo power with a periodic Hann window and 4,096-point FFT at 11.71875 Hz spacing. Whole-render centroids summarize energy distribution and can obscure brief details.

| Take | Sample peak | RMS | Centroid Hz | Left step / nearby | Right step / nearby |
| --- | ---: | ---: | ---: | ---: | ---: |
| Soft | 6233 | 1330.80 | 797.735 | 239 / 380 | 88 / 141 |
| Hard | 5861 | 941.28 | 1480.309 | 230 / 701 | 85 / 258 |
| Rain | 19543 | 3624.03 | 1414.557 | 954 / 2040 | 435 / 2448 |
| Hail | 13569 | 2844.19 | 1212.919 | 59 / 1561 | 290 / 2167 |
| Impact | 25194 | 3853.68 | 372.710 | — | — |
| Shatter | 18922 | 2060.64 | 2791.141 | — | — |
| Engine | 16977 | 6502.50 | 168.041 | 215 / 344 | 226 / 357 |
| Turbine | 14856 | 4205.63 | 679.956 | 60 / 1305 | 116 / 1198 |
| Dockyard | 17073 | 2573.51 | 630.528 | — | — |

Only soft and hard isolate a single control. Both use the first roof layer at 47 strikes/s for four seconds, scatter 93, decay 34 ms and cue gain 50. Other pairs change multiple settings including duration for impact and shatter. All 16 takes had zero clipped samples. Dockyard begins at (654, 494) and ends at (2262, 1866). Fade the edges for standalone playback of the scene and driven launch. Use the separate periodic beds for looping.

The Rust reference test compares selected frames in 1,000 seeded cases against summing every strike using floating sine with a tolerance under 50 PCM counts. Separate tests cover periodic boundaries, high modes and exact live versus recorded turbine replay. The variation sweep retains 6,500 existing takes and adds 1,000 for the new designs.

## Local cost

Ubuntu 26.04.1, Ryzen 9 5950X, Rust 1.90.0 release, Bun 1.4.5 and Chrome 159.0.8154.107. One CLI process per frozen recipe with 11 sequential JSON Lines render requests including pipe transfer, planning and hashing without WAV export. Other tests ran concurrently. Times in ms include the first request and median and maximum of the remaining ten.

| Take | First | Warm median | Warm maximum |
| --- | ---: | ---: | ---: |
| Rain, 4 s | 16.09 | 14.30 | 15.44 |
| Hail, 4 s | 24.38 | 21.28 | 21.44 |
| Dockyard, 6 s | 105.16 | 103.04 | 106.74 |

These offline measurements leave device callback deadlines untested. Standalone HTML grew from 2,373,845 to 2,405,164 bytes, WASM from 1,597,960 to 1,619,163 and Linux CLI from 1,641,640 to 1,664,744.

## Listening pending

Start at low device volume with the `-quiet.wav` copies. Each pair targets 15% of its lower whole-take RMS by attenuation. Perceived loudness may differ. Alternate order and record device, volume and preference in listening.txt. Compare material identity, repeated seams, response delay, masking of the steps, stereo placement and fatigue. Sample steps alone cannot establish an audible click. Physical playback remains unverified.
