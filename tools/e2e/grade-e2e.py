#!/usr/bin/env python3
# Render Night - Quick Grade Edit panel end-to-end driver (Phase G2)
# SPDX-License-Identifier: GPL-3.0-or-later
"""Drive the real Sequence Viewer (player-first) and its Color Grade workspace
with real X11 input on Xvfb.

The merged viewer opens in VLC-style Player mode. This driver clicks the
`viewer-mode-grade` toggle, then opens the collapsible sections it needs
(`grade-section-header-*`, `grade-sub-*`) with real clicks, scrolling the
edit panel as required. All interactions use xdotool at window coordinates
reported by the app's own `get_layout`/`get_grade` automation calls. The
native folder/preset pickers are replaced only by the documented automation
env vars (RN_TEST_FOLDER, RN_TEST_PRESET_IMPORT, RN_TEST_PRESET_EXPORT); the
clicks that open them are real.

Example:
  tools/e2e/xvfb-session.sh --display :99 -- \
    tools/e2e/grade-e2e.py --binary target/debug/render-night-gui
"""

import argparse
import hashlib
import importlib.util
import json
import os
import shutil
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
SIZES = [(1100, 700), (1280, 800), (1920, 1080)]


def _load_gui_e2e():
    spec = importlib.util.spec_from_file_location("gui_e2e", HERE / "gui-e2e.py")
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


gui = _load_gui_e2e()
Driver = gui.Driver
Failure = gui.Failure
log = gui.log
run = gui.run


