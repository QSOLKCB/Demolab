"""Exercise the actual standalone file with Chrome. No HTTP server or CDN."""
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
from playwright.sync_api import sync_playwright

def main():
    with sync_playwright() as playwright, tempfile.TemporaryDirectory() as tmp:
        browser = playwright.chromium.launch(executable_path=shutil.which("google-chrome") or shutil.which("chromium"))
        page = browser.new_page(viewport={"width": 1440, "height": 960})
        page.set_default_timeout(8000)
        errors = []
        page.on("pageerror", lambda err: errors.append(str(err)))
        page.on("console",lambda msg: print("browser",msg.type,msg.text[:200]) if msg.type=="error" else None)
        page.on("request",lambda req: errors.append(req.url) if req.url.startswith("http") else None)
        page.goto(Path("dist/index.html").resolve().as_uri())
        page.wait_for_selector("main:not([inert])")
        page.screenshot(path="desktop.jpg",quality=82,full_page=True)
        def click(key):
            page.locator("#"+key).click()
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
        compare("relay")
        click("play")
        page.wait_for_function("parseFloat(document.querySelector('#now').textContent) > 0.05")
        click("loop")
        click("play")
        click("pin")
        page.locator("#speech-pitch").press("ArrowRight")
        assert "First change" in page.inner_text("#hint")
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
        page.wait_for_function("document.querySelector('#code').value.includes('Orbital sprint')")
        click("apply")
        compare("orbital")
        page.set_viewport_size({"width":390,"height":844})
        page.screenshot(path="mobile.jpg",quality=78,full_page=True)
        assert page.evaluate("document.documentElement.scrollWidth<=innerWidth")
        assert not errors, errors
        browser.close()
        print("PASS offline playback, A/B, editing, WAV, solo, JSON round trip and mobile width")

if __name__=="__main__":
    main()
