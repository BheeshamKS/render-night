#!/usr/bin/env bash
# Render Night - headless X session helper
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Starts Xvfb and openbox on a private display, runs a command inside it, then
# tears the session down. GUI-driving tools must only ever run here.
#
# Usage:
#   tools/e2e/xvfb-session.sh [--display :99] [--size 1920x1080] -- <command...>
#
# Without a command it prints the display and waits until interrupted.
set -euo pipefail

DISPLAY_NUM=":99"
# Slightly larger than the largest audited window (1920x1080) so the window
# manager frame and titlebar do not shrink the captured client area.
SIZE="2000x1200"
while [ $# -gt 0 ]; do
    case "$1" in
        --display) DISPLAY_NUM="$2"; shift 2 ;;
        --size) SIZE="$2"; shift 2 ;;
        --) shift; break ;;
        *) break ;;
    esac
done

NUM="${DISPLAY_NUM#:}"
NUM="${NUM%%.*}"
LOCK="/tmp/.X${NUM}-lock"

if [ -e "${LOCK}" ] && xdpyinfo -display "${DISPLAY_NUM}" >/dev/null 2>&1; then
    echo "display ${DISPLAY_NUM} is already in use (${LOCK}); pick another --display" >&2
    exit 2
fi
if [ -e "${LOCK}" ]; then
    # Stale lock from a dead server; Xvfb would refuse to start.
    echo "removing stale lock ${LOCK}" >&2
    rm -f "${LOCK}"
fi

Xvfb "${DISPLAY_NUM}" -screen 0 "${SIZE}x24" -nolisten tcp >/tmp/rn-xvfb-${NUM}.log 2>&1 &
XVFB_PID=$!
export DISPLAY="${DISPLAY_NUM}"
export RN_E2E_DISPLAY="${DISPLAY_NUM}"

cleanup() {
    kill "${OB_PID:-}" 2>/dev/null || true
    kill "${XVFB_PID}" 2>/dev/null || true
    wait 2>/dev/null || true
}
trap cleanup EXIT INT TERM

for _ in $(seq 1 50); do
    if xdpyinfo >/dev/null 2>&1; then break; fi
    sleep 0.1
done
if ! xdpyinfo >/dev/null 2>&1; then
    echo "Xvfb failed to start; see /tmp/rn-xvfb-${NUM}.log" >&2
    exit 1
fi

if command -v openbox >/dev/null 2>&1; then
    openbox >/tmp/rn-openbox-${NUM}.log 2>&1 &
    OB_PID=$!
    sleep 0.5
else
    echo "warning: openbox not installed; window resize may not work" >&2
fi

# Xvfb exposes a default 1280x1024 RandR output even for a larger -screen.
# xdotool clamps pointer moves to the RandR output, so add a mode that matches
# the virtual screen or clicks past x=1279 never reach the window.
if command -v xrandr >/dev/null 2>&1 && command -v cvt >/dev/null 2>&1; then
    W="${SIZE%x*}"
    H="${SIZE#*x}"
    H="${H%%x*}"
    if ! xrandr 2>/dev/null | grep -qE "^[[:space:]]+${W}x${H}[[:space:]]"; then
        OUTPUT="$(xrandr 2>/dev/null | awk '/ connected/{print $1; exit}')"
        if [ -n "${OUTPUT}" ]; then
            MODE_LINE="$(cvt "${W}" "${H}" 60 2>/dev/null | grep '^Modeline ' | head -1)"
            if [ -n "${MODE_LINE}" ]; then
                MODE_NAME="$(printf '%s\n' "${MODE_LINE}" | sed -n 's/^Modeline "\([^"]*\)".*/\1/p')"
                MODELINE="$(printf '%s\n' "${MODE_LINE}" | sed -n 's/^Modeline "[^"]*" //p')"
                if [ -n "${MODE_NAME}" ] && [ -n "${MODELINE}" ]; then
                    # shellcheck disable=SC2086
                    xrandr --newmode "${MODE_NAME}" ${MODELINE} >/dev/null 2>&1 || true
                    xrandr --addmode "${OUTPUT}" "${MODE_NAME}" >/dev/null 2>&1 || true
                    xrandr --output "${OUTPUT}" --mode "${MODE_NAME}" >/dev/null 2>&1 || true
                    sleep 0.3
                fi
            fi
        fi
    fi
fi

echo "headless session ready on ${DISPLAY_NUM} (${SIZE})"

if [ $# -eq 0 ]; then
    echo "no command given; sleeping until interrupted"
    wait "${XVFB_PID}"
else
    "$@"
fi