class GradeDriver(Driver):
    def __init__(self, binary, display, out_dir, size, mock=None, frames=None, export=None, imp=None):
        super().__init__(binary, display, out_dir, size, mock=mock)
        self.grade_folder = frames
        self.preset_export = export
        self.preset_import = imp
        # The merged Sequence Viewer's folder picker uses RN_TEST_FOLDER.
        self.viewer_picker_dir = frames
        self.checks = []

    # ---- automation -------------------------------------------------------
    def grade(self):
        res = self.rpc({"action": "get_grade"})
        return res.get("grade") or {}

    def check(self, name, ok, detail=""):
        if not ok:
            raise Failure(f"{name}: {detail} ({json.dumps(self.grade())[:1200]})")
        self.checks.append({"name": name, "ok": True, "detail": str(detail)})
        log(f"PASS {name} {detail}")

    def wait_grade(self, pred, timeout=20, desc="grade state"):
        deadline = time.time() + timeout
        last = None
        while time.time() < deadline:
            last = self.grade()
            if pred(last):
                return last
            time.sleep(0.15)
        raise Failure(f"timed out waiting for {desc}; last={json.dumps(last)[:1200]}")

    def wait_preview(self, timeout=30):
        return self.wait_grade(
            lambda g: g.get("open") and not g.get("preview_pending") and g.get("has_preview") is not None,
            timeout=timeout,
            desc="preview ready",
        )

    def wait_idle_preview(self, timeout=30):
        return self.wait_grade(
            lambda g: not g.get("preview_pending") and (g.get("has_preview") or False),
            timeout=timeout,
            desc="preview settled",
        )

    # ---- real input helpers ----------------------------------------------
    def rect(self, test_id):
        res = self.layout([test_id])
        rects = res.get("layout") or []
        if not rects or not rects[0].get("found"):
            raise Failure(f"test id {test_id!r} has no bounds")
        r = rects[0]
        if r["w"] <= 0 or r["h"] <= 0:
            raise Failure(f"test id {test_id!r} has zero size: {r}")
        return r

    def screen_xy(self, x, y):
        wx, wy = self.geometry()
        return wx + round(x), wy + round(y)

    def xdo(self, *args):
        run(["xdotool", *[str(a) for a in args]], env=dict(os.environ, DISPLAY=self.display))

    def center(self, test_id):
        r = self.rect(test_id)
        return self.screen_xy(r["x"] + r["w"] / 2.0, r["y"] + r["h"] / 2.0)

    def click_point(self, x, y):
        self.xdo("mousemove", "--sync", x, y, "click", "1")
        time.sleep(0.25)

    def double_click(self, test_id):
        x, y = self.center(test_id)
        self.xdo("mousemove", "--sync", x, y, "click", "--repeat", "2", "--delay", "90", "1")
        time.sleep(0.3)

    def drag_points(self, x0, y0, x1, y1, steps=8, shift=False, button=1):
        self.xdo("mousemove", "--sync", x0, y0)
        if shift:
            self.xdo("keydown", "shift")
        self.xdo("mousedown", button)
        for i in range(1, steps + 1):
            x = round(x0 + (x1 - x0) * i / steps)
            y = round(y0 + (y1 - y0) * i / steps)
            self.xdo("mousemove", "--sync", x, y)
            time.sleep(0.03)
        self.xdo("mouseup", button)
        if shift:
            self.xdo("keyup", "shift")
        time.sleep(0.2)

    def drag_id(self, test_id, fx0, fy0, fx1, fy1, shift=False):
        r = self.rect(test_id)
        x0, y0 = self.screen_xy(r["x"] + r["w"] * fx0, r["y"] + r["h"] * fy0)
        x1, y1 = self.screen_xy(r["x"] + r["w"] * fx1, r["y"] + r["h"] * fy1)
        self.drag_points(x0, y0, x1, y1, shift=shift)

    def drag_from_frac_to_frac(self, test_id, fx0, fx1, shift=False):
        self.drag_id(test_id, fx0, 0.5, fx1, 0.5, shift=shift)

    def wheel(self, test_id, clicks=3, up=False):
        x, y = self.center(test_id)
        self.xdo("mousemove", "--sync", x, y)
        for _ in range(clicks):
            self.xdo("click", "4" if up else "5")
            time.sleep(0.12)
        time.sleep(0.25)

    def press_key(self, key, ctrl=False, shift=False):
        x, y = self.screen_xy(self.width / 2.0, self.height / 2.0)
        # Hover over the grade view so the root key listener receives the key.
        self.xdo("mousemove", "--sync", x, y)
        parts = []
        if ctrl:
            parts.append("ctrl")
        if shift:
            parts.append("shift")
        parts.append(key)
        self.xdo("key", "--clearmodifiers", "+".join(parts))
        time.sleep(0.25)

    def type_value(self, value_id, text):
        x, y = self.center(value_id)
        self.xdo("mousemove", "--sync", x, y, "click", "1")
        time.sleep(0.2)
        self.xdo("key", "--clearmodifiers", "ctrl+a")
        time.sleep(0.08)
        self.xdo("type", "--delay", "25", "--", text)
        self.xdo("key", "Return")
        time.sleep(0.35)

    def scroll_to(self, test_id, side="right", max_steps=120):
        """Scroll the right panel (or left preset list) until the id is on screen."""
        wx, wy = self.geometry()
        # Wheel over the scroll container's blank left padding so the pointer
        # never sits on a native number field while scrolling.
        sid = "grade-presets-list" if side == "left" else "grade-edit-scroll"
        sr = self.rect(sid)
        px = wx + round(sr["x"] + 3)
        py = wy + round(sr["y"] + sr["h"] * 0.6)
        top_min = 200 if side == "right" else 158
        last = None
        # A control above the current scroll position is "not found" and the
        # loop below only scrolls down. Start from the top so any section can
        # be reached after a later section was opened.
        r0 = (self.layout([test_id]).get("layout") or [{}])[0]
        # Bounds are stale for nodes scrolled out of view: they still carry
        # the position from before the scroll. Trust `found` only when the
        # rect sits inside the scroll container.
        in_view = (
            r0.get("found")
            and r0["y"] >= sr["y"] - 2
            and r0["y"] + r0["h"] <= sr["y"] + sr["h"] + 2
        )
        if not in_view:
            self.xdo("mousemove", "--sync", px, py)
            for _ in range(50):
                self.xdo("click", "4")
                time.sleep(0.04)
            time.sleep(0.3)
        for _ in range(max_steps):
            res = self.layout([test_id])
            r = (res.get("layout") or [{}])[0]
            last = r
            if r.get("found"):
                # A control that is fully inside the window is usable even
                # when it sits above the sliders' scroll margin (collapsible
                # section headers do).
                if (
                    r["y"] >= 0
                    and r["y"] + r["h"] <= self.height - 4
                    and r["x"] >= 0
                    and r["x"] + r["w"] <= self.width
                ):
                    return r
                top_ok = r["y"] >= top_min
                # The viewer control bar (transport, timeline, timecode)
                # occupies the bottom strip; use the timeline canvas top as the
                # visible bottom edge of the edit panel.
                tl = self.layout(["grade-timeline"]).get("layout") or [{}]
                bottom_edge = tl[0]["y"] - 12 if tl[0].get("found") else self.height - 160
                bot_ok = r["y"] + r["h"] <= bottom_edge
                x_ok = r["x"] >= 0 and r["x"] + r["w"] <= self.width
                if top_ok and bot_ok and x_ok:
                    return r
                up = r["y"] < top_min
            else:
                up = False
            self.xdo("mousemove", "--sync", px, py)
            for _ in range(3):
                self.xdo("click", "4" if up else "5")
                time.sleep(0.07)
            time.sleep(0.16)
        raise Failure(f"could not scroll {test_id!r} into view; last={last}")

    def scroll_click(self, test_id, side="right"):
        self.scroll_to(test_id, side=side)
        self.click(test_id)

    def section_click(self, test_id):
        """Click a section header that is already fully on screen, else scroll
        it into view first. Collapsible headers can sit just above the
        timeline, outside the sliders' scroll margin."""
        r = (self.layout([test_id])["layout"] or [{}])[0]
        if not (r.get("found") and r["y"] >= 0 and r["y"] + r["h"] <= self.height - 4):
            self.scroll_to(test_id)
            r = (self.layout([test_id])["layout"] or [{}])[0]
        # A header near the bottom edge can be clipped by the panel, so the
        # click misses. Wheel the panel down once and read the bounds again.
        if r.get("found") and r["y"] > self.height - 96:
            sr = self.rect("grade-edit-scroll")
            wx, wy = self.geometry()
            px = wx + round(sr["x"] + 3)
            py = wy + round(sr["y"] + sr["h"] * 0.6)
            self.xdo("mousemove", "--sync", px, py)
            for _ in range(6):
                self.xdo("click", "5")
                time.sleep(0.07)
            time.sleep(0.25)
            r = (self.layout([test_id])["layout"] or [{}])[0]
        if r.get("found"):
            x, y = self.screen_xy(r["x"] + r["w"] / 2.0, r["y"] + 6)
            self.click_point(x, y)
        else:
            self.scroll_click(test_id)
        time.sleep(0.3)

    def scroll_panel_top(self, side="right"):
        """Wheel the edit panel (or preset list) back to the top."""
        sid = "grade-presets-list" if side == "left" else "grade-edit-scroll"
        sr = self.rect(sid)
        wx, wy = self.geometry()
        px = wx + round(sr["x"] + 3)
        py = wy + round(sr["y"] + sr["h"] * 0.6)
        self.xdo("mousemove", "--sync", px, py)
        for _ in range(60):
            self.xdo("click", "4")
            time.sleep(0.02)
        time.sleep(0.3)

    def open_section(self, key):
        """Open a collapsible section and wait for the state to show it.

        Always restart from the top: the last layout of a scrolled-off header
        keeps stale bounds, so a click would land on whatever is there now.
        """
        for _ in range(4):
            if key in (self.grade().get("open_sections") or []):
                return
            self.scroll_panel_top()
            self.section_click(f"grade-section-header-{key}")
            time.sleep(0.35)
        self.shot(f"debug-{key}")
        r = (self.layout([f"grade-section-header-{key}"])["layout"] or [{}])[0]
        raise Failure(
            f"could not open the {key} section; sections={self.grade().get('open_sections')} rect={r}"
        )

    def grade_click(self, test_id, side="right"):
        self.scroll_click(test_id, side=side)

    def wait_path(self, path, timeout=6):
        deadline = time.time() + timeout
        while time.time() < deadline:
            if Path(path).exists():
                return True
            time.sleep(0.15)
        return False

    # ---- flow -------------------------------------------------------------
    def open_grade(self):
        self.click("nav-tools")
        time.sleep(0.4)
        self.click("btn-open-sequence")
        g = self.wait_grade(
            lambda g: g.get("open") and not g.get("preview_pending") and g.get("has_preview"),
            timeout=20,
            desc="grade panel open with preview",
        )
        # The merged viewer opens player-first (VLC layout); the grade
        # controls live behind the Player | Grade toggle.
        self.check(
            "viewer opens in player mode (VLC-first)",
            g.get("viewer_mode") == "player",
            f"mode={g.get('viewer_mode')}",
        )
        self.click("viewer-mode-grade")
        self.wait_grade(
            lambda st: st.get("viewer_mode") == "grade",
            timeout=10,
            desc="grade mode after the mode toggle",
        )
        # Grade mode opens with Light expanded; open Color too so the
        # grouped controls the checks expect are on screen.
        self.open_section("color")
        self.wait_grade(
            lambda st: {"light", "color"} <= set(st.get("open_sections") or []),
            timeout=10,
            desc="Light and Color sections open",
        )
        time.sleep(0.4)

    def flow(self, frames, scratch_out):
        def check(name, ok, detail=""):
            self.check(name, ok, detail)

        # ---- open panel via real clicks ----------------------------------
        self.open_grade()
        g = self.grade()
        check("panel opens from folder picker", g.get("open") is True)
        check("sequence discovery", g.get("frames") == 6 and g.get("gaps") == 0, f"frames={g.get('frames')}")
        check("36 built-in presets loaded (5 hidden by G6 review)", g.get("preset_count") == 36, f"count={g.get('preset_count')}")
        check("Light and Color sections open", set(g.get("open_sections") or []) >= {"light", "color"})
        check("histogram present on top", g.get("has_histogram") is True)
        check("preview produced off the UI thread", g.get("has_preview") is True and not g.get("error"), f"device={g.get('device')} elapsed={g.get('elapsed_ms'):.1f} ms")
        check("left presets panel has grouped rows", self.layout(["grade-preset-lc.warm-glow"])["layout"][0]["found"])
        check("viewer and right controls have bounds", all(
            self.layout([i])["layout"][0]["found"]
            for i in ("grade-viewer", "grade-histogram", "grade-slider-light.exposure", "grade-value-light.exposure", "grade-wb-picker")
        ))
        self.shot("grade-e2e-01-open")

        # ---- slider drag: one undo step per drag -------------------------
        undo0 = g["undo_depth"]
        exp0 = g["settings"]["light"]["exposure"]
        self.drag_from_frac_to_frac("grade-slider-light.exposure", 0.5, 0.75)
        g_after = self.grade()
        elapsed = float(g_after.get("elapsed_ms") or 0.0)
        if g_after.get("preview_pending") and elapsed < 100.0:
            check("Applying... hidden during first 100 ms", g_after.get("applying") is False, f"elapsed={elapsed:.1f} ms")
        saw_applying = False
        deadline = time.time() + 2.0
        while time.time() < deadline:
            gs = self.grade()
            if gs.get("applying"):
                saw_applying = True
            if not gs.get("preview_pending"):
                break
            time.sleep(0.03)
        g = self.wait_idle_preview()
        exp1 = g["settings"]["light"]["exposure"]
        check("slider drag changes Exposure", exp1 > 1.0, f"{exp0} -> {exp1}")
        check("one slider drag is one undo step", g["undo_depth"] == undo0 + 1, f"undo={g['undo_depth']}")
        check("preview settled after drag", g["preview_pending"] is False and not g["error"], f"elapsed={g['elapsed_ms']:.1f} ms device={g['device']}")
        log(f"INFO applying-visible-observed={saw_applying} elapsed={elapsed:.1f}")

        # ---- Shift fine drag --------------------------------------------
        u = g["undo_depth"]
        self.drag_from_frac_to_frac("grade-slider-light.exposure", 0.5, 0.6, shift=True)
        g = self.wait_idle_preview()
        fine = g["settings"]["light"]["exposure"]
        check("Shift drag is fine (10% of a normal drag)", 0.0 < abs(fine) < 0.35, f"exposure={fine}")
        check("Shift drag is one undo step", g["undo_depth"] == u + 1, f"undo={g['undo_depth']}")

        # ---- double-click resets ----------------------------------------
        u = g["undo_depth"]
        self.double_click("grade-slider-light.exposure")
        g = self.wait_idle_preview()
        check("double-click slider resets to default", abs(g["settings"]["light"]["exposure"]) < 1e-9, f"exposure={g['settings']['light']['exposure']}")
        check("double-click reset records undo", g["undo_depth"] >= u + 1, f"undo={g['undo_depth']} before={u}")
        # A double click is two physical clicks; undo until the value before it.
        for _ in range(3):
            self.click("grade-undo")
            g = self.wait_idle_preview()
            if abs(g["settings"]["light"]["exposure"] - fine) < 0.011:
                break
        check("Undo restores value before double-click reset", abs(g["settings"]["light"]["exposure"] - fine) < 0.011, f"exposure={g['settings']['light']['exposure']} expected={fine}")
        self.click("grade-redo")
        g = self.wait_idle_preview()

        # ---- typed value -------------------------------------------------
        u = g["undo_depth"]
        self.scroll_to("grade-value-light.exposure")
        self.type_value("grade-value-light.exposure", "1.25")
        g = self.wait_idle_preview()
        exp = g["settings"]["light"]["exposure"]
        check("typed numeric value applies", abs(exp - 1.25) < 0.011, f"exposure={exp}")
        check("typed value is one undo step", g["undo_depth"] == u + 1, f"undo={g['undo_depth']}")

        # ---- zoom / pan / fit --------------------------------------------
        self.click("grade-zoom-100")
        g = self.grade()
        check("100% button turns off Fit", g["fit"] is False and abs(g["zoom"] - 1.0) < 1e-6)
        ux, uy = self.grade()["pan_x"], self.grade()["pan_y"]
        self.drag_id("grade-viewer", 0.5, 0.5, 0.58, 0.55)
        g = self.grade()
        check("viewer drag pans", abs(g["pan_x"] - ux) > 10.0 and abs(g["pan_y"] - uy) > 5.0, f"pan=({g['pan_x']:.1f},{g['pan_y']:.1f})")
        self.wheel("grade-viewer", clicks=2, up=True)
        g = self.grade()
        check("wheel zooms viewer", g["fit"] is False and g["zoom"] != 1.0, f"zoom={g['zoom']:.3f}")
        self.click("grade-zoom-fit")
        g = self.grade()
        check("Fit button restores fit and resets pan", g["fit"] is True and g["pan_x"] == 0.0 and g["pan_y"] == 0.0)

        # ---- before/after, clipping and shortcuts ------------------------
        self.click("grade-before-after")
        check("Original button shows before", self.grade()["show_original"] is True)
        self.press_key("backslash")
        g = self.grade()
        check("backslash toggles before/after", g["show_original"] is False, f"show_original={g['show_original']}")
        self.click("grade-compare-y")
        check("Side by Side compare mode", self.grade()["compare"] == "SideBySide")
        self.click("grade-compare-y")
        check("Side by Side toggles off", self.grade()["compare"] == "Off")
        self.click("grade-compare-split")
        check("Split compare mode", self.grade()["compare"] == "Split")
        self.press_key("y", shift=True)
        check("Shift+Y toggles split off", self.grade()["compare"] == "Off")
        self.click("grade-clipping")
        check("Clipping button enables J overlay", self.grade()["show_clipping"] is True)
        self.press_key("j")
        check("J toggles clipping off", self.grade()["show_clipping"] is False)
        self.press_key("j")

        # ---- Auto, B&W, eyedropper --------------------------------------
        before_auto = self.grade()["settings"]
        self.click("grade-auto")
        g = self.wait_idle_preview()
        check("Auto changes light/WB", g["settings"] != before_auto and g["settings"]["wb"]["temp"] != before_auto["wb"]["temp"], f"wb={g['settings']['wb']} exposure={g['settings']['light']['exposure']}")
        self.click("grade-bw")
        check("B&W button sets treatment", self.grade()["settings"]["treatment"] == "bw")
        self.click("grade-bw")
        check("B&W button toggles back", self.grade()["settings"]["treatment"] == "color")
        self.scroll_to("grade-wb-picker")
        self.click("grade-wb-picker")
        check("WB picker arms eyedropper", self.grade()["eyedropper"] is True)
        self.click("grade-viewer")
        g = self.wait_idle_preview()
        check("eyedropper sets custom WB from pixel", g["eyedropper"] is False and g["settings"]["wb"]["mode"] == "custom", f"wb={g['settings']['wb']}")
        self.shot("grade-e2e-02-eyedropper")

        # ---- colour wheel drag + eye toggle ------------------------------
        u = g["undo_depth"]
        # Wheels sit in the collapsible Grading sub-section.
        self.section_click("grade-sub-color-grading")
        self.scroll_to("grade-wheel-0")
        self.drag_id("grade-wheel-0", 0.5, 0.5, 0.7, 0.35)
        g = self.wait_idle_preview()
        sh = g["settings"]["grading"]["shadows"]
        check("wheel drag changes shadows hue/sat", sh["sat"] > 1.0 and g["undo_depth"] == u + 1, f"shadows={sh}")
        self.click("grade-wheel-eye-0")
        check("wheel eye hides wheel", self.grade()["wheel_eye"][0] is False)
        self.click("grade-wheel-eye-0")
        check("wheel eye shows wheel", self.grade()["wheel_eye"][0] is True)
        self.shot("grade-e2e-03-wheels")

        # ---- mixer drag --------------------------------------------------
        self.section_click("grade-sub-color-mixer")
        self.scroll_to("grade-slider-mixer.red.hue")
        self.drag_from_frac_to_frac("grade-slider-mixer.red.hue", 0.5, 0.75)
        g = self.wait_idle_preview()
        check("8-band mixer Hue slider works", abs(g["settings"]["mixer"]["red"]["hue"]) > 1.0, f"red.hue={g['settings']['mixer']['red']['hue']}")

        # ---- curve editor ------------------------------------------------
        self.open_section("curve")
        g = self.grade()
        check("Tone Curve section opens", "curve" in g["open_sections"])
        self.section_click("grade-sub-point-curve")
        self.scroll_to("grade-curve")
        r = self.rect("grade-curve")
        # Click 25% / 70% (inside padded plot) to add a point.
        x = r["x"] + 8 + (r["w"] - 16) * 0.25
        y = r["y"] + 8 + (r["h"] - 16) * 0.30
        sx, sy = self.screen_xy(x, y)
        self.click_point(sx, sy)
        g = self.grade()
        check("curve click adds a point", len(g["curve_points"]) == 3, f"points={g['curve_points']}")
        # Drag the new point.
        before_pt = g["curve_points"][1]
        sx2, sy2 = self.screen_xy(x + 30, y - 20)
        self.drag_points(sx, sy, sx2, sy2)
        g = self.grade()
        moved = g["curve_points"][1]
        check("curve point drag moves it", abs(moved[0] - before_pt[0]) > 0.02 or abs(moved[1] - before_pt[1]) > 0.02, f"point={moved} before={before_pt}")
        # Double-click the moved point removes it.
        x3 = r["x"] + 8 + (r["w"] - 16) * moved[0]
        y3 = r["y"] + 8 + (r["h"] - 16) * (1.0 - moved[1])
        sx3, sy3 = self.screen_xy(x3, y3)
        self.xdo("mousemove", "--sync", sx3, sy3, "click", "--repeat", "2", "--delay", "90", "1")
        time.sleep(0.35)
        g = self.wait_idle_preview()
        check("double-click curve point deletes it", len(g["curve_points"]) == 2, f"points={g['curve_points']}")
        # Channel tabs.
        self.click("grade-curve-channel-1")
        check("curve channel tab switches to Red", self.grade()["active_curve"] == 1)
        self.scroll_click("grade-section-reset-curve")
        g = self.grade()
        check("Tone Curve section reset works", g["settings"]["curve"]["highlights"] == 0.0)
        self.shot("grade-e2e-04-curve")

        # ---- effects, detail, B&W sections -------------------------------
        self.open_section("effects")
        check("Effects section opens", "effects" in self.grade()["open_sections"])
        self.scroll_to("grade-slider-effects.texture")
        self.drag_from_frac_to_frac("grade-slider-effects.texture", 0.5, 0.7)
        g = self.wait_idle_preview()
        check("Effects Texture slider works", abs(g["settings"]["effects"]["texture"]) > 1.0, f"texture={g['settings']['effects']['texture']}")
        self.section_click("grade-sub-vignette")
        self.check("Vignette style dropdown exists", self.layout(["grade-vignette-style"])["layout"][0]["found"])
        self.scroll_to("grade-slider-vignette.amount")
        self.drag_from_frac_to_frac("grade-slider-vignette.amount", 0.5, 0.75)
        g = self.wait_idle_preview()
        check("Vignette Amount works", g["settings"]["vignette"]["amount"] > 5.0, f"amount={g['settings']['vignette']['amount']}")
        self.section_click("grade-sub-grain")
        self.scroll_to("grade-slider-grain.amount")
        self.drag_from_frac_to_frac("grade-slider-grain.amount", 0.5, 0.8)
        g = self.wait_idle_preview()
        check("Grain Amount works", g["settings"]["grain"]["amount"] > 5.0, f"amount={g['settings']['grain']['amount']}")

        self.open_section("detail")
        check("Detail section opens", "detail" in self.grade()["open_sections"])
        self.section_click("grade-sub-sharpen")
        self.scroll_to("grade-value-detail.sharpenAmount")
        self.type_value("grade-value-detail.sharpenAmount", "50")
        g = self.wait_idle_preview()
        check("Detail typed Sharpen Amount works", abs(g["settings"]["detail"]["sharpen_amount"] - 50.0) < 0.6, f"sharpen={g['settings']['detail']['sharpen_amount']}")

        self.open_section("bw")
        check("B&W section opens", "bw" in self.grade()["open_sections"])
        self.scroll_to("grade-bw-toggle")
        self.click("grade-bw-toggle")
        check("B&W section treatment toggle sets B&W", self.grade()["settings"]["treatment"] == "bw")
        self.scroll_to("grade-slider-bw.red")
        self.drag_from_frac_to_frac("grade-slider-bw.red", 0.5, 0.8)
        g = self.wait_idle_preview()
        check("B&W mix red weight works", g["settings"]["bw_mix"]["red"] > 5.0, f"red={g['settings']['bw_mix']['red']}")
        self.shot("grade-e2e-05-bw")
        self.scroll_to("grade-bw-toggle")
        self.click("grade-bw-toggle")
        check("B&W section toggle returns to colour", self.grade()["settings"]["treatment"] == "color")

        # ---- presets: apply, amount, favourites, save, export, import ----
        self.scroll_to("grade-preset-lc.warm-glow", side="left")
        before_p = self.grade()["settings"]
        self.click("grade-preset-lc.warm-glow")
        g = self.wait_idle_preview()
        check("preset applies its settings", g["settings"] != before_p and g["last_preset"] is not None, f"last_preset={g['last_preset']}")
        check("preset changes WB/Light values", abs(g["settings"]["wb"]["temp"] - 7200.0) < 1e-6 or abs(g["settings"]["light"]["contrast"]) > 1.0, f"wb={g['settings']['wb']}")
        # Amount slider: it lives at the top of the edit panel (scroll to it
        # first). Range is 0-200, so 100% sits mid-track; drag the thumb right.
        self.scroll_panel_top()
        self.scroll_to("grade-preset-amount")
        self.drag_id("grade-preset-amount", 0.5, 0.5, 0.75, 0.5)
        time.sleep(0.3)
        g = self.wait_idle_preview()
        check("Preset Amount changes blend percentage", abs(g["preset_amount"] - 100.0) > 5.0, f"amount={g['preset_amount']}")
        self.click("grade-preset-fav-lc.warm-glow")
        check("favourite toggle stores preset id", "lc.warm-glow" in (self.grade()["favorites"] or []))
        self.click("grade-preset-save")
        g = self.grade()
        check("Save adds a user preset", g["preset_count"] == 37, f"count={g['preset_count']}")
        user_presets = Path(scratch_out) / "scratch" / "data" / "render-night" / "grade_presets.json"
        check("user presets file persisted in app data", user_presets.exists(), str(user_presets))
        self.click("grade-preset-export")
        export_ok = self.wait_path(self.preset_export, 8)
        g = self.wait_idle_preview()
        check("preset export writes .lcpreset via picker", export_ok and Path(self.preset_export).stat().st_size > 0, str(self.preset_export))
        exported = json.loads(Path(self.preset_export).read_text())
        check("exported preset has LightCraft format", exported.get("format") == "lightcraft.preset" and len(exported.get("presets") or []) == 1)
        self.click("grade-preset-import")
        g = self.wait_idle_preview()
        check("preset import adds imported preset", g["preset_count"] == 38, f"count={g['preset_count']}")

        # ---- copy / paste by group ---------------------------------------
        self.click("grade-reset")
        g = self.wait_idle_preview()
        check("Reset All returns defaults", abs(g["settings"]["light"]["exposure"]) < 1e-9 and abs(g["settings"]["color"]["saturation"]) < 1e-9)
        self.scroll_to("grade-value-light.exposure")
        self.type_value("grade-value-light.exposure", "0.8")
        self.scroll_to("grade-value-color.saturation")
        self.type_value("grade-value-color.saturation", "25")
        g = self.wait_idle_preview()
        check("values set for copy test", abs(g["settings"]["light"]["exposure"] - 0.8) < 0.011 and abs(g["settings"]["color"]["saturation"] - 25.0) < 0.6)
        self.click("grade-copy-open")
        g = self.wait_grade(lambda x: x.get("group_popup") is not None, desc="copy popup")
        selected = set(g["group_popup"]["selected"])
        check("copy popup starts with all groups", selected >= {"light", "color", "effects", "tone_curve", "detail", "bw"}, str(selected))
        for key in ("color", "effects", "tone_curve", "detail", "bw"):
            self.click(f"grade-group-{key}")
        self.click("grade-group-confirm")
        g = self.grade()
        check("copy popup stores only Light group", g["group_popup"] is None and g["clipboard"] == ["light"], f"clipboard={g['clipboard']}")
        self.click("grade-reset")
        self.wait_idle_preview()
        self.click("grade-paste-open")
        self.wait_grade(lambda x: x.get("group_popup") is not None, desc="paste popup")
        self.click("grade-group-confirm")
        g = self.wait_idle_preview()
        check("paste restores copied Light group", abs(g["settings"]["light"]["exposure"] - 0.8) < 0.011, f"exposure={g['settings']['light']['exposure']}")
        check("paste does not touch non-copied groups", abs(g["settings"]["color"]["saturation"]) < 1e-9, f"saturation={g['settings']['color']['saturation']}")

        # ---- undo / redo --------------------------------------------------
        self.click("grade-undo")
        g = self.wait_idle_preview()
        check("Undo after paste reverts Exposure", abs(g["settings"]["light"]["exposure"]) < 1e-9, f"exposure={g['settings']['light']['exposure']}")
        self.click("grade-redo")
        g = self.wait_idle_preview()
        check("Redo restores Exposure", abs(g["settings"]["light"]["exposure"] - 0.8) < 0.011, f"exposure={g['settings']['light']['exposure']}")
        check("Undo/redo depths are populated", g["redo_depth"] == 0 and g["undo_depth"] > 0, f"undo={g['undo_depth']} redo={g['redo_depth']}")

        # ---- named versions and A/B --------------------------------------
        self.click("grade-version-new")
        g = self.grade()
        check("+ Version creates v2", "v2" in (g["versions"] or []) and g["version"] == "v2", f"versions={g['versions']}")
        self.scroll_to("grade-value-light.exposure")
        self.type_value("grade-value-light.exposure", "0.4")
        self.wait_idle_preview()
        self.click("grade-slot-b")
        g = self.grade()
        check("B slot selected", g["slot"] == "B", g["slot"])
        self.scroll_to("grade-value-light.exposure")
        self.type_value("grade-value-light.exposure", "-0.6")
        self.wait_idle_preview()
        self.click("grade-slot-a")
        g = self.wait_idle_preview()
        check("A slot keeps its own exposure", abs(g["settings"]["light"]["exposure"] - 0.4) < 0.011, f"A exposure={g['settings']['light']['exposure']}")
        self.click("grade-slot-b")
        g = self.wait_idle_preview()
        check("B slot keeps its own exposure", abs(g["settings"]["light"]["exposure"] + 0.6) < 0.011, f"B exposure={g['settings']['light']['exposure']}")
        self.click("grade-slot-a")
        g = self.wait_idle_preview()
        self.click("grade-version-v1")
        g = self.wait_idle_preview()
        check("switch to v1 restores v1", g["version"] == "v1" and abs(g["settings"]["light"]["exposure"] - 0.8) < 0.011, f"v1 exposure={g['settings']['light']['exposure']}")
        self.click("grade-version-v2")
        g = self.wait_idle_preview()
        check("switch to v2 restores v2 A", g["version"] == "v2" and abs(g["settings"]["light"]["exposure"] - 0.4) < 0.011, f"v2 exposure={g['settings']['light']['exposure']}")
        check("no preview error after switching", not g.get("error"), str(g.get("error")))

        # ---- sidecar / source safety -------------------------------------
        side = Path(frames) / ".rn-grade"
        check("sidecar lives under .rn-grade/", side.is_dir() and any(side.glob("*.json")), str(side))
        check("sidecar has v1 and v2", (side / "v1.json").exists() and (side / "v2.json").exists())
        check("no extra files written beside frames", sorted(p.name for p in Path(frames).iterdir() if p.is_file()) == [f"frame_{i:04d}.png" for i in range(1, 7)])
        return {"checks": self.checks}


