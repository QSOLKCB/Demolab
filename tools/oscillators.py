"""Build R003 comparisons without playing anything. Use a fresh directory."""
import hashlib
import json
import math
from pathlib import Path
import sys

from revs import cli, pcm, read, rms, save


def amplitude(samples, hz):
    # Rectangular 250 ms center, integer periods for each test frequency.
    x = samples[6000*2:18000*2:2]
    assert len(x) == 12000 and hz % 4 == 0
    w = math.tau * hz / 48000
    return 2 * math.hypot(*(math.fsum(v * f(w*i) for i, v in enumerate(x))
                            for f in (math.cos, math.sin))) / len(x)


def build(root):
    root.mkdir(parents=True)
    report = {}

    def render(name, recipe, probes=()):
        dest = root / name
        cli("render", "-", "--out", dest, recipe=recipe)
        cli("verify", dest)
        receipt = read(dest / "receipt.json")["files"]["mix.wav"]
        data = pcm(dest / "mix.wav")
        assert receipt["peak"] and not receipt["clipped"]
        report[name] = dict(receipt, frames=len(data)//2, rms=rms(data),
                            dc_left=sum(data[::2])/(len(data)//2),
                            left_counts=list(data[12000:12064:2]),
                            amplitude={hz: amplitude(data, hz) for hz in probes})
        spectrum = cli("inspect", "-", "--at", "12000", recipe=recipe)["result"]["spectrum"]
        (dest / "spectrum.json").write_text(json.dumps(spectrum))
        return data

    def matched(a, b):
        takes = [pcm(root / name / "mix.wav") for name in (a, b)]
        assert len(takes[0]) == len(takes[1])
        first = next(i//2 for i, (x, y) in enumerate(zip(*takes)) if x != y)
        report[b]["compared_to"] = a
        report[b]["first_difference"] = first
        target = .15 * min(map(rms, takes))
        for name, data in zip((a, b), takes):
            gain = target / rms(data)
            save(root / (name + "-quiet.wav"), (round(x * gain) for x in data))

    for source in ("triangle", "band_triangle", "band_square", "band_saw", "sine"):
        layer = dict(source=source, id="carrier", hz=9000, level=30)
        cue = dict(id="probe", sound=dict(kind="noise", patch="machinery", duration_ms=500, layers=[layer]))
        render(source, dict(format="demolab.v1", name="Probe", seed=1983, cues=[cue]), (9000, 21000))
    matched("triangle", "band_triangle")

    recipe = read("examples/oscillator.json")
    instrument = recipe["cues"][0]["sound"]["instruments"][0]
    render("table", recipe, (1760, 21600))
    del instrument["oscillator"]
    render("linear", recipe, (1760, 21600))
    matched("linear", "table")
    for old, new, fundamental, image in (("triangle", "band_triangle", 9000, 21000),
                                         ("linear", "table", 1760, 21600)):
        for name in (old, new):
            a = report[name]["amplitude"]
            report[name]["image_ratio"] = a[image] / a[fundamental]
        assert report[new]["image_ratio"] < .05 * report[old]["image_ratio"]
        assert report[new]["amplitude"][fundamental] > .9 * report[old]["amplitude"][fundamental]

    modes = [dict(kind="table"), dict(kind="additive", partials=[65, -20, 10, 0, 5, 0, 0, 0]),
             dict(kind="fm", ratio=2, depth=80), dict(kind="pm", ratio=3, depth=45)]
    song = cli("tracker", "title")
    lead = song["cues"][0]["sound"]["instruments"][0]
    render("title-original", song)
    for mode in modes:
        lead["oscillator"] = mode
        render("title-" + mode["kind"], song)
    matched("title-original", "title-table")
    lead["cutoff_hz"] = 1500
    render("title-filtered", song)
    matched("title-pm", "title-filtered")

    revs = cli("freeze", "examples/revs.json")
    render("drive-original", revs)
    for layer in revs["cues"][0]["sound"]["layers"]:
        layer["source"] = {"motor": "band_motor", "triangle": "band_triangle",
                           "tone": "sine"}.get(layer["source"], layer["source"])
    render("drive-band", revs)
    matched("drive-original", "drive-band")
    (root / "measurements.json").write_text(json.dumps(report, indent=2))
    (root / "listening.txt").write_text(
        "Begin quietly with the title and drive -quiet pairs. Avoid loud high-frequency probes.\n"
        "Record device, take, brightness, unwanted tones, pitch, attack, fatigue and preference.\n")
    with (root / "SHA256SUMS").open("w") as f:
        for p in sorted(root.rglob("*")):
            if p.is_file() and p.name != "SHA256SUMS":
                print(hashlib.sha256(p.read_bytes()).hexdigest(), p.relative_to(root), file=f)


if __name__ == "__main__":
    build(Path(sys.argv[1]))
