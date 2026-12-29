"""Black-box CLI and JSON Lines tests. No project dependencies."""
import copy
import hashlib
import json
import os
import subprocess
import tempfile
import tomllib
from pathlib import Path

def call(*args, data=b"", code=0):
    p = subprocess.run(["target/release/demolab", *args], input=data, capture_output=True)
    assert p.returncode == code, (args, p.stdout[:400], p.stderr)
    return json.loads(p.stdout)

def batch(data, root, code=0):
    p = subprocess.run(["target/release/demolab", "api", "--out", root], input=data, capture_output=True)
    assert p.returncode == code, (p.stdout[:400],p.stderr)
    return [json.loads(line) for line in p.stdout.splitlines()]

version = tomllib.loads(Path("Cargo.toml").read_text())["package"]["version"]
banner = subprocess.check_output(["target/release/demolab", "--version"], text=True).strip()
assert banner == f"demolab {version} demolab.pcm.v1", banner
help_text = subprocess.check_output(["target/release/demolab", "--help"], text=True)
assert help_text.startswith(f"Demolab v{version} "), help_text[:80]
# Close the reader before launch so this also catches small writes deterministically.
if os.name == "posix":
    for flag in ("--help", "--version"):
        reader, writer = os.pipe()
        os.close(reader)
        with os.fdopen(writer, "wb") as stream:
            result = subprocess.run(["target/release/demolab", flag], stdout=stream, stderr=subprocess.PIPE)
        assert result.returncode == 0 and not result.stderr, (flag, result.returncode, result.stderr)
print("PASS CLI metadata", banner)

with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    r = call("new", "relay")
    assert call("schema") == call("describe")["result"]["schema"]
    assert call("check","-",data=json.dumps(r).encode())["result"]["recipe"] == r
    before = Path("examples/relay.json")
    edited = call("set",before,"/cues/1/sound/pitch","120")
    assert call("diff",before,"-",data=json.dumps(edited).encode())["result"]["first_frame"] >= 31200
    assert call("diff",before,before)["result"]["identical_pcm"]
    assert call("set",before,"/cues/0/gaim","42",code=2)["error"]["code"] == "pointer"
    assert call("music","--bpm","0",code=2)["error"]["path"]=="cues[0].sound.bpm"
    assert call("speech","Ready.","--voice","industrial")["cues"][0]["sound"]["pitch"]==83
    assert call("sfx","laser","--seed","99")["seed"]==99
    assert call("render",before,"--out",root/"mix","--stems")["result"]["clipped"]==0
    assert call("verify",root/"mix"/"receipt.json")["result"]["verified"]
    assert not call("render",before,"--out",root/"mix",code=1)["ok"]
    path=root/"mix"/"sfx.wav"
    wav=bytearray(path.read_bytes())
    wav[44+4*400+2]^=1
    path.write_bytes(wav)
    err=call("verify",root/"mix",code=1)["error"]
    assert "frame 400, channel 1" in err["message"] and err["path"]=="sfx.wav"
    good=Path("examples/bank.jsonl").read_bytes()
    assert all(row["ok"] for row in batch(good,root/"bank"))
    for case in ("confirm","warning","battle"):
        assert call("verify",root/"bank"/case)["ok"]
    invalid=copy.deepcopy(r)
    invalid["cues"][0]["sound"]["unexpected"]=1
    bad=json.dumps({"id":"bad","op":"render","recipe":invalid}).encode()
    edit=json.dumps({"op":"edit","recipe":r,"changes":{"/cues/1/sound/pitch":120}}).encode()
    unsafe=good.splitlines()[0].replace(b'confirm',b'../escape')
    lines=b'\n'.join([bad, b'x'*100000,unsafe,edit,good.splitlines()[0]])
    replies=batch(lines,root/"again",3)
    assert [r["ok"] for r in replies]==[False,False,False,True,True]
    assert replies[0]["id"]=="bad" and replies[1]["error"]["code"]=="budget"
    assert replies[3]["result"]==edited
    assert not (root/"escape").exists()
    assert not (root/"again"/"bad").exists()
    assert not batch(good.splitlines()[0],root/"again",3)[0]["ok"]
    print("PASS CLI recipes, edits, diff, stems, tamper detection, batch recovery and safe paths")

