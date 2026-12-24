#!/usr/bin/env python3
# Render Night - Phase F4 e2e: toast auto-dismiss (idle) and real preview dock frames
# SPDX-License-Identifier: GPL-3.0-or-later
"""Drive the real GUI on a private Xvfb display through the automation socket.

Run through tools/quiet-run.sh so DISPLAY is a private Xvfb, HOME/XDG are temp
and audio/power are disabled. Never uses the operator's session.

  RN_POWER_DRYRUN=1 tools/quiet-run.sh \
      python3 tools/e2e/f4-display-e2e.py --out docs/evidence/f4-display/mock
"""
import argparse
import json
import os
import shutil
import signal
import socket
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
FIXTURE_BLEND = ROOT / "tests" / "fixtures" / "eevee-basic.blend"


class Failure(Exception):
    pass


def log(msg):
    print(msg, flush=True)


def xenv():
    return dict(os.environ)


class Driver:
    def __init__(self, binary, out_dir, blender_bin, display):
        self.binary = Path(binary).resolve()
        self.out = Path(out_dir).resolve()
        self.out.mkdir(parents=True, exist_ok=True)
        self.display = display
        self.blender_bin = Path(blender_bin).resolve()
        self.proc = None
        self.window = None
        self.log_file = None
        self.scratch = self.out / "scratch"
        self.sock_path = self.scratch / "automation.sock"

    def env(self):
        env = dict(os.environ)
        env["DISPLAY"] = self.display
        env.pop("WAYLAND_DISPLAY", None)
        env["RN_AUDIO"] = "off"
        env["RN_POWER_DRYRUN"] = "1"
        env["RN_BLENDER_BIN"] = str(self.blender_bin)
        # Quiet-run already isolated HOME/XDG; keep a per-run copy too.
        env["XDG_CONFIG_HOME"] = str(self.scratch / "config")
        env["XDG_DATA_HOME"] = str(self.scratch / "data")
        env["XDG_CACHE_HOME"] = str(self.scratch / "cache")
        env["HOME"] = str(self.scratch / "home")
        return env

    def start(self):
        for sub in ("config", "data", "cache", "home"):
            (self.scratch / sub).mkdir(parents=True, exist_ok=True)
        self.log_file = open(self.out / "gui.log", "w")
        cmd = [str(self.binary), "--automation", str(self.sock_path)]
        log(f"launch: {' '.join(cmd)} (DISPLAY={self.display})")
        self.proc = subprocess.Popen(
            cmd,
            env=self.env(),
            stdout=self.log_file,
            stderr=subprocess.STDOUT,
            start_new_session=True,
        )
        deadline = time.time() + 20
        while time.time() < deadline:
            if self.proc.poll() is not None:
                raise Failure(f"app exited early rc={self.proc.returncode}")
            if self.sock_path.exists():
                try:
                    if self.rpc({"action": "ping"}).get("ok"):
                        break
                except OSError:
                    pass
            time.sleep(0.2)
        else:
            raise Failure("automation socket did not answer ping in 20s")
        self.wait_window()
        time.sleep(0.6)

    def wait_window(self, timeout=20):
        deadline = time.time() + timeout
        while time.time() < deadline:
            res = subprocess.run(
                ["xdotool", "search", "--onlyvisible", "--name", "^Render Night$"],
                env=xenv(),
                capture_output=True,
                text=True,
                check=False,
            )
            ids = [i for i in res.stdout.split() if i.strip()]
            if ids:
                self.window = ids[-1]
                return
            time.sleep(0.2)
        raise Failure("no visible Render Night window")

    def stop(self):
        if self.proc is None:
            return
        if self.proc.poll() is None:
            try:
                self.rpc({"action": "quit"})
            except OSError:
                pass
        try:
            self.proc.wait(timeout=8)
        except subprocess.TimeoutExpired:
            self.proc.send_signal(signal.SIGKILL)
            self.proc.wait(timeout=10)
        if self.log_file:
            self.log_file.close()
            self.log_file = None

    def rpc(self, payload, timeout=10.0):
        with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as s:
            s.settimeout(timeout)
            s.connect(str(self.sock_path))
            s.sendall((json.dumps(payload) + "\n").encode())
            data = b""
            while b"\n" not in data:
                chunk = s.recv(65536)
                if not chunk:
                    break
                data += chunk
        text = data.decode("utf-8", "replace").strip()
        if not text:
            raise Failure(f"empty response to {payload}")
        return json.loads(text)

    def state(self):
        return self.rpc({"action": "get_state"})

    def layout(self, ids):
        res = self.rpc({"action": "get_layout", "ids": ids})
        return {r["id"]: r for r in res.get("layout") or []}

    def origin(self):
        res = subprocess.run(
            ["xdotool", "getwindowgeometry", "--shell", self.window],
            env=xenv(), capture_output=True, text=True, check=False,
        )
        ox = oy = 0
        for line in res.stdout.splitlines():
            if line.startswith("X="):
                ox = int(line.split("=")[1])
            elif line.startswith("Y="):
                oy = int(line.split("=")[1])
        return ox, oy

    def click(self, test_id):
        rects = self.layout([test_id])
        r = rects.get(test_id)
        if not r or not r.get("found"):
            raise Failure(f"layout id not found: {test_id}")
        ox, oy = self.origin()
        x = int(ox + r["x"] + r["w"] / 2)
        y = int(oy + r["y"] + r["h"] / 2)
        subprocess.run(
            ["xdotool", "mousemove", "--sync", str(x), str(y), "click", "1"],
            env=xenv(), check=True,
        )
        time.sleep(0.3)

    def key(self, key):
        ox, oy = self.origin()
        subprocess.run(
            ["xdotool", "mousemove", "--sync", str(ox + 300), str(oy + 300)],
            env=xenv(), check=False,
        )
        time.sleep(0.25)
        subprocess.run(
            ["xdotool", "windowactivate", "--sync", self.window],
            env=xenv(), check=False,
        )
        subprocess.run(
            ["xdotool", "windowfocus", "--sync", self.window],
            env=xenv(), check=False,
        )
        subprocess.run(
            ["xdotool", "key", "--clearmodifiers", key],
            env=xenv(), check=True,
        )
        time.sleep(0.3)

    def shot(self, name):
        path = self.out / name
        res = subprocess.run(
            ["import", "-display", self.display, "-window", self.window, str(path)],
            env=xenv(), capture_output=True, text=True, check=False,
        )
        if res.returncode != 0 or not path.exists():
            raise Failure(f"import failed for {name}: {res.stderr.strip()}")
        log(f"shot: {path.name}")
        return path

    def add_blend(self, path, wait_inspect=True):
        before = self.state().get("jobs_count") or 0
        res = self.rpc({"action": "add_blend", "path": str(path)})
        if not res.get("ok"):
            raise Failure(f"add_blend failed: {res.get('error')}")
        if res.get("jobs_count") != before + 1:
            raise Failure(f"expected jobs_count {before + 1}, got {res.get('jobs_count')}")
        if not wait_inspect:
            return None
        deadline = time.time() + 15
        while time.time() < deadline:
            jobs = self.state().get("jobs") or []
            if jobs and all(j.get("status") != "Inspecting" for j in jobs):
                return jobs[-1]["id"]
            time.sleep(0.2)
        raise Failure("inspection did not finish in 15s")

    def configure_job(self, job_id, pattern, start, end, overrides=None):
        payload = {
            "action": "configure_job",
            "job_id": job_id,
            "output_pattern": str(pattern),
            "range_start": start,
            "range_end": end,
        }
        if overrides:
            payload["overrides"] = overrides
        res = self.rpc(payload)
        if not res.get("ok"):
            raise Failure(f"configure_job failed: {res.get('error')}")

    def wait_idle(self, timeout=90):
        deadline = time.time() + timeout
        while time.time() < deadline:
            st = self.state()
            if st.get("queue_status") == "Idle" and all(
                j.get("status") not in ("Pending", "Active", "Paused", "Inspecting")
                for j in (st.get("jobs") or [])
            ):
                return st
            time.sleep(0.25)
        raise Failure(f"queue did not settle to Idle: {self.state()}")

    def wait_preview(self, timeout=20):
        deadline = time.time() + timeout
        while time.time() < deadline:
            p = self.state().get("preview") or {}
            if p.get("has_image") or p.get("error"):
                return p
            time.sleep(0.2)
        raise Failure(f"preview never decoded: {self.state().get('preview')}")


