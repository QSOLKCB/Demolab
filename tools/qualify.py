"""R012. Regenerate pinned offline evidence without playing audio or publishing."""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import platform
import shutil
import subprocess
import sys
from time import perf_counter_ns

from revs import CLI, cli, pcm, rms, save

TOOLS = Path(__file__).resolve().parent
PINS = TOOLS / "qualification.sha256"
BASELINE = "8564202555572ff16bac578294c1e42d8f70b753"
GENERATORS = ("revs", "spatial", "oscillators", "voices", "tracker", "workbench",
              "living", "mastering", "cartridges", "designer")
PAIRS = [
    ("Throttle", "Listen for clicks, double pitch and response delay.",
     "direct/mix.wav", "continuous-10/mix.wav"),
    ("Airlock", "Which way does the flyby travel? Can you follow the dialogue?",
     "indoor/mix.wav", "indoor-mirror/mix.wav"),
    ("Oscillators", "Compare high notes, brightness and stray tones.",
     "triangle/mix.wav", "band_triangle/mix.wav"),
    ("Speech", "Transcribe the words. Mark hard joins and unclear consonants.",
     "rollcall-classic/mix.wav", "rollcall-connected/mix.wav"),
    ("Tracker", "Describe the sweep and listen for abrupt changes.",
     "static/mix.wav", "sweep/mix.wav"),
    ("Spectrum", "Describe the timbre and harmonic balance.",
     "patch/mix.wav", "edited/mix.wav"),
    ("Living Score", "Listen for doubled cues, missing beats and transition timing.",
     "cut/mix.wav", "smooth/mix.wav"),
    ("Mastering", "Check dialogue masking, pumping, balance and fatigue.",
     "indoor/mix.wav", "master/mix.wav"),
    ("Cartridge", "Compare the repeated engines for seams and changes in level.",
     "single.wav", "shared.wav"),
    ("Materials", "Describe the surface, attack and ringing of the hailstones.",
     "soft/mix.wav", "hard/mix.wav"),
    ("Delivery", "Compare the game cue in the two delivery paths.",
     "asset-confirm.wav", "individual/mix.wav"),
]


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def write(path, data):
    path.write_text(json.dumps(data, indent=2, sort_keys=True)+"\n", encoding="utf8")


def require(ok, message):
    if not ok:
        raise ValueError(message)


def pins(root):
    counts = Counter()
    for line in PINS.read_text().splitlines():
        expected, name = line.split("  ", 1)
        path = root/name
        require(sha(path) == expected, f"Baseline mismatch in {name}")
        counts[name.split("/")[0]] += 1
    return dict(counts)


def inventory(root, separator="  "):
    return "".join(f"{sha(p)}{separator}{p.relative_to(root).as_posix()}\n"
                   for p in sorted(root.rglob("*"))
                   if p.is_file() and p != root/"SHA256SUMS")


def verify(root):
    # Derive paths from the trusted reference and directory, never a received list.
    counts = pins(root)
    require((root/"SHA256SUMS").read_text() == inventory(root), "Bundle inventory mismatch")
    print(f"{sum(counts.values())} baseline matches across {len(counts)} missions")


def audition(root):
    dest = root/"listening"
    dest.mkdir()
    pairs = []
    for i, (title, prompt, first, second) in enumerate(PAIRS, 1):
        mission = f"R{i:03}"
        paths = [root/mission/first, root/mission/second]
        takes = [pcm(p) for p in paths]
        levels = [rms(x) for x in takes]
        require(min(levels) > 0, f"Silent comparison {mission}")
        # Match RMS with attenuation only. Cap both preview peaks at 4096.
        target = min(min(levels)*0.15, *(4096*level/max(map(abs, x))
                                       for x, level in zip(takes, levels)))
        files = []
        for k, (path, data, level) in enumerate(zip(paths, takes, levels)):
            preview = dest/f"{mission}-{k}.wav"
            gain = target/level
            save(preview, (round(x*gain) for x in data))
            files.append(dict(file=preview.name, sha256=sha(preview),
                              source=path.relative_to(root).as_posix(),
                              source_sha256=sha(path), gain=gain, frames=len(data)//2))
        pairs.append(dict(mission=mission, title=title, prompt=prompt, files=files))
    form = (TOOLS/"listening.html").read_text(encoding="utf8")
    content = dict(baseline=BASELINE, pins=sha(PINS), pairs=pairs)
    write(dest/"pairs.json", content)
    (dest/"index.html").write_text(form.replace("__PAIRS__", json.dumps(content)), encoding="utf8")


def performance():
    bundled = Path("demolab").is_file()
    bench = "./cartridge_bench" if bundled else "target/release/examples/cartridge_bench"
    binary = Path(CLI)
    wasm = Path("sdk/demolab_core.wasm" if bundled else
                "target/wasm32-unknown-unknown/release/demolab_core.wasm")
    system = dict(os=platform.platform(), arch=platform.machine(), python=platform.python_version())
    if Path("/proc/cpuinfo").exists():
        for line in Path("/proc/cpuinfo").read_text().splitlines():
            if line.startswith("model name"):
                system["cpu"] = line.partition(":")[2].strip()
                break
    if not bundled and shutil.which("rustc"):
        system["local_rustc"] = subprocess.check_output(["rustc", "-V"], text=True).strip()
    return dict(host=system, benchmark=json.loads(subprocess.check_output([bench, "--json"])),
                build={p.name: dict(bytes=p.stat().st_size, sha256=sha(p))
                       for p in (binary, wasm, Path("index.html"))})


def build(root):
    require(__debug__, "Qualification needs Python assertions enabled")
    root.mkdir(parents=True)
    timings = {}
    for i, generator in enumerate(GENERATORS, 1):
        mission = f"R{i:03}"
        print(mission, generator, flush=True)
        start = perf_counter_ns()
        dest = root/mission
        subprocess.run([sys.executable, TOOLS/(generator+".py"), dest], check=True)
        require((dest/"SHA256SUMS").read_text() == inventory(dest, " "), f"{mission} inventory mismatch")
        timings[mission] = perf_counter_ns()-start
    jobs = Path("examples/bank.jsonl")
    batch = root/"R011"
    result = cli("batch", jobs, "--out", batch)
    require(cli("verify-batch", batch) == result, "Agent replay differs")
    one = json.loads(jobs.read_text().splitlines()[0])
    cli("render", "-", "--out", batch/"individual", recipe=one["recipe"])
    require(sha(batch/"individual/mix.wav") == sha(batch/"asset-confirm.wav"), "Delivery differs")
    counts = pins(root)
    audition(root)
    write(root/"automated.json", dict(format="demolab.qualification.v1", baseline=BASELINE,
          reference_sha256=sha(PINS), matched=counts, hardware_listening="pending",
          device_timing="pending", release="not assessed"))
    write(root/"observations.json", dict(performance(), generation_wall_ns=timings))
    (root/"SHA256SUMS").write_text(inventory(root))
    verify(root)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--verify", action="store_true", help="Check an existing evidence directory")
    args = parser.parse_args()
    (verify if args.verify else build)(args.directory)