with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    catalog=call("voices")["result"]
    classic=call("voice","Airlock?")
    connected=call("voice","Airlock?","--refinery","{}")
    assert connected["cues"][0]["sound"]["refinery"]==catalog["refinery"]["defaults"]
    pointer="/cues/0/sound/refinery"
    assert call("set","-",pointer,"{}",data=json.dumps(classic).encode())==connected
    assert call("set","-",pointer,"null",data=json.dumps(connected).encode())==classic
    assert call("cry","fall","--refinery",'{"join_ms":0}')["cues"][0]["sound"]["refinery"]["join_ms"]==0
    for value in ('{"join_ms":51}','{"band_hz":null}','{"expression":-1}','{"alien":1}',"{"):
        assert not call("voice","Go","--refinery",value,code=2)["ok"]
    assert catalog==call("describe")["result"]["voices"]
    r=call("voice","QSOL","--pronounce","qsol=kUsOl","--accent","broad","--character","scout","--radio","40")
    frozen=call("freeze","-",data=json.dumps(r).encode())
    assert batch(json.dumps({"op":"freeze","recipe":r}).encode(),root)[0]["result"]==frozen
    phones=frozen["cues"][0]["sound"]["phones"]
    assert "".join(p["symbol"] for p in phones)=="_kUsOl"
    assert call("set","-","/cues/0/sound/phones/2/stress","2",data=json.dumps(frozen).encode())["cues"][0]["sound"]["phones"][2]["stress"]==2
    assert call("cry","fall","--seed","3","--out",root/"fall","--stems")["result"]["clipped"]==0
    assert call("verify",root/"fall")["result"]["verified"]
    for args in [("voice","Go","--pronounce","go=gO,go=go"),("cry","speech"),("voice","Go","--radio","101"),("cry","fall","--pronounce","go=gO")]:
        assert not call(*args,code=2)["ok"]
    replies=batch(Path("examples/voice-bank.jsonl").read_bytes(),root)
    assert [row["id"] for row in replies]==["dispatch","impact","scout"]
    assert all(call("verify",root/row["id"])["result"]["verified"] for row in replies)
    print("PASS Voice Factory prompts, overrides, freeze, segment edit, cries and bank replay")

with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    assert call("patches")["result"] == call("describe")["result"]["patches"]
    designer=call("new","dockyard")
    assert designer==call("check","examples/dockyard.json")["result"]["recipe"]
    assert call("noise","turbine","--throttle","80")["cues"][0]["sound"]["throttle"]==80
    for material in ("water","snow"):
        assert call("noise","footstep","--surface",material)["cues"][0]["sound"]["surface"]==material
    flags=["noise","footstep","--surface","metal","--variation","7","--seed","13"]
    foot=call(*flags)
    frozen=call("freeze","-",data=json.dumps(foot).encode())
    assert frozen["cues"][0]["sound"]["layers"][0]["id"]=="heel"
    jobs=subprocess.check_output(["target/release/demolab","variants","-","--count","4"],input=json.dumps(foot).encode())
    assert jobs==subprocess.check_output(["target/release/demolab",*flags,"--count","4"])
    expected=batch(jobs,root/"api")
    result=subprocess.check_output(["target/release/demolab",*flags,"--count","4","--out",root/"direct"])
    actual=[json.loads(line) for line in result.splitlines()]
    assert [r["id"] for r in actual]==[f"footstep-metal-v{i:04}" for i in range(7,11)]
    for a,b in zip(actual,expected,strict=True):
        assert a["result"]["wav_sha256"]==b["result"]["wav_sha256"]
        assert call("verify",root/"direct"/a["id"])["result"]["verified"]
    assert call("noise","engine","--throttle","100","--duration-ms","1000","--out",root/"loop")["result"]["frames"]==48000
    assert not call("noise","rain","--throttle","10",code=2)["ok"]
    assert not call("noise","engine","--count","0",code=2)["ok"]
    assert not call("noise","footstep","--count","2","--variation","4294967295","--out",root/"overflow",code=2)["ok"]
    assert not (root/"overflow").exists()
    print("PASS patch discovery, identical direct and piped variant exports, replay and overflow")

