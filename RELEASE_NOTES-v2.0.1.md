# Demolab v2.0.1 — THE SOUND OF INDEPENDENCE

[Open the studio](https://qsolkcb.github.io/Demolab/) · [Edit Ion trail](https://qsolkcb.github.io/Demolab/#curve) · [Play Relay Run](https://qsolkcb.github.io/Demolab/#cartridge)

This patch brings the Linux CLI, standalone studio and qualification package together under a single version. It preserves the original synthesis engine, the `demolab.pcm.v1` audio profile, DMLB v1 soundbanks and the existing audio references.

## What changed

- The CLI reports `demolab 2.0.1 demolab.pcm.v1`. Its help banner and the studio title, About panel and offline filename use the version from Cargo.
- The CLI exits cleanly when a pager or another reader closes the pipe for `--help` or `--version` early. Output failures for data commands still count as errors.
- CI checks the CLI output and the browser download name. A stale Pages bundle still fails the byte comparison. CI keeps the candidate HTML for one day to help reproduce the difference.
- The original [v2.0.0 tag](https://github.com/QSOLKCB/Demolab/releases/tag/v2.0.0) remains at `33cb909`. Its CLI reported 0.9.0. [PR #25](https://github.com/QSOLKCB/Demolab/pull/25) corrected that metadata on main. This patch gives the corrected package its own version.

## Verify the files

Save all four release files in a fresh directory. On Linux, run the checksum command first. Expect three OK results before extracting or running the downloads.

```sh
sha256sum --check SHA256SUMS
```

Open **Demolab-v2.0.1.html** directly for the offline studio. To run the Linux x86-64 CLI and check the evidence, use these commands from the download directory.

```sh
tar -xzf Demolab-v2.0.1-linux-x86_64.tar.gz
unzip -q Demolab-v2.0.1-qualification.zip -d qualification
cmp Demolab-v2.0.1.html Demolab/index.html
cd Demolab
./demolab --version
./demolab render examples/orbit.json --out ion-trail
./demolab verify ion-trail
python3 tools/qualify.py --verify ../qualification
```

The CLI bundle includes the SDKs, examples, studio, six-sound Relay Run cartridge and verification tools. The qualification ZIP contains the complete evidence tree and its own internal `SHA256SUMS`. Keep both manifests in their respective directories.

## Listen and compare

Open `qualification/listening/index.html` at low volume. The eleven randomised A/B pairs include two identical controls. Export listening notes outside the verified directory. The qualification tools compare 594 fixed reference files across eleven refinements. Timings in `observations.json` describe the build host.

Physical listening, device interruption recovery, latency and underruns under load remain open. Windows and macOS CI cover native test subsets. The prebuilt CLI targets Linux x86-64.

[Qualification guide](https://github.com/QSOLKCB/Demolab/blob/main/docs/QUALIFICATION.md) · [Roadmap](https://github.com/QSOLKCB/Demolab/blob/main/ROADMAP.md) · [Source and licence](https://github.com/QSOLKCB/Demolab)

QSOL-IMC · Trent Slade · Apache 2.0
