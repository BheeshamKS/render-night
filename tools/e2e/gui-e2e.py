#!/usr/bin/env python3
# Render Night - GUI end-to-end driver
# SPDX-License-Identifier: GPL-3.0-or-later
"""Drive the real Render Night GUI with real X11 input on a headless display.

The app draws its own widgets, so an accessibility tree cannot see them. This
driver asks the app for the bounds of each test id over the --automation socket,
then clicks those coordinates with xdotool. Screenshots come from ImageMagick.

Safety: the driver refuses to run unless DISPLAY is owned by an Xvfb process.
It never touches a real user session.

Modes:
  e2e        functional flow: add job, click Start Queue, wait, resize, quit
  baseline   capture the canonical screens into tests/visual/baseline
  verify     capture the canonical screens and compare them to the baselines
  capture    capture the canonical screens into --out only

Examples:
  tools/e2e/gui-e2e.py --mode e2e --binary target/debug/render-night-gui
  tools/e2e/gui-e2e.py --mode verify --out target/e2e/visual
"""

import argparse
import json
import os
import re
import shutil
import zlib
import struct
import signal
import socket
import struct
import subprocess
import sys
import tempfile
import time
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SIZES = [(1100, 700), (1280, 800), (1920, 1080)]
BASELINE_DIR = ROOT / "tests" / "visual" / "baseline"
FIXTURE_BLEND = ROOT / "tests" / "fixtures" / "eevee-basic.blend"
MOCK_BLENDER = ROOT / "target" / "debug" / "rn-mock-blender"

SCREENS = [
    # (name, click target from the previous screen, or None)
    ("queue", None),
    ("queued-jobs", None),
    ("job-editor", "btn-edit-first"),
    ("history", "nav-history"),
    ("tools", "nav-tools"),
    ("settings", "nav-settings"),
    ("grade-edit", None),
    ("grade-popup", None),
    ("viewer-player", None),
    ("viewer-grade", None),
    ("export-modal", None),
]


class Failure(Exception):
    pass


def log(msg):
    print(msg, flush=True)


def write_png(path, width, height, rgb):
    """Write a tiny solid-colour PNG with the Python standard library."""
    raw = b"".join(b"\x00" + bytes(rgb) * width for _ in range(height))

    def chunk(tag, data):
        body = struct.pack(">I", len(data)) + tag + data
        return body + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)

    png = (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(raw))
        + chunk(b"IEND", b"")
    )
    path.write_bytes(png)


def xvfb_displays():
    """Display names currently owned by an Xvfb process."""
    try:
        out = subprocess.run(
            ["pgrep", "-a", "Xvfb"], capture_output=True, text=True, check=False
        ).stdout
    except FileNotFoundError:
        return set()
    found = set()
    for line in out.splitlines():
        for m in re.finditer(r"(:\d+)(?:\.\d+)?", line):
            found.add(m.group(1))
    return found


def assert_headless(display):
    if not display or not display.startswith(":"):
        raise Failure(f"DISPLAY {display!r} is not a local X display")
    base = display.split(".")[0]
    if base not in xvfb_displays():
        raise Failure(
            f"Refusing to drive DISPLAY {display}: it is not owned by Xvfb. "
            "Start Xvfb (e.g. Xvfb :99) or use tools/e2e/xvfb-session.sh."
        )


def run(cmd, env=None, check=True, capture=False, timeout=60):
    return subprocess.run(
        cmd,
        env=env,
        check=check,
        capture_output=capture,
        text=True,
        timeout=timeout,
    )


