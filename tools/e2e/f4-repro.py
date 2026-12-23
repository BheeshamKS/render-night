#!/usr/bin/env python3
# Render Night - F4 Stage 0 repro driver (pre-fix layout clipping on Xvfb).
# SPDX-License-Identifier: GPL-3.0-or-later
"""Reproduce the manual-test (0.1.0, 2026-12-22) UI clipping on private Xvfb.

Drives the real GUI through tools/e2e/gui-e2e.py's Driver and captures the
states that break on the user's desktop: job selected (bulk bar + toast),
Job Settings editor open, expanded Preview dock, Settings page, and the
Keyboard Shortcuts sheet.

Run through tools/quiet-run.sh (one private Xvfb per run):

  RN_POWER_DRYRUN=1 RN_XVFB_DPI=96 tools/quiet-run.sh \
    python3 tools/e2e/f4-repro.py --binary \
    "$HOME/.cache/cargo-target/render-night/debug/render-night-gui" \
    --out /tmp/f4-repro --width 1280 --height 800 --tag 96dpi-1280x800

The Driver also isolates HOME and XDG_* per run.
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


def park_mouse(d, env):
    """Move the pointer to empty space so a hover tooltip from the last click
    does not linger over the next screenshot (e.g. "Select job" over Settings)."""
    win = getattr(d, "window", "")
    if not win:
        return
    subprocess.run(
        ["xdotool", "mousemove", "--window", str(win), "8", "600"],
        env=env,
        check=False,
    )
    time.sleep(0.6)


def load_driver():
    path = ROOT / "tools" / "e2e" / "gui-e2e.py"
    spec = importlib.util.spec_from_file_location("rn_gui_e2e", path)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--binary", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--width", type=int, default=1280)
    ap.add_argument("--height", type=int, default=800)
    ap.add_argument("--tag", default="run")
    ap.add_argument("--mock-blender", default=str(ROOT / "target" / "debug" / "rn-mock-blender"))
    args = ap.parse_args()

    m = load_driver()
    display = os.environ.get("RN_E2E_DISPLAY", "")
    m.assert_headless(display)
    out = Path(args.out) / args.tag
    d = m.Driver(
        Path(args.binary),
        display,
        out,
        (args.width, args.height),
        mock=Path(args.mock_blender),
    )
    env = dict(os.environ, DISPLAY=display)
    info = {"tag": args.tag, "width": args.width, "height": args.height}
    try:
        d.start()
        d.resize(args.width, args.height)
        d.add_blend()
        job_id = d.state()["jobs"][0]["id"]
        d.shot("00-queued")
        d.click(f"btn-select-{job_id}")
        time.sleep(0.3)
        d.shot("01-selected-toast")
        d.click(f"btn-edit-job-{job_id}")
        time.sleep(0.5)
        d.shot("02-editor-open")
        d.click("btn-toggle-dock")
        time.sleep(0.8)
        d.shot("03-editor-and-dock")
        res = d.layout([
            "btn-add-blend",
            f"btn-edit-job-{job_id}",
            "bulk-cycles",
            "bulk-deselect",
            "btn-toggle-dock",
            "nav-tools",
            "nav-settings",
        ])
        info["layout"] = res
        info["window"] = res.get("window") or {}
        # Settings, then the Keyboard Shortcuts sheet (toolbar overflow button).
        subprocess.run(["xdotool", "key", "Escape"], env=env, check=False)
        time.sleep(0.3)
        d.click("nav-settings")
        time.sleep(0.5)
        park_mouse(d, env)
        d.shot("04-settings")
        d.click("btn-overflow-menu")
        time.sleep(0.6)
        park_mouse(d, env)
        d.shot("05-shortcuts-sheet")
    except Exception as exc:  # noqa: BLE001
        info["error"] = str(exc)
        try:
            d.shot("99-error")
        except Exception:  # noqa: BLE001
            pass
    finally:
        d.stop(graceful=False)
    (out / "info.json").write_text(json.dumps(info, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({k: v for k, v in info.items() if k != "layout"}))
    return 0


if __name__ == "__main__":
    sys.exit(main())