def source_hashes(frames):
    return {
        p.name: hashlib.sha256(p.read_bytes()).hexdigest()
        for p in sorted(Path(frames).glob("frame_*.png"))
    }


def write_import_preset(path):
    preset = {
        "id": "e2e.imported",
        "name": "E2E Imported",
        "group": "User",
        "settings": {"light": {"exposure": 0.5}},
        "favorite": False,
        "builtin": False,
    }
    Path(path).parent.mkdir(parents=True, exist_ok=True)
    Path(path).write_text(json.dumps(preset, indent=2) + "\n")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--binary", default=str(ROOT / "target" / "debug" / "render-night-gui"))
    ap.add_argument("--display", default=os.environ.get("RN_E2E_DISPLAY", ":99"))
    ap.add_argument("--out", default=str(ROOT / "e2e-output" / "grade"))
    ap.add_argument("--mock-blender", default=str(ROOT / "target" / "debug" / "rn-mock-blender"))
    ap.add_argument("--frames", default=None)
    ap.add_argument("--size", default="1280x800")
    args = ap.parse_args()

    gui.assert_headless(args.display)
    binary = Path(args.binary).resolve()
    if not binary.exists():
        raise Failure(f"binary not found: {binary}")
    mock = Path(args.mock_blender).resolve() if Path(args.mock_blender).exists() else None
    out = Path(args.out).resolve()
    out.mkdir(parents=True, exist_ok=True)
    frames = Path(args.frames).resolve() if args.frames else out / "fixtures" / "grade_frames"
    gui.make_grade_frames(frames)
    shutil.rmtree(frames / ".rn-grade", ignore_errors=True)
    # clean user presets from any previous run in the shared scratch
    shutil.rmtree(out / "scratch", ignore_errors=True)

    export_path = out / "exported.lcpreset"
    import_path = out / "imported.lcpreset"
    for p in (export_path, import_path):
        if p.exists():
            p.unlink()
    write_import_preset(import_path)

    hashes_before = source_hashes(frames)
    w, h = (int(x) for x in args.size.lower().split("x"))
    report = {
        "display": args.display,
        "binary": str(binary),
        "size": args.size,
        "checks": [],
        "screenshots": [],
    }

    d = GradeDriver(binary, args.display, out, (w, h), mock=mock, frames=frames, export=export_path, imp=import_path)
    try:
        d.start()
        report.update(d.flow(frames, out))
        report["screenshots"] = sorted(p.name for p in out.glob("grade-e2e-*.png"))
    finally:
        d.stop(graceful=True)

    # ---- restart persistence ---------------------------------------------
    d2 = GradeDriver(binary, args.display, out, (w, h), mock=mock, frames=frames, export=export_path, imp=import_path)
    try:
        d2.start()
        d2.open_grade()
        g = d2.grade()
        d2.check("restart reopens latest named version", g.get("version") == "v2", f"version={g.get('version')} versions={g.get('versions')}")
        d2.check("restart restores A slot exposure", abs(g["settings"]["light"]["exposure"] - 0.4) < 0.011, f"exposure={g['settings']['light']['exposure']}")
        d2.check("restart keeps both named versions", set(g.get("versions") or []) >= {"v1", "v2"}, str(g.get("versions")))
        d2.check("restart keeps favourite", "lc.warm-glow" in (g.get("favorites") or []), str(g.get("favorites")))
        d2.check("restart keeps user/imported presets", g.get("preset_count") == 38, f"count={g.get('preset_count')}")
        d2.click("grade-slot-b")
        g = d2.wait_idle_preview()
        d2.check("restart restores B slot independently", abs(g["settings"]["light"]["exposure"] + 0.6) < 0.011, f"B exposure={g['settings']['light']['exposure']}")
        d2.click("grade-slot-a")
        d2.wait_idle_preview()
        report["checks"].extend(d2.checks)
    finally:
        d2.stop(graceful=True)

    hashes_after = source_hashes(frames)
    report["source_frames_unchanged"] = hashes_before == hashes_after
    if hashes_before != hashes_after:
        raise Failure("source frame bytes changed during grading")
    log("PASS source frames unchanged (sha256)")
    (out / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    log(f"QUICK GRADE E2E PASSED ({len(report['checks'])} checks, {out})")
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except Failure as e:
        print(f"FAIL: {e}", file=sys.stderr)
        sys.exit(1)
