"""R007 adaptive score comparisons and cartridge replay. No playback."""
from copy import deepcopy
import hashlib
import json
from pathlib import Path
import sys

from revs import cli, join, pcm, read, rms, save


def build(root):
    root.mkdir(parents=True)
    report = {}

    song = read("examples/living.json")
    trace = song["cues"][0]["sound"]["trace"]
    (root / "trace.json").write_text(json.dumps(trace, indent=2))
    takes = {}
    for name in ("classic", "smooth", "held", "living", "short", "cut", "bar"):
        recipe = deepcopy(song)
        sound = recipe["cues"][0]["sound"]
        mix = sound["living"]
        if name == "classic":
            del sound["living"]
        if name in ("smooth", "held"):
            mix.update(duck=0, stinger_gain=100)
        if name == "smooth":
            mix["hysteresis"] = 0
        if name in ("short", "cut"):
            sound["fade_rows"] = int(name == "short")
        if name == "bar":
            sound["grid"] = "bar"
        dest = root / name
        frozen = cli("freeze", "-", recipe=recipe)
        run = cli("conduct", "-", recipe=frozen)["result"]["schedules"][0]["schedule"]
        decisions = run["decisions"]
        assert len(decisions) == len(set(d["at"] for d in decisions))
        if name == "living":
            assert run["schedule_sha256"] == "44ad605fd43b47dc0c6308f4d54e320b085a9ccc8a54af1acade10bc53ef1064"
        cli("render", "-", "--out", dest, recipe=frozen)
        cli("verify", dest)
        receipt = read(dest / "receipt.json")["files"]["mix.wav"]
        assert receipt["peak"] and not receipt["clipped"], name
        samples = takes[name] = pcm(dest / "mix.wav")
        spectrum = cli("inspect", "-", recipe=recipe)["result"]["spectrum"]
        (dest / "spectrum.json").write_text(json.dumps(spectrum))
        channels = samples[::2], samples[1::2]
        boundaries = [dict(at=d["at"], channels=[join(ch, d["at"]) for ch in channels])
                      for d in decisions[1:]]
        delays = [at-t["tick"]*800 for t, at in zip(trace, run["targets"]) if at is not None]
        first = next((i//2 for i, (x,y) in enumerate(zip(takes["classic"], samples)) if x != y), None)
        report[name] = dict(receipt, frames=len(samples)//2, rms=rms(samples), boundaries=boundaries,
                            changes=sum(a["state"] != b["state"] for a,b in zip(decisions, decisions[1:])),
                            stingers=sum(bool(d["stinger"]) for d in decisions),
                            deadline_delays=delays, first_difference=first,
                            centroid_millihz=spectrum["centroid_millihz"])
    assert report["living"]["sha256"] == "0793e79e42c64f6a6f6c58afe9fa11abfcbc3654b7d031eb6fb66674b1f4c96d"
    assert [report[k]["changes"] for k in ("classic", "smooth", "held", "living")] == [8, 8, 6, 6]
    assert report["living"]["stingers"] == 4 and report["bar"]["stingers"] == 3
    gain = .15 * min(map(rms, takes.values()))
    for name, samples in takes.items():
        scale = gain / rms(samples)
        save(root / (name+"-quiet.wav"), (round(v * scale) for v in samples))

    manifest = dict(format="demolab.bank.v1", name="Signal crossing",
                    assets=[dict(id="score", recipe=song)])
    bank = root / "score.dmlb"
    cli("pack", "-", "--out", bank, recipe=manifest)
    log = dict(format="demolab.events.v1", bank_sha256=hashlib.sha256(bank.read_bytes()).hexdigest(),
               frames=report["living"]["frames"],
               events=[dict(frame=0, command=dict(op="play", slot=0, asset="score"))])
    (root / "events.json").write_text(json.dumps(log, indent=2))
    for block in (1, 64, 127, 128, 256, 317, 512, 1024):
        replay = cli("replay", bank, root / "events.json", "--block", str(block))["result"]
        assert replay["wav_sha256"] == report["living"]["sha256"]
    (root / "measurements.json").write_text(json.dumps(report, indent=2))
    (root / "listening.txt").write_text(
        "Start quietly. Compare classic / smooth / held / living, cut / short / living and living / bar.\n"
        "Record device, volume, transition timing, lead stability at 2.4–4 s, Hit clarity at 4.8 s,\n"
        "stereo balance, pumping, clicks, fatigue and gameplay preference.\n")
    with (root / "SHA256SUMS").open("w") as f:
        for p in sorted(root.rglob("*")):
            if p.is_file() and p.name != "SHA256SUMS":
                print(hashlib.sha256(p.read_bytes()).hexdigest(), p.relative_to(root), file=f)


if __name__ == "__main__":
    build(Path(sys.argv[1]))
