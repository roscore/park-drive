import json
import os
import sys

from pathlib import Path
from urllib.parse import urlunsplit

from playwright.sync_api import expect, sync_playwright

ROOT = urlunsplit(("https", "park-drive.invalid", "/park-drive/", "", ""))
MIME = {".css": "text/css", ".html": "text/html; charset=utf-8",
        ".wasm": "application/wasm", ".js": "application/javascript"}
OUT = Path("docs/evidence/park-drive")
CAPTURE = "--evidence" in sys.argv

CARS = json.loads(Path("data/cars/park-drive.json").read_text(encoding="utf8"))


def visit(browser, mobile=False, hash_="", blocked=False, clock=False, fallback=False):
    w, h = (390, 844) if mobile else (1280, 800)
    page = browser.new_page(viewport={"width": w, "height": h}, has_touch=mobile)
    page.set_default_timeout(7000)
    errors = []

    def serve(route):
        name = route.request.url.removeprefix(ROOT) or "index.html"
        file = Path("dist") / name
        if name != file.name or not file.is_file() or file.suffix not in MIME:
            errors.append(route.request.url)
            route.abort()
        else:
            route.fulfill(path=file, content_type=MIME[file.suffix])

    page.route("**/*", serve)
    page.on("pageerror", lambda err: errors.append(str(err)))
    page.on("console", lambda msg: errors.append(msg.text) if msg.type == "error" else None)
    if fallback:
        page.add_init_script("""const orig = HTMLCanvasElement.prototype.getContext;
            HTMLCanvasElement.prototype.getContext = function (kind, ...args) {
                return kind === 'webgl2' ? null : orig.call(this, kind, ...args);
            };""")
    if blocked:
        page.add_init_script("Object.defineProperty(window,'localStorage',{get(){throw Error()}})")
    if clock:
        page.clock.install(time="2026-12-22T01:00:00Z")
        page.clock.pause_at("2026-12-22T01:00:02Z")
    page.goto(ROOT + hash_)
    expect(page.locator("#car option")).to_have_count(21)
    expect(page.locator("#stage option")).to_have_count(15)
    return page, errors


def launch(p):
    return p.chromium.launch(executable_path=os.getenv("CHROMIUM_PATH"),
                             args=["--enable-unsafe-swiftshader"])


def capture(browser, mobile):
    page, errors = visit(browser, mobile)
    label = "mobile" if mobile else "desktop"
    def shot(name):
        page.wait_for_timeout(350)
        assert not errors, errors
        size = page.evaluate("[document.documentElement.scrollWidth,document.documentElement.scrollHeight]")
        assert size == ([390, 844] if mobile else [1280, 800]), size
        print(label, name, size)
        if CAPTURE:
            OUT.mkdir(parents=True, exist_ok=True)
            page.screenshot(path=OUT / f"{label}{name}.png")
    shot("")
    page.click("#start")
    shot("-parking")
    page.click("#garage")
    page.select_option("#stage", index=14)
    page.click("#start")
    page.keyboard.down("ArrowUp")
    expect(page.locator("#speed")).not_to_have_text("0")
    shot("-winding")
    page.keyboard.up("ArrowUp")
    page.keyboard.press("c")
    expect(page.locator("#view")).to_have_text("탑 뷰")
    page.click("#view")
    expect(page.locator("#view")).to_have_text("운전석")
    shot("-cockpit")
    page.close()


if __name__ == "__main__":
    with sync_playwright() as p:
        with launch(p) as browser:
            for mobile in (False, True):
                capture(browser, mobile)
