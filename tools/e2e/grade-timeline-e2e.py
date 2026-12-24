#!/usr/bin/env python3
# Render Night - Quick Grade G3 timeline and graded playback e2e driver
# SPDX-License-Identifier: GPL-3.0-or-later
"""Drive the Quick Grade timeline with real X11 mouse/keyboard input on Xvfb.

Checks the G3 contract through `get_grade`:
- filmstrip thumbnails render (graded and original) and the playhead scrubs
  by click and by drag;
- in/out markers bound stepping;
- keyboard stepping, Home/End, Space and J/K/L shuttle;
- graded playback advances frames, reports presented frames and measured fps;
- scrubbing during playback stops it and the preview cache stays keyed to the
  current settings hash;
- the Cache graded preview button fills the bounded RAM cache and a slider
  change during playback invalidates it.

Example:
  tools/e2e/xvfb-session.sh --display :99 -- \
    tools/e2e/grade-timeline-e2e.py --binary target/debug/render-night-gui
"""

import argparse
import importlib.util
import json
import os
import shutil
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]


def _load(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


gui = _load("gui_e2e", HERE / "gui-e2e.py")
grade_mod = _load("grade_e2e", HERE / "grade-e2e.py")
GradeDriver = grade_mod.GradeDriver
Failure = gui.Failure
log = gui.log


class TimelineDriver(GradeDriver):
    def timeline(self, g=None):
        return (g or self.grade()).get("timeline") or {}

    def wait_timeline(self, pred, timeout=20, desc="timeline state"):
        deadline = time.time() + timeout
        last = None
        while time.time() < deadline:
            last = self.grade()
            if pred(last, self.timeline(last)):
                return last
            time.sleep(0.12)
        raise Failure(f"timed out waiting for {desc}; last={json.dumps(last)[:1400]}")

    def click_timeline_frac(self, fx, y_frac=0.5):
        r = self.rect("grade-timeline")
        sx, sy = self.screen_xy(r["x"] + r["w"] * fx, r["y"] + r["h"] * y_frac)
        self.click_point(sx, sy)
        return sx, sy

    def drag_timeline(self, fx0, fx1, y_frac=0.5, steps=10):
        r = self.rect("grade-timeline")
        x0, y0 = self.screen_xy(r["x"] + r["w"] * fx0, r["y"] + r["h"] * y_frac)
        x1, y1 = self.screen_xy(r["x"] + r["w"] * fx1, r["y"] + r["h"] * y_frac)
        self.drag_points(x0, y0, x1, y1, steps=steps)
        return x0, y0, x1, y1

    def flow(self, frames, scratch_out):
        def check(name, ok, detail=""):
            self.check(name, ok, detail)

        self.open_grade()
        g = self.grade()
        t = self.timeline(g)
        check("timeline canvas has bounds", t.get("bounds") is not None and t["bounds"]["w"] > 100, str(t.get("bounds")))
        check("timecode readout present", t.get("timecode") == "00:00:00:01", str(t.get("timecode")))

        # ---- thumbnails render (graded and original) ----------------------
        g = self.wait_timeline(
            lambda g, t: t.get("thumb_count", 0) >= 6 and t.get("cache") is not None,
            desc="graded thumbnails",
        )
        t = self.timeline(g)
        check("graded thumbnails cover the sequence", t["thumb_count"] == 6, f"thumbs={t['thumb_count']}")
        self.click("grade-tl-graded")
        t = self.timeline()
        check("timeline toggle switches to Original thumbnails", t["graded"] is False)
        self.click("grade-tl-graded")
        check("timeline toggle switches back to Graded", self.timeline()["graded"] is True)

        # ---- scrub by click and by real drag ------------------------------
        self.click_timeline_frac(0.45)
        g = self.wait_idle_preview()
        t = self.timeline(g)
        check("click on filmstrip moves playhead", t.get("in_index") is None and g["frame_index"] == 2, f"frame_index={g['frame_index']}")
        check("timecode follows the playhead", t["timecode"] == "00:00:00:03", str(t["timecode"]))
        self.drag_timeline(0.15, 0.80)
        g = self.wait_idle_preview()
        check("dragging the playhead scrubs frames", g["frame_index"] == 4, f"frame_index={g['frame_index']}")
        self.drag_timeline(0.80, 0.05)
        g = self.wait_idle_preview()
        check("dragging back scrubs to the first frame", g["frame_index"] == 0, f"frame_index={g['frame_index']}")
        check("scrubbing releases", self.timeline(g)["scrubbing"] is False)

        # ---- stepping and in/out markers ----------------------------------
        self.press_key("Right")
        g = self.wait_idle_preview()
        check("Right key steps forward", g["frame_index"] == 1, f"frame_index={g['frame_index']}")
        self.press_key("Right")
        self.wait_idle_preview()
        self.click("grade-tl-in")
        check("Set In marks frame 2", self.timeline()["in_index"] == 2, str(self.timeline().get("in_index")))
        self.press_key("End")
        g = self.wait_idle_preview()
        check("End jumps to the last frame", g["frame_index"] == 5, f"frame_index={g['frame_index']}")
        self.click("grade-tl-out")
        t = self.timeline()
        check("Set Out marks frame 6", t["out_index"] == 5, str(t.get("out_index")))
        self.press_key("Home")
        g = self.wait_idle_preview()
        check("Home jumps to In", g["frame_index"] == 2, f"frame_index={g['frame_index']}")
        self.press_key("Left")
        g = self.wait_idle_preview()
        check("Left stops at In marker", g["frame_index"] == 2, f"frame_index={g['frame_index']}")
        self.press_key("End")
        self.wait_idle_preview()
        self.press_key("Right")
        g = self.wait_idle_preview()
        check("Right stops at Out marker", g["frame_index"] == 5, f"frame_index={g['frame_index']}")
        # Clear markers with x, then check full range stepping.
        self.press_key("x")
        t = self.timeline()
        check("x clears in/out markers", t["in_index"] is None and t["out_index"] is None, str(t))
        self.press_key("Home")
        self.wait_idle_preview()

        # ---- graded playback, measured fps, J/K/L shuttle ----------------
        before = self.timeline()
        self.press_key("l")
        g = self.wait_timeline(lambda g, t: t.get("playing") is True and t.get("presented", 0) > before.get("presented", 0), timeout=15, desc="graded playback")
        time.sleep(1.0)
        g = self.grade()
        t = self.timeline(g)
        check("L starts graded playback", t["playing"] is True and t["speed"] == 1.0, str(t.get("speed")))
        check("playback advances the playhead", t["presented"] > before["presented"], f"presented={t['presented']} before={before['presented']}")
        check("playback measures presented fps", t["measured_fps"] > 0.0, f"measured_fps={t['measured_fps']:.1f}")
        self.press_key("l")
        t = self.timeline(self.wait_timeline(lambda g, t: t.get("speed") == 2.0, timeout=5, desc="2x shuttle"))
        self.press_key("j")
        t = self.timeline(self.wait_timeline(lambda g, t: t.get("speed") == -1.0, timeout=5, desc="reverse shuttle"))
        check("J during playback reverses", t["speed"] == -1.0, str(t["speed"]))
        self.press_key("j")
        t = self.timeline(self.wait_timeline(lambda g, t: t.get("speed") == -2.0, timeout=5, desc="reverse 2x shuttle"))
        self.press_key("k")
        t = self.timeline(self.wait_timeline(lambda g, t: t.get("playing") is False, timeout=5, desc="K stop"))
        check("K stops playback and resets speed", t["speed"] == 1.0, str(t["speed"]))

        # ---- scrub during playback stops it -------------------------------
        self.click("grade-tl-play")
        self.wait_timeline(lambda g, t: t.get("playing") is True, timeout=5, desc="Play button")
        self.drag_timeline(0.30, 0.70, steps=6)
        g = self.wait_idle_preview()
        t = self.timeline(g)
        check("scrubbing during play stops playback", t["playing"] is False, str(t.get("playing")))
        check("scrub during play lands on the dragged frame", g["frame_index"] == 4, f"frame_index={g['frame_index']}")

        # ---- Cache graded preview button ----------------------------------
        self.click("grade-cache-preview")
        g = self.wait_timeline(
            lambda g, t: (t.get("cache") or {}).get("total", 0) == 6
            and (t.get("cache") or {}).get("progress", 0) == 6
            and (t.get("cache") or {}).get("building") is False,
            timeout=40,
            desc="graded preview cache",
        )
        t = self.timeline(g)
        c = t.get("cache") or {}
        check("Cache graded preview caches all frames", c.get("frames") == 6 and c.get("bytes", 0) > 0, str(c))
        check("cache respects the RAM budget", c.get("bytes", 0) <= c.get("budget_bytes", 0), f"{c.get('bytes')} <= {c.get('budget_bytes')}")
        check("cache records the render device", bool(c.get("device")), str(c.get("device")))
        gen = t["generation"]
        old_hash = t["settings_hash"]
        self.shot("grade-timeline-e2e-01-cached")

        # ---- slider change during playback invalidates the cache ----------
        self.click("grade-tl-play")
        self.wait_timeline(lambda g, t: t.get("playing") is True, timeout=5, desc="Play button (2)")
        self.scroll_to("grade-slider-light.exposure")
        self.drag_from_frac_to_frac("grade-slider-light.exposure", 0.5, 0.68)
        g = self.wait_timeline(
            lambda g, t: t["settings_hash"] != old_hash and t["generation"] > gen,
            timeout=10,
            desc="cache invalidation on slider change",
        )
        t = self.timeline(g)
        c = t.get("cache") or {}
        check("slider change during playback bumps generation", t["generation"] > gen and t["settings_hash"] != old_hash, f"gen {gen}->{t['generation']}")
        check("stale cached frames are dropped", c.get("frames", 0) == 0 or c.get("settings_hash") == t["settings_hash"], str(c))
        check("cache stops building stale settings", c.get("building") is False, str(c.get("building")))
        self.press_key("k")
        self.wait_timeline(lambda g, t: t.get("playing") is False, timeout=5, desc="stop after invalidation")
        self.shot("grade-timeline-e2e-02-invalidated")
        return {"checks": self.checks}


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--binary", default=str(ROOT / "target" / "debug" / "render-night-gui"))
    ap.add_argument("--display", default=os.environ.get("RN_E2E_DISPLAY", ":99"))
    ap.add_argument("--out", default=str(ROOT / "e2e-output" / "grade-timeline"))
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
    shutil.rmtree(out / "scratch", ignore_errors=True)
    hashes_before = grade_mod.source_hashes(frames)
    w, h = (int(x) for x in args.size.lower().split("x"))
    report = {
        "display": args.display,
        "binary": str(binary),
        "size": args.size,
        "checks": [],
        "screenshots": [],
    }
    d = TimelineDriver(binary, args.display, out, (w, h), mock=mock, frames=frames)
    try:
        d.start()
        report.update(d.flow(frames, out))
        report["screenshots"] = sorted(p.name for p in out.glob("grade-timeline-e2e-*.png"))
    finally:
        d.stop(graceful=True)
    hashes_after = grade_mod.source_hashes(frames)
    report["source_frames_unchanged"] = hashes_before == hashes_after
    if hashes_before != hashes_after:
        raise Failure("source frame bytes changed during timeline playback")
    log("PASS source frames unchanged (sha256)")
    (out / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    log(f"QUICK GRADE TIMELINE E2E PASSED ({len(report['checks'])} checks, {out})")
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except Failure as e:
        print(f"FAIL: {e}", file=sys.stderr)
        sys.exit(1)
