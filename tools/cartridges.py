"""Build a DMLB v1 reuse and slot-pressure comparison. No device playback."""
from copy import deepcopy
import hashlib
import json
from pathlib import Path
import sys

from revs import cli, pcm, read, save


def build(root):
    root.mkdir(parents=True)
    original = read("examples/relay-bank.json")
    motor = next(a for a in original["assets"] if a["id"] == "motor")
    aliases = [dict(deepcopy(motor), id=f"motor{i}") for i in range(8)]
    aliases[1]["looped"] = False
    aliases[2]["recipe"]["name"] = "Second print"
    report = {}
    for name, assets in (("single", [motor]), ("shared", aliases)):
        manifest = dict(format=original["format"], name=name, assets=assets)
        bank = root / (name+".dmlb")
        (root / (name+".json")).write_text(json.dumps(manifest, indent=2))
        info = cli("pack", "-", "--out", bank, recipe=manifest)["result"]
        assert cli("bank", bank)["result"] == info
        assert info["unique_clips"] == 1 and info["renders"] == (1 if name == "single" else 2)
        assert info["resident_pcm_bytes"] == 384000
        assert info["pcm_bytes"] == 384000 * len(assets)
        events = []
        for slot in range(16):
            # Independent offsets, balances and gains. Stop the one-shot
            # aliases before the first seam for the compact control.
            cmd = dict(op="play", slot=slot, asset=assets[slot % len(assets)]["id"],
                       pan=slot*12-90, gain=3+slot%3)
            events.append(dict(frame=slot*127, command=cmd))
        for slot in (1, 9):
            events.append(dict(frame=95999, command=dict(op="stop", slot=slot)))
        events.extend([
            dict(frame=96000, command=dict(op="set", slot=3, gain=6, pan=-90)),
            dict(frame=96001, command=events[2]["command"]),
            dict(frame=128000, command=dict(op="stop_all")),
            dict(frame=128000, command=dict(events[0]["command"], gain=25)),
            dict(frame=192000, command=dict(op="stop_all")),
        ])
        log = dict(format="demolab.events.v1", bank_sha256=info["bank_sha256"],
                   frames=192001, events=events)
        trace = root / (name+"-events.json")
        trace.write_text(json.dumps(log, indent=2))
        wav = root / (name+".wav")
        replay = cli("replay", bank, trace, "--out", wav)["result"]
        assert replay["max_active"] == 16 and replay["replacements"] == 1
        assert replay["peak"] and not replay["clipped"]
        for block in (1, 64, 127, 128, 256, 317, 512, 1024, 4096):
            assert cli("replay", bank, trace, "--block", str(block))["result"] == replay
        report[name] = dict(storage=info, replay=replay)
    assert (root/"shared.wav").read_bytes() == (root/"single.wav").read_bytes()
    save(root/"quiet.wav", (v//5 for v in pcm(root/"shared.wav")))
    (root/"measurements.json").write_text(json.dumps(report, indent=2))
    with (root/"SHA256SUMS").open("w") as f:
        for p in sorted(root.iterdir()):
            if p.name != "SHA256SUMS":
                print(hashlib.sha256(p.read_bytes()).hexdigest(), p.name, file=f)


if __name__ == "__main__":
    build(Path(sys.argv[1]))
