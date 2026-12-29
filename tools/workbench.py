"""Verify the R006 workbench against PCM, then render and edit both handoffs."""
from copy import deepcopy
import hashlib
import json
import math
from pathlib import Path
import sys

from revs import cli, pcm, read, rms, save


def projection(samples, center, hz):
    """Floating Hann reference, in counts, with zero extension."""
    def terms(fn):
        for i in range(4096):
            frame = center + i - 2048
            if 0 <= frame < len(samples):
                weight = (1-math.cos(math.tau*i/4096))/2
                yield samples[frame]*weight*fn(math.tau*hz*i/48000)
    return math.hypot(math.fsum(terms(math.sin)), math.fsum(terms(math.cos)))/1024


def build(root):
    root.mkdir(parents=True)
    summary = {}

    def analyze(name, recipe, center, midi, **interval):
        dest = root/name
        cli("render", "-", "--out", dest, recipe=recipe)
        cli("verify", dest)
        data = pcm(dest/"mix.wav")
        options = dict(midi=midi, **interval)
        report = cli("inspect", "-", "--at", str(center), "--workbench",
                     json.dumps(options), recipe=recipe)["result"]
        assert report["wav_sha256"] == hashlib.sha256((dest/"mix.wav").read_bytes()).hexdigest()
        assert not report["clipped"]
        (dest/"inspect.json").write_text(json.dumps(report))
        w = report["workbench"]
        a, b = w["start"], w["end"]
        errors = []
        for ch in range(2):
            x = data[ch::2]
            m = w["signal"]["channels"][ch]
            assert m["peak"] == max(map(abs, x[a:b]))
            assert abs(m["rms_milli"]/1000-rms(x[a:b])) < .001001
            assert abs(m["dc_milli"]/1000-sum(x[a:b])/(b-a)) < .001001
            assert m["step_frame"] == max(range(a+1,b), key=lambda i: abs(x[i]-x[i-1]))
            for h in w["harmonics"]:
                hz = 440*2**((midi-69)/12)*h["harmonic"]
                errors.append(abs(projection(x,center,hz)-h["amplitude_milli"][ch]/1000))
        assert max(errors) < 1, (name, max(errors))
        series = w["envelope"]["cues"][0]["sound"]["source"]["values"]
        for i,c in enumerate(w["spectrogram"]["columns"]):
            assert series[i] == int(rms(data[2*c["start"]:2*c["end"]]))
        summary[name] = dict(peak=report["peak"], rms=rms(data),
                             max_projection_error=max(errors),
                             centroid_millihz=report["spectrum"]["centroid_millihz"])
        return w

    probe = analyze("probe", read("examples/oscillator.json"), 12000, 93)
    patch = probe["patch"]
    analyze("patch", patch, 12000, 93)
    edited = deepcopy(patch)
    edited["cues"][0]["sound"]["instruments"][0]["oscillator"]["partials"][1] = 42
    changed = analyze("edited", edited, 12000, 93)
    assert abs(changed["harmonics"][1]["stereo_milli"]/changed["harmonics"][0]["stereo_milli"]-.42)<.001
    yard = analyze("switchyard", read("examples/switchyard.json"), 157664, 74)
    analyze("crossfade", read("examples/switchyard.json"), 157664, 74, start=157424, end=157905)
    assert (root/"crossfade/mix.wav").read_bytes() == (root/"switchyard/mix.wav").read_bytes()
    analyze("envelope", yard["envelope"], 54000, 50)
    takes = [pcm(root/name/"mix.wav") for name in ("patch", "edited")]
    summary["edited"]["first_difference"] = next(i//2 for i,(a,b) in enumerate(zip(*takes)) if a!=b)
    target = .15*min(map(rms,takes))
    for name, data in zip(("patch","edited"),takes):
        gain = target/rms(data)
        save(root/(name+"-quiet.wav"), (round(v*gain) for v in data))
    (root/"measurements.json").write_text(json.dumps(summary,indent=2))
    (root/"listening.txt").write_text(
        "Start quietly with the patch and edited -quiet.wav files. Record device, level, timbre,\n"
        "attack, fatigue and preference. Compare the rhythm of Switchyard and its RMS sonification.\n")
    with (root/"SHA256SUMS").open("w") as f:
        for p in sorted(root.rglob("*")):
            if p.is_file() and p.name != "SHA256SUMS":
                print(hashlib.sha256(p.read_bytes()).hexdigest(), p.relative_to(root), file=f)


if __name__ == "__main__":
    build(Path(sys.argv[1]))