class Driver:
    def __init__(self, binary, display, out_dir, size, mock=None, blender=None):
        self.binary = Path(binary).resolve()
        self.display = display
        self.out = Path(out_dir).resolve()
        self.out.mkdir(parents=True, exist_ok=True)
        self.width, self.height = size
        self.mock = Path(mock).resolve() if mock else None
        self.blender = Path(blender).resolve() if blender else None
        self._fixture = None
        self.proc = None
        self.log_file = None
        self.window = None
        self.scratch = self.out / "scratch"
        self.frames_dir = self.scratch / "frames"
        self.sock_path = self.scratch / "automation.sock"
        self.transcript = []
        self.shot_log_path = self.out / "shot-log.txt"
        self.grade_folder = None
        self.preset_export = None
        self.preset_import = None
        # Folder the merged Sequence Viewer's native picker returns
        # (overrides RN_TEST_FOLDER when set).
        self.viewer_picker_dir = None

    # ---- process -----------------------------------------------------------
    def env(self):
        env = dict(os.environ)
        env["DISPLAY"] = self.display
        env.pop("WAYLAND_DISPLAY", None)
        # Keep the app's config, queue state and logs inside the artifact dir.
        env["XDG_CONFIG_HOME"] = str(self.scratch / "config")
        env["XDG_DATA_HOME"] = str(self.scratch / "data")
        env["XDG_CACHE_HOME"] = str(self.scratch / "cache")
        env["HOME"] = str(self.scratch / "home")
        env["RN_E2E"] = "1"
        # Native folder picker target for the Sequence Player / Converter.
        # A caller (f4-converter-gui.py) can set its own output folder.
        env.setdefault("RN_TEST_FOLDER", str(self.frames_dir))
        if self.viewer_picker_dir is not None:
            env["RN_TEST_FOLDER"] = str(self.viewer_picker_dir)
        if self.blender:
            env["RN_BLENDER_BIN"] = str(self.blender)
        elif self.mock:
            env["RN_BLENDER_BIN"] = str(self.mock)
        if self.grade_folder:
            env["RN_TEST_GRADE_DIR"] = str(self.grade_folder)
        if self.preset_export:
            env["RN_TEST_PRESET_EXPORT"] = str(self.preset_export)
        if self.preset_import:
            env["RN_TEST_PRESET_IMPORT"] = str(self.preset_import)
        return env

    def start(self):
        self.scratch.mkdir(parents=True, exist_ok=True)
        for sub in ("config", "data", "cache", "home"):
            (self.scratch / sub).mkdir(parents=True, exist_ok=True)
        # Real PNG frames for the Sequence Player flow (8 distinct frames).
        self.frames_dir.mkdir(parents=True, exist_ok=True)
        for frame in range(1, 9):
            rgb = ((frame * 30) % 256, (frame * 60) % 256, (frame * 90) % 256)
            write_png(self.frames_dir / f"shot_{frame:04d}.png", 160, 90, rgb)
        self.log_file = open(self.out / "gui.log", "w")
        cmd = [str(self.binary)]
        if str(self.binary).endswith(".AppImage"):
            cmd.append("--appimage-extract-and-run")
        cmd += ["--automation", str(self.sock_path)]
        log(f"launch: {' '.join(cmd)} (DISPLAY={self.display})")
        self.proc = subprocess.Popen(
            cmd,
            env=self.env(),
            stdout=self.log_file,
            stderr=subprocess.STDOUT,
            start_new_session=True,
        )
        # xdotool needs the window; the socket tells us the app is alive.
        deadline = time.time() + 20
        while time.time() < deadline:
            if self.proc.poll() is not None:
                raise Failure(f"app exited early with {self.proc.returncode}; see gui.log")
            if self.sock_path.exists():
                try:
                    if self.rpc({"action": "ping"}).get("ok"):
                        break
                except (ConnectionRefusedError, FileNotFoundError, OSError):
                    pass
            time.sleep(0.2)
        else:
            raise Failure("automation socket did not answer a ping within 20s")
        self.wait_window()
        time.sleep(0.8)  # one settled frame after mapping

    def shot_log(self, msg):
        """Append to shot-log.txt so the artifact shows every capture attempt."""
        line = f"{time.time():.3f} {msg}"
        log(msg)
        with open(self.shot_log_path, "a", encoding="utf-8") as fh:
            fh.write(line + "\n")

    def window_info(self):
        """xwininfo for the current window: map state and raw geometry."""
        res = subprocess.run(
            ["xwininfo", "-id", self.window],
            env=dict(os.environ, DISPLAY=self.display),
            capture_output=True,
            text=True,
            check=False,
        )
        info = {"exit": res.returncode, "map_state": None, "raw": res.stdout.strip()}
        for line in res.stdout.splitlines():
            if "Map State" in line:
                info["map_state"] = line.split(":", 1)[1].strip()
        return info

    def wait_window(self, timeout=20):
        """Wait for the app window and, importantly, for it to be mapped.

        `xdotool search --sync` returns as soon as a matching window exists, but
        ImageMagick's `import -window <id>` fails with "missing an image
        filename" when that id is not viewable yet (observed in CI: id 4194305.
        exit 1, about 1s after launch). So the driver picks only a visible
        window and then waits for Map State: IsViewable before any capture.
        """
        xenv = dict(os.environ, DISPLAY=self.display)
        t0 = time.time()
        res = subprocess.run(
            [
                "xdotool",
                "search",
                "--sync",
                "--onlyvisible",
                "--name",
                "^Render Night$",
            ],
            env=xenv,
            capture_output=True,
            text=True,
            check=False,
            timeout=timeout + 5,
        )
        ids = [i for i in res.stdout.split() if i.strip()]
        if not ids:
            raise Failure(
                f"no visible window titled 'Render Night' after {timeout}s "
                f"(xdotool exit {res.returncode})"
            )
        self.window = ids[-1]
        self.shot_log(
            f"window {self.window} appeared after {time.time() - t0:.2f}s "
            f"(candidates={ids})"
        )
        self.wait_mapped()

    def wait_mapped(self, timeout=10):
        deadline = time.time() + timeout
        seen = None
        while time.time() < deadline:
            seen = self.window_info()
            if seen["map_state"] == "IsViewable":
                self.shot_log(
                    f"window {self.window} mapped (Map State: IsViewable) "
                    f"after {timeout - max(0.0, deadline - time.time()):.2f}s"
                )
                time.sleep(0.5)
                return
            time.sleep(0.1)
        raise Failure(
            f"window {self.window} never became viewable "
            f"(xwininfo exit {seen['exit'] if seen else 'n/a'}, "
            f"Map State {seen['map_state'] if seen else 'n/a'})"
        )

    def stop(self, graceful=True):
        if self.proc is None:
            return
        if graceful and self.proc.poll() is None:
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

    # ---- automation socket -------------------------------------------------
    def rpc(self, payload, timeout=5.0):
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
        return self.rpc({"action": "get_layout", "ids": ids})

    # ---- real input and evidence ------------------------------------------
    def geometry(self):
        """Window origin on screen, for logging only (clicks are window-relative)."""
        res = run(
            ["xwininfo", "-id", self.window],
            env=dict(os.environ, DISPLAY=self.display),
            capture=True,
        )
        ax = ay = 0
        for line in res.stdout.splitlines():
            if "Absolute upper-left X" in line:
                ax = int(line.split(":")[1])
            elif "Absolute upper-left Y" in line:
                ay = int(line.split(":")[1])
        return ax, ay

    def click(self, test_id):
        """Click the on-screen centre of a test id, using the app's own bounds."""
        res = self.layout([test_id])
        rects = res.get("layout") or []
        if not rects or not rects[0].get("found"):
            raise Failure(f"test id {test_id!r} has no bounds on this screen")
        rect = rects[0]
        scale = (res.get("window") or {}).get("scale", 1.0) or 1.0
        # Absolute coordinates from the window origin: xdotool's --window
        # coordinates are relative to the WM frame, which shifts the click by
        # the titlebar height.
        wx, wy = self.geometry()
        x = wx + round((rect["x"] + rect["w"] / 2.0) * scale)
        y = wy + round((rect["y"] + rect["h"] / 2.0) * scale)
        log(f"click {test_id} at screen ({x},{y}) rect={rect}")
        run(
            ["xdotool", "mousemove", "--sync", str(x), str(y), "click", "1"],
            env=dict(os.environ, DISPLAY=self.display),
        )
        self.transcript.append({"click": test_id, "x": x, "y": y, "rect": rect})
        time.sleep(0.4)

    def resize(self, w, h):
        run(
            ["xdotool", "windowsize", self.window, str(w), str(h)],
            env=dict(os.environ, DISPLAY=self.display),
        )
        time.sleep(0.8)
        self.width, self.height = w, h

    def shot(self, name, attempts=5):
        """Capture the window, retrying while it settles.

        The app has no BUI API to read its own window pixels, so the capture is
        X11 (ImageMagick). Every attempt is logged with the window id, its map
        state and the command result, so a failure shows what the driver saw.
        """
        path = self.out / f"{name}.png"
        if self.window_info()["map_state"] != "IsViewable":
            self.shot_log(f"shot {name}: window not viewable, waiting")
            self.wait_mapped()
        last = None
        for attempt in range(1, attempts + 1):
            if path.exists():
                path.unlink()
            res = subprocess.run(
                [
                    "import",
                    "-display",
                    self.display,
                    "-window",
                    self.window,
                    str(path),
                ],
                capture_output=True,
                text=True,
                check=False,
                timeout=60,
            )
            if res.returncode == 0 and path.exists() and path.stat().st_size > 0:
                if attempt > 1:
                    self.shot_log(f"shot {name}: captured on attempt {attempt}")
                else:
                    self.shot_log(f"shot {name}: captured on attempt 1")
                self.assert_painted(path)
                return path
            last = res
            info = self.window_info()
            self.shot_log(
                f"shot {name}: attempt {attempt}/{attempts} failed "
                f"rc={res.returncode} window={self.window} "
                f"map_state={info['map_state']} xwininfo_exit={info['exit']} "
                f"file={path.exists()} stderr={(res.stderr or '').strip()[:200]!r}"
            )
            time.sleep(0.5 * attempt)
        info = self.window_info()
        raise Failure(
            f"could not capture {name} after {attempts} attempts "
            f"(window={self.window} map_state={info['map_state']} "
            f"xwininfo_exit={info['exit']} rc={last.returncode} "
            f"stderr={(last.stderr or '').strip()[:300]!r})"
        )

    def assert_painted(self, path):
        """Fail on a blank or unpainted screenshot."""
        res = run(
            ["identify", "-format", "%[fx:mean] %[fx:standard_deviation]", str(path)],
            capture=True,
        )
        mean, sd = (float(v) for v in res.stdout.split())
        if mean < 0.01 or sd < 0.01:
            raise Failure(f"{path.name} looks blank (mean={mean:.4f}, sd={sd:.4f})")
        log(f"shot {path.name} mean={mean:.3f} sd={sd:.3f}")

    def close_window_and_wait(self, timeout=15):
        """Close the window the way a user does, and return the exit code.

        `xdotool windowclose` destroys the X window without sending
        WM_DELETE_WINDOW, so the app never sees a close request and keeps
        running (checked locally). This sends the real ClientMessage, the same
        thing the title-bar X sends.
        """
        win_id = int(self.window)
        script = (
            "import os\n"
            "from Xlib import X, display as D\n"
            "from Xlib.protocol import event\n"
            "d = D.Display()\n"
            "w = d.create_resource_object('window', int(os.environ['RN_CLOSE_WIN']))\n"
            "p = d.intern_atom('WM_PROTOCOLS')\n"
            "t = d.intern_atom('WM_DELETE_WINDOW')\n"
            "w.send_event(event.ClientMessage(window=w, client_type=p,\n"
            "    data=(32, [t, X.CurrentTime, 0, 0, 0])))\n"
            "d.flush()\n"
            "d.sync()\n"
        )
        env = dict(os.environ, DISPLAY=self.display, RN_CLOSE_WIN=str(win_id))
        res = subprocess.run(
            [sys.executable, "-c", script],
            env=env,
            capture_output=True,
            text=True,
            check=False,
        )
        self.shot_log(
            f"WM_DELETE sent to window {win_id} rc={res.returncode} "
            f"stderr={(res.stderr or '').strip()[:120]!r}"
        )
        if res.returncode != 0:
            raise Failure(f"could not send WM_DELETE to window {win_id}: {res.stderr.strip()[:200]}")
        try:
            return self.proc.wait(timeout=timeout)
        except subprocess.TimeoutExpired:
            raise Failure(
                f"app did not exit {timeout}s after WM_DELETE (window {win_id})"
            )

    # ---- canonical screens -------------------------------------------------
    def capture_screens(self, dest):
        dest = Path(dest)
        dest.mkdir(parents=True, exist_ok=True)
        shot = self.shot
        w, h = self.width, self.height
        shutil.copyfile(self.out / "queue.png", dest / f"queue-{w}x{h}.png")
        # queued jobs
        self.add_blend()
        # Info toasts auto-dismiss after about 4 s; wait so the canonical shots
        # do not depend on how fast the machine is (CI caught one mid-expiry).
        self.wait_toasts_clear()
        shot("queued-jobs")
        shutil.copyfile(self.out / "queued-jobs.png", dest / f"queued-jobs-{w}x{h}.png")
        # job editor (first job)
        job = self.state()["jobs"][0]
        self.click(f"btn-edit-job-{job['id']}")
        time.sleep(0.6)
        shot("job-editor")
        shutil.copyfile(self.out / "job-editor.png", dest / f"job-editor-{w}x{h}.png")
        run(
            ["xdotool", "key", "--window", self.window, "Escape"],
            env=dict(os.environ, DISPLAY=self.display),
        )
        time.sleep(0.5)
        # Let the "Added ... to queue" toast expire so it does not cover
        # the Tools, Settings or Quick Grade screens.
        time.sleep(5.2)
        for name, target in (("history", "nav-history"), ("tools", "nav-tools"), ("settings", "nav-settings")):
            self.click(target)
            time.sleep(0.5)
            shot(name)
            shutil.copyfile(self.out / f"{name}.png", dest / f"{name}-{w}x{h}.png")
        # Sequence Viewer screens (grade panel inside the merged viewer)
        if self.grade_folder:
            # RN_TEST_FOLDER points at the render fixture, so open the grade
            # fixture through the same automation action the UI uses.
            self.rpc({"action": "open_grade", "path": str(self.grade_folder)})
            deadline = time.time() + 15
            while time.time() < deadline:
                g = (self.rpc({"action": "get_grade"}).get("grade") or {})
                if g.get("open") and not g.get("preview_pending") and g.get("has_preview"):
                    break
                time.sleep(0.25)
            time.sleep(0.6)
            # The merged viewer opens player-first (VLC layout).
            shot("viewer-player")
            shutil.copyfile(
                self.out / "viewer-player.png", dest / f"viewer-player-{w}x{h}.png"
            )
            self.click("viewer-mode-grade")
            time.sleep(0.7)
            shot("viewer-grade")
            shutil.copyfile(
                self.out / "viewer-grade.png", dest / f"viewer-grade-{w}x{h}.png"
            )
            shot("grade-edit")
            shutil.copyfile(self.out / "grade-edit.png", dest / f"grade-edit-{w}x{h}.png")
            # Export modal, then close it before the copy popup.
            self.click("grade-export-open")
            self.wait_layout("btn-grade-export-add-start")
            time.sleep(0.4)
            shot("export-modal")
            shutil.copyfile(
                self.out / "export-modal.png", dest / f"export-modal-{w}x{h}.png"
            )
            self.click("btn-grade-export-close")
            time.sleep(0.3)
            if w > 1280:
                # After xdotool grows a window past 1280 px in this headless
                # session the X pointer stays confined to the old width, so
                # open the popup at 1280 and resize back with it open.
                self.resize(1280, 800)
                self.click("grade-copy-open")
                time.sleep(0.4)
                self.resize(w, h)
                time.sleep(0.4)
            else:
                self.click("grade-copy-open")
                time.sleep(0.4)
            shot("grade-popup")
            shutil.copyfile(self.out / "grade-popup.png", dest / f"grade-popup-{w}x{h}.png")
            self.click("grade-group-cancel")
            time.sleep(0.3)
            self.click("grade-close")
            time.sleep(0.3)
        self.click("nav-queue")
        time.sleep(0.4)

    def make_proxy_video(self):
        """A real H.264 clip long enough that proxy extraction takes a moment."""
        ffmpeg = shutil.which("ffmpeg")
        if not ffmpeg:
            return None
        video = self.scratch / "proxy_case.mp4"
        if not video.exists():
            run(
                [
                    ffmpeg,
                    "-hide_banner",
                    "-loglevel",
                    "error",
                    "-y",
                    "-f",
                    "lavfi",
                    "-i",
                    "testsrc2=size=3840x2160:rate=24",
                    "-t",
                    "10",
                    "-c:v",
                    "libx264",
                    "-preset",
                    "ultrafast",
                    "-pix_fmt",
                    "yuv420p",
                    str(video),
                ],
                timeout=180,
            )
        return video

    # ---- flows -------------------------------------------------------------
    def fixture_copy(self):
        # Add a scratch copy: the mock resolves // output paths against the
        # .blend folder, and the test must not write into tests/fixtures.
        if self._fixture is None:
            dest = self.out / "fixtures"
            dest.mkdir(parents=True, exist_ok=True)
            self._fixture = dest / FIXTURE_BLEND.name
            shutil.copy2(FIXTURE_BLEND, self._fixture)
        return self._fixture

    def add_blend(self, expected=1):
        res = self.rpc({"action": "add_blend", "path": str(self.fixture_copy())})
        if not res.get("ok"):
            raise Failure(f"add_blend failed: {res.get('error')}")
        if res.get("jobs_count") != expected:
            raise Failure(f"expected {expected} job(s) after add, got {res.get('jobs_count')}")
        # Inspection runs in the background; the engine only starts Pending jobs.
        deadline = time.time() + 15
        while time.time() < deadline:
            jobs = self.state().get("jobs") or []
            if jobs and all(j.get("status") not in ("Inspecting",) for j in jobs):
                return res
            time.sleep(0.2)
        raise Failure("inspection did not finish within 15s: " + str([(j.get("name"), j.get("status")) for j in (self.state().get("jobs") or [])]))

    def wait_toasts_clear(self, timeout=8):
        deadline = time.time() + timeout
        while time.time() < deadline:
            if not (self.state().get("toasts") or []):
                return
            time.sleep(0.2)
        raise Failure("info toasts did not clear within %ss" % timeout)

    def wait_status(self, want, timeout=90):
        deadline = time.time() + timeout
        last = None
        while time.time() < deadline:
            st = self.state()
            last = st.get("queue_status")
            if last == want:
                return st
            time.sleep(0.25)
        raise Failure(f"queue_status did not become {want!r} within {timeout}s (last {last!r})")

    def wait_sequence(self, pred, timeout=8):
        """Wait for the Sequence Player snapshot to satisfy pred(seq or None)."""
        deadline = time.time() + timeout
        last = None
        while time.time() < deadline:
            st = self.state()
            last = st.get("sequence")
            if pred(last):
                return last
            time.sleep(0.15)
        raise Failure(f"sequence state did not match within {timeout}s (last {last!r})")

    def wait_grade(self, pred, timeout=20, desc="grade state"):
        """Wait for the merged Sequence Viewer snapshot to satisfy pred(g)."""
        deadline = time.time() + timeout
        last = None
        while time.time() < deadline:
            last = self.rpc({"action": "get_grade"}).get("grade") or {}
            if pred(last):
                return last
            time.sleep(0.15)
        raise Failure(f"grade state did not match within {timeout}s ({desc}; last {last!r})")

    def key(self, key):
        run(
            ["xdotool", "key", "--clearmodifiers", key],
            env=dict(os.environ, DISPLAY=self.display),
        )
        time.sleep(0.2)

    def wait_layout(self, test_id, timeout=8):
        deadline = time.time() + timeout
        while time.time() < deadline:
            res = self.layout([test_id])
            rects = res.get("layout") or []
            if rects and rects[0].get("found"):
                return rects[0]
            time.sleep(0.15)
        raise Failure(f"test id {test_id!r} never appeared within {timeout}s")

    def flow(self):
        report = {"display": self.display, "binary": str(self.binary), "checks": []}

        def check(name, ok, detail=""):
            if not ok:
                raise Failure(f"{name}: {detail}")
            report["checks"].append({"name": name, "ok": True, "detail": detail})
            log(f"PASS {name} {detail}")

        title_res = subprocess.run(
            ["xdotool", "getwindowname", self.window],
            env=dict(os.environ, DISPLAY=self.display),
            capture_output=True,
            text=True,
            check=False,
        )
        title = title_res.stdout.strip()
        check("window title is Render Night", title == "Render Night", f"title={title!r}")

        st = self.state()
        check("initial queue empty", st.get("jobs_count") == 0, f"jobs={st.get('jobs_count')}")
        check("initial status idle", st.get("queue_status") == "Idle", st.get("queue_status"))

        lay = self.layout([])
        found = {r["id"]: r["found"] for r in lay.get("layout") or []}
        # Pause/resume/stop only exist while a queue is active.
        always = [
            "btn-start-queue",
            "btn-add-blend",
            "btn-browse-blend",
            "btn-toggle-dock",
            "nav-queue",
            "nav-history",
            "nav-tools",
            "nav-settings",
        ]
        missing = [k for k in always if not found.get(k)]
        check("default test ids visible", not missing, f"missing={missing}")
        win = lay.get("window") or {}
        check(
            "window size matches",
            abs(win.get("width", 0) - self.width) <= 2
            and abs(win.get("height", 0) - self.height) <= 2,
            f"reported={win}",
        )

        self.shot("01-empty")

        # ---- F4 Tools discoverability + Sequence Player (real clicks) ----
        hint = {r["id"]: r["found"] for r in self.layout(["tools-hint", "btn-open-tools-hint"])["layout"]}
        check("first-run Tools hint visible on Queue", hint.get("tools-hint") and hint.get("btn-open-tools-hint"), str(hint))
        self.click("btn-open-tools-hint")
        cards = {
            r["id"]: r["found"]
            for r in self.layout(["btn-open-sequence", "btn-open-presets"])["layout"]
        }
        old_cards = {
            r["id"]: r["found"]
            for r in self.layout(["btn-open-grade", "btn-open-sequence-player", "btn-open-converter"])["layout"]
        }
        check("Tools page shows one Sequence Viewer card and Presets", all(cards.values()), str(cards))
        check("old Grade/Player/Converter cards are gone", not any(old_cards.values()), str(old_cards))
        self.shot("01b-tools-cards")

        self.click("btn-open-sequence")
        g = self.wait_grade(
            lambda s: bool(s) and s.get("open") and s.get("frames") == 8 and s.get("has_preview"),
            desc="Tools card opens the merged Sequence Viewer",
        )
        check("Tools Sequence Viewer card loads the real PNG folder", g.get("frames") == 8, str(g))
        check("viewer opens on the picked frames folder", Path(g.get("sequence_dir", "")) == self.frames_dir, str(g))
        check(
            "viewer opens in player mode (VLC-first)",
            g.get("viewer_mode") == "player",
            str(g.get("viewer_mode")),
        )
        # The timeline and the edit controls live in the Grade workspace.
        self.click("viewer-mode-grade")
        self.wait_grade(lambda s: s.get("viewer_mode") == "grade", desc="grade mode")
        # The timeline canvas lives in the filmstrip drawer.
        self.click("viewer-filmstrip")
        self.wait_layout("grade-timeline")
        time.sleep(0.3)
        lay_ids = {
            r["id"]: r["found"]
            for r in self.layout(["grade-tl-play", "grade-timeline", "grade-timecode", "grade-tl-next", "grade-tl-prev", "grade-export-open"])["layout"]
        }
        check("viewer bottom bar has transport, timeline and timecode", all(lay_ids.values()), str(lay_ids))
        self.shot("01c-viewer-frame-1")
        self.click("grade-tl-next")
        g = self.wait_grade(lambda s: s.get("frame_index") == 1, desc="next step")
        check("Next steps to frame 2", g.get("frame_index") == 1, str(g.get("frame")))
        self.shot("01d-viewer-frame-2")
        self.click("grade-tl-prev")
        g = self.wait_grade(lambda s: s.get("frame_index") == 0, desc="prev step")
        check("Prev steps back to frame 1", g.get("frame_index") == 0, str(g.get("frame")))
        # Keyboard transport: Right steps forward, Left back, Space toggles play.
        self.key("Right")
        g = self.wait_grade(lambda s: s.get("frame_index") == 1, desc="Right key step")
        check("Right arrow steps the viewer", g.get("frame_index") == 1, str(g.get("frame")))
        self.key("Left")
        self.wait_grade(lambda s: s.get("frame_index") == 0, desc="Left key step")
        self.click("grade-tl-play")
        g = self.wait_grade(lambda s: (s.get("timeline") or {}).get("playing") is True, desc="play")
        frames_seen = {g.get("frame_index")}
        for _ in range(8):
            time.sleep(0.07)
            cur = (self.rpc({"action": "get_grade"}).get("grade") or {}).get("frame_index")
            frames_seen.add(cur)
        check("viewer plays through frames", len([f for f in frames_seen if f is not None]) >= 2, f"seen={sorted(frames_seen)}")
        self.shot("01e-viewer-playing")
        self.click("grade-tl-play")
        g = self.wait_grade(lambda s: (s.get("timeline") or {}).get("playing") is False, desc="pause")
        check("viewer pauses", (g.get("timeline") or {}).get("playing") is False, str(g.get("timeline")))

        # Timeline scrub with a real click on the grader timeline canvas.
        tl = self.wait_layout("grade-timeline")
        wx, wy = self.geometry()
        tx = wx + tl["x"] + tl["w"] * 0.8
        ty = wy + tl["y"] + tl["h"] * 0.5
        run(["xdotool", "mousemove", "--sync", str(round(tx)), str(round(ty)), "click", "1"], env=dict(os.environ, DISPLAY=self.display))
        g = self.wait_grade(lambda s: s.get("frame_index", 0) >= 5, desc="timeline scrub")
        check("timeline scrub jumps to a later frame", g.get("frame_index", 0) >= 5, str(g.get("frame_index")))
        self.shot("01f-viewer-scrubbed")
        self.click("grade-export-open")
        self.wait_layout("btn-grade-export-add-start")
        self.shot("01g-viewer-export-modal")
        self.click("btn-grade-export-close")
        self.click("grade-close")
        self.wait_grade(lambda s: not s.get("open"), desc="viewer close")
        check("Sequence Viewer closes back to the app", True)

        # Preview dock entry point: expand dock, click Choose Frames Folder.
        self.click("btn-toggle-dock")
        self.wait_layout("btn-preview-choose-frames")
        self.click("btn-preview-choose-frames")
        g = self.wait_grade(
            lambda s: bool(s) and s.get("open") and s.get("frames") == 8,
            desc="Preview dock opens the viewer",
        )
        check("Preview dock opens Sequence Viewer", g.get("frames") == 8, str(g))
        self.shot("01h-preview-dock-viewer")
        self.click("grade-close")
        self.wait_grade(lambda s: not s.get("open"), desc="viewer close")
        self.click("btn-toggle-dock")
        self.click("nav-queue")

        # ---- Streamed video proxy: first frames + progress line ----
        video = self.make_proxy_video()
        if video is None:
            log("SKIP video proxy early-open (ffmpeg missing)")
        else:
            res = self.rpc({"action": "open_grade", "path": str(video)})
            check("video open starts the streamed proxy", bool(res.get("ok")), str(res))
            deadline = time.time() + 90
            early = None
            progress_layout = False
            while time.time() < deadline:
                g = self.rpc({"action": "get_grade"}).get("grade") or {}
                vb = g.get("video_build")
                if g.get("open") and vb:
                    if early is None and g.get("frames", 0) > 0:
                        early = {
                            "viewer_frames": g.get("frames"),
                            "built": vb.get("frames"),
                            "total": vb.get("total"),
                        }
                    if not progress_layout:
                        lay = self.layout(["viewer-proxy-progress"]).get("layout") or []
                        if lay and lay[0].get("found"):
                            progress_layout = True
                            self.shot("01i-video-proxy-building")
                    if early is not None and progress_layout:
                        break
                elif g.get("open") and early is not None:
                    break
                time.sleep(0.03)
            check(
                "viewer shows a frame while the video proxy is still extracting",
                early is not None,
                str(early),
            )
            check(
                "viewer shows the proxy progress line while it builds",
                progress_layout,
                str(progress_layout),
            )
            g = self.wait_grade(
                lambda s: bool(s) and s.get("open") and s.get("has_preview") and not s.get("video_build"),
                timeout=180,
                desc="video proxy finishes while the viewer stays open",
            )
            final_frames = g.get("frames", 0)
            check(
                "first frames showed before the whole clip was extracted",
                final_frames > early["viewer_frames"],
                f"early={early} final={final_frames}",
            )
            lay = self.layout(["viewer-proxy-progress"]).get("layout") or []
            check(
                "progress line goes away when the proxy is complete",
                not (lay and lay[0].get("found")),
                str(lay),
            )
            check(
                "the viewer holds the whole proxy sequence",
                final_frames == (early.get("total") or final_frames),
                f"final={final_frames} total={early.get('total')}",
            )
            self.shot("01j-video-proxy-done")
            self.click("grade-close")
            self.wait_grade(lambda s: not s.get("open"), desc="video viewer close")

        self.add_blend()
        st = self.state()
        check("job added over socket", st.get("jobs_count") == 1, f"jobs={st.get('jobs_count')}")
        self.shot("02-queued")

        # Real OS input: click the Start Queue button at its reported bounds.
        self.click("btn-start-queue")
        self.wait_status("Running", timeout=20)
        check("start queue via real click", True, "status=Running")
        running = {r["id"]: r["found"] for r in self.layout([])["layout"]}
        check("stop control appears while running", running.get("btn-stop-queue", False), str(running))
        self.shot("03-running")

        st = self.wait_status("Idle", timeout=120)
        check("queue finished", True, "status=Idle")
        check("post-action disarmed", st.get("when_finished") == "None", st.get("when_finished"))
        self.shot("04-done")

        jobs = st.get("jobs") or []
        check("job completed", bool(jobs) and jobs[0].get("status") in ("Done", "Completed"), str(jobs[:1]))

        # Completion toast actions (real clicks).
        self.wait_layout("btn-toast-view-frames-1")
        toast_ids = {
            r["id"]: r["found"]
            for r in self.layout(["btn-toast-open-folder-0", "btn-toast-view-frames-1"])["layout"]
        }
        check("completion toast shows Open Folder / View Sequence", all(toast_ids.values()), str(toast_ids))
        self.shot("04a-toast-actions")
        self.click("btn-toast-view-frames-1")
        g = self.wait_grade(
            lambda s: bool(s) and s.get("open") and s.get("has_preview") and Path(s.get("sequence_dir", "")) != self.frames_dir,
            desc="toast View Sequence opens the rendered output in the viewer",
        )
        check("toast View Sequence opens the viewer on the render", Path(g.get("sequence_dir", "")) != self.frames_dir, str(g))
        check("grade panel is ready inside the viewer", bool(g.get("preset_count", 0)) and bool(g.get("has_preview")), str(g))
        self.shot("04b-toast-view-sequence-viewer")
        self.click("grade-close")
        self.wait_grade(lambda s: not s.get("open"), desc="viewer close")

        # History row actions (real clicks).
        self.click("nav-history")
        history = self.state().get("history") or []
        check("finished job is in History", len(history) >= 1, str(history[:2]))
        entry_id = history[0]["id"]
        hist_ids = {
            r["id"]: r["found"]
            for r in self.layout([
                f"btn-history-open-folder-{entry_id}",
                f"btn-history-view-frames-{entry_id}",
            ])["layout"]
        }
        check("History row shows Open Folder / View Sequence", all(hist_ids.values()), str(hist_ids))
        self.click(f"btn-history-view-frames-{entry_id}")
        g = self.wait_grade(
            lambda s: bool(s) and s.get("open") and Path(s.get("sequence_dir", "")) != self.frames_dir,
            desc="history View Sequence opens the viewer",
        )
        check("History View Sequence opens Sequence Viewer", Path(g.get("sequence_dir", "")) != self.frames_dir, str(g))
        self.shot("04c-history-view-sequence-viewer")
        self.click("grade-close")
        self.wait_grade(lambda s: not s.get("open"), desc="viewer close")
        self.click("nav-queue")

        # Finished job row actions.
        done_job = jobs[0]["id"]
        row_ids = {
            r["id"]: r["found"]
            for r in self.layout([
                f"btn-job-open-folder-{done_job}",
                f"btn-job-view-frames-{done_job}",
            ])["layout"]
        }
        check("finished job row shows Folder / View Sequence", all(row_ids.values()), str(row_ids))
        self.click(f"btn-job-view-frames-{done_job}")
        g = self.wait_grade(
            lambda s: bool(s) and s.get("open") and s.get("has_preview") and Path(s.get("sequence_dir", "")) != self.frames_dir,
            desc="job row View Sequence opens the viewer on the output",
        )
        check("job row View Sequence opens Sequence Viewer on the render", Path(g.get("sequence_dir", "")) != self.frames_dir, str(g))
        self.shot("04d-job-row-view-sequence-viewer")
        self.click("grade-close")
        self.wait_grade(lambda s: not s.get("open"), desc="viewer close")

        # A finished queue must start again: add a job and press Start once.
        self.add_blend(expected=2)
        self.click("btn-start-queue")
        self.wait_status("Running", timeout=20)
        st = self.wait_status("Idle", timeout=120)
        done = [j for j in (st.get("jobs") or []) if j.get("status") == "Done"]
        check("queue restarts after completion", len(done) == 2, f"done={len(done)}")

        for w, h in SIZES:
            self.resize(w, h)
            lay = self.layout([])
            win = lay.get("window") or {}
            check(
                f"resize {w}x{h}",
                abs(win.get("width", 0) - w) <= 2 and abs(win.get("height", 0) - h) <= 2,
                f"reported={win.get('width')}x{win.get('height')}",
            )
            self.shot(f"05-{w}x{h}")

        # A real window close must exit cleanly, not only the socket quit.
        code = self.close_window_and_wait()
        check("window close exits 0", code == 0, f"code={code}")
        return report



