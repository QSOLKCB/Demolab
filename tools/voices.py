"""R004 offline voice comparisons. Use a fresh destination. No playback."""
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
        data = pcm(dest / "mix.wav")
        assert receipt["peak"] and not receipt["clipped"], name
        events = [e for track in read(dest / "plan.json")["tracks"]
                  for e in track["events"] if e["type"] == "vocal"]
        channels = (data[::2], data[1::2])
        boundaries = []
        for a, b in zip(events, events[1:]):
            if "_" in (a["symbol"], b["symbol"]) or a["at"]+a["frames"] != b["at"]:
                continue
            t = b["at"]
            boundaries.append(dict(at=t, phones=a["symbol"]+b["symbol"],
                                   channels=[join(ch, t) for ch in channels],
                                   rms_2ms=rms(data[2*(t-48):2*(t+48)])))
        spectrum = cli("inspect", "-", recipe=recipe)["result"]["spectrum"]
        (dest / "spectrum.json").write_text(json.dumps(spectrum))
        report[name] = dict(receipt, frames=len(data)//2, rms=rms(data),
                            centroid_millihz=spectrum["centroid_millihz"], joins=boundaries)

    def compare(a, b):
        takes = [pcm(root / name / "mix.wav") for name in (a, b)]
        assert len(takes[0]) == len(takes[1])
        first = next(i//2 for i, (x, y) in enumerate(zip(*takes)) if x != y)
        report[b].update(reference=a, first_difference=first)
        target = .15 * min(map(rms, takes))
        for name, data in zip((a, b), takes):
            gain = target / rms(data)
            save(root / (name+"-quiet.wav"), (round(v*gain) for v in data))

    probe = dict(format="demolab.v1", name="Vowel join", seed=41, cues=[
        dict(id="probe", sound=dict(kind="voice", character="droid", pitch=137,
                                   phones=[dict(symbol=s, ms=137) for s in "aiU"]))])
    render("probe-classic", probe)
    for ms in (0, 1, 5, 10, 16, 20, 50):
        probe["cues"][0]["sound"]["refinery"] = dict(join_ms=ms)
        render("probe-"+str(ms), probe)
    compare("probe-classic", "probe-16")
    for name in ("rollcall", "cries", "airlock"):
        recipe = read("examples/"+name+".json")
        render(name+"-classic", recipe)
        connected = deepcopy(recipe)
        for cue in connected["cues"]:
            if cue["sound"]["kind"] == "voice":
                cue["sound"]["refinery"] = {}
        render(name+"-connected", connected)
        compare(name+"-classic", name+"-connected")
    dispatch = read("examples/refinery.json")
    render("dispatch", dispatch)
    frozen = cli("freeze", "-", recipe=dispatch)
    render("frozen", frozen)
    assert report["dispatch"]["sha256"] == report["frozen"]["sha256"]
    frozen["cues"][0]["sound"]["radio"] = 0
    render("dry", frozen)
    compare("dry", "dispatch")
    (root / "measurements.json").write_text(json.dumps(report, indent=2))
    (root / "listening.txt").write_text(
        "Start quietly with -quiet.wav pairs. Log device and level. Transcribe before reading.\n"
        "Note joins, missing consonants, vowel colour, urgency, radio clarity, masking and fatigue.\n")
    with (root / "SHA256SUMS").open("w") as f:
        for p in sorted(root.rglob("*")):
            if p.is_file() and p.name != "SHA256SUMS":
                print(hashlib.sha256(p.read_bytes()).hexdigest(), p.relative_to(root), file=f)


if __name__ == "__main__":
    build(Path(sys.argv[1]))
