"""Check the built app offline, including touch and WebGL fallback."""
import re

from game_check import CARS, expect, launch, sync_playwright, visit


def garage(browser, mobile):
    page, errors = visit(browser, mobile)
    for i, car in enumerate(CARS):
        page.select_option("#car", index=i)
        expect(page.locator("#model")).to_have_text(car["name"])
        expect(page.locator("#drive")).to_contain_text(car["performance"]["drive"])
        expect(page.locator("#swatches button")).to_have_count(len(car["colors"]))
        page.locator("#swatches button").last.click()
        expect(page.locator("#paint")).to_have_text(car["colors"][-1]["name"])
        expect(page.locator("#start")).to_be_in_viewport(ratio=0.99)
        assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
    assert page.locator("input[type=range]").count() == 1
    before = page.locator("canvas").screenshot()
    page.click("#turn")
    assert before != page.locator("canvas").screenshot()
    page.select_option("#car", index=0)
    page.select_option("#stage", index=9)
    expect(page.locator("#start")).to_be_disabled()
    page.select_option("#stage", index=0)
    page.click("#start")
    page.click("#help")
    expect(page.locator("#manual")).to_be_visible()
    page.click("#close")
    if mobile:
        for selector in ("#gas", "#wheel", "#forward", "#reverse", "#brake"):
            expect(page.locator(selector)).to_be_in_viewport(ratio=0.98)
        page.tap("#reverse")
        expect(page.locator("#gear")).to_have_text("R")
        page.tap("#forward")
        # Independent pointers steer and hold the accelerator together.
        cdp = page.context.new_cdp_session(page)
        def touch(kind, points):
            cdp.send("Input.dispatchTouchEvent", {"type": kind, "touchPoints": points})
        def center(selector, i):
            b = page.locator(selector).bounding_box()
            return {"x": b["x"]+b["width"]/2, "y": b["y"]+b["height"]/2, "id": i}
        wheel = center("#wheel", 0)
        gas = center("#gas", 1)
        touch("touchStart", [wheel, gas])
        wheel["x"] += 38
        touch("touchMove", [wheel, gas])
        expect(page.locator("#speed")).not_to_have_text("0")
        assert "rotate(0deg)" not in page.locator("#wheel").get_attribute("style")
        touch("touchEnd", [])
        expect(page.locator("#wheel")).to_have_attribute("style", re.compile(r"rotate\(-?0deg\)"))
    assert not errors, errors
    page.close()


def play(browser):
    page, errors = visit(browser, clock=True)
    page.click("#start")
    page.clock.run_for(32)
    page.keyboard.down("ArrowUp")
    page.clock.run_for(3330)
    page.keyboard.up("ArrowUp")
    page.clock.run_for(600)
    expect(page.locator("#finish")).to_be_visible()
    expect(page.locator("#summary")).to_contain_text("접촉 0회")
    assert "#game/avante-n/1/1/" in page.input_value("#link")
    page.click("#back")
    expect(page.locator("#best")).to_contain_text("★")
    page.click("#start")
    page.keyboard.down("ArrowUp")
    page.clock.run_for(4500)
    page.keyboard.up("ArrowUp")
    expect(page.locator("#hits")).to_have_text("접촉 1")
    page.keyboard.press("r")
    page.keyboard.down("ArrowUp")
    page.clock.run_for(240)
    page.keyboard.up("ArrowUp")
    expect(page.locator("#gear")).to_have_text("R")
    assert page.evaluate("localStorage.length") == 1
    assert not errors, errors
    page.close()
    guest, errors = visit(browser, hash_="#game/dolphin/3/6/24000/1/0/12/80")
    expect(guest.locator("#summary")).to_contain_text("6회")
    assert guest.evaluate("localStorage.length") == 0
    assert not errors, errors
    guest.close()


def gamepad(browser):
    page, errors = visit(browser)
    page.click("#start")
    page.evaluate("""() => {
        const buttons = Array.from({length: 8}, (_, i) =>
           Object.create(GamepadButton.prototype, {value: {value: +(i===7)}}));
        const pad = Object.create(Gamepad.prototype, {
           axes: {value: [0.4]}, buttons: {value: buttons}
        });
        Object.defineProperty(navigator, "getGamepads", {value: () => [pad]});
    }""")
    expect(page.locator("#speed")).not_to_have_text("0")
    expect(page.locator("#wheel")).to_have_attribute("style", re.compile("rotate[(]50deg[)]"))
    assert not errors, errors
    page.close()


def fallback(browser):
    page, errors = visit(browser, blocked=True, fallback=True)
    assert page.evaluate("!!document.querySelector('canvas').getContext('2d')")
    page.click("#start")
    page.keyboard.down("ArrowUp")
    expect(page.locator("#timer")).not_to_have_text("0.0 s")
    page.keyboard.up("ArrowUp")
    assert not errors, errors
    page.close()


if __name__ == "__main__":
    with sync_playwright() as p:
        with launch(p) as browser:
            garage(browser, False)
            garage(browser, True)
            play(browser)
            gamepad(browser)
            fallback(browser)
            print("Offline garage, gamepad, controls, results, collision, links and Canvas2D passed")