def run_toast_checks(drv, report):
    def check(name, ok, detail=""):
        if not ok:
            raise Failure(f"{name}: {detail}")

    # Adding a blend raises the "Added ... to queue" info toast.
    t0 = time.time()
    drv.add_blend(FIXTURE_BLEND, wait_inspect=False)
    st = drv.state()
    log(f"add->state took {time.time() - t0:.2f}s")
    toasts = st.get("toasts") or []
    check("toast appears after add", any("Added" in t["message"] for t in toasts), str(toasts))
    check("toast has severity Info", toasts[-1]["severity"] == "Info", str(toasts[-1]))
    toast_id = toasts[-1]["id"]
    drv.shot("01-toast-visible.png")
    report["checks"].append({"name": "info toast visible after add", "ok": True})

    # Real idle wait: NO input and NO socket call while the timer runs.
    time.sleep(5.5)
    drv.shot("02-toast-after-idle-5.5s.png")
    st = drv.state()
    check(
        "info toast auto-dismissed after idle wait",
        not any(t["message"] == toasts[-1]["message"] for t in (st.get("toasts") or [])),
        str(st.get("toasts")),
    )
    report["checks"].append({
        "name": "info toast auto-dismissed after 5.5s idle without input",
        "ok": True,
        "before": "01-toast-visible.png",
        "after": "02-toast-after-idle-5.5s.png",
    })

    # Close button.
    drv.add_blend(FIXTURE_BLEND, wait_inspect=False)
    st = drv.state()
    toasts = st.get("toasts") or []
    check("toast present before close button", bool(toasts), str(toasts))
    drv.click(f"btn-toast-close-{toasts[-1]['id']}")
    st = drv.state()
    check("close button dismisses toast", not st.get("toasts"), str(st.get("toasts")))
    report["checks"].append({"name": "close button dismisses toast", "ok": True})

    # Click-to-dismiss on the toast body.
    drv.add_blend(FIXTURE_BLEND, wait_inspect=False)
    st = drv.state()
    toasts = st.get("toasts") or []
    tid = toasts[-1]["id"]
    drv.click(f"toast-{tid}")
    st = drv.state()
    check("click on toast dismisses it", not st.get("toasts"), str(st.get("toasts")))
    report["checks"].append({"name": "click-to-dismiss works", "ok": True})

    # Esc dismisses the top toast.
    drv.add_blend(FIXTURE_BLEND, wait_inspect=False)
    st = drv.state()
    toasts = st.get("toasts") or []
    check("toast present before Esc", bool(toasts), str(toasts))
    drv.key("Escape")
    st = drv.state()
    check("Esc dismisses top toast", not st.get("toasts"), str(st.get("toasts")))
    report["checks"].append({"name": "Esc dismisses top toast", "ok": True})


