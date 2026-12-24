#!/usr/bin/env python3
# Render Night - automatic layout lint matrix runner (Phase F4).
# SPDX-License-Identifier: GPL-3.0-or-later
"""Run `render-night-gui --layout-lint` over a window-size matrix and merge
the per-cell JSON reports into one report.

The GUI binary opens one headless BUI window per screen. To keep memory flat
on small machines this runner starts one process per (screen, size, scale)
cell (`--screen NAME`), so each process opens one window and exits. The
screen list comes from `render-night-gui --layout-lint --screen list`.

Run through tools/quiet-run.sh (private Xvfb, dbus-run-session, isolated
XDG dirs, RN_AUDIO=off, RN_POWER_DRYRUN=1):

  RN_POWER_DRYRUN=1 tools/quiet-run.sh python3 tools/e2e/layout-lint.py \
      --binary "$HOME/.cache/cargo-target/render-night/debug/render-night-gui" \
      --matrix reduced --out target/e2e/layout-lint

Real-window mode (`--real`) opens the normal window on the private Xvfb and
resizes it per size, so it also checks the real BUI scale from `Xft.dpi`
(set by quiet-run from RN_XVFB_DPI). Use tools/e2e/layout-lint-real-dpi.sh
to loop the DPI values.
"""

import argparse
import json
import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]

FULL_SIZES = [(1100, 700), (1280, 800), (1366, 768), (1600, 900), (1920, 1080)]
# 1000x640 is the minimum usable window and must stay in the matrix.
REDUCED_SIZES = [(1000, 640), (1100, 700), (1280, 800), (1920, 1080)]
FULL_SCALES = [1.0, 1.25, 1.5, 2.0]
REDUCED_SCALES = [1.0, 1.5]
TOO_SMALL_SIZES = [(900, 600), (800, 500)]


def log(msg):
    print(msg, flush=True)


def run_cell(binary, args, out_path, timeout):
    out_path.parent.mkdir(parents=True, exist_ok=True)
    if out_path.exists():
        out_path.unlink()
    cmd = [str(binary), *args, "--out", str(out_path)]
    try:
        p = subprocess.run(cmd, capture_output=True, text=True, timeout=timeout)
    except subprocess.TimeoutExpired:
        return None, 124, f"timeout after {timeout}s"
    detail = (p.stderr or "").strip()
    data = None
    if out_path.exists():
        try:
            data = json.loads(out_path.read_text(encoding="utf-8"))
        except (OSError, ValueError) as exc:
            detail = f"{detail}\nbad report JSON: {exc}".strip()
    return data, p.returncode, detail


def list_screens(binary):
    p = subprocess.run(
        [str(binary), "--layout-lint", "--headless", "--screen", "list"],
        capture_output=True,
        text=True,
        timeout=30,
    )
    names = [line.strip() for line in (p.stdout or "").splitlines() if line.strip()]
    if p.returncode != 0 or not names:
        raise RuntimeError(f"cannot list lint screens: {(p.stderr or '').strip()}")
    return names


