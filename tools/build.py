"""Bundle the frozen Rust/WASM build as one directly openable, offline document."""
import base64
import html
from pathlib import Path
import subprocess
import tomllib

ROOT = Path(__file__).resolve().parents[1]
WEB = ROOT / "web"
TARGET = "wasm32-unknown-unknown"

def build():
    subprocess.run(["cargo", "build", "--frozen", "--lib", "--release", "--target", TARGET],
                   cwd=ROOT, check=True)
    wasm = ROOT / "target" / TARGET / "release" / "demolab_core.wasm"
    bundle(wasm)

def bundle(wasm):
    page = (WEB / "index.html").read_text(encoding="utf-8")
    version = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))["package"]["version"]
    page = page.replace("__VERSION__", version)
    for marker, value in {
        "__STYLE__": (WEB / "style.css").read_text(encoding="utf-8"),
        "__ENGINE__": (WEB / "engine.js").read_text(encoding="utf-8"),
        "__CONDUCTOR__": (WEB / "conductor.js").read_text(encoding="utf-8"),
        "__WORKBENCH__": (WEB / "workbench.js").read_text(encoding="utf-8"),
        "__SPECTRAL__": (WEB / "spectral.js").read_text(encoding="utf-8"),
        "__TRACKER__": (WEB / "tracker.js").read_text(encoding="utf-8"),
        "__FOUNDRY__": (WEB / "foundry.js").read_text(encoding="utf-8"),
        "__FACTORY__": (WEB / "factory.js").read_text(encoding="utf-8"),
        "__MIXER__": (WEB / "mixer.js").read_text(encoding="utf-8"),
        "__CARTRIDGE_PANEL__": (WEB / "cartridge.html").read_text(encoding="utf-8"),
        "__SDK__": (ROOT / "sdk" / "demolab.js").read_text(encoding="utf-8"),
        "__RACE__": (WEB / "race.js").read_text(encoding="utf-8"),
        "__CARTRIDGE__": (WEB / "cartridge.js").read_text(encoding="utf-8"),
        "__COURSE__": (ROOT / "examples" / "relay-course.json").read_text(encoding="utf-8"),
        "__DESK__": (WEB / "desk.js").read_text(encoding="utf-8"),
        "__NOTICE__": html.escape((ROOT / "NOTICE").read_text(encoding="utf-8") +
                                  (ROOT / "LICENSE").read_text(encoding="utf-8")),
        "__WASM__": base64.b64encode(wasm.read_bytes()).decode("ascii"),
    }.items():
        assert page.count(marker) == 1
        page = page.replace(marker, value)
    dest = ROOT / "dist" / "index.html"
    dest.parent.mkdir(exist_ok=True)
    dest.write_text(page, encoding="utf-8")
    print(f"{dest} · {dest.stat().st_size} bytes")

if __name__ == "__main__":
    build()