with tempfile.TemporaryDirectory() as tmp:
    root=Path(tmp)
    suite=call("new","suite")
    assert suite==call("tracker","suite")
    yard=call("tracker","switchyard")
    filled=call("cell","examples/switchyard.json","east","0","bell","interpolate","--field","velocity","--to-row","12")
    assert [n["velocity"] for n in filled["cues"][0]["sound"]["patterns"][0]["notes"][:5]]==[48,60,68,84,96]
    path="/cues/0/sound/patterns/0/automation"
    curves=yard["cues"][0]["sound"]["patterns"][0]["automation"]
    flat=call("set","-",path,"[]",data=json.dumps(yard).encode())
    assert call("set","-",path,json.dumps(curves),data=json.dumps(flat).encode())==yard
    assert not call("cell","examples/switchyard.json","east","0","bell","interpolate","--field","velocity","--to-row","4",code=2)["ok"]
    for preset in ("title","stage","boss"):
        score=call("tracker",preset)
        assert score==call("new",preset)
        assert score["cues"][0]["sound"]["instruments"]==suite["cues"][0]["sound"]["instruments"]
        assert all(x["pattern"].startswith(preset) for x in score["cues"][0]["sound"]["order"])
    # A second pass through the stage arrangement must reproduce the exported loop exactly.
    stage=call("tracker","stage")
    call("tracker","stage","--out",root/"single")
    stage["cues"][0]["sound"]["order"]*=2
    call("render","-","--out",root/"double",data=json.dumps(stage).encode())
    assert (root/"double"/"mix.wav").read_bytes()[44:]==(root/"single"/"mix.wav").read_bytes()[44:]*2
    assert call("tracker","stage","--bpm","137","--seed","13","--out",root/"stage","--stems")["result"]["clipped"]==0
    assert call("verify",root/"stage")["result"]["verified"]
    changed=call("cell","examples/suite.json","title","0","lead","72","--length","2","--velocity","90")
    update=call("describe")["result"]["tracker"]["cell"]
    result=batch(json.dumps({"op":"cell","recipe":suite,"cell":update}).encode(),root)[0]
    assert result["result"]==changed
    clear=call("cell","-","title","0","lead","off",data=json.dumps(changed).encode())
    assert len(clear["cues"][0]["sound"]["patterns"][0]["notes"])==len(suite["cues"][0]["sound"]["patterns"][0]["notes"])-1
    assert not call("cell","-","title","1","lead","70",data=json.dumps(changed).encode(),code=2)["ok"]
    assert not call("tracker","relay",code=2)["ok"]
    print("PASS tracker discovery, shared bank, cell edits, stem export and verify")

