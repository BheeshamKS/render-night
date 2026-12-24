#!/usr/bin/env python3
# Render Night - F4 Format & Proxy Converter GUI e2e
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Runs the real GUI on a private Xvfb display (tools/quiet-run.sh), drives it
# through the automation socket with real clicks, picks the input sequence with
# RN_TEST_FILES and the output folder with RN_TEST_FOLDER, runs a real ffmpeg
# conversion job, checks the output with ffprobe, and captures screenshots.
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from importlib import import_module  # noqa: E402

gui_e2e = import_module("gui-e2e")
Driver = gui_e2e.Driver


def write_png_frames(folder: Path, count: int, w: int = 32, h: int = 32) -> None:
    folder.mkdir(parents=True, exist_ok=True)
    for n in range(1, count + 1):
        rows = []
        for y in range(h):
            row = bytearray()
            for x in range(w):
                row += bytes([(n * 37) % 256, (x * 7) % 256, (y * 5) % 256])
            rows.append(bytes(row))
        gui_e2e._write_png(folder / f"frame_{n:04d}.png", w, h, rows)


def ffprobe(path: Path):
    out = subprocess.run(
        [
            "ffprobe",
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-count_frames",
            "-show_entries",
            "stream=nb_read_frames,r_frame_rate,width",
            "-of",
            "default=nw=1",
            str(path),
        ],
        capture_output=True,
        text=True,
        timeout=30,
    )
    if out.returncode != 0:
        raise RuntimeError(f"ffprobe failed: {out.stderr}")
    frames = 0
    fps = 0.0
    width = 0
    for line in out.stdout.splitlines():
        if line.startswith("nb_read_frames="):
            frames = int(line.split("=", 1)[1])
        elif line.startswith("r_frame_rate="):
            n, d = line.split("=", 1)[1].split("/")
            fps = float(n) / float(d or 1)
        elif line.startswith("width="):
            width = int(line.split("=", 1)[1])
    return frames, fps, width


