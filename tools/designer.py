"""Build R010 comparisons and a verified game bank. No audio playback."""
from copy import deepcopy
import hashlib
import json
from pathlib import Path
import sys

from revs import cli, join, pcm, read, rms, save


def build(root):
    root.mkdir(parents=True)
    scene = read("examples/dockyard.json")
    assert cli("new", "dockyard") == cli("check", "-", recipe=scene)["result"]["recipe"]
    assets = []
    report = {}
    samples = {}

    def take(name, recipe, loop=False):
        frozen = cli("freeze", "-", recipe=recipe)
        dest = root / name
        result = cli("render", "-", "--out", dest, recipe=frozen)["result"]
        cli("verify", dest)
        assert result["peak"] and not result["clipped"], name
        spectrum = cli("inspect", "-", recipe=recipe)["result"]["spectrum"]
        (dest / "spectrum.json").write_text(json.dumps(spectrum))
        data = samples[name] = pcm(dest / "mix.wav")
        report[name] = dict(peak=result["peak"], clipped=result["clipped"], rms=rms(data),
                            frames=len(data)//2, centroid_millihz=spectrum["centroid_millihz"],
                            wav_sha256=result["wav_sha256"])
        if loop:
            report[name]["seam"] = [join(x+x, len(x)) for x in (data[::2], data[1::2])]
        else:
            report[name]["edges"] = list(data[:2])+list(data[-2:])
        assets.append(dict(id=name, recipe=recipe, looped=loop))

    take("dockyard", scene)
    assert report["dockyard"]["wav_sha256"] == "fd77989448e5213fa448b0e99c8a7c14fc60b16cbe766fdc01cc07d78f1d4ac0"
    for cue in scene["cues"]:
        recipe = dict(scene, name=cue["id"], cues=[dict(cue, at=0)])
        take(cue["id"], recipe, cue["id"] in ("roof", "core"))
    for patch in ("rain", "hail", "impact", "shatter", "engine", "turbine"):
        take(patch, cli("noise", patch, "--seed", "1010"), patch in ("rain", "hail", "engine", "turbine"))
    layer = cli("freeze", "-", recipe=assets[1]["recipe"])["cues"][0]["sound"]["layers"][0]
    for name, hard in (("soft", 0), ("hard", 100)):
        selected = deepcopy(layer)
        selected["particles"]["hardness"] = hard
        take(name, dict(scene, name=name, cues=[dict(id="roof", gain=50, sound=dict(
            kind="noise", patch="hail", layers=[selected]))]), True)
    assert report["hard"]["centroid_millihz"] > report["soft"]["centroid_millihz"]
    assert samples["soft"] != samples["hard"]
    for group in (("soft","hard"), ("hail","rain"), ("shatter","impact"), ("engine","turbine"),
                  ("snow","puddle"), ("press","glass"), ("core","roof"), ("dockyard",), ("launch",)):
        target = .15 * min(report[k]["rms"] for k in group)
        for name in group:
            gain = target/report[name]["rms"]
            save(root / (name+"-quiet.wav"), (round(x*gain) for x in samples[name]))
    manifest = dict(format="demolab.bank.v1",name="Dockyard",assets=assets)
    bank = root/"dockyard.dmlb"
    (root/"bank.json").write_text(json.dumps(manifest, indent=2))
    info = cli("pack", "-", "--out", bank, recipe=manifest)["result"]
    assert cli("bank", bank)["result"] == info
    trace = dict(format="demolab.events.v1",bank_sha256=info["bank_sha256"],frames=288000,
                 events=[dict(frame=cue.get("at",0),command=dict(op="play",slot=i,asset=cue["id"]))
                         for i,cue in enumerate(scene["cues"])])
    trace["events"].sort(key=lambda e:e["frame"])
    (root/"events.json").write_text(json.dumps(trace,indent=2))
    for block in (1,64,127,128,256,317,512,1024,4096):
        replay = cli("replay",bank,root/"events.json","--block",str(block))["result"]
        assert replay["wav_sha256"] == report["dockyard"]["wav_sha256"]
    (root/"measurements.json").write_text(json.dumps(report, indent=2))
    (root/"listening.txt").write_text(
        "Start quietly with the -quiet copies. Record device, volume, sound and preference.\n"
        "Compare soft/hard, rain/hail, impact/shatter, snow/puddle and engine/turbine.\n"
        "Check seams on repeated beds, turbine response, placement, masking and fatigue.\n")
    with (root/"SHA256SUMS").open("w") as f:
        for p in sorted(root.rglob("*")):
            if p.is_file() and p.name!="SHA256SUMS":
                print(hashlib.sha256(p.read_bytes()).hexdigest(),p.relative_to(root),file=f)


if __name__ == "__main__":
    build(Path(sys.argv[1]))
