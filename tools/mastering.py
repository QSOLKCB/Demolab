"""R008 Airlock masters comparisons and cartridge replay. No playback."""
from copy import deepcopy
import hashlib
import json
from pathlib import Path
import sys

from revs import cli, join, pcm, read, rms, save


def build(root):
    root.mkdir(parents=True)
    report = {}

    song = cli("new", "master")
    takes = {}
    for name in ("indoor", "bypass", "bell", "compressed", "master", "mono", "wide", "instant"):
        recipe = deepcopy(song)
        m = recipe["mixer"]
        stage = m["master"]
        if name == "indoor":
            m["ceiling"] = 30000
            del m["master"]
        if name == "bypass":
            stage["bypass"] = True
        if name in ("bell", "compressed"):
            stage.update(trim_db=0, width=100, release_ms=80)
        if name == "bell":
            stage["compressor"]["ratio"] = 1
        if name in ("mono", "wide"):
            stage["width"] = 0 if name == "mono" else 200
        if name == "instant":
            stage["release_ms"] = 0
        dest = root / name
        result = cli("render", "-", "--stems", "--out", dest, recipe=recipe)["result"]
        cli("verify", dest)
        samples = takes[name] = pcm(dest / "mix.wav")
        stems = [pcm(dest / (bus+".wav")) for bus in ("speech", "music", "sfx")]
        assert all(len(s) == len(samples) for s in stems)
        assert all(x == sum(v) for x, *v in zip(samples, *stems)), name
        assert result["peak"] <= m["ceiling"] and not result["clipped"], name
        spectrum = cli("inspect", "-", recipe=recipe)["result"]["spectrum"]
        (dest / "spectrum.json").write_text(json.dumps(spectrum))
        meter = result["meters"].get("master")
        if meter:
            size = 2 * meter["window_frames"]
            levels = [int(rms(samples[i:i+size])) for i in range(0,len(samples),size)]
            assert levels == meter["stereo_rms"]
            assert meter["headroom"] == 32768 - max(map(abs, samples))
        first = next((i//2 for i, (x,y) in enumerate(zip(takes["indoor"], samples)) if x != y), None)
        report[name] = dict(frames=len(samples)//2, rms=rms(samples), first_difference=first,
                            sha256=result["wav_sha256"], peak=result["peak"], meters=result["meters"],
                            radio_onset=[join(samples[i::2], 28000) for i in range(2)],
                            centroid_millihz=spectrum["centroid_millihz"])
    assert report["master"]["sha256"] == "8f2db529f3b52ce33b07d84598c2b006428264f601fb05f48e6808fb91c37568"
    assert report["mono"]["meters"]["master"]["side_rms"] == 0
    assert report["wide"]["meters"]["master"]["side_rms"] > report["master"]["meters"]["master"]["side_rms"]
    gain = .15 * min(map(rms, takes.values()))
    for name, samples in takes.items():
        scale = gain / rms(samples)
        save(root / (name+"-quiet.wav"), (round(v * scale) for v in samples))

    manifest = dict(format="demolab.bank.v1", name="Airlock master",
                    assets=[dict(id="score", recipe=song)])
    bank = root / "score.dmlb"
    cli("pack", "-", "--out", bank, recipe=manifest)
    log = dict(format="demolab.events.v1", bank_sha256=hashlib.sha256(bank.read_bytes()).hexdigest(),
               frames=report["master"]["frames"],
               events=[dict(frame=0, command=dict(op="play", slot=0, asset="score"))])
    (root / "events.json").write_text(json.dumps(log, indent=2))
    for block in (1, 64, 127, 128, 256, 317, 512, 1024):
        replay = cli("replay", bank, root / "events.json", "--block", str(block))["result"]
        assert replay["wav_sha256"] == report["master"]["sha256"]
    (root / "measurements.json").write_text(json.dumps(report, indent=2))
    (root / "listening.txt").write_text(
        "Begin with the quiet matched WAVs. Record device, volume and fatigue.\n"
        "Compare bypass / bell / compressed for both radio lines. Compare master / mono / wide\n"
        "for placement and cancellation, then instant / master for pumping and transient clarity.\n")
    with (root / "SHA256SUMS").open("w") as f:
        for p in sorted(root.rglob("*")):
            if p.is_file() and p.name != "SHA256SUMS":
                print(hashlib.sha256(p.read_bytes()).hexdigest(), p.relative_to(root), file=f)


if __name__ == "__main__":
    build(Path(sys.argv[1]))
