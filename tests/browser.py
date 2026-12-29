"""Test the offline studio and the project Pages path in Chrome."""
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from threading import Thread
import hashlib
import io
import zipfile
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
import tomllib
from playwright.sync_api import expect, sync_playwright
import re

def main():
    with sync_playwright() as playwright, tempfile.TemporaryDirectory() as tmp:
        browser = playwright.chromium.launch(args=["--mute-audio"],executable_path=shutil.which("google-chrome") or shutil.which("chromium"))
        page = browser.new_page(viewport={"width": 1440, "height": 960})
        page.set_default_timeout(8000)
        errors = []
        page.on("pageerror", lambda err: errors.append(str(err)))
        page.on("console",lambda msg: print("browser",msg.type,msg.text[:200]) if msg.type=="error" else None)
        page.on("request",lambda req: errors.append(req.url) if req.url.startswith("http") else None)
        page.context.set_offline(True)
        page.goto(Path("dist/index.html").resolve().as_uri())
        page.wait_for_selector("main:not([inert])")
        def click(key):
            page.locator("#"+key).click()
        def interrupt():
            page.evaluate("""() => {
              Object.defineProperty(document,'hidden',{value:true,configurable:true});
              document.dispatchEvent(new Event('visibilitychange'));
              delete document.hidden;
              document.dispatchEvent(new Event('visibilitychange'));
            }""")

        def defer_resume(key):
            page.evaluate("""key => {
              const resume=AudioContext.prototype.resume;
              AudioContext.prototype.resume=function(){
                AudioContext.prototype.resume=resume;
                return new Promise((resolve,reject)=>{
                  window.settle=fail=>fail?reject(Error('cancelled resume')):resolve();
                });
              };
              document.getElementById(key).click();
            }""",key)
            interrupt()

        def save(key):
            with page.expect_download() as item:
                click(key)
            return item.value.path().read_bytes()
        def compare(name, bus="mix"):
            path=Path(tmp)/name
            subprocess.run(["target/release/demolab","render",f"examples/{name}.json","--out",str(path),"--stems"],check=True,capture_output=True)
            wav=save("export")
            assert wav==(path/f"{bus}.wav").read_bytes()
            print(name,bus,len(wav),hashlib.sha256(wav).hexdigest())
        click("edit")
        page.locator("#agent summary").click()
        click("queueJob")
        assert json.loads(page.input_value("#jobsText"))["id"]=="take-1"
        page.fill("#jobId","TAKE-1")
        click("queueJob")
        expect(page.locator("#jobsSummary")).to_contain_text("already used")
        source=Path("examples/bank.jsonl")
        page.set_input_files("#jobsFile",source)
        expect(page.locator("#jobsText")).to_have_value(source.read_text())
        assert save("saveJobs")==source.read_bytes()
        page.fill("#jobsText","{\n"+source.read_text())
        click("dryJobs")
        expect(page.locator("#jobsSummary")).to_contain_text("3 ready · 1 failed")
        page.fill("#jobsText",source.read_text())
        first=save("buildJobs")
        assert first==save("buildJobs")
        with zipfile.ZipFile(io.BytesIO(first)) as z:
            assert z.read("jobs.jsonl")==source.read_bytes()
            assert len(z.namelist())==5
            report=json.loads(z.read("report.json"))
            for row in report["jobs"]:
                assert hashlib.sha256(z.read(row["file"])).hexdigest()==row["wav_sha256"]
            z.extractall(Path(tmp)/"agent")
        replay=subprocess.check_output(["target/release/demolab","verify-batch",Path(tmp)/"agent"])
        assert json.loads(replay)["result"]==report
        page.locator("#agent summary").click()
        page.locator("#editor [data-close]").click()
        print("PASS offline agent queue, recovery, repeatable ZIP and native verification")
        click("gameTab")
        expect(page.locator("#bankCount")).to_have_text("6 / 32")
        page.set_viewport_size({"width":390,"height":844})
        assert page.evaluate("document.documentElement.scrollWidth<=innerWidth")
        page.set_viewport_size({"width":1440,"height":960})
        cli="target/release/demolab"
        bank=Path(tmp)/"run.dmlb"
        subprocess.run([cli,"pack","examples/relay-bank.json","--out",bank],capture_output=True,check=True)
        assert save("bankDownload")==bank.read_bytes()
        assert json.loads(save("bankManifest"))==json.loads(subprocess.check_output([cli,"unpack",bank]))
        log=json.loads(Path("examples/relay-events.json").read_bytes())
        assert json.loads(save("logSave"))==log
        click("logAudit")
        expect(page.locator("#voiceSummary")).to_contain_text("3 / 16 peak")
        report=json.loads(save("voiceSave"))
        assert report["log"]==log and report["storage"]["resident_pcm_bytes"]==1704768
        assert report["points"][-1]["frame"]==log["frames"] and report["stats"]["clipped"]==0
        page.locator("#voiceHistory button").last.click()
        assert "614400" in page.inner_text("#voicePoint")
        click("raceDemo")
        expect(page.locator("#raceMode")).to_have_text("Finish",timeout=23000)
        assert page.inner_text("#cellScore")=="10 / 12 cells"
        assert json.loads(save("logSave"))==log
        assert hashlib.sha256(save("logWav")).hexdigest()=="21f3ad034ebf5d075f4291f257d05522e09a6b823e4db67e06cc61e86f0fb9de"
        defer_resume("logPlay")
        click("logPlay")
        expect(page.locator("#raceMode")).to_have_text("Replay")
        page.evaluate("window.settle(true)")
        expect(page.locator("#raceMode")).to_have_text("Replay")
        interrupt()
        expect(page.locator("#raceMode")).to_have_text("Stopped")
        assert json.loads(save("logSave"))==log
        click("logPlay")
        expect(page.locator("#raceMode")).to_have_text("Replay")
        click("raceStop")
        click("road2")
        click("raceStart")
        expect(page.locator("#raceMode")).to_have_text("Drive")
        page.keyboard.press("a")
        page.wait_for_timeout(320)
        click("raceStop")
        live=save("logSave")
        assert any(e["command"]["op"]=="set" and e["command"]["pan"]==-65 for e in json.loads(live)["events"])
        path=Path(tmp)/"drive.wav"
        subprocess.run([cli,"replay",bank,"-","--block","107","--out",path],input=live,capture_output=True,check=True)
        assert path.read_bytes()==save("logWav")
        page.set_input_files("#logFile","examples/relay-events.json")
        expect(page.locator("#logMeta")).to_contain_text("28 events")
        click("emptyBank")
        expect(page.locator("#bankCount")).to_have_text("1 / 32")
        assert page.is_disabled("#raceStart")
        assert hashlib.sha256(save("logWav")).hexdigest()=="3070059fcde57f2794a846aacd6956348bd5d3139aeca5c664154d1c4051ab5e"
        page.fill("#assetName","twin")
        click("addAsset")
        expect(page.locator("#bankReuse")).to_contain_text("twin → scene")
        assert not page.is_visible("#voiceReport")
        page.set_input_files("#logFile","examples/relay-events.json")
        expect(page.locator("#cartStatus")).to_contain_text("another bank")
        page.set_input_files("#bankFile",str(bank))
        expect(page.locator("#bankCount")).to_have_text("6 / 32")
        assert save("bankDownload")==bank.read_bytes()
        click("studioTab")
        assert not errors,errors
        print("PASS DMLB studio export, 3D demo, live 2D steering, imported log and native replay")
        def native_recipe(recipe, bus="mix"):
            path=Path(tempfile.mkdtemp(dir=tmp))/("desk-"+bus)
            subprocess.run(["target/release/demolab","render","-","--select",bus,"--out",str(path)],
                           input=json.dumps(recipe).encode(),check=True,capture_output=True)
            return (path/f"{bus}.wav").read_bytes()
        indoor=json.loads(subprocess.check_output(["target/release/demolab","new","indoor"]))
        assert page.input_value("#scene")=="indoor"
        ids=page.locator("[id]").evaluate_all("nodes=>nodes.map(node=>node.id)")
        assert len(set(ids))==len(ids),[k for k in ids if ids.count(k)>1]
        assert page.inner_text("#spatialToggle")=="Spatial"
        assert "Frame" in page.inner_text("#position")
        assert save("export")==native_recipe(indoor)
        click("pin")
        click("propagate")
        expect(page.locator("#arrivalTime")).to_contain_text("L 8427 / R 8453")
        click("reflectPath")
        expect(page.locator("#arrivalTime")).to_contain_text("L 8453 / R 8427")
        page.fill("#space-y_cm","100")
        page.locator("#space-y_cm").press("Tab")
        page.select_option("#space-facing","left")
        page.fill("#ear-Z","-40")
        page.locator("#ear-Z").press("Tab")
        click("edit")
        positioned=json.loads(page.input_value("#code"))
        page.locator("#editor [data-close]").click()
        assert positioned["cues"][1:]==indoor["cues"][1:]
        assert positioned["cues"][0]["spatial"]["acoustics"]["listener_cm"]==[0,0,-40]
        assert save("export")==native_recipe(positioned)
        click("previewMono")
        expect(page.locator("#play")).to_contain_text("Stop")
        click("play")
        assert save("export")==native_recipe(positioned)
        page.set_viewport_size({"width":390,"height":844})
        assert page.evaluate("document.documentElement.scrollWidth<=innerWidth")
        page.set_viewport_size({"width":1440,"height":960})
        click("undo")
        click("pin")
        print("PASS 3D propagation, mirrored arrival, listener and mono preview")
        page.set_viewport_size({"width":390,"height":844})
        assert page.evaluate("document.documentElement.scrollWidth<=innerWidth")
        page.set_viewport_size({"width":1440,"height":960})
        assert json.loads(save("saveMeters"))["meters"]["music"]["duck_pct"]==68
        click("pin")
        page.locator("#roomPresets [value=outdoor]").click()
        assert "First change" in page.inner_text("#hint")
        click("undo")
        click("pin")
        def drag_plot(canvas,x,y,u,v):
            view=page.locator("#"+canvas)
            view.scroll_into_view_if_needed()
            box=view.bounding_box()
            page.mouse.move(box["x"]+box["width"]*x,box["y"]+box["height"]*y)
            page.mouse.down()
            page.mouse.move(box["x"]+box["width"]*u,box["y"]+box["height"]*v,steps=4)
            page.mouse.up()
        drag_plot("eqView",.52,.55,.52,.24)
        assert int(page.input_value("#eq-1"))>=5
        pair=json.loads(save("eqReport"))
        assert pair["before"]["wav_sha256"]!=pair["after"]["wav_sha256"]
        assert pair["before"]["spectrum"]["power_q20"]!=pair["after"]["spectrum"]["power_q20"]
        drag_plot("mapView",.38,.40,.44,.62)
        assert int(page.input_value("#pos-00"))!=-300
        page.select_option("#route","music")
        click("mute-sfx")
        assert json.loads(save("saveMeters"))["meters"]["sfx"]["peak"]==[0,0]
        click("mute-sfx")
        page.locator("#masterControls summary").first.click()
        page.select_option("#keyBus","sfx")
        assert page.is_disabled("#bus-sfx-duck")
        assert not page.is_disabled("#bus-speech-duck")
        page.locator("#masterControls summary").last.click()
        page.fill("#room-feedback","50")
        page.locator("#room-feedback").press("Tab")
        assert page.input_value("#room-feedback")=="50"
        click("solo2")
        click("edit")
        changed=json.loads(page.input_value("#code"))
        page.locator("#editor [data-close]").click()
        assert changed["cues"][0]["bus"]=="music"
        assert save("export")==native_recipe(changed,"music")
        page.select_option("#scene","relay")
        click("openMixer")
        assert page.is_visible("#desk")
        assert page.input_value("#bus-speech-gain")=="100"
        print("PASS Airlock mix, profile A/B, drag EQ, FFT pair, spatial motion, routing and solo WAV parity")
        page.select_option("#scene","master")
        master=json.loads(subprocess.check_output(["target/release/demolab","new","master"]))
        assert save("export")==native_recipe(master)
        assert page.locator("#masterHistory button").count()==15
        page.locator("#masterHistory button").last.click()
        assert "5.600" in page.inner_text("#masterWindow")
        page.fill("#master-width","0")
        page.press("#master-width","Tab")
        report=json.loads(save("saveMeters"))["meters"]["master"]
        assert report["side_rms"]==0 and report["correlation_milli"]==1000
        click("masterBypass")
        assert page.is_disabled("#master-width")
        master["mixer"]["master"].update(width=0,bypass=True)
        assert save("export")==native_recipe(master)
        click("masterToggle")
        assert not page.is_visible("#masterHistory")
        click("masterToggle")
        assert page.input_value("#master-width")=="100"
        print("PASS mastering, bypass, mono, RMS seek and export")
        page.select_option("#scene","living")
        compare("living","music")
        page.locator("#runInputs button").nth(3).click()
        assert "held by hysteresis" in page.inner_text("#runDecision")
        page.fill("#runMargin","0")
        page.press("#runMargin","Tab")
        assert "alert" in page.inner_text("#runDecision")
        page.fill("#runDuck","75")
        page.press("#runDuck","Tab")
        page.fill("#runGain","63")
        page.press("#runGain","Tab")
        locked=json.loads(save("runLock"))
        assert locked["cues"][0]["sound"]["living"]==dict(hysteresis=0,duck=75,stinger_gain=63)
        page.select_option("#runMode","classic")
        assert "living" not in json.loads(save("runSave"))
        page.select_option("#runMode","living")
        assert page.input_value("#runMargin")=="5"
        page.select_option("#scene","chase")
        compare("chase","music")
        assert page.locator("#runInputs button").count()==12
        assert "11 decisions" in page.inner_text("#runSummary")
        page.set_viewport_size({"width":390,"height":844})
        assert page.evaluate("document.documentElement.scrollWidth<=innerWidth")
        page.set_viewport_size({"width":1440,"height":960})
        def run_plan(r):
            reply=subprocess.check_output(["target/release/demolab","conduct","-"],input=json.dumps(r).encode())
            return json.loads(reply)["result"]["schedules"][0]["schedule"]
        chase=json.loads(Path("examples/chase.json").read_bytes())
        assert json.loads(save("runSave"))==run_plan(chase)
        click("pin")
        page.locator("#runInputs button").nth(2).click()
        assert "superseded" in page.inner_text("#runDecision")
        page.select_option("#runGrid","bar")
        assert "First change" in page.inner_text("#hint")
        page.fill("#runTick","100")
        page.fill("#runIntensity","95")
        page.select_option("#runSignal","hit")
        click("runInsert")
        assert page.locator("#runInputs button").count()==13
        page.fill("#runIntensity","76")
        click("runApply")
        trace=json.loads(save("runExport"))
        assert trace[2]==dict(tick=100,intensity=76,stinger="hit")
        click("runDelete")
        assert page.locator("#runInputs button").count()==12
        click("runDelete")
        assert page.locator("#runInputs button").count()==11
        page.set_input_files("#traceFile","examples/chase-trace.json")
        expect(page.locator("#runInputs button")).to_have_count(12)
        assert json.loads(save("runExport"))==chase["cues"][0]["sound"]["trace"]
        page.locator("#runStates summary").click()
        page.get_by_label("chase lead",exact=True).fill("41")
        page.get_by_label("chase lead",exact=True).press("Tab")
        assert json.loads(save("runLock"))["cues"][0]["sound"]["states"][2]["layers"]["lead"]==41
        page.locator("#runStates summary").click()
        click("undo")
        click("pin")
        defer_resume("runRecord")
        page.evaluate("window.settle(false)")
        expect(page.locator("#performance")).to_be_hidden()
        click("runRecord")
        expect(page.locator("#performance")).to_be_visible()
        interrupt()
        expect(page.locator("#liveMessage")).to_contain_text("stopped while hidden")
        expect(page.locator("#liveStates button").first).to_be_disabled()
        click("liveCancel")
        click("runRecord")
        expect(page.locator("#performance")).to_be_visible()
        page.locator("#liveStates button").last.click()
        expect(page.locator("#liveState")).to_have_text("redline")
        page.locator("#liveSignals button").first.click()
        expect(page.locator("#liveMessage")).to_contain_text("spot")
        click("liveKeep")
        recorded=json.loads(save("runLock"))
        recorded_trace=recorded["cues"][0]["sound"]["trace"]
        assert recorded_trace[0]["intensity"]==75 and recorded_trace[-1]["stinger"]=="spot"
        assert json.loads(save("runSave"))==run_plan(recorded)
        out=Path(tmp)/"live-take"
        subprocess.run(["target/release/demolab","render","-","--out",str(out)],check=True,
                       input=json.dumps(recorded).encode(),capture_output=True)
        assert save("export")==(out/"mix.wav").read_bytes()
        click("runRecord")
        expect(page.locator("#performance")).to_be_visible()
        click("liveCancel")
        assert json.loads(save("runExport"))==recorded_trace
        print("PASS chase grid, trace edits, live adaptive playback, stingers and frozen replay parity")
        page.select_option("#scene","orbit")
        compare("orbit","music")
        assert page.locator("#specLanes .specLane").count()==4
        assert "Peak" in page.inner_text("#specStats")
        page.set_viewport_size({"width":390,"height":844})
        assert page.evaluate("document.documentElement.scrollWidth<=innerWidth")
        page.set_viewport_size({"width":1440,"height":960})
        def native_report(recipe,*flags):
            p=subprocess.check_output(["target/release/demolab","inspect","-",*flags],input=json.dumps(recipe).encode())
            return json.loads(p)["result"]
        orbit=json.loads(Path("examples/orbit.json").read_bytes())
        report=json.loads(save("specDownload"))
        assert report==native_report(orbit)
        def revise(op,r,**kwargs):
            line=json.dumps(dict(op=op,recipe=r,**kwargs),separators=(",",":")).encode()
            return json.loads(subprocess.check_output([cli,"api"],input=line))["result"]
        reference=json.loads(save("specFreeze"))
        baseline=save("export")
        # Cancelling a stroke must not leave a draft or commit a revision.
        view=page.locator("#mappingPlot")
        view.scroll_into_view_if_needed()
        box=view.bounding_box()
        page.mouse.move(box["x"]+10,box["y"]+120)
        page.mouse.down()
        page.mouse.move(box["x"]+10,box["y"]+20)
        page.keyboard.press("Escape")
        page.mouse.up()
        assert page.is_disabled("#curveUndo") and page.input_value("#pointRow")=="0"
        assert json.loads(save("specFreeze"))==reference
        drag_plot("mappingPlot",.008,.9,.46,.26)
        gesture=json.loads(save("specFreeze"))
        edited_sound=gesture["cues"][0]["sound"]
        data=edited_sound["source"]["values"]
        assert data[0]>50 and data[1:]==orbit["cues"][0]["sound"]["source"]["values"][1:]
        assert edited_sound["history"]["edits"]==[dict(points=[dict(row=0,value=data[0])])]
        assert edited_sound["source"]["parent_sha256"]==report["lineage"][0]["source_sha256"]
        click("curveUndo")
        assert save("export")==baseline and page.is_disabled("#curveUndo")
        click("curveRedo")
        assert json.loads(save("specFreeze"))==gesture
        page.fill("#pointRow","4")
        page.press("#pointRow","Enter")
        page.fill("#pointValue","-8")
        page.press("#pointValue","Enter")
        assert page.input_value("#pointValue")=="-8"
        page.press("#mappingPlot","ArrowUp")
        assert page.input_value("#pointValue")=="-7"
        page.press("#mappingPlot","Control+z")
        assert page.input_value("#pointValue")=="-8"
        click("drawTool")
        drag_plot("mappingPlot",.18,.82,.35,.16)
        stroke=json.loads(save("specFreeze"))
        changes=stroke["cues"][0]["sound"]["history"]["edits"]
        assert len(changes)==3 and len(changes[-1]["points"])>=9
        mapped=orbit
        for change in changes:
            mapped=revise("curve",mapped,curve=change)
        assert revise("freeze",mapped)==stroke
        assert native_report(mapped)==json.loads(save("specDownload"))
        page.set_viewport_size({"width":390,"height":844})
        assert page.evaluate("document.documentElement.scrollWidth<=innerWidth")
        page.set_viewport_size({"width":1440,"height":960})
        click("pointTool")
        click("curveListen")
        expect(page.locator("#curveListen")).to_have_text("Stop original")
        click("curveListen")
        shaped=save("export")
        assert shaped!=baseline
        page.locator("#specLanes .specLane").nth(1).locator(".hit").first.click()
        assert page.input_value("#instrument")=="bass" and page.input_value("#pattern")=="series"
        assert save("export")==shaped
        page.select_option("#note","53")
        page.fill("#velocity","46")
        page.fill("#noteRows","1")
        click("writeCell")
        score=json.loads(save("scoreSave"))
        expected=revise("cell",revise("derive",mapped),cell=dict(cue="signal",pattern="series",row=0,
                        instrument="bass",note=dict(midi=53,length=1,velocity=46)))
        assert score==expected
        final_audio=save("export")
        assert final_audio!=shaped
        out=Path(tmp)/"studio-score"
        rendered=json.loads(subprocess.check_output([cli,"render","-","--out",out],input=json.dumps(score).encode()))
        assert (out/"mix.wav").read_bytes()==final_audio
        assert json.loads((out/"recipe.json").read_bytes())==score
        assert rendered["result"]["lineage"]==native_report(score)["lineage"]
        subprocess.run([cli,"verify",out],capture_output=True,check=True)
        click("scoreUndo")
        assert save("export")==shaped
        click("scoreRedo")
        assert save("export")==final_audio
        click("scoreRemap")
        assert json.loads(save("specFreeze"))==stroke
        click("curveRedo")
        assert json.loads(save("scoreSave"))==score
        page.select_option("#scene","flux")
        click("edit")
        page.set_input_files("#file",str(out/"recipe.json"))
        expect(page.locator("#code")).to_have_value(re.compile("original|origin"))
        click("apply")
        assert save("export")==final_audio
        page.locator("#scoreOrigin summary").click()
        assert json.loads(save("scoreOriginal"))==reference
        assert json.loads(save("scoreMapping"))==stroke
        assert rendered["result"]["lineage"][0]["edition"]["history_sha256"] in page.inner_text("#scoreHashes")
        page.set_viewport_size({"width":390,"height":844})
        assert page.evaluate("document.documentElement.scrollWidth<=innerWidth")
        page.set_viewport_size({"width":1440,"height":960})
        page.select_option("#scene","orbit")
        lane=page.locator("#specLanes .specLane").nth(1).locator(".hit")
        lane.first.press("ArrowRight")
        expect(lane.nth(1)).to_be_focused()
        page.keyboard.press("Enter")
        assert page.input_value("#instrument")=="bass"
        assert page.locator("#grid [aria-pressed=true]").get_attribute("aria-label").startswith("Row 2 bass")
        # A pointer still over the hidden chart may leave after the keyboard handoff.
        page.dispatch_event("#mappingPlot","pointerleave")
        assert not errors,errors
        click("scoreRemap")
        click("derive")
        assert save("export")==baseline
        click("scoreRemap")
        assert not errors,errors
        print("PASS draggable points, interpolated stroke, exact values, undo, derived notes, original recovery, history and PCM")
        click("pin")
        page.select_option("#specMap","delta")
        change=json.loads(save("specDownload"))
        assert change["lineage"][0]["source_sha256"]==report["lineage"][0]["source_sha256"]
        assert change["wav_sha256"]!=report["wav_sha256"]
        assert "First change" in page.inner_text("#hint")
        page.select_option("#specMode","cursor")
        page.locator("#mappingPlot").click(position={"x":120,"y":70})
        cursor=json.loads(save("specDownload"))
        at=cursor["spectrum"]["center_frame"]
        assert at>0
        orbit=revise("curve",orbit,curve={"mapping":"delta"})
        assert cursor==native_report(orbit,"--at",str(at))
        page.fill("#drums-density","0")
        page.locator("#drums-density").press("Tab")
        assert page.locator("#specLanes .specLane").last.locator(".hit").count()==0
        click("specEdit")
        page.fill("#seriesRev","flight-2")
        page.fill("#seriesValues","-4, 5, 0, 7, 23, 2, 11, -1")
        click("seriesApply")
        frozen=json.loads(save("specFreeze"))
        new=frozen["cues"][0]["sound"]
        assert new["source"]["parent_sha256"]==report["lineage"][0]["source_sha256"]
        assert new["frozen"]["notes"] and new["streams"]["drums"]["density"]==0
        assert hashlib.sha256(save("export")).hexdigest()==native_report(frozen)["wav_sha256"]
        click("undo")
        click("pin")
        print("PASS data revision, stream mute, mapping A/B, cursor and whole FFT reports, frozen WAV parity")
        page.select_option("#scene","suite")
        compare("suite","music")
        initial=save("export")
        click("pin")
        page.select_option("#synthMode","table")
        assert page.locator("#harmonics rect").count()>0
        assert initial!=save("export")
        page.select_option("#synthMode","additive")
        assert page.locator("#tableWave").is_hidden()
        page.fill("#partial2","-31")
        page.locator("#partial2").press("Tab")
        assert page.input_value("#partial2")=="-31"
        page.select_option("#synthMode","fm")
        page.fill("#synthRatio","4")
        page.locator("#synthRatio").press("Tab")
        page.select_option("#synthMode","pm")
        assert page.input_value("#synthRatio")=="4"
        page.fill("#synthCutoff","1800")
        page.locator("#synthCutoff").press("Tab")
        click("edit")
        osc_recipe=json.loads(page.input_value("#code"))
        page.locator("#editor [data-close]").click()
        assert osc_recipe["cues"][0]["sound"]["instruments"][0]["cutoff_hz"]==1800
        assert native_recipe(osc_recipe)==save("export")
        page.set_viewport_size({"width":390,"height":844})
        assert page.evaluate("document.documentElement.scrollWidth<=innerWidth")
        page.set_viewport_size({"width":1440,"height":960})
        click("undo")
        click("pin")
        assert initial==save("export")
        print("PASS oscillator modes, signed partials, filter, native parity and restore")
        click("pin")
        click("orderLater")
        assert page.input_value("#pattern")=="title"
        click("orderEarlier")
        assert initial==save("export")
        for a,b in [("waveLeft","waveRight"),("waveReverse","waveReverse"),("waveInvert","waveInvert")]:
            click(a)
            assert initial!=save("export")
            click(b)
            assert initial==save("export")
        page.select_option("#fillField","midi")
        page.select_option("#fillEnd","13")
        click("fillNotes")
        page.fill("#autoValue","10")
        click("autoSet")
        page.fill("#autoRow","16")
        page.locator("#autoRow").press("Tab")
        page.fill("#autoValue","100")
        click("autoSet")
        assert page.locator("#autoGraph circle").count()==3
        page.select_option("#autoShape","hold")
        page.select_option("#autoParam","pan")
        page.locator("#autoGraph").click(position={"x":75,"y":27})
        expect(page.locator("#autoCount")).to_contain_text("1 point")
        click("edit")
        arranged=json.loads(page.input_value("#code"))
        page.locator("#editor [data-close]").click()
        first=arranged["cues"][0]["sound"]["patterns"][0]
        assert first["automation"][0]["points"]==[dict(row=0,value=10),dict(row=16,value=100)]
        assert first["automation"][0]["shape"]=="hold"
        assert [n["midi"] for n in first["notes"] if n["instrument"]=="lead"]==[74,73,73,72,72]
        assert native_recipe(arranged)==save("export")
        click("autoDelete")
        page.select_option("#autoParam","gain")
        click("autoClear")
        assert page.locator("#autoGraph circle").count()==1
        click("undo")
        click("pin")
        assert initial==save("export")
        print("PASS automation, interpolation, order moves, reversible table edits and native parity")
        page.set_viewport_size({"width":390,"height":844})
        assert page.evaluate("document.documentElement.scrollWidth<=innerWidth")
        page.set_viewport_size({"width":1440,"height":960})
        assert page.locator("#chain button").count()==10
        click("play")
        expect(page.locator("#chain button.running").first).to_be_visible()
        click("play")
        click("pin")
        page.locator("#grid button").first.click()
        page.select_option("#note","72")
        click("writeCell")
        assert "First change" in page.inner_text("#hint")
        click("clearCell")
        assert page.locator("#clearCell").is_disabled()
        click("undo")
        click("pin")
        page.locator("#chain button").nth(2).click()
        assert page.input_value("#transition")=="crossfade"
        page.select_option("#transition","gap")
        assert page.input_value("#transitionRows")=="1"
        click("clonePattern")
        assert page.input_value("#pattern")=="pattern1"
        assert page.locator("#chain button").count()==11
        click("removeOrder")
        page.select_option("#instrument","bass")
        click("copyInstrument")
        assert page.input_value("#instrument")=="synth1"
        page.locator("#tableWave").click(position={"x":8,"y":12})
        assert int(page.input_value("#waveValue"))>0
        page.fill("#waveValue","-80")
        page.locator("#waveValue").press("Tab")
        assert page.input_value("#waveValue")=="-80"
        page.select_option("#note","43")
        click("writeCell")
        assert page.locator("#clearCell").is_enabled()
        click("patternPlay")
        expect(page.locator("#now")).not_to_have_text("0.000")
        click("play")
        pattern=save("patternExport")
        click("edit")
        song=json.loads(save("save"))
        assert song["cues"][0]["sound"]["instruments"][-1]["wave"][0]==-80
        page.locator("#editor [data-close]").click()
        def check_song(r,name,expected):
            out=Path(tmp)/name
            subprocess.run(["target/release/demolab","render","-","--out",str(out)],
                           input=json.dumps(r).encode(),check=True,capture_output=True)
            assert expected==(out/"mix.wav").read_bytes()
        check_song(song,"edited-score",save("export"))
        order=song["cues"][0]["sound"]["order"]
        song["cues"][0]["sound"]["order"]=[dict(order[3],transition="cut",transition_rows=0,repeat=1)]
        check_song(song,"pattern",pattern)
        print("PASS tracker cells, pattern cloning, transitions, custom wavetable and WAV parity")
        page.select_option("#scene","switchyard")
        compare("switchyard","music")
        page.select_option("#autoParam","pan")
        assert page.locator("#autoGraph circle").count()==4
        preview=save("patternExport")
        click("edit")
        shifted=json.loads(page.input_value("#code"))
        shifted["cues"][0]["at"]=48000
        page.fill("#code",json.dumps(shifted))
        click("apply")
        page.select_option("#autoParam","pan")
        expect(page.locator("#autoHint")).to_contain_text("frame 48,000 ")
        page.fill("#autoRow","9")
        page.locator("#autoRow").press("Tab")
        expect(page.locator("#autoHint")).to_contain_text("frame 95,299 ")
        assert save("patternExport")==preview
        assert native_recipe(shifted)==save("export")
        print("PASS absolute automation frame hints and isolated pattern export")
        # Analyze a known tone and transfer both measurements back to editable recipes.
        click("edit")
        probe=json.loads(Path("examples/oscillator.json").read_bytes())
        page.fill("#code",json.dumps(probe))
        click("apply")
        if page.is_visible("#undo"):
            click("pin")
        click("spectrumToggle")
        page.select_option("#specMode","work")
        page.fill("#benchMidi","93")
        page.fill("#benchAt","12000")
        click("benchApply")
        detailed=json.loads(save("specDownload"))
        assert detailed==native_report(probe,"--at","12000","--workbench",'{"midi":93}')
        assert page.locator("#benchHarmonics div").count()==8
        page.fill("#benchEnd","12000")
        click("benchApply")
        expect(page.locator("#benchRead")).to_contain_text("Use whole frames")
        assert json.loads(save("specDownload"))==detailed
        click("benchStep")
        assert int(page.input_value("#benchEnd"))-int(page.input_value("#benchStart"))==481
        expect(page.locator("#benchAt")).to_have_value("18846")
        click("benchZoom")
        page.set_viewport_size({"width":390,"height":844})
        assert page.evaluate("document.documentElement.scrollWidth<=innerWidth")
        page.set_viewport_size({"width":1440,"height":960})
        click("benchFull")
        page.locator("#benchMap").click(position={"x":118,"y":85})
        assert 0<int(page.input_value("#benchAt"))<12000
        page.fill("#benchAt","12000")
        click("benchApply")
        click("pin")
        expect(page.locator("#benchDiff")).to_contain_text("Identical")
        click("benchPatch")
        assert page.input_value("#synthMode")=="additive"
        assert save("export")==native_recipe(detailed["workbench"]["patch"])
        page.fill("#partial2","42")
        page.locator("#partial2").press("Tab")
        assert save("export")!=native_recipe(detailed["workbench"]["patch"])
        click("undo")
        assert save("export")==native_recipe(probe)
        click("spectrumToggle")
        page.select_option("#specMode","work")
        click("benchSeries")
        assert save("export")==native_recipe(detailed["workbench"]["envelope"])
        assert page.is_visible("#mappingPlot")
        click("undo")
        click("pin")
        print("PASS workbench measurements, stereo zoom, A/B, additive editing and RMS sonification")
        page.select_option("#scene","dockyard")
        compare("dockyard")
        assert page.input_value("#noisePatch")=="hail"
        assert page.locator("#particleBins button").count()==48
        page.fill("#grainRate","90")
        page.press("#grainRate","Tab")
        assert "540 strikes" in page.inner_text("#resolved")
        assert "shortened" in page.inner_text("#layerHint")
        page.fill("#grainHardness","0")
        page.press("#grainHardness","Tab")
        click("edit")
        shaped=json.loads(page.input_value("#code"))
        page.locator("#editor [data-close]").click()
        assert shaped["cues"][0]["sound"]["layers"][0]["particles"]["hardness"]==0
        assert save("export")==native_recipe(shaped)
        page.select_option("#osc","sine")
        assert not page.is_visible("#particlePanel")
        click("resetLayers")
        page.locator("#takes button").nth(4).click()
        page.locator("#particleBins button").first.click()
        assert "Frame 75360 " in page.inner_text("#particleReadout")
        page.locator("#takes button").last.click()
        assert page.input_value("#driveMode")=="continuous"
        assert page.is_visible("#throttleBox")
        print("PASS Dockyard particle editing, timeline, native export and turbine drive")
        page.select_option("#scene","foundry")
        compare("foundry")
        click("spectrumToggle")
        assert json.loads(save("specDownload"))==native_report(json.loads(Path("examples/foundry.json").read_bytes()))
        click("spectrumToggle")
        page.set_viewport_size({"width":390,"height":844})
        assert page.evaluate("document.documentElement.scrollWidth<=innerWidth")
        page.set_viewport_size({"width":1440,"height":960})
        assert page.input_value("#noisePatch")=="blaster"
        page.locator("#layers button").nth(1).click()
        click("pin")
        page.select_option("#osc","band_saw")
        assert page.input_value("#osc")=="band_saw"
        page.fill("#layerHz","1550")
        page.locator("#layerHz").press("Tab")
        assert "First change" in page.inner_text("#hint")
        click("duplicate")
        assert page.locator("#layers button").count()==4
        click("removeLayer")
        click("hearLayer")
        expect(page.locator("#now")).not_to_have_text("0.000")
        click("resetLayers")
        assert "Identical" in page.inner_text("#hint")
        click("pin")
        page.select_option("#scene","steps")
        compare("steps")
        page.select_option("#surface","metal")
        click("nextTake")
        assert page.input_value("#variation")=="1"
        bank=save("bank")
        assert bank==save("bank")
        with zipfile.ZipFile(io.BytesIO(bank)) as z:
            assert z.testzip() is None and len(z.namelist())==5
            jobs=z.read("jobs.jsonl")
            out=Path(tmp)/"foundry-bank"
            subprocess.run(["target/release/demolab","api","--out",str(out)],input=jobs,check=True,capture_output=True)
            for i,job in enumerate(jobs.splitlines(),1):
                name=json.loads(job)["id"]
                assert name==f"footstep-metal-v{i:04}"
                assert z.read(name+".wav")== (out/name/"mix.wav").read_bytes()
            assert save("saveNoise")==z.read("footstep-metal-v0001.wav")
        page.select_option("#scene","engine")
        compare("engine")
        page.click("#revs summary")
        page.select_option("#driveMode","direct")
        direct=save("export")
        click("pin")
        page.select_option("#driveMode","continuous")
        assert direct==save("driveSave")
        compare("revs")
        report=json.loads(save("driveReport"))
        assert report["first_difference"]==24000
        assert report["A"]["channels"][0]["step"]==4336
        assert report["B"]["channels"][1]["step"]<=report["B"]["channels"][1]["near"]
        page.set_viewport_size({"width":390,"height":844})
        assert page.evaluate("document.documentElement.scrollWidth<=innerWidth")
        page.set_viewport_size({"width":1440,"height":960})
        page.select_option("#driveZoom","12")
        assert page.locator("#driveWave polyline").count()==2
        click("driveA")
        click("driveB")
        expect(page.locator("#play")).to_contain_text("Stop")
        interrupt()
        expect(page.locator("#play")).to_contain_text("Play")
        defer_resume("driveA")
        click("driveB")
        expect(page.locator("#play")).to_contain_text("Stop")
        page.evaluate("window.settle(true)")
        expect(page.locator("#play")).to_contain_text("Stop")
        click("play")
        click("driveAdd")
        assert page.locator("#drivePoint option").count()==4
        click("driveRemove")
        click("undo")
        assert direct==save("export")
        click("pin")
        page.select_option("#driveMode","steady")
        assert save("export")==(Path(tmp)/"engine/mix.wav").read_bytes()
        click("pin")
        page.locator("#throttle").press("ArrowRight")
        assert page.input_value("#throttle")=="41"
        assert "First change" in page.inner_text("#hint")
        click("pin")
        assert page.locator("#gate").is_hidden()
        click("verify")
        assert "Identical" in page.inner_text("#verified")
        page.select_option("#scene","rollcall")
        print("PASS Noise Foundry layers, changes, throttle, reproducible ZIP and CLI WAV parity")
        compare("rollcall")
        page.set_viewport_size({"width":390,"height":844})
        assert page.evaluate("document.documentElement.scrollWidth<=innerWidth")
        page.set_viewport_size({"width":1440,"height":960})
        page.locator("#cast button").nth(1).click()
        assert page.input_value("#character")=="scout"
        cue=save("exportCue")
        roll=(Path(tmp)/"rollcall/mix.wav").read_bytes()
        start=44+72000*4
        assert len(cue)==44+51504*4 and cue[44:]==roll[start:start+len(cue)-44]
        click("audition")
        expect(page.locator("#now")).not_to_have_text("0.000")
        click("play")
        click("pin")
        click("freeze")
        assert "Identical" in page.inner_text("#hint")
        page.locator("#phones button").nth(1).click()
        assert page.input_value("#symbol")=="i"
        page.select_option("#stress","2")
        assert "First change" in page.inner_text("#hint")
        click("insert")
        page.fill("#ms","220")
        page.locator("#ms").press("Tab")
        click("hear-phone")
        click("edit")
        edited=json.loads(save("save"))
        assert edited["cues"][1]["sound"]["phones"][2]["ms"]==220
        assert json.loads(save("plan"))["tracks"][1]["events"][2]["frames"]==10560
        page.locator("#editor [data-close]").click()
        out=Path(tmp)/"edited"
        subprocess.run(["target/release/demolab","render","-","--out",str(out)],
                       input=json.dumps(edited).encode(),check=True,capture_output=True)
        assert save("export")== (out/"mix.wav").read_bytes()
        click("delete")
        click("revert")
        click("pin")
        page.fill("#dictionary","qsol=kUsOl")
        page.locator("#dictionary").press("Tab")
        page.fill("#callout","QSOL online!")
        page.locator("#callout").press("Tab")
        page.select_option("#accent","rhotic")
        page.fill("#radio","90")
        page.locator("#radio").press("Tab")
        page.select_option("#voiceMode","connected")
        for key,value in [("join_ms","18"),("expression","125"),("formant_pct","95"),("band_hz","2500")]:
            page.fill("#"+key,value)
            page.locator("#"+key).press("Tab")
        page.locator("#phones button").nth(2).click()
        expect(page.locator("#joinInfo")).to_contain_text("864 transition frames")
        click("hearJoin")
        click("roll")
        click("edit")
        comparison=json.loads(save("save"))
        cast=comparison["cues"]
        assert all(c["sound"]["refinery"]==dict(join_ms=18,expression=125,formant_pct=95,band_hz=2500) for c in cast)
        refined=Path(tmp)/"refined"
        subprocess.run(["target/release/demolab","render","-","--out",str(refined)],
                       input=json.dumps(comparison).encode(),check=True,capture_output=True)
        assert len(set(c["sound"]["character"] for c in cast))==4
        assert all(c["sound"]["text"]=="QSOL online!" and c["sound"]["radio"]==90 for c in cast)
        page.locator("#editor [data-close]").click()
        assert save("export")== (refined/"mix.wav").read_bytes()
        page.select_option("#voiceMode","classic")
        assert not page.is_visible("#joinInfo")
        print("PASS connected phones, join preview, cast controls and native WAV parity")
        click("pin")
        page.select_option("#scene","cries")
        compare("cries")
        page.select_option("#delivery","hurt")
        assert not page.is_visible("#scriptLine")
        page.select_option("#scene","relay")
        compare("relay")
        click("play")
        expect(page.locator("#now")).not_to_have_text("0.000")
        click("loop")
        click("play")
        click("pin")
        page.locator("#speech-pitch").press("ArrowRight")
        assert "First change at frame 31,220" in page.inner_text("#hint")
        print(page.inner_text("#hint"))
        click("undo")
        assert "Identical" in page.inner_text("#hint")
        click("pin")
        page.select_option("#scene","pursuit")
        click("solo2")
        compare("pursuit","music")
        click("solo2")
        page.get_by_role("button",name="Arp",exact=True).click()
        click("verify")
        assert "Identical" in page.inner_text("#verified")
        click("edit")
        recipe=json.loads(save("save"))
        assert recipe["cues"][0]["sound"]["parts"]==11
        assert json.loads(save("plan"))["frames"]==288000
        page.fill("#code",'{}')
        click("apply")
        assert page.inner_text("#invalid")
        page.set_input_files("#file","examples/orbital.json")
        expect(page.locator("#code")).to_have_value(re.compile("Orbital sprint"))
        click("apply")
        compare("orbital")
        page.set_viewport_size({"width":390,"height":844})
        assert page.evaluate("document.documentElement.scrollWidth<=innerWidth")
        assert not errors, errors
        # Simulate a GitHub project subpath, including the trailing slash.
        site=Path(tmp)/"www"
        (site/"Demolab").mkdir(parents=True)
        shutil.copy("index.html",site/"Demolab/index.html")
        with ThreadingHTTPServer(("127.0.0.1",0),partial(SimpleHTTPRequestHandler,directory=str(site))) as server:
            worker=Thread(target=server.serve_forever,daemon=True)
            worker.start()
            try:
                online=browser.new_page()
                requests=[]
                online.on("request",lambda req: requests.append(req.url))
                online.on("pageerror",lambda err: errors.append(str(err)))
                url=f"http://127.0.0.1:{server.server_port}/Demolab/"
                assert online.goto(url).status==200
                online.wait_for_selector("main:not([inert])",timeout=8000)
                assert online.input_value("#scene")=="indoor"
                online.click("#verify")
                assert "Identical" in online.inner_text("#verified")
                assert requests==[url] and not errors,(requests,errors)
                with online.expect_download() as offline:
                    online.click("#offline")
                version=tomllib.loads(Path("Cargo.toml").read_text())["package"]["version"]
                assert online.title().startswith(f"Demolab v{version} ")
                assert offline.value.suggested_filename==f"Demolab-v{version}.html"
                assert offline.value.path().read_bytes()==Path("dist/index.html").read_bytes()
                curve=browser.new_page()
                curve.goto(url+"#curve")
                expect(curve.locator("#pointTool")).to_be_visible()
                assert curve.input_value("#scene")=="orbit"
                curve.close()
                online.goto(url+"#cartridge")
                expect(online.locator("#bankCount")).to_have_text("6 / 32")
                assert online.is_visible("#race") and requests==[url] and not errors
            finally:
                server.shutdown()
                worker.join()
        print("PASS /Demolab/ root, no subrequests, voice timeline and edited WAV parity")
        browser.close()
        print("PASS offline playback, A/B, editing, WAV, solo, JSON round trip and mobile width")

if __name__=="__main__":
    main()
