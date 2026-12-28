"""Build the R001 listening set from the release renderer. No playback."""
import array
import copy
import hashlib
import json
import math
from pathlib import Path
import subprocess
import sys
import wave

CLI = "./demolab" if Path("demolab").is_file() else "target/release/demolab"
RAMPS = (1, 5, 10, 20, 50, 100)


def read(path):
    return json.loads(Path(path).read_bytes())


def cli(*args, recipe=None):
    return json.loads(subprocess.check_output(
        [CLI, *args], input=json.dumps(recipe).encode() if recipe else None))


def pcm(path):
    with wave.open(str(path)) as w:
        assert (w.getnchannels(), w.getframerate(), w.getsampwidth()) == (2, 48000, 2)
        samples = array.array("h", w.readframes(w.getnframes()))
    if sys.byteorder != "little":
        samples.byteswap()
    return samples


def save(path, samples):
    data = array.array("h", samples)
    if sys.byteorder != "little":
        data.byteswap()
    with wave.open(str(path), "wb") as w:
        w.setparams((2, 2, 48000, 0, "NONE", ""))
        w.writeframes(data.tobytes())


def rms(x):
    return math.sqrt(sum(v*v for v in x)/len(x))


def join(x, t):
    delta = lambda i: abs(x[i]-x[i-1])
    return dict(step=delta(t), near=max(delta(i) for i in range(max(1,t-240), min(len(x),t+241)) if i!=t),
                waveform=list(x[t-12:t+13]))


def metrics(data, times, clips):
    left, right = data[::2], data[1::2]
    channels = [dict(rms=rms(x), dc=sum(x)/len(x), joins=[join(x,t) for t in times])
                for x in (left, right)]
    denom = math.prod(math.sqrt(max(0,c["rms"]**2-c["dc"]**2)) for c in channels)
    corr = (sum(l*r for l,r in zip(left,right))/len(left)-channels[0]["dc"]*channels[1]["dc"])/denom if denom else None
    return dict(channels=channels, correlation=corr, peak=max(map(abs,data)), clipped=clips,
                rms=rms(data), frames=len(left), at=times)


def fade(loops, points, ms, equal):
    old = loops[40]
    out = old[:]
    length = ms*48
    clips = 0
    for p in points:
        start = p["frame"]
        new = loops[p["throttle"]]
        out[2*start:] = new[2*start:]
        for i in range(length):
            u = i/length
            a,b = (math.cos(u*math.pi/2),math.sin(u*math.pi/2)) if equal else (1-u,u)
            for ch in (0,1):
                k = (start+i)*2+ch
                v = round(a*old[k]+b*new[k])
                out[k] = min(32767,max(-32768,v))
                clips += v != out[k]
        old = new
    return out, clips


