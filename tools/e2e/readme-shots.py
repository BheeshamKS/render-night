#!/usr/bin/env python3
# Render Night - README screenshot capture
# SPDX-License-Identifier: GPL-3.0-or-later
"""Capture fresh README screenshots from the real GUI on a private Xvfb.

Run through tools/quiet-run.sh:

  RN_POWER_DRYRUN=1 RN_MIN_FREE_GB=10 CARGO_TARGET_DIR=$PWD/target \
      tools/quiet-run.sh bash -c 'python3 tools/e2e/readme-shots.py \
      --binary "$PWD/target/debug/render-night-gui" \
      --out target/e2e/readme'

Writes the final images into --dest (default docs/screenshots).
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


def wait(pref, timeout=15):
    deadline = time.time() + timeout
    last = None
    while time.time() < deadline:
        last = pref()
        if last:
            return last
        time.sleep(0.2)
    raise gui.Failure(f"wait timed out: {last}")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--binary", default=str(ROOT / "target/debug/render-night-gui"))
    ap.add_argument("--out", required=True)
    ap.add_argument("--dest", default=str(ROOT / "docs/screenshots"))
    ap.add_argument("--display", default=os.environ.get("DISPLAY", ":99"))
    args = ap.parse_args()

    gui.assert_headless(args.display)
    out = Path(args.out).resolve()
    dest = Path(args.dest).resolve()
    dest.mkdir(parents=True, exist_ok=True)
    out.mkdir(parents=True, exist_ok=True)
    mock = Path(args.binary).resolve().parent / "rn-mock-blender"
    frames = out / "fixtures" / "living_room_frames"
    gui.make_grade_frames(frames)
    shutil.rmtree(frames / ".rn-grade", ignore_errors=True)

    d = gui.Driver(args.binary, args.display, out / "gui", (1280, 800), mock=mock)
    d.viewer_picker_dir = frames
    shots = []

    def keep(name):
        src = d.out / f"{name}.png"
        target = dest / f"readme-{name}.png"
        shutil.copyfile(src, target)
        shots.append(target)
        return src

    try:
        d.start()
        # Dismiss the first-run Tools hint so it does not cover the queue.
        lay = {r["id"]: r["found"] for r in d.layout(["btn-dismiss-tools-hint"])["layout"]}
        if lay.get("btn-dismiss-tools-hint"):
            d.click("btn-dismiss-tools-hint")
            time.sleep(0.3)

        # Job A: mock render with "Stitch to MP4" on -> produces frames and a video.
        fa = out / "fixtures" / "living_room.blend"
        shutil.copy2(gui.FIXTURE_BLEND, fa)
        res = d.rpc({"action": "add_blend", "path": str(fa)})
        if not res.get("ok"):
            raise gui.Failure(f"add_blend failed: {res.get('error')}")
        time.sleep(0.3)
        deadline = time.time() + 15
        while time.time() < deadline:
            if all(j.get("status") != "Inspecting" for j in d.state()["jobs"]):
                break
            time.sleep(0.2)
        job_a = d.state()["jobs"][0]["id"]
        renders = out / "renders"
        renders.mkdir(parents=True, exist_ok=True)
        d.rpc({
            "action": "configure_job",
            "job_id": job_a,
            "output_pattern": str(renders / "living_room" / "living_room_####.png"),
            "range_start": 1,
            "range_end": 2,
        })
        d.click(f"btn-edit-job-{job_a}")
        time.sleep(0.5)
        d.click("btn-toggle-stitch-mp4")
        time.sleep(0.3)
        d.click("btn-close-editor")
        time.sleep(0.4)
        d.click("btn-start-queue")
        deadline = time.time() + 120
        job = {}
        while time.time() < deadline:
            st = d.state()
            job = next(j for j in st["jobs"] if j["id"] == job_a)
            if job.get("status") in ("Done", "Failed", "Canceled"):
                break
            time.sleep(0.2)
        if job.get("status") not in ("Done", "Completed"):
            raise gui.Failure(f"job A did not finish: {job}")
        print("job A finished with output:", sorted(p.name for p in (renders / "living_room").glob("*")))
        # Wait for the finish toast to expire so the queue shot is clean.
        deadline = time.time() + 12
        while time.time() < deadline:
            if not (d.state().get("toasts") or []):
                break
            time.sleep(0.25)

        # Two more jobs stay queued so the Queue screen shows a few jobs.
        for name in ("kitchen.blend", "bedroom.blend"):
            copy = out / "fixtures" / name
            shutil.copy2(gui.FIXTURE_BLEND, copy)
            d.rpc({"action": "add_blend", "path": str(copy)})
            wait(lambda: d.state().get("jobs_count") == len(d.state()["jobs"]))
            deadline = time.time() + 15
            while time.time() < deadline:
                if all(j.get("status") != "Inspecting" for j in d.state()["jobs"]):
                    break
                time.sleep(0.2)
        deadline = time.time() + 12
        while time.time() < deadline:
            if not (d.state().get("toasts") or []):
                break
            time.sleep(0.25)
        time.sleep(0.4)
        d.shot("queue")
        keep("queue")

        # Job Settings (editor) on the completed job.
        d.click(f"btn-edit-job-{job_a}")
        time.sleep(0.6)
        d.shot("editor")
        keep("editor")
        d.click("btn-close-editor")
        time.sleep(0.4)

        # Tools screen with the single Sequence Viewer card and Presets.
        d.click("nav-tools")
        time.sleep(0.5)
        d.shot("tools")
        keep("tools")

        # Sequence Viewer open on the 6-frame fixture with a preset applied.
        d.rpc({"action": "open_grade", "path": str(frames)})
        wait(lambda: (
            (lambda g: g.get("open") and g.get("has_preview") and not g.get("preview_pending"))(
                d.rpc({"action": "get_grade"}).get("grade") or {}
            )
        ), timeout=25)
        time.sleep(0.6)
        preset_id = "lc.warm-glow"
        lay = {r["id"]: r["found"] for r in d.layout([f"grade-preset-{preset_id}"])["layout"]}
        if lay.get(f"grade-preset-{preset_id}"):
            d.click(f"grade-preset-{preset_id}")
            wait(lambda: not (d.rpc({"action": "get_grade"}).get("grade") or {}).get("preview_pending"),
                 timeout=15)
            time.sleep(0.9)
        else:
            print("preset row not found; keeping default look")
        d.click("grade-tl-next")
        wait(lambda: (d.rpc({"action": "get_grade"}).get("grade") or {}).get("frame_index") == 1)
        wait(lambda: not (d.rpc({"action": "get_grade"}).get("grade") or {}).get("preview_pending"),
             timeout=15)
        time.sleep(0.8)
        d.shot("viewer")
        keep("viewer")

        # Export modal: graded images state, then Video only state.
        d.click("grade-export-open")
        d.wait_layout("btn-grade-export-add-start")
        time.sleep(0.5)
        d.shot("export-images")
        keep("export-images")
        d.click("grade-export-mode-video")
        time.sleep(0.5)
        d.shot("export-video")
        keep("export-video")
        d.click("btn-grade-export-close")
        time.sleep(0.4)
        d.click("grade-close")
        wait(lambda: not (d.rpc({"action": "get_grade"}).get("grade") or {}).get("open"))
        time.sleep(0.4)

        # Settings screen.
        d.click("nav-settings")
        time.sleep(0.6)
        d.shot("settings")
        keep("settings")

        # History (optional extra).
        d.click("nav-history")
        time.sleep(0.5)
        d.shot("history")
        keep("history")
    finally:
        d.stop(graceful=True)

    print("SHOTS:")
    for p in shots:
        print(" ", p)


if __name__ == "__main__":
    try:
        main()
    except gui.Failure as exc:
        print(f"FAIL: {exc}", file=sys.stderr)
        sys.exit(1)
