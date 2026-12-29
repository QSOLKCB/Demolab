"""R012 package integrity and muted browser checks. No listening verdicts."""
import json
from pathlib import Path
import shutil
import sys
import tempfile
from playwright.sync_api import expect, sync_playwright

sys.path.insert(0, str(Path(__file__).resolve().parents[1]/"tools"))
from qualify import pins, sha, verify
from revs import pcm, rms


def corruption_tests(root):
    # Change a disposable copy. A new local checksum list cannot approve it.
    with tempfile.TemporaryDirectory() as temp:
        folder = Path(temp)/"R001"
        folder.mkdir()
        source = root/"R001/A.wav"
        for defect, replacement in (("step", b"\xff\x7f\x00\x80"), ("shift", None)):
            data = bytearray(source.read_bytes())
            if replacement:
                data[4044:4048] = replacement
            else:
                data[44:] = bytes(4)+data[44:-4]
            (folder/"A.wav").write_bytes(data)
            try:
                pins(Path(temp))
            except ValueError as err:
                assert "R001/A.wav" in str(err)
            else:
                raise AssertionError(defect)


def run(root):
    verify(root)
    corruption_tests(root)
    folder = root/"listening"
    study = json.loads((folder/"pairs.json").read_bytes())
    assert len(study["pairs"]) == 11
    for pair in study["pairs"]:
        levels = []
        for take in pair["files"]:
            assert sha(root/take["source"]) == take["source_sha256"]
            path = folder/take["file"]
            assert sha(path) == take["sha256"]
            data = pcm(path)
            assert 0 < max(map(abs, data)) <= 4096
            assert len(data) == take["frames"]*2
            levels.append(rms(data))
        assert abs(levels[0]-levels[1]) <= 1

    with sync_playwright() as p:
        browser = p.chromium.launch(args=["--mute-audio"],
            executable_path=shutil.which("google-chrome") or shutil.which("chromium"))
        page = browser.new_page(viewport={"width":390,"height":844})
        page.context.set_offline(True)
        errors = []
        page.on("pageerror", lambda error: errors.append(str(error)))
        page.on("request", lambda req: errors.append(req.url) if req.url.startswith("http") else None)
        page.goto((folder/"index.html").resolve().as_uri())
        assert page.evaluate("document.documentElement.scrollWidth<=innerWidth")
        assert page.evaluate("player.paused")
        page.fill("#device", "Automated UI test")
        page.check("#loop")
        for key in ("left","right"):
            page.click("#"+key)
            expect(page.locator("#status")).to_contain_text("Playing")
        page.fill("#notes","Automated entry")
        page.select_option("#decision","Needs investigation")
        page.click("#next")
        assert page.evaluate("player.paused")
        assert page.input_value("#notes") == ""
        page.select_option("#pair","0")
        assert page.input_value("#notes") == "Automated entry"
        with page.expect_download() as export:
            page.click("#save")
        report = json.loads(export.value.path().read_bytes())
        assert report["pins"] == study["pins"]
        assert report["observations"][0]["decision"] == "Needs investigation"
        for row, pair in zip(report["observations"], study["pairs"], strict=True):
            assert row["mission"] == pair["mission"]
            assert {row[k]["file"] for k in "AB"} == {x["file"] for x in pair["files"]}
        assert not errors, errors
        browser.close()
    print("PASS preview levels, corruption detection, offline playback controls and notes")


if __name__ == "__main__":
    run(Path(sys.argv[1]))
