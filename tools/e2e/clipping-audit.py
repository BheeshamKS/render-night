#!/usr/bin/env python3
# Render Night - popup clipping audit
# SPDX-License-Identifier: GPL-3.0-or-later
"""Open every reachable dropdown at three window sizes and save screenshots.

Run it under tools/e2e/xvfb-session.sh:

  tools/e2e/xvfb-session.sh --display :99 -- \\
    python3 tools/e2e/clipping-audit.py --out target/e2e/clipping-audit

The screenshots are the evidence for the clipping audit. The script also
writes report.json with the window size and every opened control.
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
SIZES = [(1100, 700), (1280, 800), (1920, 1080)]


def load_gui_e2e():
    path = ROOT / "tools" / "e2e" / "gui-e2e.py"
    spec = importlib.util.spec_from_file_location("rn_gui_e2e", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--binary", default=str(ROOT / "target/debug/render-night-gui"))
    ap.add_argument("--out", default=str(ROOT / "target/e2e/clipping-audit"))
    ap.add_argument("--display", default=os.environ.get("RN_E2E_DISPLAY", ":99"))
    ap.add_argument("--mock-blender", default=str(ROOT / "target/debug/rn-mock-blender"))
    args = ap.parse_args()

    m = load_gui_e2e()
    m.assert_headless(args.display)
    out = Path(args.out).resolve()
    out.mkdir(parents=True, exist_ok=True)
    report = {"binary": str(Path(args.binary).resolve()), "sizes": {}, "screens": []}

    for w, h in SIZES:
        size_out = out / f"{w}x{h}"
        d = m.Driver(
            Path(args.binary).resolve(),
            args.display,
            size_out,
            (w, h),
            mock=Path(args.mock_blender).resolve(),
        )
        env = dict(os.environ, DISPLAY=d.display)
        opened = []
        try:
            d.start()
            d.resize(w, h)
            d.shot("00-base")

            def open_dropdown(test_id, name, allow_scroll=False):
                rect = {}
                # Keep clear of the bottom monitor dock (~30 px) so a click
                # lands on the control and not on the dock.
                max_bottom = d.height - 60
                if allow_scroll:
                    wx, wy = d.geometry()
                    subprocess.run(
                        ["xdotool", "mousemove", "--sync", str(wx + 500), str(wy + 300)],
                        env=env,
                        check=False,
                    )
                    for _ in range(25):
                        res = d.layout([test_id])
                        rect = (res.get("layout") or [{}])[0]
                        if (
                            rect.get("found")
                            and rect.get("y", -1) >= 0
                            and rect.get("y", 0) + rect.get("h", 0) <= max_bottom
                        ):
                            break
                        subprocess.run(["xdotool", "click", "5"], env=env, check=False)
                        time.sleep(0.15)
                else:
                    res = d.layout([test_id])
                    rect = (res.get("layout") or [{}])[0]
                if not (
                    rect.get("found")
                    and rect.get("y", -1) >= 0
                    and rect.get("y", 0) + rect.get("h", 0) <= max_bottom
                ):
                    opened.append({"id": test_id, "opened": False, "reason": "not visible"})
                    return
                d.click(test_id)
                time.sleep(0.45)
                d.shot(name)
                opened.append(
                    {
                        "id": test_id,
                        "opened": True,
                        "rect": rect,
                        "shot": f"{name}.png",
                    }
                )
                subprocess.run(["xdotool", "key", "Escape"], env=env, check=False)
                time.sleep(0.3)

            open_dropdown("dropdown-when-finished", "01-toolbar-when-finished")
            d.add_blend()
            job_id = d.state()["jobs"][0]["id"]
            d.click(f"btn-edit-job-{job_id}")
            time.sleep(0.6)
            open_dropdown("dd-job-engine", "02-job-engine")
            open_dropdown("dd-job-device", "03-job-device")
            subprocess.run(["xdotool", "key", "Escape"], env=env, check=False)
            time.sleep(0.4)

            d.click("nav-history")
            time.sleep(0.5)
            open_dropdown("dd-history-filter", "04-history-filter")

            d.click("nav-settings")
            time.sleep(0.6)
            for test_id in (
                "dd-device-preference",
                "dd-crash-policy",
                "dd-settings-post-action",
                "dd-preflight-mode",
            ):
                open_dropdown(test_id, f"05-settings-{test_id}", allow_scroll=True)
            d.shot("07-settings-scrolled")
        finally:
            d.stop(graceful=False)
        report["sizes"][f"{w}x{h}"] = opened

    (out / "report.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(f"clipping audit screenshots: {out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