with tempfile.TemporaryDirectory() as tmp:
    root=Path(tmp)
    assert call("mappings")["result"]==call("describe")["result"]["spectral"]
    for name,sha in [
        ("orbit","1f96e123aa443115ea89684dcf7cf8a84be43fb295ca0819064b388f830eda4e"),
        ("flux","8318143f93ea3a4ea251bb76d08e73a1adf7c24aebf03a23ad1468c9fecece82")
    ]:
        r=call("spectral",name)
        assert r==call("new",name)
        data=json.dumps(r).encode()
        v=call("inspect","-",data=data)["result"]
        assert v["wav_sha256"]==sha and v["clipped"]==0
        assert len(v["spectrum"]["power_q20"])==2049
        assert v["lineage"][0]["data_sha256"]==hashlib.sha256(
            json.dumps(r["cues"][0]["sound"]["source"]["values"],separators=(",",":")).encode()).hexdigest()
        f=call("freeze","-",data=data)
        export=call("render","-","--out",root/name,"--stems",data=json.dumps(f).encode())["result"]
        assert export["plan_sha256"]==v["plan_sha256"] and export["wav_sha256"]==sha
        assert json.loads((root/name/"receipt.json").read_bytes())["lineage"]==v["lineage"]
        assert call("verify",root/name)["result"]["verified"]
        assert call("inspect","-","--at",str(v["frames"]),data=data,code=2)["error"]["path"]=="at"
    custom=call("spectral","orbit","--values","[-6,3,0,12]","--source","speed","--revision","lap-2",
                "--mapping","rank","--root","60","--bpm","220","--seed","4294967295")
    assert custom["cues"][0]["sound"]["source"]==dict(id="speed",revision="lap-2",values=[-6,3,0,12])
    req=dict(op="inspect",recipe=custom,at=100)
    rows=batch(b'\n'.join(json.dumps(x).encode() for x in [dict(req,op="check"),req]),root,3)
    assert not rows[0]["ok"] and rows[1]["result"]["spectrum"]["windows"]==1
    assert call("spectral","orbit","--values","[]",code=2)["error"]["path"].endswith("values")
    probe=Path("examples/oscillator.json")
    options=dict(midi=93,start=11800,end=12201)
    standard=call("inspect",probe,"--at","12000")["result"]
    detailed=call("inspect",probe,"--at","12000","--workbench",json.dumps(options))["result"]
    assert {k:v for k,v in detailed.items() if k!="workbench"}==standard
    request=dict(op="inspect",recipe=json.loads(probe.read_bytes()),at=12000,workbench=options)
    results=batch(b"\n".join(json.dumps(x).encode() for x in [dict(request,op="plan",at=None),request]),root,3)
    assert results[0]["error"]["path"]=="workbench" and results[1]["result"]==detailed
    assert len(detailed["workbench"]["signal"]["wave"])==401
    for value in ('{"midi":100}','{"start":24000}','{"bad":3}','{"midi":69.1}',"{"):
        assert not call("inspect",probe,"--workbench",value,code=2)["ok"]
    print("PASS spectral reference WAVs, inspection, frozen plans, receipts and CLI/API validation")

    orbit=Path("examples/orbit.json")
    gesture={"points":[{"row":0,"value":87},{"row":1,"value":61}]}
    def raw(r):
        return json.dumps(r,separators=(",",":")).encode()
    revised=call("curve",orbit,json.dumps(gesture),"--cue","signal")
    mapped=call("derive","-",data=raw(revised))
    assert call("remap","-",data=raw(mapped))==call("freeze","-",data=raw(revised))
    assert call("undo","-",data=raw(revised))==call("new","orbit")
    changed=call("cell","-","series","0","bass","50","--length","2","--velocity","62",data=raw(mapped))
    assert call("undo","-",data=raw(changed))==mapped
    assert call("original","-",data=raw(changed))==call("freeze",orbit)
    take=root/"derived"
    result=call("render","-","--out",take,data=raw(changed))["result"]
    checked=call("check",take/"recipe.json")["result"]
    assert json.loads((take/"recipe.json").read_bytes())==changed
    assert checked["lineage"]==result["lineage"]==json.loads((take/"receipt.json").read_bytes())["lineage"]
    assert checked["lineage"][0]["edition"]["note_edits"]==1
    call("verify",take)
    assert not call("curve",orbit,'{"points":[{"row":64,"value":5}]}',code=2)["ok"]
    print("PASS curve, derive, note edits, recovered frozen mapping and checked history")


