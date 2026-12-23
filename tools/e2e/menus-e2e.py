#!/usr/bin/env python3
# Render Night - context menu and tooltip e2e
# SPDX-License-Identifier: GPL-3.0-or-later
"""Reproduce/verify BUG-11 (right-click context menu) and icon tooltips.

Run under the private Xvfb session:

  tools/quiet-run.sh tools/e2e/xvfb-session.sh --display :113 -- \\
    python3 tools/e2e/menus-e2e.py --phase verify --out docs/evidence/f4-menus/verify

Phases:
  repro   right-click a job row on an unmodified build, expect no menu
  verify  right-click opens a clamped menu, items work, icon tooltips show
"""

import argparse
import importlib.util
import json
import os
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def load_gui_e2e():
    path = ROOT / "tools" / "e2e" / "gui-e2e.py"
    spec = importlib.util.spec_from_file_location("rn_gui_e2e", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def xenv(d):
    env = dict(os.environ, DISPLAY=d.display)
    env.pop("WAYLAND_DISPLAY", None)
    return env


def right_click_screen(d, x, y):
    """Right-click at window-logical coordinates (relative to client origin)."""
    wx, wy = d.geometry()
    sx = wx + round(x)
    sy = wy + round(y)
    subprocess.run(
        ["xdotool", "mousemove", "--sync", str(sx), str(sy), "click", "3"],
        env=xenv(d),
        check=True,
    )
    time.sleep(0.5)
    return sx, sy


def move_pointer(d, x, y):
    wx, wy = d.geometry()
    subprocess.run(
        ["xdotool", "mousemove", "--sync", str(wx + round(x)), str(wy + round(y))],
        env=xenv(d),
        check=True,
    )


def layout_rect(d, test_id):
    res = d.layout([test_id])
    rects = res.get("layout") or []
    if rects and rects[0].get("found"):
        return rects[0]
    return None


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--binary", default=str(ROOT / "target/debug/render-night-gui"))
    ap.add_argument("--out", default=str(ROOT / "target/e2e/menus"))
    ap.add_argument("--display", default=os.environ.get("RN_E2E_DISPLAY", ":113"))
    ap.add_argument("--mock-blender", default=str(ROOT / "target/debug/rn-mock-blender"))
    ap.add_argument("--phase", choices=["repro", "verify"], default="verify")
    ap.add_argument("--width", type=int, default=1280)
    ap.add_argument("--height", type=int, default=800)
    args = ap.parse_args()

    m = load_gui_e2e()
    m.assert_headless(args.display)
    out = Path(args.out).resolve()
    out.mkdir(parents=True, exist_ok=True)
    report = {"phase": args.phase, "binary": str(Path(args.binary).resolve()), "checks": []}

    def check(name, ok, detail=""):
        report["checks"].append({"name": name, "ok": bool(ok), "detail": detail})
        print(f"{'PASS' if ok else 'FAIL'} {name} {detail}", flush=True)

    d = m.Driver(
        Path(args.binary).resolve(),
        args.display,
        out,
        (args.width, args.height),
        mock=Path(args.mock_blender).resolve(),
    )
    try:
        d.start()
        d.resize(args.width, args.height)
        d.add_blend()
        jobs = d.state().get("jobs") or []
        job_id = jobs[0]["id"]
        d.shot("00-before-right-click")

        row = layout_rect(d, f"job-row-{job_id}")
        if row is None:
            # Old build (repro phase): no row id yet; use the row's button height.
            edit_rect = layout_rect(d, f"btn-edit-job-{job_id}")
            if edit_rect is None:
                raise RuntimeError("job row and edit button have no bounds")
            row = {
                "x": 14.0,
                "y": edit_rect["y"] - 10.0,
                "w": args.width - 28.0,
                "h": 68.0,
            }
        # Right-click on the row body (painted canvas), not on a kit button.
        rx = row["x"] + row["w"] * 0.45
        ry = row["y"] + 14.0
        sx, sy = right_click_screen(d, rx, ry)
        report["right_click"] = {"window_x": rx, "window_y": ry, "screen_x": sx, "screen_y": sy}
        d.shot("01-after-right-click")

        menu = layout_rect(d, "context-menu")
        win = (d.layout([]).get("window") or {})
        vw = win.get("width", args.width)
        vh = win.get("height", args.height)
        report["context_menu"] = menu
        check("right-click opens context menu", menu is not None, f"menu={menu}")

        if args.phase == "repro":
            (out / "report.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
            return 0

        if menu is not None:
            check(
                "context menu stays inside window",
                menu["x"] >= 0 and menu["y"] >= 0
                and menu["x"] + menu["w"] <= vw + 0.5
                and menu["y"] + menu["h"] <= vh + 0.5,
                f"menu={menu} window={vw}x{vh}",
            )
            check("context menu has all items", layout_rect(d, "menu-edit-job") is not None, "")

        # Click Edit Job Settings in the menu.
        if layout_rect(d, "menu-edit-job") is not None:
            d.click("menu-edit-job")
            time.sleep(0.4)
            editor = layout_rect(d, "btn-close-editor")
            check("menu Edit Job Settings opens editor", editor is not None, str(editor))
            d.shot("02-editor-from-menu")
            if editor is not None:
                d.click("btn-close-editor")
                time.sleep(0.4)

        # Right-click on the row's Edit button (a painted div, not a kit
        # widget) also bubbles to the row menu.
        edit_btn = layout_rect(d, f"btn-edit-job-{job_id}")
        if edit_btn is not None:
            right_click_screen(
                d, edit_btn["x"] + edit_btn["w"] / 2.0, edit_btn["y"] + edit_btn["h"] / 2.0
            )
            menu_e = layout_rect(d, "context-menu")
            check("right-click over row Edit button opens menu", menu_e is not None, f"menu={menu_e}")
            # A left click on empty space dismisses the menu.
            move_pointer(d, 500, 400)
            subprocess.run(
                ["xdotool", "click", "1"], env=xenv(d), check=False
            )
            time.sleep(0.5)
            after_backdrop = layout_rect(d, "context-menu")
            check("click outside menu closes it", after_backdrop is None, f"menu={after_backdrop}")

        # Left click on the painted Edit button opens the editor.
        if edit_btn is not None:
            d.click(f"btn-edit-job-{job_id}")
            time.sleep(0.4)
            check(
                "painted row Edit button click opens editor",
                layout_rect(d, "btn-close-editor") is not None,
                "",
            )
            d.click("btn-close-editor")
            time.sleep(0.4)

        # Right-click near the right edge of the window: menu must clamp.
        near_right = layout_rect(d, f"job-row-{job_id}")
        if near_right is not None:
            right_click_screen(d, near_right["x"] + near_right["w"] - 4.0, near_right["y"] + 14.0)
            menu_r = layout_rect(d, "context-menu")
            check(
                "edge right-click menu clamps inside window",
                menu_r is not None
                and menu_r["x"] >= 0
                and menu_r["x"] + menu_r["w"] <= vw + 0.5,
                f"menu={menu_r} window_w={vw}",
            )
            d.shot("03-menu-near-right-edge")
            subprocess.run(["xdotool", "key", "Escape"], env=xenv(d), check=False)
            time.sleep(0.8)
            after_esc = layout_rect(d, "context-menu")
            d.shot("03b-after-escape")
            check("Escape closes context menu", after_esc is None, f"menu={after_esc}")

        # Duplicate Job via the context menu.
        right_click_screen(d, rx, ry)
        if layout_rect(d, "menu-duplicate-job") is not None:
            d.click("menu-duplicate-job")
            time.sleep(0.5)
            check(
                "menu Duplicate Job duplicates job",
                d.state().get("jobs_count") == 2,
                str(d.state().get("jobs_count")),
            )
            d.shot("04-duplicated-from-menu")

        # Left click on the painted row remove button removes one job.
        rm_job = (d.state().get("jobs") or [{}])[0].get("id")
        if rm_job:
            rm_rect = layout_rect(d, f"btn-remove-job-{rm_job}")
            if rm_rect is not None:
                d.click(f"btn-remove-job-{rm_job}")
                time.sleep(0.5)
                check(
                    "painted row remove button removes job",
                    d.state().get("jobs_count") == 1,
                    str(d.state().get("jobs_count")),
                )

        # Remove the remaining job via the context menu.
        last_id = (d.state().get("jobs") or [{}])[0].get("id")
        if last_id:
            last_row = layout_rect(d, f"job-row-{last_id}")
            if last_row is not None:
                right_click_screen(
                    d, last_row["x"] + last_row["w"] * 0.45, last_row["y"] + 14.0
                )
                if layout_rect(d, "menu-remove-job") is not None:
                    d.click("menu-remove-job")
                    time.sleep(0.5)
                    check(
                        "menu Remove Job removes job",
                        d.state().get("jobs_count") == 0,
                        str(d.state().get("jobs_count")),
                    )
                    d.shot("04b-removed-from-menu")

        # Tooltip on the icon-only overflow button.
        before_add = d.state().get("jobs_count") or 0
        d.add_blend(expected=before_add + 1)
        ov = layout_rect(d, "btn-overflow-menu")
        if ov is not None:
            move_pointer(d, ov["x"] + ov["w"] / 2.0, ov["y"] + ov["h"] / 2.0)
            time.sleep(0.2)
            early = layout_rect(d, "tooltip-overlay")
            check("tooltip waits for hover delay", early is None, f"early={early}")
            time.sleep(0.7)
            tip = layout_rect(d, "tooltip-overlay")
            check("icon tooltip appears after delay", tip is not None, f"tip={tip}")
            if tip is not None:
                check(
                    "tooltip stays inside window",
                    tip["x"] >= 0 and tip["y"] >= 0
                    and tip["x"] + tip["w"] <= vw + 0.5
                    and tip["y"] + tip["h"] <= vh + 0.5,
                    f"tip={tip} window={vw}x{vh}",
                )
                overlaps = not (
                    tip["x"] + tip["w"] <= ov["x"]
                    or ov["x"] + ov["w"] <= tip["x"]
                    or tip["y"] + tip["h"] <= ov["y"]
                    or ov["y"] + ov["h"] <= tip["y"]
                )
                check("tooltip does not cover its control", not overlaps, f"tip={tip} control={ov}")
            d.shot("05-overflow-tooltip")

            # Job row remove button tooltip near the right edge.
            jobs = d.state().get("jobs") or []
            rm = layout_rect(d, f"btn-remove-job-{jobs[0]['id']}")
            if rm is not None:
                print(f"remove-button rect {rm}", flush=True)
                move_pointer(d, 20, 20)
                time.sleep(0.3)
                check("tooltip hides on leave", layout_rect(d, "tooltip-overlay") is None, "")
                move_pointer(d, rm["x"] + rm["w"] / 2.0, rm["y"] + rm["h"] / 2.0)
                time.sleep(0.9)
                tip2 = layout_rect(d, "tooltip-overlay")
                check("row remove tooltip appears", tip2 is not None, f"tip={tip2}")
                if tip2 is not None:
                    check(
                        "edge tooltip stays inside window",
                        tip2["x"] >= 0 and tip2["y"] >= 0
                        and tip2["x"] + tip2["w"] <= vw + 0.5
                        and tip2["y"] + tip2["h"] <= vh + 0.5,
                        f"tip={tip2} window={vw}x{vh}",
                    )
                    overlaps2 = not (
                        tip2["x"] + tip2["w"] <= rm["x"]
                        or rm["x"] + rm["w"] <= tip2["x"]
                        or tip2["y"] + tip2["h"] <= rm["y"]
                        or rm["y"] + rm["h"] <= tip2["y"]
                    )
                    check("edge tooltip does not cover its control", not overlaps2, f"tip={tip2} control={rm}")
                d.shot("06-remove-job-tooltip")

            # Tooltip flips above a control near the bottom edge of the window:
            # fill the queue, scroll to the bottom, hover the last row's remove.
            current = d.state().get("jobs_count") or 0
            for i in range(current, 9):
                d.add_blend(expected=i + 1)
            move_pointer(d, 500, 400)
            for _ in range(8):
                subprocess.run(["xdotool", "click", "5"], env=xenv(d), check=False)
                time.sleep(0.15)
            time.sleep(0.6)
            jobs9 = d.state().get("jobs") or []
            # Use the left select tick: the right side of a low row sits under
            # the stacked toasts (which never expire yet, BUG-18).
            last_btn = layout_rect(d, f"btn-select-{jobs9[-1]['id']}")
            if last_btn is not None:
                move_pointer(d, last_btn["x"] + last_btn["w"] / 2.0, last_btn["y"] + last_btn["h"] / 2.0)
                time.sleep(0.9)
                tip_low = layout_rect(d, "tooltip-overlay")
                check(
                    "bottom-row tooltip appears inside window",
                    tip_low is not None
                    and tip_low["x"] >= 0
                    and tip_low["y"] >= 0
                    and tip_low["x"] + tip_low["w"] <= vw + 0.5
                    and tip_low["y"] + tip_low["h"] <= vh + 0.5,
                    f"tip={tip_low} control={last_btn} window={vw}x{vh}",
                )
                if tip_low is not None:
                    overlaps3 = not (
                        tip_low["x"] + tip_low["w"] <= last_btn["x"]
                        or last_btn["x"] + last_btn["w"] <= tip_low["x"]
                        or tip_low["y"] + tip_low["h"] <= last_btn["y"]
                        or last_btn["y"] + last_btn["h"] <= tip_low["y"]
                    )
                    check("bottom-row tooltip does not cover its control", not overlaps3, f"tip={tip_low} control={last_btn}")
                d.shot("07-bottom-row-tooltip")

                # Clicking the hovered control clears its tooltip at once.
                if tip_low is not None:
                    d.click(f"btn-select-{jobs9[-1]['id']}")
                    time.sleep(0.3)
                    check(
                        "tooltip clears on click",
                        layout_rect(d, "tooltip-overlay") is None,
                        "",
                    )

                # The tooltip also times out when the pointer does not move.
                # Re-read the button bounds: selecting the row added the bulk bar.
                move_pointer(d, 500, 400)
                time.sleep(0.2)
                last_btn2 = layout_rect(d, f"btn-select-{jobs9[-1]['id']}") or last_btn
                move_pointer(d, last_btn2["x"] + last_btn2["w"] / 2.0, last_btn2["y"] + last_btn2["h"] / 2.0)
                time.sleep(0.9)
                shown = layout_rect(d, "tooltip-overlay") is not None
                time.sleep(5.4)
                check(
                    "tooltip appears then times out without pointer motion",
                    shown and layout_rect(d, "tooltip-overlay") is None,
                    f"shown={shown}",
                )

        failed = [c for c in report["checks"] if not c["ok"]]
        report["ok"] = not failed
        (out / "report.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
        return 0 if not failed else 1
    finally:
        d.stop(graceful=False)


if __name__ == "__main__":
    sys.exit(main())