def build(root):
    root.mkdir(parents=True)
    # Independent defects for the join and overload counters.
    spike = [0]*601
    spike[300:] = [32767]*301
    assert join(spike,300)["step"]==32767 and join(spike,300)["near"]==0
    assert join(spike,301)["near"]==32767
    hot = [32767]*200
    assert fade({40:hot,100:hot},[dict(frame=0,throttle=100)],1,True)[1]>0
    report = {}
    def render(name, recipe, times=(), stems=False):
        dest = root/name
        cli("render","-","--out",dest,*(["--stems"] if stems else []),recipe=recipe)
        cli("verify",dest)
        data = pcm(dest/"mix.wav")
        files = read(dest/"receipt.json")["files"]
        m = report[name] = metrics(data,times,files["mix.wav"]["clipped"])
        if times:
            spec = cli("inspect","-","--at",str(times[0]),recipe=recipe)["result"]["spectrum"]
            (dest/"spectrum.json").write_text(json.dumps(spec))
            m["centroid_millihz"] = spec["centroid_millihz"]
            power = spec["power_q20"]
            m["percent_above_4k"] = 100*sum(power[342:])/sum(power) if sum(power) else None
        return data

    stock = cli("freeze","examples/engine.json")
    def take(initial, points, ms=10, mode="continuous"):
        r = copy.deepcopy(stock)
        r["cues"][0]["sound"].update(throttle=initial,drive=dict(mode=mode,ramp_ms=ms,points=points))
        return r

    loops = {}
    for load in (0,40,100):
        stock["cues"][0]["sound"]["throttle"] = load
        loops[load] = render(f"loop-{load}",stock)
    assert [read(root/f"loop-{x}"/"receipt.json")["files"]["mix.wav"]["sha256"]
            for x in (0,40,100)] == [
        "9b4ddd1ae109c81759d21cb817637d4579ea7ba9da463146ebbe5a7804718eb8",
        "30a8a9371f39cbbee8ece98236f9bbaab2683c83352488f8358d8f44d7fc6887",
        "6f98242108ee39e4f42a25d44779a8dec87bf0329bceefcde4fa8ad943a250c6",
    ]
    repeat = loops[40]*2
    save(root/"repeat.wav",repeat)
    report["repeat"] = metrics(repeat,[96000],0)
    points = read("examples/revs.json")["cues"][0]["sound"]["drive"]["points"]
    times = [p["frame"] for p in points]
    direct = render("direct",take(40,points,0,"direct"),times)
    for i,x in enumerate([40,100,0,40]):
        assert direct[i*48000:(i+1)*48000]==loops[x][i*48000:(i+1)*48000]
    render("phase",take(40,points,0),times)
    for ms in RAMPS:
        for method in ("linear","equal","continuous"):
            name = f"{method}-{ms}"
            if method=="continuous":
                data = render(name,take(40,points,ms),times)
            else:
                data,clips = fade(loops,points,ms,method=="equal")
                save(root/(name+".wav"),data)
                report[name] = metrics(data,times,clips)
            m = report[name]
            m["ramp_ms"] = ms
            m["first_difference"] = next(i//2 for i,(a,b) in enumerate(zip(direct,data)) if a!=b)
            m["fade_rms"] = [rms(data[2*t:2*(t+48*ms)]) for t in times]
            # Compare each 1 ms slice to the quieter and louder input in that same slice.
            ratios = []
            for p,x in zip(points,[40,100,0]):
                for i in range(ms):
                    k=2*(p["frame"]+48*i)
                    a,b=sorted(rms(loops[l][k:k+96]) for l in (x,p["throttle"]))
                    v=rms(data[k:k+96])
                    ratios.append((v/a,v/b))
            m["min_vs_quieter"]=min(a for a,b in ratios)
            m["max_vs_louder"]=max(b for a,b in ratios)
    smooth = pcm(root/"continuous-10/mix.wav")
    target = .2*min(rms(direct),rms(smooth))
    for name,data in (("A",direct),("B",smooth)):
        gain=target/rms(data)
        save(root/(name+".wav"),(round(v*gain) for v in data))
    cycle = render("cycle",take(0,points[:2]),times[:2])
    assert cycle[-9600:]==loops[0][-9600:]
    report["cycle"]["seam"] = [join((cycle*2)[c::2],96000) for c in range(2)]
    for name,initial,steps in (("acceleration",0,[dict(frame=400+i*800,throttle=i) for i in range(101)]),
                               ("release",100,[dict(frame=24000,throttle=0,load=0)]),
                               ("rapid",40,[dict(frame=24000+i*127,throttle=100*(i%2)) for i in range(40)])):
        render(name,take(initial,steps),[s["frame"] for s in steps])
    for name in ("direct","continuous-10"):
        mix = read(root/name/"recipe.json")
        mix["cues"].append(dict(id="signal",at=24240,gain=45,sound=dict(kind="sfx",patch="pickup")))
        render("mixed-"+name,mix,times)
    for room in ("indoor","outdoor"):
        scene = cli("mix","examples/airlock.json","--preset",room)
        for suffix in ("","-mirror"):
            if suffix:
                path = scene["cues"][0]["spatial"]
                path["x_cm"] *= -1
                path["to"][0] *= -1
            name = room+suffix
            render(name,scene,stems=True)
            fx = pcm(root/name/"sfx.wav")
            report[name]["approach_rms"] = [rms(fx[16000+c:102400:2]) for c in (0,1)]
        for stem in ("speech.wav","music.wav"):
            assert (root/room/stem).read_bytes()==(root/(room+"-mirror")/stem).read_bytes()
    assert all(m["clipped"]==0 for m in report.values())
    (root/"measurements.json").write_text(json.dumps(report,indent=2))
    (root/"listening.txt").write_text(
        "Start quietly. A.wav = direct, B.wav = continuous 10 ms, RMS matched and attenuated.\n"
        "Device / listener / date / file / clicks / smoothness / pitch / character / delay / "
        "stereo / fatigue / pickup and speech clarity / gameplay suitability / preference:\n")
    with (root/"SHA256SUMS").open("w") as f:
        for p in sorted(root.rglob("*")):
            if p.is_file() and p.name!="SHA256SUMS":
                print(hashlib.sha256(p.read_bytes()).hexdigest(),p.relative_to(root),file=f)


if __name__=="__main__":
    build(Path(sys.argv[1]))
