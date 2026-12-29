"""Black-box cartridge tests using only the standard library."""
from pathlib import Path
import hashlib
import json
import subprocess as sp
import tempfile

CLI = "target/release/demolab"
manifest = Path("examples/relay-bank.json")
log = Path("examples/relay-events.json")
sha = "21f3ad034ebf5d075f4291f257d05522e09a6b823e4db67e06cc61e86f0fb9de"


def run(*args, data=None, code=0):
    p = sp.run([CLI, *args], input=data, capture_output=True)
    assert p.returncode == code, (p.stdout[:500], p.stderr)
    return json.loads(p.stdout)


with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    bank, wav = root/"relay.dmlb", root/"relay.wav"
    meta = run("pack", manifest, "--out", bank)["result"]
    assert meta == run("bank", bank)["result"]
    assert meta["bank_bytes"] == 2008 and meta["pcm_bytes"] == 1704768
    assert meta["bank_sha256"] == hashlib.sha256(bank.read_bytes()).hexdigest()
    assert run("cartridge")["result"] == run("describe")["result"]["cartridge"]
    assert not run("pack", manifest, "--out", bank, code=1)["ok"]
    assert not run("bank", manifest, code=2)["ok"]
    recovered = run("unpack", bank)
    run("pack", "-", "--out", root/"roundtrip", data=json.dumps(recovered).encode())
    assert (root/"roundtrip").read_bytes() == bank.read_bytes()
    replay = run("replay", bank, log, "--block", "1", "--out", wav)["result"]
    assert replay["max_active"]==3 and replay["replacements"]==0
    assert meta["renders"]==meta["unique_clips"]==6 and meta["saved_pcm_bytes"]==0
    assert replay["clipped"] == 0 and replay["frames"] == 614400 and replay["events"] == 28
    assert replay["wav_sha256"] == hashlib.sha256(wav.read_bytes()).hexdigest() == sha
    assert not run("replay", bank, log, "--out", wav, code=1)["ok"]
    assert run("replay", bank, log, "--block", "4096")["result"] == replay
    bad = dict(json.loads(log.read_bytes()), bank_sha256="0"*64)
    assert not run("replay", bank, "-", "--out", root/"missing", data=json.dumps(bad).encode(), code=2)["ok"]
    assert not (root/"missing").exists()
    requests = [dict(op="pack", manifest=recovered),
                dict(op="replay", manifest=recovered, log=json.loads(log.read_bytes()), block=79)]
    answers = sp.check_output([CLI, "api"], input=b"\n".join(json.dumps(q).encode() for q in requests))
    pack, played = [json.loads(row)["result"] for row in answers.splitlines()]
    assert bytes.fromhex(pack.pop("bank_hex")) == bank.read_bytes() and pack == meta
    assert played == replay
    actual = sp.run(["target/release/examples/relay_run", bank, "--demo", "--log", root/"take.json"],
                    check=True, capture_output=True)
    assert b"10/12" in actual.stderr
    assert json.loads((root/"take.json").read_bytes()) == json.loads(log.read_bytes())
    assert actual.stdout == wav.read_bytes()[44:]
    sp.run(["cc", "-std=c99", "-DDML_TEST_RELAY", "-Wall", "-Wextra", "-Werror", "-Isdk", "tests/device.c", "-Ltarget/release",
            "-ldemolab_core", "-Wl,-rpath,"+str(Path("target/release").resolve()), "-o", root/"device"], check=True)
    assert sp.check_output([root/"device", bank, log]) == actual.stdout
    edges = Path("examples/relay-edges.json")
    run("replay",bank,edges,"--out",root/"edges.wav")
    reference = (root/"edges.wav").read_bytes()[44:]
    assert not any(reference[:127*4]) and any(reference[127*4:128*4])
    assert reference[-8:-4] == bytes(4) and reference[-4:] == reference[127*4:128*4]
    for block in (1,64,127,128,256,317,512,1024):
        assert run("replay",bank,log,"--block",str(block))["result"] == replay
        for fixture, expected in ((log,actual.stdout),(edges,reference)):
            assert sp.check_output([root/"device",bank,fixture,str(len(expected)//4),str(block)]) == expected
    print("PASS DMLB round trip, CLI, JSON Lines, native Relay Run and C99 PCM parity", sha)
