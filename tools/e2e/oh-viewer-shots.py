#!/usr/bin/env python3
# Render Night - overhaul viewer evidence capture (VLC Player + Color Grade)
# SPDX-License-Identifier: GPL-3.0-or-later
"""Capture the new viewer screens from the real GUI on a private Xvfb.

Run through tools/quiet-run.sh (private display, isolated HOME/XDG):

  RN_POWER_DRYRUN=1 tools/quiet-run.sh python3 tools/e2e/oh-viewer-shots.py \
      --binary "$HOME/.cache/cargo-target/render-night/debug/render-night-gui" \
      --out docs/evidence/oh-viewer
"""
import argparse
import importlib.util
import os
import shutil
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
spec = importlib.util.spec_from_file_location("gui_e2e", HERE / "gui-e2e.py")
gui = importlib.util.module_from_spec(spec)
spec.loader.exec_module(gui)


def wait(pref, timeout=25):
    deadline = time.time() + timeout
    last = None
    while time.time() < deadline:
        last = pref()
        if last:
            return last
        time.sleep(0.2)
    raise gui.Failure(f"wait timed out: {last}")


def run_size(binary, display, out_dir, frames, w, h, tag):
    d = gui.Driver(binary, display, out_dir / "run" / f"gui-{tag}", (w, h), mock=None)
    d.viewer_picker_dir = frames
    shots = []
    try:
        d.start()
        if (w, h) != (1280, 800):
            d.resize(w, h)
        d.rpc({"action": "open_grade", "path": str(frames)})
        wait(lambda: (
            (lambda g: g.get("open") and g.get("has_preview") and not g.get("preview_pending"))(
                d.rpc({"action": "get_grade"}).get("grade") or {}
            )
        ))
        time.sleep(0.8)
        # Default mode must be the clean VLC-style Player.
        grade = d.rpc({"action": "get_grade"}).get("grade") or {}
        print("mode after open:", grade.get("viewer_mode", "player"))
        name = f"viewer-player-{tag}"
        d.shot(name)
        shots.append(out_dir / f"{name}.png")
        shutil.copyfile(d.out / f"{name}.png", out_dir / f"{name}.png")

        # Filmstrip drawer.
        d.click("viewer-filmstrip")
        time.sleep(0.6)
        name = f"viewer-player-filmstrip-{tag}"
        d.shot(name)
        shutil.copyfile(d.out / f"{name}.png", out_dir / f"{name}.png")
        shots.append(out_dir / f"{name}.png")
        d.click("viewer-filmstrip")
        time.sleep(0.4)

        # Toggle Color Grade workspace.
        d.click("viewer-mode-grade")
        time.sleep(0.8)
        name = f"viewer-grade-{tag}"
        d.shot(name)
        shutil.copyfile(d.out / f"{name}.png", out_dir / f"{name}.png")
        shots.append(out_dir / f"{name}.png")

        # Export modal with the two clear output modes and a progress area.
        d.click("grade-export-open")
        d.wait_layout("btn-grade-export-add-start")
        time.sleep(0.5)
        name = f"export-modal-{tag}"
        d.shot(name)
        shutil.copyfile(d.out / f"{name}.png", out_dir / f"{name}.png")
        shots.append(out_dir / f"{name}.png")
        d.click("btn-grade-export-close")
        time.sleep(0.4)

        # Back to Player mode without losing the session.
        d.click("viewer-mode-grade")
        time.sleep(0.6)
        lay = d.layout(["viewer-queue-pill", "viewer-proxy-mode", "grade-auto"])["layout"]
        present = {r["id"]: r["found"] for r in lay}
        print("after toggle back:", present)
        d.click("grade-close")
        wait(lambda: not (d.rpc({"action": "get_grade"}).get("grade") or {}).get("open"))
    finally:
        d.stop(graceful=True)
    return shots


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--binary", default=str(ROOT / "target/debug/render-night-gui"))
    ap.add_argument("--out", default=str(ROOT / "docs/evidence/oh-viewer"))
    ap.add_argument("--display", default=os.environ.get("DISPLAY", ":99"))
    args = ap.parse_args()

    gui.assert_headless(args.display)
    out = Path(args.out).resolve()
    out.mkdir(parents=True, exist_ok=True)
    frames = out / "fixtures" / "living_room_frames"
    gui.make_grade_frames(frames)
    shutil.rmtree(frames / ".rn-grade", ignore_errors=True)

    shots = []
    for (w, h, tag) in [(1280, 800, "1280x800"), (1000, 640, "1000x640")]:
        shots += run_size(args.binary, args.display, out, frames, w, h, tag)
    print("SHOTS:")
    for p in shots:
        print(" ", p)


if __name__ == "__main__":
    try:
        main()
    except gui.Failure as exc:
        print(f"FAIL: {exc}", file=sys.stderr)
        sys.exit(1)