def merge_reports(shards, meta, dpi_tag=None):
    runs = []
    too_small = []
    cells = []
    screens = set()
    for shard in shards:
        data = shard["data"]
        if data is None:
            cells.append(
                {
                    "cell": shard["cell"],
                    "command": shard["command"],
                    "returncode": shard["returncode"],
                    "ok": False,
                    "error": shard["detail"],
                }
            )
            continue
        runs.extend(data.get("runs", []))
        too_small.extend(data.get("too_small", []))
        screens.update(data.get("screens", []))
        cells.append(
            {
                "cell": shard["cell"],
                "command": shard["command"],
                "returncode": shard["returncode"],
                "ok": shard["returncode"] == 0 and bool(data.get("passed")),
                "runs": len(data.get("runs", [])),
                "too_small": len(data.get("too_small", [])),
                "issues": data.get("total_issues", 0),
            }
        )
    total_issues = sum(len(r.get("issues", [])) for r in runs) + sum(
        len(r.get("issues", [])) for r in too_small
    )
    failed_cells = [c for c in cells if not c["ok"]]
    report = {
        "mode": meta["mode"],
        "matrix": meta["matrix"],
        "platform": meta["platform"],
        "screens": sorted(screens),
        "sizes": meta["sizes"],
        "scales": meta["scales"],
        "dpi_tag": dpi_tag,
        "cells": cells,
        "runs": runs,
        "too_small": too_small,
        "total_issues": total_issues,
        "failed_cells": len(failed_cells),
        "passed": total_issues == 0 and not failed_cells and len(runs) > 0,
    }
    return report


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--binary", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--matrix", choices=["reduced", "full"], default="reduced")
    ap.add_argument(
        "--real",
        action="store_true",
        help="use the real X11 window on the current (private Xvfb) display",
    )
    ap.add_argument("--dpi-tag", default=None, help="record the Xft.dpi used for a real-window run")
    ap.add_argument("--timeout", type=int, default=180, help="seconds per cell")
    ap.add_argument("--platform", default=sys.platform)
    args = ap.parse_args()

    binary = Path(args.binary).resolve()
    if not binary.exists():
        log(f"layout-lint: binary not found: {binary}")
        return 2
    out_dir = Path(args.out)
    out_dir.mkdir(parents=True, exist_ok=True)
    shards_dir = out_dir / "shards"
    shards_dir.mkdir(parents=True, exist_ok=True)

    full = args.matrix == "full"
    sizes = FULL_SIZES if full else REDUCED_SIZES
    scales = FULL_SCALES if full else REDUCED_SCALES

    shards = []
    if args.real:
        if not os.environ.get("DISPLAY"):
            log("layout-lint: --real needs a display (run through tools/quiet-run.sh)")
            return 2
        cell = f"real-{args.dpi_tag or 'dpi'}-{args.matrix}"
        cell_args = ["--layout-lint", "--matrix", args.matrix]
        data, rc, detail = run_cell(binary, cell_args, shards_dir / f"{cell}.json", args.timeout)
        shards.append(
            {
                "cell": cell,
                "command": " ".join([str(binary), *cell_args]),
                "data": data,
                "returncode": rc,
                "detail": detail,
            }
        )
        log(f"layout-lint: real-window {args.matrix} dpi={args.dpi_tag or '?'} rc={rc}")
        if detail:
            log(detail)
    else:
        screens = list_screens(binary)
        log(f"layout-lint: {len(screens)} screens per cell: {', '.join(screens)}")
        for scale in scales:
            for (w, h) in sizes:
                issues_cell = 0
                bad = []
                for screen in screens:
                    cell = f"headless-{w}x{h}@{scale}:{screen}"
                    cell_args = [
                        "--layout-lint",
                        "--headless",
                        "--screen",
                        screen,
                        "--size",
                        f"{w}x{h}",
                        "--scale",
                        str(scale),
                    ]
                    out_file = shards_dir / f"headless-{w}x{h}@{scale}-{screen}.json"
                    data, rc, detail = run_cell(binary, cell_args, out_file, args.timeout)
                    shards.append(
                        {
                            "cell": cell,
                            "command": " ".join([str(binary), *cell_args]),
                            "data": data,
                            "returncode": rc,
                            "detail": detail,
                        }
                    )
                    if data is None:
                        bad.append(f"{screen}:rc={rc}")
                        log(f"layout-lint: {cell} rc={rc} no report: {detail}")
                    else:
                        issues_cell += data.get("total_issues", 0)
                        if detail and rc != 0:
                            log(detail)
                        if rc != 0:
                            bad.append(f"{screen}:rc={rc}")
                status = "ok" if not bad else "FAIL " + ",".join(bad)
                log(f"layout-lint: headless-{w}x{h}@{scale} issues={issues_cell} {status}")
            for (w, h) in TOO_SMALL_SIZES:
                cell = f"headless-{w}x{h}@{scale}-too-small"
                cell_args = [
                    "--layout-lint",
                    "--headless",
                    "--screen",
                    "queue-3-jobs@too-small",
                    "--size",
                    f"{w}x{h}",
                    "--scale",
                    str(scale),
                ]
                data, rc, detail = run_cell(
                    binary, cell_args, shards_dir / f"{cell}.json", args.timeout
                )
                shards.append(
                    {
                        "cell": cell,
                        "command": " ".join([str(binary), *cell_args]),
                        "data": data,
                        "returncode": rc,
                        "detail": detail,
                    }
                )
                n = data.get("total_issues", "?") if data else "?"
                log(f"layout-lint: {cell} rc={rc} issues={n}")
                if detail and (rc != 0 or data is None):
                    log(detail)

    meta = {
        "mode": "real-window" if args.real else "headless",
        "matrix": args.matrix,
        "platform": args.platform,
        "sizes": [[w, h] for (w, h) in sizes],
        "scales": scales if not args.real else [],
    }
    report = merge_reports(shards, meta, args.dpi_tag)
    report_path = out_dir / "report.json"
    report_path.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")

    for run in report["runs"]:
        for issue in run.get("issues", []):
            log(
                f"  [{run['screen']}] {run['width']:.0f}x{run['height']:.0f} @{run['scale']:.2f}: "
                f"{issue['rule']} — {issue['detail']}"
            )
    for run in report["too_small"]:
        for issue in run.get("issues", []):
            log(
                f"  [{run['screen']}] {run['width']:.0f}x{run['height']:.0f} @{run['scale']:.2f}: "
                f"{issue['rule']} — {issue['detail']}"
            )
    for cell in report["cells"]:
        if not cell["ok"]:
            log(f"  FAILED CELL {cell['cell']}: {cell.get('error', '')}")
    log(
        f"layout-lint: {len(report['cells'])} cells, {len(report['runs'])} runs, "
        f"{len(report['too_small'])} too-small checks, {report['total_issues']} issue(s), "
        f"{report['failed_cells']} failed cell(s) -> {report_path}"
    )
    log("layout-lint: PASSED" if report["passed"] else "layout-lint: FAILED")
    return 0 if report["passed"] else 1


if __name__ == "__main__":
    sys.exit(main())
