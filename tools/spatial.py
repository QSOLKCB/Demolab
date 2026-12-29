"""DML-R002. Rebuild all comparisons from the existing three demonstrations."""
import copy
import hashlib
import json
from pathlib import Path
import sys

from revs import cli, pcm, read, rms, save


def write_json(path, data):
    path.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")


def levels(data):
    left, right = data[::2], data[1::2]
    return dict(left=rms(left), right=rms(right), mono=rms([(x+y)/2 for x, y in zip(left, right)]))


def render(root, name, recipe, report, stems=False):
    dest = root/name
    cli("render", "-", "--out", dest, *(["--stems"] if stems else []), recipe=recipe)
    cli("verify", dest)
    data = pcm(dest/"mix.wav")
    receipt = read(dest/"receipt.json")
    assert not any(item["clipped"] for item in receipt["files"].values())
    report[name] = dict(frames=len(data)//2, levels=levels(data), mix=receipt["files"]["mix.wav"])
    return data


def airlock(root, report):
    for room in ("indoor", "outdoor"):
        original = cli("mix", "examples/airlock.json", "--preset", room)
        baseline = render(root, room+"-legacy", original, report)
        for suffix, sign in (("", 1), ("-mirror", -1)):
            name = room+suffix
            scene = copy.deepcopy(original)
            source = scene["cues"][0]["spatial"]
            source["acoustics"] = dict(reflections=35)
            source["x_cm"] *= sign
            source["to"][0] *= sign
            mix = render(root, name, scene, report, True)
            assert len(mix) == len(baseline)
            report[name]["first_change"] = next(i//2 for i, (x, y) in enumerate(zip(mix, baseline)) if x != y)
            fx = pcm(root/name/"sfx.wav")
            report[name]["approach"] = levels(fx[8000*2:51200*2])
            tracks = read(root/name/"plan.json")["tracks"]
            report[name]["arrival"] = next(t["arrival"] for t in tracks if t["id"] == "flyby")
            save(root/name/"mono.wav", (int((mix[i]+mix[i+1])/2) for i in range(0, len(mix), 2) for _ in range(2)))
        a, b = report[room]["approach"], report[room+"-mirror"]["approach"]
        assert a["left"] > a["right"] and b["right"] > b["left"]
        for stem in ("speech.wav", "music.wav"):
            assert (root/room/stem).read_bytes() == (root/(room+"-mirror")/stem).read_bytes()


def walk(root, report):
    scene = read("examples/steps.json")
    scene["cues"] = scene["cues"][:4]
    scene["frames"] = 96000
    for distance in (100, 600):
        for cue in scene["cues"]:
            cue["spatial"] = dict(z_cm=distance, acoustics={})
        name = f"walk-{distance}"
        render(root, name, scene, report)
        report[name]["steps"] = [
            {k: t[k] for k in ("id", "at", "seed", "spatial", "arrival")}
            for t in read(root/name/"plan.json")["tracks"]]
    assert report["walk-600"]["levels"]["left"] < report["walk-100"]["levels"]["left"]/5


def reverse(root, report):
    # Keep the stock score and Spot event. Cross exactly on a beat, reverse
    # one simulation tick later and hold. The control omits only the crossing.
    scene = read("examples/chase.json")
    trace = read("examples/chase-trace.json")[:2]
    for point in trace:
        point["intensity"] = 49
    trace.extend([dict(tick=96, intensity=49), dict(tick=97, intensity=49)])
    sound = scene["cues"][0]["sound"]
    sound.update(trace=trace, bars=2)
    for rows in (1, 4):
        sound["fade_rows"] = rows
        trace[2]["intensity"] = trace[3]["intensity"] = 49
        control = render(root, f"hold-{rows}", scene, report)
        trace[2]["intensity"] = trace[3]["intensity"] = 50
        sustained = render(root, f"sustain-{rows}", scene, report)
        trace[3]["intensity"] = 49
        name = f"reverse-{rows}"
        frozen = cli("freeze", "-", recipe=scene)
        schedule = cli("conduct", "-", recipe=frozen)["result"]["schedules"][0]["schedule"]
        data = render(root, name, frozen, report)
        write_json(root/name/"schedule.json", schedule)
        decisions = schedule["decisions"]
        assert [d["state"] for d in decisions] == ["alert", "chase", "alert"]
        assert [d["stinger"] for d in decisions] == [None, "spot", None]
        assert decisions[1]["layers"]["lead"] and not decisions[2]["layers"]["lead"]
        report[name]["decision_delays"] = [d["at"]-800*d["intensity_tick"] for d in decisions[1:]]
        report[name]["fade_frames"] = decisions[1]["fade_frames"]
        report[name]["first_change"] = next(i//2 for i, (x, y) in enumerate(zip(data, control)) if x != y)
        report[name]["reverse_change"] = next(i//2 for i, (x, y) in enumerate(zip(data, sustained)) if x != y)
        assert report[name]["decision_delays"] == [0, 18400]
        assert 96*800 <= report[name]["first_change"] < 120*800
        assert report[name]["reverse_change"] >= 120*800


def build(root):
    root.mkdir(parents=True)
    report = {}
    airlock(root, report)
    walk(root, report)
    reverse(root, report)
    write_json(root/"measurements.json", report)
    (root/"listening.txt").write_text(
        "Start quietly. Record listener, date, device and take.\n"
        "Airlock: direction, closest point, room, words obscured in stereo and mono.\n"
        "Walk: surface change and perceived distance on small speakers.\n"
        "Reverse: response time, repeated stingers and missing layers.\n", encoding="utf-8")
    with (root/"SHA256SUMS").open("w") as f:
        for p in sorted(root.rglob("*")):
            if p.is_file() and p.name != "SHA256SUMS":
                print(hashlib.sha256(p.read_bytes()).hexdigest(), p.relative_to(root), file=f)


if __name__ == "__main__":
    build(Path(sys.argv[1]))
