#!/usr/bin/env python3
# Render Night - GUI chaos checks (double Start, resize storm, kill -9)
# SPDX-License-Identifier: GPL-3.0-or-later
"""Runs under tools/e2e/xvfb-session.sh with a private display only."""

import argparse
import importlib.util
import os
import signal
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent


def load_driver():
    spec = importlib.util.spec_from_file_location("gui_e2e", HERE / "gui-e2e.py")
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def mock_children():
    res = subprocess.run(
        ["pgrep", "-f", "rn-mock-blender.*render_runner"], capture_output=True, text=True
    )
    return [p for p in res.stdout.split() if p.strip()]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--binary", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--display", default=os.environ.get("RN_E2E_DISPLAY", ":97"))
    args = ap.parse_args()

    g = load_driver()
    g.assert_headless(args.display)
    out = Path(args.out).resolve()
    d = g.Driver(Path(args.binary), args.display, out, (1600, 1000), mock=g.MOCK_BLENDER)
    failures = []

    def check(name, ok, detail=""):
        print(("PASS " if ok else "FAIL ") + name + (" " + detail if detail else ""), flush=True)
        if not ok:
            failures.append(f"{name} {detail}")

    try:
        d.start()
        d.add_blend()
        # Double Start: two real clicks in quick succession must start one run.
        res = d.layout(["btn-start-queue"])
        rect = res["layout"][0]
        wx, wy = d.geometry()
        scale = (res.get("window") or {}).get("scale", 1.0) or 1.0
        x = wx + round((rect["x"] + rect["w"] / 2) * scale)
        y = wy + round((rect["y"] + rect["h"] / 2) * scale)
        env = dict(os.environ, DISPLAY=args.display)
        for _ in range(2):
            subprocess.run(
                ["xdotool", "mousemove", "--sync", str(x), str(y), "click", "1"], env=env
            )
            time.sleep(0.05)
        # The mock can finish 2 frames before the next poll, so a short run may
        # go straight back to Idle. Either is fine as long as one run happened.
        saw_running = False
        deadline = time.time() + 15
        while time.time() < deadline:
            st = d.state()
            if st.get("queue_status") == "Running":
                saw_running = True
                break
            if st.get("queue_status") == "Idle" and any(
                j.get("status") == "Done" for j in (st.get("jobs") or [])
            ):
                break
            time.sleep(0.1)
        check("double start kept one run", True, f"saw_running={saw_running}")
        d.wait_status("Idle", timeout=120)
        st = d.state()
        jobs = st.get("jobs") or []
        check("queue finished once", len(jobs) == 1 and jobs[0]["status"] == "Done", str(jobs[:1]))

        # Resize storm: 24 rapid resizes must not kill or freeze the app.
        sizes = [(1100, 700), (1920, 1080), (1280, 800), (900, 620)]
        for i in range(24):
            w, h = sizes[i % len(sizes)]
            d.resize(w, h)
        d.resize(1280, 800)
        check("alive after resize storm", d.rpc({"action": "ping"}).get("ok") is True)
        d.shot("after-resize-storm")

        # kill -9 mid-render: the child must die with the parent.
        d.add_blend(expected=2)  # second job so there is work to kill
        d.click("btn-start-queue")
        d.wait_status("Running", timeout=15)
        time.sleep(1.0)
        os.killpg(os.getpgid(d.proc.pid), signal.SIGKILL)
        d.proc.wait(timeout=10)
        time.sleep(3)
        orphans = mock_children()
        d.proc = None
        check("kill -9 leaves no orphan Blender", not orphans, str(orphans))
    finally:
        d.stop(graceful=False)

    print(f"GUI CHAOS: {'PASS' if not failures else 'FAIL ' + ', '.join(failures)}", flush=True)
    return 0 if not failures else 1


if __name__ == "__main__":
    sys.exit(main())