def _write_png(path, width, height, rows):
    def chunk(kind, data):
        c = kind + data
        return struct.pack(">I", len(data)) + c + struct.pack(">I", zlib.crc32(c) & 0xFFFFFFFF)
    raw = b"".join(b"\x00" + row for row in rows)
    png = b"\x89PNG\r\n\x1a\n"
    png += chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
    png += chunk(b"IDAT", zlib.compress(raw, 6))
    png += chunk(b"IEND", b"")
    Path(path).write_bytes(png)


def make_grade_frames(dest):
    """Deterministic PNG fixture frames for Quick Grade (never touched by the app)."""
    dest = Path(dest)
    dest.mkdir(parents=True, exist_ok=True)
    # Deterministic gradients + colour patches so preview, histogram and curve
    # screenshots match from run to run without ImageMagick plasma noise.
    w, h = 640, 360
    for i in range(1, 7):
        path = dest / f"frame_{i:04d}.png"
        rows = []
        for y in range(h):
            fy = y / (h - 1)
            row = bytearray()
            for x in range(w):
                fx = x / (w - 1)
                r = int(30 + 190 * fx + 25 * i) % 256
                g = int(30 + 170 * fy + 15 * i) % 256
                b = int(40 + 150 * (1.0 - fx) * fy + 20 * i) % 256
                if 40 + i * 12 < x < 150 + i * 12 and 60 < y < 160:
                    r, g, b = 230 - i * 8, 200 - i * 6, 180
                if 420 < x < 560 and 190 < y < 310:
                    r, g, b = 70 + i * 10, 170 + i * 5, 210 - i * 6
                row += bytes((max(0, min(255, r)), max(0, min(255, g)), max(0, min(255, b))))
            rows.append(bytes(row))
        _write_png(path, w, h, rows)


