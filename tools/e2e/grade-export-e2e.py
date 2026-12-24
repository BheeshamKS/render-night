#!/usr/bin/env python3
# Render Night - Quick Grade G4 "Grade export" GUI e2e driver
# SPDX-License-Identifier: GPL-3.0-or-later
"""Start a real Grade export job from the Grade modal with real clicks.

Checks:
- the Grade toolbar Export button opens the Grade export modal;
- Add & Start creates a `grade` queue job and runs it in the queue engine;
- the job passes through a running state and finishes Done;
- the output folder holds one graded file per source frame;
- the source frames stay byte-identical.

Example:
  tools/e2e/xvfb-session.sh --display :99 -- \
    tools/e2e/grade-export-e2e.py --binary target/debug/render-night-gui
"""

import argparse
import importlib.util
import json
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


class ExportDriver(GradeDriver):
    def state(self):
        return self.rpc({"action": "get_state"})

    def flow(self, frames, scratch_out):
        def check(name, ok, detail=""):
            self.check(name, ok, detail)

        out_dir = Path(frames).parent / (Path(frames).name + "_graded")
        shutil.rmtree(out_dir, ignore_errors=True)

        import hashlib

        def source_hashes():
            return {
                p.name: hashlib.sha256(p.read_bytes()).hexdigest()
                for p in sorted(Path(frames).glob("*.png"))
            }

        hashes_before = source_hashes()
        self.open_grade()
        self.click("grade-export-open")
        time.sleep(0.3)
        check(
            "Export button opens the Grade export modal",
            self.layout(["btn-grade-export-add-start"])["layout"][0]["found"],
        )
        check("default format is PNG 8-bit",
            self.layout(["grade-export-format-png"])["layout"][0]["found"],
        )
        modes = {
            r["id"]: r["found"]
            for r in self.layout(["grade-export-mode-images", "grade-export-mode-video"])["layout"]
        }
        check("export modal offers graded images and Video only modes", all(modes.values()), str(modes))
        self.shot("grade-export-e2e-01-modal")

        self.click("btn-grade-export-add-start")
        seen_active = False
        done = None
        deadline = time.time() + 120
        while time.time() < deadline:
            jobs = [j for j in (self.state().get("jobs") or []) if str(j.get("id", "")).startswith("grade_")]
            if jobs:
                st = jobs[-1].get("status")
                if st in ("Active", "Running"):
                    seen_active = True
                if st == "Done":
                    done = jobs[-1]
                    break
                if st == "Failed":
                    raise Failure(f"grade export job failed: {jobs[-1]}")
            time.sleep(0.01)
        if done is None:
            raise Failure("grade export job did not finish in 120 s")
        check("Add & Start queues a real grade job", done["id"].startswith("grade_"), str(done))
        check("job was observed running (progress)", seen_active, "Fast exports may finish between polls; output check follows")
        check("job finished Done", done["status"] == "Done", str(done.get("status")))

        files = sorted(p.name for p in out_dir.glob("*.png"))
        check(
            "output folder has one graded file per source frame",
            len(files) == len(list(Path(frames).glob("frame_*.png"))),
            f"{len(files)} files in {out_dir}",
        )
        check("graded files are named after the source frames", files and files[0] == "frame_0001.png", str(files[:2]))
        check("source frames stay byte-identical", source_hashes() == hashes_before, "source hashes changed")
        time.sleep(0.3)
        # Grade is a full-screen view with no nav rail; close it first so the
        # Queue screen with the new grade job can be inspected.
        if self.layout(["grade-close"])["layout"][0]["found"]:
            self.click("grade-close")
            self.wait_grade(lambda g: not g.get("open"), 3, "grade closed")
        self.click("nav-queue")
        time.sleep(0.3)
        self.shot("grade-export-e2e-02-queue")
        return {"checks": self.checks}


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--binary", default=str(ROOT / "target" / "debug" / "render-night-gui"))
    ap.add_argument("--display", default=":99")
    ap.add_argument("--out", default=str(ROOT / "e2e-output" / "grade-export"))
    ap.add_argument("--mock-blender", default=str(ROOT / "target" / "debug" / "rn-mock-blender"))
    ap.add_argument("--size", default="1280x800")
    args = ap.parse_args()

    gui.assert_headless(args.display)
    binary = Path(args.binary).resolve()
    if not binary.exists():
        raise Failure(f"binary not found: {binary}")
    mock = Path(args.mock_blender).resolve() if Path(args.mock_blender).exists() else None
    out = Path(args.out).resolve()
    out.mkdir(parents=True, exist_ok=True)
    frames = out / "fixtures" / "grade_frames"
    gui.make_grade_frames(frames)
    # Extend the sequence to 24 frames so the job has a visible running phase.
    for n in range(7, 25):
        src = frames / f"frame_{(n - 1) % 6 + 1:04d}.png"
        shutil.copyfile(src, frames / f"frame_{n:04d}.png")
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
    d = ExportDriver(binary, args.display, out, (w, h), mock=mock, frames=frames)
    try:
        d.start()
        report.update(d.flow(frames, out))
        report["screenshots"] = sorted(p.name for p in out.glob("grade-export-e2e-*.png"))
    finally:
        d.stop(graceful=True)
    hashes_after = grade_mod.source_hashes(frames)
    report["source_frames_unchanged"] = hashes_before == hashes_after
    if hashes_before != hashes_after:
        raise Failure("source frame bytes changed during grade export")
    log("PASS source frames unchanged (sha256)")
    (out / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    log(f"QUICK GRADE EXPORT E2E PASSED ({len(report['checks'])} checks, {out})")
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except Failure as e:
        print(f"FAIL: {e}", file=sys.stderr)
        sys.exit(1)
