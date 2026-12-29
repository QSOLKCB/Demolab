"""R005 tracker comparisons and cartridge replay. No playback."""
from copy import deepcopy
import hashlib
import json
from pathlib import Path
import sys

from revs import cli, join, pcm, read, rms, save


def build(root):
    root.mkdir(parents=True)
    report = {}

    def render(name, recipe):
        dest = root / name
        cli("render", "-", "--out", dest, recipe=recipe)
        cli("verify", dest)
        receipt = read(dest / "receipt.json")["files"]["mix.wav"]
        samples = pcm(dest / "mix.wav")
        assert receipt["peak"] and not receipt["clipped"], name
        channels = samples[::2], samples[1::2]
        spectrum = cli("inspect", "-", recipe=recipe)["result"]["spectrum"]
        (dest / "spectrum.json").write_text(json.dumps(spectrum))
        plan = read(dest / "plan.json")
        spans = plan["tracks"][0]["tracker"]["spans"]
        boundaries = [dict(at=s["at"], channels=[join(ch, s["at"]) for ch in channels])
                      for s in spans[1:]]
        report[name] = dict(receipt, frames=plan["frames"], rms=rms(samples),
                            stereo_rms=list(map(rms, channels)), boundaries=boundaries,
                            centroid_millihz=spectrum["centroid_millihz"])
        return samples

    def compare(a, before, b, after):
        x, y = render(a, before), render(b, after)
        assert len(x) == len(y)
        first = next(i//2 for i, (l, r) in enumerate(zip(x, y)) if l != r)
        report[b].update(reference=a, first_difference=first)
        gain = .15 * min(rms(x), rms(y))
        for name, data in ((a, x), (b, y)):
            scale = gain / rms(data)
            save(root / (name+"-quiet.wav"), (round(v * scale) for v in data))

    song = read("examples/switchyard.json")
    flat = deepcopy(song)
    for pat in flat["cues"][0]["sound"]["patterns"]:
        del pat["automation"]
    compare("static", flat, "switchyard", song)
    held = deepcopy(song)
    for pat in held["cues"][0]["sound"]["patterns"]:
        for curve in pat["automation"]:
            curve["shape"] = "hold"
    filled = cli("cell", "-", "east", "0", "bell", "interpolate",
                 "--field", "velocity", "--to-row", "12", recipe=held)
    compare("hold", held, "hold-filled", filled)
    rail = deepcopy(flat)
    for pat in rail["cues"][0]["sound"]["patterns"]:
        pat["notes"] = [n for n in pat["notes"] if n["instrument"] == "rail"]
    sweep = deepcopy(rail)
    sweep["cues"][0]["sound"]["patterns"][0]["automation"] = [
        song["cues"][0]["sound"]["patterns"][0]["automation"][1]]
    compare("rail", rail, "sweep", sweep)
    reverse = deepcopy(song)
    reverse["cues"][0]["sound"]["instruments"][1]["wave"].reverse()
    compare("forward", song, "reverse", reverse)
    assert report["forward"]["sha256"] == report["switchyard"]["sha256"]

    manifest = dict(format="demolab.bank.v1", name="Switchyard",
                    assets=[dict(id="score", recipe=song)])
    bank = root / "score.dmlb"
    cli("pack", "-", "--out", bank, recipe=manifest)
    log = dict(format="demolab.events.v1", bank_sha256=hashlib.sha256(bank.read_bytes()).hexdigest(),
               frames=report["switchyard"]["frames"],
               events=[dict(frame=0, command=dict(op="play", slot=0, asset="score"))])
    (root / "events.json").write_text(json.dumps(log, indent=2))
    for block in (1, 64, 127, 128, 256, 317, 512, 1024):
        replay = cli("replay", bank, root / "events.json", "--block", str(block))["result"]
        assert replay["wav_sha256"] == report["switchyard"]["sha256"]
    (root / "measurements.json").write_text(json.dumps(report, indent=2))
    (root / "listening.txt").write_text(
        "Start with the quiet files. Record device, volume, phrase, stereo travel, brightness,\n"
        "unexpected steps, repeat timing, transition clarity, fatigue and preference.\n"
        "Compare static / switchyard, hold / hold-filled, rail / sweep and forward / reverse.\n")
    with (root / "SHA256SUMS").open("w") as f:
        for p in sorted(root.rglob("*")):
            if p.is_file() and p.name != "SHA256SUMS":
                print(hashlib.sha256(p.read_bytes()).hexdigest(), p.relative_to(root), file=f)


if __name__ == "__main__":
    build(Path(sys.argv[1]))