def main() -> int:
    import argparse

    ap = argparse.ArgumentParser()
    ap.add_argument("--binary", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--display", default=os.environ.get("DISPLAY", ":99"))
    args = ap.parse_args()

    out_root = Path(args.out).resolve()
    out_root.mkdir(parents=True, exist_ok=True)
    fixtures = Path(tempfile.mkdtemp(prefix="rn-conv-e2e-"))
    seq = fixtures / "tiny_seq"
    out_dir = fixtures / "renders"
    out_dir.mkdir(parents=True, exist_ok=True)
    write_png_frames(seq, 6)

    report = {"checks": [], "ffprobe": None, "missing_ffmpeg": None, "ok": False}

    def check(name, ok, detail=""):
        report["checks"].append({"name": name, "ok": bool(ok), "detail": str(detail)})
        print(f"[{'PASS' if ok else 'FAIL'}] {name}: {detail}")
        return ok

    # ---- Run 1: video export from the merged Sequence Viewer ----
    os.environ["RN_TEST_FILES"] = str(seq)
    os.environ["RN_TEST_FOLDER"] = str(out_dir)
    os.environ.pop("RN_FFMPEG_BIN", None)
    d = Driver(args.binary, args.display, out_root / "gui", (1280, 800))
    try:
        d.start()
        d.click("nav-tools")
        time.sleep(0.4)
        d.shot("01-tools-grid")
        # Open the viewer directly on the frame folder (same handler the
        # Tools card uses), then use the export modal's Video only mode.
        d.rpc({"action": "open_grade", "path": str(seq)})
        deadline = time.time() + 20
        g = {}
        while time.time() < deadline:
            g = (d.rpc({"action": "get_grade"}).get("grade") or {})
            if g.get("open") and g.get("has_preview"):
                break
            time.sleep(0.2)
        check("Sequence Viewer opens on the sequence", g.get("open") is True and g.get("frames") == 6, str(g)[:300])
        d.shot("02-viewer")
        d.click("grade-export-open")
        time.sleep(0.4)
        d.click("grade-export-mode-video")
        time.sleep(0.3)
        d.click("btn-grade-export-folder")
        time.sleep(0.8)
        d.shot("03-export-video")

        d.click("btn-grade-export-add-start")
        deadline = time.time() + 60
        status = "Pending"
        jobs = []
        while time.time() < deadline:
            st = d.state()
            jobs = [j for j in (st.get("jobs") or []) if str(j.get("id", "")).startswith("convert_")]
            if jobs:
                status = jobs[0].get("status", "")
            if status in ("Done", "Failed", "Canceled"):
                break
            time.sleep(0.2)
        check(
            "video-only export adds a real convert job that finishes Done",
            status == "Done",
            f"status={status} job_id={jobs[0].get('id') if jobs else None}",
        )
        d.shot("04-queue-done")

        video = out_dir / "tiny_seq.mp4"
        if video.exists():
            frames, fps, width = ffprobe(video)
            report["ffprobe"] = {
                "frames": frames,
                "fps": fps,
                "width": width,
                "path": "renders/tiny_seq.mp4 (temp fixture dir)",
            }
            check("ffprobe frame count is 6", frames == 6, f"frames={frames}")
            check("ffprobe fps is 24", abs(fps - 24.0) < 0.05, f"fps={fps}")
        else:
            check("output video exists", False, str(video))

        # Close the full-screen viewer so the nav rail is back.
        if d.layout(["grade-close"]).get("layout", [{}])[0].get("found"):
            d.click("grade-close")
            deadline = time.time() + 5
            while time.time() < deadline:
                if not (d.rpc({"action": "get_grade"}).get("grade") or {}).get("open"):
                    break
                time.sleep(0.15)
        d.click("nav-history")
        time.sleep(0.5)
        d.shot("05-history-entry")
    finally:
        d.stop(graceful=True)

    # ---- Run 2: ffmpeg missing shows the download panel in the export modal ----
    os.environ["RN_FFMPEG_BIN"] = "/nonexistent/rn-no-ffmpeg"
    d2 = Driver(args.binary, args.display, out_root / "gui-missing", (1280, 800))
    try:
        d2.start()
        d2.rpc({"action": "open_grade", "path": str(seq)})
        deadline = time.time() + 20
        g = {}
        while time.time() < deadline:
            g = (d2.rpc({"action": "get_grade"}).get("grade") or {})
            if g.get("open"):
                break
            time.sleep(0.2)
        d2.click("grade-export-open")
        time.sleep(0.4)
        d2.click("grade-export-mode-video")
        time.sleep(0.4)
        d2.shot("06-ffmpeg-missing")
        panel = {r["id"]: r["found"] for r in d2.layout(["btn-grade-export-ffmpeg-download"])["layout"]}
        report["missing_ffmpeg"] = "screenshot captured; download panel rendered by the export modal"
        check("ffmpeg-missing panel has a download button", panel.get("btn-grade-export-ffmpeg-download", False), str(panel))
    finally:
        d2.stop(graceful=True)

    # ---- Run 3: finished render job -> completion toast View Sequence ----
    mock = Path(args.binary).resolve().parent / "rn-mock-blender"
    if mock.exists():
        os.environ.pop("RN_FFMPEG_BIN", None)
        d3 = Driver(args.binary, args.display, out_root / "gui-toast", (1280, 800), mock=mock)
        try:
            d3.start()
            d3.add_blend()
            d3.click("btn-start-queue")
            d3.wait_status("Running", timeout=20)
            d3.wait_status("Idle", timeout=120)
            toast = None
            deadline = time.time() + 15
            while time.time() < deadline and toast is None:
                for t in d3.state().get("toasts") or []:
                    if t.get("message", "").startswith("Finished:") and "View Sequence" in (
                        t.get("actions") or []
                    ):
                        toast = t
                        break
                if toast is None:
                    time.sleep(0.2)
            check(
                "finished render job toast has a View Sequence button",
                toast is not None,
                str(toast),
            )
            if toast is not None:
                d3.shot("07-finished-toast")
                view_index = list(toast.get("actions") or []).index("View Sequence")
                d3.click(f"btn-toast-view-frames-{view_index}")
                opened = False
                lay = {}
                deadline = time.time() + 12
                while time.time() < deadline and not opened:
                    time.sleep(0.3)
                    g = d3.rpc({"action": "get_grade"}).get("grade") or {}
                    lay = {
                        r["id"]: r["found"]
                        for r in d3.layout(["grade-tl-play", "grade-timeline", "grade-timecode", "grade-export-open"]).get("layout") or []
                    }
                    opened = bool(g.get("open") and g.get("has_preview")) and all(lay.values())
                check(
                    "toast View Sequence opens the Sequence Viewer with grade panel ready",
                    opened,
                    f"layout={lay}",
                )
                time.sleep(0.3)
                d3.shot("08-view-sequence-from-toast")
        finally:
            d3.stop(graceful=True)
    else:
        check("mock blender available for toast flow", False, f"missing {mock}")

    report["ok"] = all(c["ok"] for c in report["checks"])
    (out_root / "report.json").write_text(json.dumps(report, indent=2), encoding="utf-8")
    shutil.rmtree(fixtures, ignore_errors=True)
    return 0 if report["ok"] else 1


if __name__ == "__main__":
    sys.exit(main())