def run_format_checks(drv, report, out_dir, formats):
    def check(name, ok, detail=""):
        if not ok:
            raise Failure(f"{name}: {detail}")

    # Expand the Preview dock so the frame is on screen.
    dock = drv.layout(["btn-toggle-dock"]).get("btn-toggle-dock")
    if dock and dock.get("found"):
        drv.click("btn-toggle-dock")
        time.sleep(0.3)

    for ext in formats:
        fixture = out_dir / "fixtures" / f"shot_{ext}.blend"
        fixture.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(FIXTURE_BLEND, fixture)
        job_id = drv.add_blend(fixture)
        frames_dir = out_dir / "frames"
        frames_dir.mkdir(parents=True, exist_ok=True)
        pattern = frames_dir / f"shot_####.{ext}"
        drv.configure_job(job_id, pattern, 1, 2, None)
        drv.click("btn-start-queue")
        st = drv.wait_idle(timeout=60)
        job = next(j for j in st["jobs"] if j["id"] == job_id)
        check(f"{ext}: job completed", job["status"] == "Done", str(job))
        p = drv.wait_preview(timeout=20)
        check(f"{ext}: preview image decoded", p.get("has_image"), str(p))
        check(f"{ext}: preview frame is 2", p.get("frame") == 2, str(p))
        check(
            f"{ext}: preview file name",
            p.get("file_name") == f"shot_0002.{ext}",
            str(p),
        )
        check(
            f"{ext}: tone-mapped flag",
            bool(p.get("tone_mapped")) == (ext == "exr"),
            str(p),
        )
        frames = sorted(frames_dir.glob(f"shot_*.{ext}"))
        check(f"{ext}: two frame files written", len(frames) == 2, str(frames))
        drv.shot(f"preview-{ext}.png")
        report["checks"].append({
            "name": f"mock render {ext.upper()} shows last finished frame in dock",
            "ok": True,
            "preview": p,
            "evidence": f"preview-{ext}.png",
        })

    # Click the preview frame: opens the merged Sequence Viewer at that frame.
    first_job = drv.state()["jobs"][0]["id"]
    _ = first_job
    if drv.layout(["preview-frame"]).get("preview-frame", {}).get("found"):
        drv.click("preview-frame")
        deadline = time.time() + 8
        opened = False
        while time.time() < deadline:
            g = drv.rpc({"action": "get_grade"}).get("grade") or {}
            if g.get("open"):
                opened = True
                break
            time.sleep(0.2)
        time.sleep(0.4)
        drv.shot("preview-sequence-player-open.png")
        report["checks"].append({
            "name": "click on preview opens Sequence Viewer",
            "ok": bool(opened),
            "evidence": "preview-sequence-player-open.png",
        })


