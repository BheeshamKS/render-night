#!/usr/bin/env python3
# Render Night - Stage H packaged-artifact harness
# SPDX-License-Identifier: GPL-3.0-or-later
"""Run the real-OS-input GUI e2e against a packaged Render Night artifact.

Supported artifacts:
  * .deb        extracted with dpkg-deb -x
  * .pkg.tar.*  extracted with tar (Arch package)
  * .AppImage   run directly with --appimage-extract-and-run
  * executable  used directly (installed binary or an extracted install)

The driver starts its own Xvfb display through tools/e2e/xvfb-session.sh, so it
never touches a real desktop session. It checks provenance, drives the packaged
GUI with real X11 input, validates the rendered PNG frames and writes a JSON
report plus logs and screenshots into --out.
"""

import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PNG_HEADER = b"\x89PNG\r\n\x1a\n"


class Failure(Exception):
    pass


def run(cmd, cwd=None, env=None, timeout=180):
    res = subprocess.run(
        cmd,
        cwd=cwd,
        env=env,
        capture_output=True,
        text=True,
        timeout=timeout,
    )
    if res.returncode != 0:
        raise Failure(
            f"command failed ({res.returncode}): {' '.join(map(str, cmd))}\n"
            f"stdout:\n{res.stdout[-2000:]}\nstderr:\n{res.stderr[-2000:]}"
        )
    return res


def workspace_version():
    text = (ROOT / "Cargo.toml").read_text(encoding="utf-8")
    match = re.search(r'^version\s*=\s*"([^"]+)"', text, re.MULTILINE)
    if not match:
        raise Failure("could not read the workspace version from Cargo.toml")
    return match.group(1)


def workspace_sha():
    res = subprocess.run(
        ["git", "rev-parse", "--short", "HEAD"],
        cwd=ROOT,
        capture_output=True,
        text=True,
        check=False,
    )
    return res.stdout.strip() if res.returncode == 0 else ""


class Artifact:
    """Resolves a packaged artifact to runnable CLI and GUI paths."""

    def __init__(self, path, scratch):
        self.path = Path(path).resolve()
        self.scratch = scratch
        self.kind = "binary"
        self.cli = None
        self.gui = None
        self.argv_prefix = []
        if not self.path.exists():
            raise Failure(f"artifact not found: {self.path}")

        name = self.path.name
        if name.endswith(".deb"):
            self.kind = "deb"
            root = scratch / "root"
            root.mkdir(parents=True, exist_ok=True)
            run(["dpkg-deb", "-x", str(self.path), str(root)])
            self._from_root(root)
        elif name.endswith((".pkg.tar.zst", ".pkg.tar.xz", ".pkg.tar.gz")):
            self.kind = "arch-package"
            root = scratch / "root"
            root.mkdir(parents=True, exist_ok=True)
            try:
                run(["tar", "--zstd", "-xf", str(self.path), "-C", str(root)])
            except (Failure, FileNotFoundError):
                run(["tar", "-xf", str(self.path), "-C", str(root)])
            self._from_root(root)
        elif name.endswith(".AppImage"):
            self.kind = "appimage"
            self.argv_prefix = ["--appimage-extract-and-run"]
            self.gui = self.path
        elif os.access(self.path, os.X_OK):
            self.kind = "binary"
            self.gui = self.path
            sibling = self.path.parent / "render-night"
            if sibling.exists() and os.access(sibling, os.X_OK):
                self.cli = sibling
        else:
            raise Failure(f"unsupported artifact (not a package or executable): {self.path}")

        if self.gui is None or not self.gui.exists():
            raise Failure(f"no render-night-gui binary found in {self.path}")

    def _from_root(self, root):
        self.cli = root / "usr/bin/render-night"
        self.gui = root / "usr/bin/render-night-gui"

    def version_command(self, binary):
        return [str(binary), *self.argv_prefix, "--version"]