def _mask_build_info(src):
    """Return a copy of a settings screenshot with the About box build
    sha/date painted out. Those two lines change on every commit and build, so
    the canonical screenshot cannot match across revisions."""
    res = subprocess.run(["identify", "-format", "%w %h", str(src)], capture_output=True, text=True)
    try:
        w, h = (int(v) for v in res.stdout.split())
    except ValueError:
        return src
    dst = Path(tempfile.gettempdir()) / f"rn-mask-{os.getpid()}-{Path(src).name}"
    x0, y0 = int(w * 0.55), int(h * 0.78)
    subprocess.run(
        ["convert", str(src), "-fill", "#000000", "-draw", f"rectangle {x0},{y0} {w},{h}", str(dst)],
        capture_output=True,
        check=False,
    )
    return dst if dst.exists() else src


def compare_dirs(actual_dir, baseline_dir, size_label, fuzz="2%"):
    failures, comparisons = [], []
    for name, _ in SCREENS:
        fname = f"{name}-{size_label}.png"
        a = Path(actual_dir) / fname
        b = Path(baseline_dir) / fname
        if not b.exists():
            failures.append(f"{fname}: no baseline")
            continue
        if name == "settings":
            a = _mask_build_info(a)
            b = _mask_build_info(b)
        res = subprocess.run(
            ["compare", "-metric", "AE", "-fuzz", fuzz, str(a), str(b), "null:"],
            capture_output=True,
            text=True,
        )
        try:
            diff = int(float((res.stderr or "0").strip().split()[0]))
        except (ValueError, IndexError):
            failures.append(f"{fname}: compare failed: {res.stderr.strip()}")
            continue
        comparisons.append({"screen": fname, "diff_pixels": diff})
        log(f"compare {fname}: {diff} pixels differ")
        if diff != 0:
            failures.append(f"{fname}: {diff} pixels differ")
    return failures, comparisons


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--mode", choices=["e2e", "baseline", "verify", "capture"], default="e2e")
    ap.add_argument("--binary", default=str(ROOT / "target" / "debug" / "render-night-gui"))
    ap.add_argument("--display", default=os.environ.get("RN_E2E_DISPLAY", ":99"))
    ap.add_argument("--out", default=str(ROOT / "e2e-output" / "gui"))
    ap.add_argument("--size", default=None, help="WxH for capture/baseline/verify")
    ap.add_argument("--baseline", default=str(BASELINE_DIR))
    ap.add_argument(
        "--mock-blender",
        default=str(MOCK_BLENDER),
        help="rn-mock-blender binary the app should use as its Blender",
    )
    ap.add_argument(
        "--blender",
        default=None,
        help="real Blender executable to use instead of rn-mock-blender",
    )
    ap.add_argument("--fuzz", default="2%")
    args = ap.parse_args()

    assert_headless(args.display)

    # Start every gui-e2e run with an empty app data folder: a video proxy or
    # frame cache left by an earlier run in the same scratch folder makes the
    # video open a cache hit, so the streamed first-frame path never runs. Done
    # here, not in Driver.start, because grade-e2e restarts the app on the same
    # app data on purpose (preset favourites must survive).
    shutil.rmtree(Path(args.out).resolve() / "scratch" / "data", ignore_errors=True)

    binary = Path(args.binary).resolve()
    if not binary.exists():
        raise Failure(f"binary not found: {binary} (build it first)")
    mock_blender = None
    real_blender = None
    if args.blender:
        real_blender = Path(args.blender).resolve()
        if not real_blender.exists():
            raise Failure(f"blender not found: {real_blender}")
    else:
        mock_blender = Path(args.mock_blender).resolve()
        if not mock_blender.exists():
            raise Failure(
                f"mock blender not found: {mock_blender} (cargo build -p rn-mock-blender)"
            )

    out = Path(args.out).resolve()
    out.mkdir(parents=True, exist_ok=True)
    report = {"mode": args.mode, "display": args.display, "binary": str(binary)}

    if args.mode == "e2e":
        d = Driver(
            binary,
            args.display,
            out,
            (1280, 800),
            mock=mock_blender,
            blender=real_blender,
        )
        try:
            d.start()
            report.update(d.flow())
        finally:
            d.stop(graceful=False)
        (out / "report.json").write_text(json.dumps(report, indent=2) + "\n")
        log(f"GUI E2E PASSED ({out})")
        return 0

    sizes = [tuple(map(int, args.size.lower().split("x")))] if args.size else SIZES
    failures = []
    grade_frames = out / "fixtures" / "grade_frames"
    make_grade_frames(grade_frames)
    for w, h in sizes:
        size_out = out / f"{w}x{h}"
        shutil.rmtree(grade_frames / ".rn-grade", ignore_errors=True)
        d = Driver(
            binary,
            args.display,
            size_out,
            (w, h),
            mock=mock_blender,
            blender=real_blender,
        )
        d.grade_folder = grade_frames
        try:
            d.start()
            # Capture at the requested size. Without this resize every size
            # was a copy of the default 1280x800 window.
            d.resize(w, h)
            d.shot("queue")
            d.capture_screens(size_out)
        finally:
            d.stop(graceful=False)
        label = f"{w}x{h}"
        if args.mode == "baseline":
            dest = Path(args.baseline)
            dest.mkdir(parents=True, exist_ok=True)
            for name, _ in SCREENS:
                src = size_out / f"{name}-{label}.png"
                shutil.copyfile(src, dest / src.name)
            log(f"baseline updated for {label} -> {dest}")
        elif args.mode == "verify":
            fails, comps = compare_dirs(size_out, Path(args.baseline), label, args.fuzz)
            failures.extend(fails)
            report[f"compare-{label}"] = comps
        else:
            failures.extend([])

    (out / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    if failures:
        for f in failures:
            print(f"VISUAL DIFF: {f}", file=sys.stderr)
        return 1
    if args.mode == "verify":
        log("VISUAL REGRESSION PASSED")
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except Failure as e:
        print(f"FAIL: {e}", file=sys.stderr)
        sys.exit(1)