with tempfile.TemporaryDirectory() as tmp:
    root=Path(tmp)
    trace=Path("examples/chase-trace.json").read_bytes()
    assert call("conductor","living")==call("new","living")
    score=call("conductor","chase")
    assert score==call("new","chase")==call("conductor","chase","--trace","-",data=trace)
    assert call("describe")["result"]["conductor"]["frames_per_tick"]==800
    schedule=call("conduct","examples/chase.json")["result"]
    timeline=schedule["schedules"][0]["schedule"]
    assert timeline["targets"][2:4]==[134400,134400]
    assert timeline["decisions"][2]["intensity_tick"]==164
    assert len(timeline["decisions"])==11 and schedule["runs"][0]["stingers"]==6
    job=dict(op="conduct",recipe=score)
    assert batch(json.dumps(job).encode(),root)[0]["result"]==schedule
    for name,sha in [
        ("chase","54531467b94b1355af55ea46583b71d025639ee093d714ef27f6d8bfcd56b27f"),
        ("patrol","e73dc590a3d766802aa790d560012ea7035b9d37c2d1d285bc6ea3dcd35edd73")
    ]:
        out=root/name
        report=call("conductor",name,"--out",out,"--stems")["result"]
        assert report["frames"]==614400 and report["wav_sha256"]==sha and report["clipped"]==0
        assert (out/"mix.wav").read_bytes()==(out/"music.wav").read_bytes()
        assert call("verify",out)["result"]["receipt"]["runs"]==report["runs"]
        frozen=call("freeze",out/"recipe.json")
        assert call("plan","-",data=json.dumps(frozen).encode())["result"]["plan_sha256"]==report["plan_sha256"]
    assert call("conductor","patrol","--trace","examples/chase-trace.json","--grid","bar","--out",root/"bar")["result"]["runs"][0]["past_last_grid"]==1
    assert not call("conduct","examples/suite.json",code=2)["ok"]
    assert not call("conductor","chase","--trace","-",data=b'[{"tick":0}]',code=2)["ok"]
    assert not call("conductor","chase","--fade-rows","10",code=2)["ok"]
    print("PASS 60 Hz gameplay trace, beat collisions, stingers, conductor receipts and frozen schedules")

    assert call("mixer")["result"]==call("describe")["result"]["mixer"]
    for scene,sha in [
        ("master","8f2db529f3b52ce33b07d84598c2b006428264f601fb05f48e6808fb91c37568"),
        ("indoor","3070059fcde57f2794a846aacd6956348bd5d3139aeca5c664154d1c4051ab5e"),
        ("outdoor","6e792796926074268ad25f4b8dd728079f2843d5d3859f184061a98d277a2aa3")
    ]:
        take=call("mix","examples/airlock.json","--preset",scene)
        preset=call("new",scene)
        assert take==dict(preset,name="Airlock")
        inputs=json.dumps(take).encode()
        out=root/scene
        stats=call("meters","-",data=inputs)["result"]
        assert stats["wav_sha256"]==sha and stats["frames"]==273600 and stats["clipped"]==0
        assert stats["meters"]["music"]["duck_pct"]==68 and stats["meters"]["keyed_frames"]>0
        assert stats["meters"]["speech"]["compression_pct"]>0
        result=call("render","-","--stems","--out",out,data=inputs)["result"]
        assert result["meters"]==stats["meters"]
        assert call("verify",out)["result"]["receipt"]["mixer_sha256"]==stats["mixer_sha256"]
        assert hashlib.sha256((out/"mix.wav").read_bytes()).hexdigest()==sha
        assert batch(json.dumps(dict(op="meters",recipe=take)).encode(),root)[0]["result"]==stats
    assert call("set",before,"/cues/0/bus",'"sfx"')["cues"][0]["bus"]=="sfx"
    assert call("set",before,"/cues/0/spatial",'{"x_cm":25}')["cues"][0]["spatial"]["x_cm"]==25
    assert not call("mix",before,"--preset","cathedral",code=2)["ok"]
    assert not call("set",before,"/mixer",'{"music":{"compressor":{"ratio":21}}}',code=2)["ok"]
    print("PASS Airlock profiles, preset edits, metering, reference SHA-256 and wet stem receipts")
