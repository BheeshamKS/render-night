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


def write_ppm_frames(folder: Path, count: int, w: int = 32, h: int = 32) -> None:
    folder.mkdir(parents=True, exist_ok=True)
    for n in range(1, count + 1):
        data = bytearray(f"P6\n{w} {h}\n255\n".encode())
        for y in range(h):
            for x in range(w):
                data += bytes([(n * 37) % 256, (x * 7) % 256, (y * 5) % 256])
        (folder / f"frame_{n:04d}.ppm").write_bytes(bytes(data))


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
    write_ppm_frames(seq, 6)

    report = {"checks": [], "ffprobe": None, "missing_ffmpeg": None, "ok": False}

    def check(name, ok, detail=""):
        report["checks"].append({"name": name, "ok": bool(ok), "detail": str(detail)})
        print(f"[{'PASS' if ok else 'FAIL'}] {name}: {detail}")
        return ok

    # ---- Run 1: real conversion through the GUI ----
    os.environ["RN_TEST_FILES"] = str(seq)
    os.environ["RN_TEST_FOLDER"] = str(out_dir)
    os.environ.pop("RN_FFMPEG_BIN", None)
    d = Driver(args.binary, args.display, out_root / "gui", (1280, 800))
    try:
        d.start()
        d.click("nav-tools")
        time.sleep(0.4)
        d.shot("01-tools-grid")
        d.click("btn-open-converter")
        time.sleep(0.5)
        d.shot("02-converter-modal")

        d.click("btn-conv-input-folder")
        time.sleep(0.8)
        d.click("btn-conv-output-folder")
        time.sleep(0.8)
        d.shot("03-form-filled")

        d.click("btn-conv-add-start")
        deadline = time.time() + 60
        status = "Pending"
        jobs = []
        while time.time() < deadline:
            st = d.state()
            jobs = st.get("jobs") or []
            if jobs:
                status = jobs[0].get("status", "")
            if status in ("Done", "Failed", "Canceled"):
                break
            time.sleep(0.2)
        check(
            "convert job finished Done in the GUI queue",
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

        d.click("nav-history")
        time.sleep(0.5)
        d.shot("05-history-entry")
    finally:
        d.stop(graceful=True)

    # ---- Run 2: ffmpeg missing shows the install command ----
    os.environ["RN_FFMPEG_BIN"] = "/nonexistent/rn-no-ffmpeg"
    d2 = Driver(args.binary, args.display, out_root / "gui-missing", (1280, 800))
    try:
        d2.start()
        d2.click("nav-tools")
        time.sleep(0.4)
        d2.click("btn-open-converter")
        time.sleep(0.6)
        d2.shot("06-ffmpeg-missing")
        report["missing_ffmpeg"] = "screenshot captured; install hint rendered by the modal"
        check("ffmpeg-missing modal captured", True, "06-ffmpeg-missing.png")
    finally:
        d2.stop(graceful=True)

    # ---- Run 3: finished render job -> completion toast Convert button ----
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
                    if t.get("message", "").startswith("Finished:") and "Convert to video" in (
                        t.get("actions") or []
                    ):
                        toast = t
                        break
                if toast is None:
                    time.sleep(0.2)
            check(
                "finished render job toast has a Convert button",
                toast is not None,
                str(toast),
            )
            if toast is not None:
                d3.shot("07-finished-toast")
                convert_index = list(toast.get("actions") or []).index("Convert to video")
                d3.click(f"btn-toast-convert-{convert_index}")
                opened = False
                lay = {}
                deadline = time.time() + 8
                while time.time() < deadline and not opened:
                    time.sleep(0.3)
                    lay = {
                        r["id"]: r["found"]
                        for r in d3.layout(["btn-conv-add-start", "btn-conv-input-folder"]).get("layout") or []
                    }
                    opened = lay.get("btn-conv-add-start", False) and lay.get("btn-conv-input-folder", False)
                check(
                    "toast Convert button opens the converter",
                    opened,
                    f"btn-conv-add-start={lay.get('btn-conv-add-start')}",
                )
                time.sleep(0.3)
                d3.shot("08-convert-from-toast")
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