def main():
    ap = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    ap.add_argument("--artifact", required=True, help=".deb, .pkg.tar.zst, .AppImage or executable")
    ap.add_argument("--out", default=str(ROOT / "target/e2e/stage-h"), help="output directory")
    ap.add_argument(
        "--mock-blender",
        default=str(ROOT / "target/debug/rn-mock-blender"),
        help="mock Blender used by the GUI e2e",
    )
    ap.add_argument("--real-blender", default=None, help="real Blender executable instead of the mock")
    ap.add_argument("--expected-sha", default=os.environ.get("RN_EXPECTED_SHA", ""))
    ap.add_argument("--display", default=":98", help="private Xvfb display")
    args = ap.parse_args()

    out = Path(args.out).resolve()
    out.mkdir(parents=True, exist_ok=True)
    scratch = Path(tempfile.mkdtemp(prefix="rn-stage-h-"))
    report = {
        "artifact": str(Path(args.artifact).resolve()),
        "checks": [],
    }

    def check(name, ok, detail=""):
        report["checks"].append({"name": name, "ok": bool(ok), "detail": detail})
        if not ok:
            raise Failure(f"{name}: {detail}")

    try:
        art = Artifact(args.artifact, scratch)
        report["artifact_kind"] = art.kind
        report["gui_binary"] = str(art.gui)
        report["cli_binary"] = str(art.cli) if art.cli else None
        version = workspace_version()
        expected_sha = args.expected_sha or workspace_sha()

        # 1. Provenance of the packaged binaries.
        gui_version = run(art.version_command(art.gui)).stdout.strip()
        report["gui_version"] = gui_version
        check("GUI reports the workspace version", version in gui_version, gui_version)
        if expected_sha:
            check("GUI reports the expected commit", expected_sha in gui_version, gui_version)
        if art.cli:
            cli_version = run(art.version_command(art.cli)).stdout.strip()
            report["cli_version"] = cli_version
            check("CLI reports the workspace version", version in cli_version, cli_version)
            if expected_sha:
                check("CLI reports the expected commit", expected_sha in cli_version, cli_version)
            doctor = subprocess.run(
                [str(art.cli), *art.argv_prefix, "--doctor"],
                capture_output=True,
                text=True,
                timeout=60,
            )
            (out / "doctor.txt").write_text(
                doctor.stdout + doctor.stderr, encoding="utf-8"
            )
            check("CLI --doctor exits 0", doctor.returncode == 0, f"rc={doctor.returncode}")
            check("CLI --doctor finds an audio backend", "Audio Backend:" in doctor.stdout, "")

        # 2. Real-OS-input GUI e2e through xvfb-session and gui-e2e.
        gui_out = out / "gui"
        cmd = [
            str(ROOT / "tools/e2e/xvfb-session.sh"),
            "--display",
            args.display,
            "--",
            sys.executable,
            str(ROOT / "tools/e2e/gui-e2e.py"),
            "--mode",
            "e2e",
            "--binary",
            str(art.gui),
            "--out",
            str(gui_out),
        ]
        if args.real_blender:
            cmd += ["--blender", str(Path(args.real_blender).resolve())]
        else:
            mock = Path(args.mock_blender).resolve()
            if not mock.exists():
                raise Failure(f"mock Blender not found: {mock} (build rn-mock-blender first)")
            cmd += ["--mock-blender", str(mock)]
        (out / "stage-h.log").write_text(" ".join(cmd) + "\n", encoding="utf-8")
        res = subprocess.run(cmd, capture_output=True, text=True, timeout=420)
        with open(out / "stage-h.log", "a", encoding="utf-8") as fh:
            fh.write(res.stdout)
            fh.write(res.stderr)
        if res.returncode != 0:
            raise Failure(
                f"gui e2e failed ({res.returncode}):\n{res.stdout[-3000:]}\n{res.stderr[-3000:]}"
            )

        gui_report = json.loads((gui_out / "report.json").read_text(encoding="utf-8"))
        report["gui_checks"] = gui_report.get("checks", [])
        check("gui e2e ran real X input", len(report["gui_checks"]) >= 8, str(len(report["gui_checks"])))
        check(
            "window title check passed",
            any(c.get("name") == "window title is Render Night" and c.get("ok") for c in report["gui_checks"]),
            "",
        )
        check(
            "add .blend produced a row in the packaged build",
            any(c.get("name") == "job added over socket" and c.get("ok") for c in report["gui_checks"])
            and any(c.get("name") == "job completed" and c.get("ok") for c in report["gui_checks"]),
            "",
        )
        check(
            "queue started with a real click",
            any(c.get("name") == "start queue via real click" and c.get("ok") for c in report["gui_checks"]),
            "",
        )

        # 3. Validate the rendered PNG frames on disk.
        frames = sorted((gui_out / "fixtures").rglob("*.png"))
        report["frame_count"] = len(frames)
        check("at least 10 frames were rendered", len(frames) >= 10, f"frames={len(frames)}")
        for frame in frames[:10]:
            data = frame.read_bytes()
            if len(data) <= len(PNG_HEADER) or data[:8] != PNG_HEADER:
                raise Failure(f"frame {frame.name} is not a valid PNG ({len(data)} bytes)")
        report["frames_checked"] = min(10, len(frames))
        check("rendered frames are valid PNG files", True, f"checked={report['frames_checked']}")

        # Remove the scratch HOME/config dirs, keep screenshots and frame files.
        shutil.rmtree(gui_out / "scratch", ignore_errors=True)

        report["ok"] = True
        (out / "report.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
        print(f"STAGE H PASSED: {args.artifact}")
        print(f"  version: {report.get('gui_version')}")
        print(f"  frames:  {report.get('frame_count')}")
        print(f"  report:  {out / 'report.json'}")
        return 0
    except (Failure, subprocess.TimeoutExpired, OSError, json.JSONDecodeError) as exc:
        report["ok"] = False
        report["error"] = str(exc)
        (out / "report.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
        print(f"STAGE H FAILED: {exc}", file=sys.stderr)
        return 1
    finally:
        shutil.rmtree(scratch, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