def run_real_blender_check(drv, report, out_dir):
    def check(name, ok, detail=""):
        if not ok:
            raise Failure(f"{name}: {detail}")

    blend = out_dir / "tiny_cpu_16.blend"
    script = (
        "import bpy\n"
        "s = bpy.context.scene\n"
        "s.render.engine = 'CYCLES'\n"
        "s.cycles.device = 'CPU'\n"
        "s.cycles.samples = 1\n"
        "s.render.resolution_x = 16\n"
        "s.render.resolution_y = 16\n"
        "s.render.resolution_percentage = 100\n"
        "s.frame_start = 1\n"
        "s.frame_end = 2\n"
        "bpy.ops.wm.save_as_mainfile(filepath=r'" + str(blend) + "')\n"
    )
    res = subprocess.run(
        ["nice", "-n", "19", "blender", "-b", "--factory-startup",
         "--python-expr", script],
        env=xenv(), capture_output=True, text=True, check=False, timeout=120,
    )
    (out_dir / "tiny-scene-create.log").write_text(res.stdout + res.stderr)
    check("tiny 16x16 CPU scene created", blend.exists(), f"rc={res.returncode}")

    job_id = drv.add_blend(blend)
    frames_dir = out_dir / "real_frames"
    frames_dir.mkdir(parents=True, exist_ok=True)
    overrides = {
        "scene.render.engine": "CYCLES",
        "scene.cycles.device": "CPU",
        "scene.cycles.samples": 1,
        "scene.render.resolution_x": 16,
        "scene.render.resolution_y": 16,
        "scene.render.resolution_percentage": 100,
        "scene.render.image_settings.file_format": "PNG",
        "scene.render.threads_mode": "FIXED",
        "scene.render.threads": 2,
    }
    drv.configure_job(job_id, frames_dir / "real_####.png", 1, 2, overrides)
    drv.click("btn-start-queue")
    st = drv.wait_idle(timeout=120)
    job = next(j for j in st["jobs"] if j["id"] == job_id)
    check("real Blender job completed", job["status"] == "Done", str(job))
    p = drv.wait_preview(timeout=30)
    check("real Blender preview image decoded", p.get("has_image"), str(p))
    check("real Blender preview frame is 2", p.get("frame") == 2, str(p))
    check(
        "real Blender preview file name",
        p.get("file_name") == "real_0002.png",
        str(p),
    )
    frames = sorted(frames_dir.glob("real_*.png"))
    check("real Blender wrote two frames", len(frames) == 2, str(frames))
    ident = subprocess.run(
        ["identify", "-format", "%wx%h", str(frames[-1])],
        capture_output=True, text=True, check=False,
    )
    check("real frame is 16x16", ident.stdout.strip() == "16x16", ident.stdout)
    drv.shot("real-blender-preview.png")
    report["checks"].append({
        "name": "real Blender CPU 16x16 render shows preview frame",
        "ok": True,
        "preview": p,
        "evidence": "real-blender-preview.png",
    })


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--binary", default=str(ROOT / "target/debug/render-night-gui"))
    ap.add_argument("--mock-blender", default=str(ROOT / "target/debug/rn-mock-blender"))
    ap.add_argument("--real-blender", default="")
    ap.add_argument("--out", required=True)
    args = ap.parse_args()

    display = os.environ.get("DISPLAY", "")
    if os.environ.get("RN_TEST_MODE") != "1":
        raise SystemExit("run through tools/quiet-run.sh (RN_TEST_MODE=1 required)")
    if not display or display != os.environ.get("RN_TEST_DISPLAY"):
        raise SystemExit("DISPLAY must be the private RN_TEST_DISPLAY")
    if os.environ.get("RN_AUDIO") != "off" or os.environ.get("RN_POWER_DRYRUN") != "1":
        raise SystemExit("RN_AUDIO=off and RN_POWER_DRYRUN=1 are required")

    out = Path(args.out).resolve()
    out.mkdir(parents=True, exist_ok=True)
    mock = Path(args.mock_blender)
    if not mock.exists():
        raise SystemExit(f"missing mock blender at {mock}")
    report = {"display": display, "checks": []}

    drv = Driver(args.binary, out, mock, display)
    try:
        drv.start()
        drv.shot("00-initial.png")
        run_toast_checks(drv, report)
        run_format_checks(drv, report, out, ["png", "jpg", "exr"])
    finally:
        drv.stop()

    real = args.real_blender or shutil.which("blender") or ""
    if real:
        real_out = out / "real"
        real_out.mkdir(parents=True, exist_ok=True)
        drv2 = Driver(args.binary, real_out, real, display)
        try:
            drv2.start()
            dock = drv2.layout(["btn-toggle-dock"]).get("btn-toggle-dock")
            if dock and dock.get("found"):
                drv2.click("btn-toggle-dock")
            run_real_blender_check(drv2, report, real_out)
        finally:
            drv2.stop()

    (out / "report.json").write_text(json.dumps(report, indent=2))
    log(f"PASS {len(report['checks'])} checks; report: {out / 'report.json'}")


if __name__ == "__main__":
    try:
        main()
    except Failure as exc:
        log(f"FAIL: {exc}")
        sys.exit(1)
