"""Verify batch handoff, recovery, C99 and corruption detection without playback."""
import hashlib
import json
from pathlib import Path
import subprocess as sp
import tempfile

cli = "target/release/demolab"


def call(*args, data=None, code=0):
    p = sp.run([cli, *args], input=data, capture_output=True)
    assert p.returncode == code, (p.stdout[:500], p.stderr)
    return json.loads(p.stdout)


def main(root):
    exe = root / "agent"
    lib = Path("target/release").resolve()
    sp.run(["cc", "-std=c99", "-Wall", "-Wextra", "-Werror", "-Isdk",
            "examples/agent.c", "-L", lib, "-ldemolab_core", f"-Wl,-rpath,{lib}",
            "-o", exe], check=True)

    def native(data):
        p = sp.run([exe], input=data, capture_output=True, check=True)
        return json.loads(p.stderr), p.stdout

    for name in ("bank", "voice-bank", "noise-bank"):
        src = Path("examples", name+".jsonl")
        jobs = src.read_bytes()
        dest = root / name
        dry = call("preflight", "-", data=jobs)["result"]
        report = call("batch", src, "--out", dest)["result"]
        assert not dry["bytes"] and dry["frames"] == report["frames"]
        assert report["failed"] == 0 and report["succeeded"] == len(jobs.splitlines())
        assert json.loads((dest/"report.json").read_bytes()) == report
        assert call("verify-batch", dest)["result"] == report
        query = json.dumps(dict(op="batch", jsonl=jobs.decode())).encode()
        response, audio = native(query)
        assert response == call("api", data=query) and response["result"] == report
        assert report["bytes"] == len(audio)
        for line, row in zip(jobs.splitlines(), report["jobs"], strict=True):
            single, wav = native(line)
            start = row["offset"]
            assert single["result"]["wav_sha256"] == row["wav_sha256"]
            assert wav == audio[start:start+row["bytes"]] == (dest/row["file"]).read_bytes()
            assert hashlib.sha256(wav).hexdigest() == row["wav_sha256"]
        if name == "bank":
            assert hashlib.sha256((dest/"report.json").read_bytes()).hexdigest() == "d0b11499ee764ed1fda62b0abf342de8b525632fb7f3bcaeb7061c913680892b"
        print(name, report["frames"], report["bytes"])
        assert not call("batch", src, "--out", dest, code=1)["ok"]
        for file in ("report.json", row["file"], "jobs.jsonl"):
            path = dest/file
            original = path.read_bytes()
            path.write_bytes(original+b" ")
            assert not call("verify-batch", dest, code=1)["ok"]
            path.write_bytes(original)

    for bad in (b"", b"{", b"x"*65537, b'{"op":"preflight"}'):
        error, audio = native(bad)
        assert not error["ok"] and not audio
    partial = root/"partial"
    rows = b"{\n"+jobs
    result = call("batch", "-", "--out", partial, data=rows, code=3)
    assert result["ok"] and result["result"]["failed"] == 1
    assert call("verify-batch", partial, code=3) == result
    assert not call("preflight", "-", data=b"{}\n"*33, code=2)["ok"]
    print("PASS native batch verification, C99, partial recovery and tamper checks")


with tempfile.TemporaryDirectory() as directory:
    main(Path(directory))
