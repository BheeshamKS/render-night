#!/usr/bin/env python3
# Render Night - quiet-mode rules lint (Phase F4 rule 13).
# SPDX-License-Identifier: GPL-3.0-or-later
"""Fail if a test script or workflow breaks the quiet-mode rules.

Rules checked:
  - no killing by process name (pkill / killall); kill only own PIDs/groups
  - no real audio device use in scripts or tests
  - no real power action commands in scripts or tests (use RN_POWER_DRYRUN=1)
  - no DISPLAY outside the private Xvfb range :99-:120

Exit 1 and print file:line for every violation.
"""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SELF = Path(__file__).resolve()

SCRIPT_GLOBS = [
    "tools/e2e/*.sh",
    "tools/e2e/*.py",
    "tools/*.sh",
    "tools/*.py",
    "crates/*/tests/**/*.rs",
    ".github/workflows/*.yml",
]

NAME_KILL = re.compile(r"\b(pkill|killall)\b")
AUDIO_DEVICE = re.compile(
    r"\b(aplay|paplay|pw-play|pw-cli|speaker-test|pacmd)\b"
    r"|\bpactl\s+(set-|load-|unload-)"
    r"|\b(arecord|parecord|pw-record)\b"
)
REAL_POWER = re.compile(
    r"\bsystemctl\s+(poweroff|reboot|suspend|hibernate|hybrid-sleep|soft-reboot)\b"
    r"|\b(shutdown|poweroff|reboot|halt)\s+(-[a-zA-Z]|/[srph]|now\b)"
    r"|\b(loginctl|pm-suspend|rtcwake)\b"
)
DISPLAY_ASSIGN = re.compile(r"\bDISPLAY\s*=\s*[\"']?(:[0-9]+)")
DISPLAY_FLAG = re.compile(r"--display[= ]+[\"']?(:[0-9]+)")
PRIVATE_DISPLAY = range(99, 121)


def check_display(display: str, path: Path, lineno: int, filepath: str, text: str, out: list) -> None:
    num = int(display.lstrip(":").split(".")[0])
    if num not in PRIVATE_DISPLAY:
        out.append(
            f"{filepath}:{lineno}: DISPLAY {display} is outside the private Xvfb range :99-:120: {text.strip()}"
        )


def check_file(path: Path) -> list:
    filepath = str(path.relative_to(ROOT))
    text = path.read_text(encoding="utf-8", errors="replace")
    out = []
    for lineno, line in enumerate(text.splitlines(), 1):
        stripped = line.strip()
        if NAME_KILL.search(line):
            # rust tests may assert on the word in a doc string; only report real uses
            if not ("# " in line and not stripped.startswith("#")):
                out.append(f"{filepath}:{lineno}: kill by name is forbidden: {stripped}")
        if AUDIO_DEVICE.search(line):
            out.append(f"{filepath}:{lineno}: real audio device use in tests is forbidden: {stripped}")
        if REAL_POWER.search(line):
            out.append(f"{filepath}:{lineno}: real power action command in tests is forbidden: {stripped}")
        for m in DISPLAY_ASSIGN.finditer(line):
            check_display(m.group(1), path, lineno, filepath, line, out)
        for m in DISPLAY_FLAG.finditer(line):
            check_display(m.group(1), path, lineno, filepath, line, out)
    return out


def main() -> int:
    files = set()
    for pattern in SCRIPT_GLOBS:
        for p in ROOT.glob(pattern):
            if p.is_file() and p.resolve() != SELF:
                files.add(p)
    violations = []
    for p in sorted(files):
        violations.extend(check_file(p))
    # The wrapper itself must refuse to run without the power dry-run.
    wrapper = ROOT / "tools/quiet-run.sh"
    if wrapper.exists():
        wtext = wrapper.read_text(encoding="utf-8", errors="replace")
        if "RN_POWER_DRYRUN" not in wtext or "wayland" not in wtext.lower():
            violations.append(
                "tools/quiet-run.sh: missing RN_POWER_DRYRUN refusal or WAYLAND_DISPLAY isolation"
            )
    for v in violations:
        print(v)
    if violations:
        print(f"quiet-rules: {len(violations)} violation(s)")
        return 1
    print(f"quiet-rules: OK ({len(files)} files checked)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
