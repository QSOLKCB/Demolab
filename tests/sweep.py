"""Exercise the stock Noise Foundry range through the release JSON Lines CLI."""
import json
import subprocess

CLI = "target/release/demolab"
SEED = 1983


def sweep(sound, count):
    jobs = []
    for variation in range(count):
        cue = {"id": "test", "sound": {"kind": "noise", "variation": variation, **sound}}
        recipe = {"format": "demolab.v1", "name": "take", "seed": SEED, "cues": [cue]}
        jobs.append(json.dumps({"op": "render", "id": str(variation), "recipe": recipe}))
    replies = subprocess.run(
        [CLI, "api"], input="\n".join(jobs), stdout=subprocess.PIPE, text=True, check=True
    ).stdout.splitlines()
    assert len(replies) == count, sound
    peak = 0
    hashes = set()
    for variation, line in enumerate(replies):
        reply = json.loads(line)
        assert reply["ok"] and reply["id"] == str(variation), reply
        result = reply["result"]
        assert result["peak"] > 0 and result["clipped"] == 0, (sound, variation, result)
        assert result["wav_sha256"] not in hashes, (sound, variation, result)
        peak = max(peak, result["peak"])
        hashes.add(result["wav_sha256"])
    print(json.dumps({**sound, "seed": SEED, "distinct": len(hashes), "peak": peak}), flush=True)
    return len(hashes)


def main():
    total = 0
    for surface in ("concrete", "gravel", "metal", "wood"):
        total += sweep({"patch": "footstep", "surface": surface}, 1000)
    for patch in ("impact", "blaster", "thunder", "rain", "machinery", "engine", "wind"):
        total += sweep({"patch": patch}, 1000 if patch in ("impact", "blaster") else 100)
    print(f"PASS {total} renders, unique within each group, no silent or clipped takes")
    extra=sum(sweep({"patch":"footstep","surface":material},250) for material in ("water","snow"))
    extra+=sum(sweep({"patch":p},100) for p in ("turbine","press","shatter","reactor","hail"))
    print(f"PASS {extra} Sound Designer variations")


if __name__ == "__main__":
    main()
