#!/usr/bin/env bash
# Render Night - quiet, isolated runner for every local build, test, lint, bench and e2e run.
# SPDX-License-Identifier: GPL-3.0-or-later
#
# The user works on this laptop. A run through this script must never be
# noticeable and must never touch his session, config, queue, history, presets,
# logs, clipboard or audio device:
#   - private Xvfb display in :99-:120 (-nolisten tcp), DISPLAY points at it,
#     WAYLAND_DISPLAY is unset, the user's real DISPLAY is never inherited
#   - private D-Bus session (dbus-run-session)
#   - RN_AUDIO=off and RN_TEST_MODE=1 (DISPLAY must equal RN_TEST_DISPLAY)
#   - RN_POWER_DRYRUN=1 is required; the script refuses to run without it
#   - isolated HOME and XDG_* dirs in a temp folder, removed on exit
#   - nice 19 + ionice class 3 inside a user systemd scope with CPU and memory
#     caps (falls back to nice/ionice + ulimit when systemd-run is unavailable)
#   - CARGO_BUILD_JOBS=2, test threads 2, RAYON_NUM_THREADS=2
#   - tools/disk-guard.sh before and after
#   - kills only the PIDs it started
#
# Usage:
#   RN_POWER_DRYRUN=1 tools/quiet-run.sh cargo test --workspace
#   RN_POWER_DRYRUN=1 RN_XVFB_DPI=144 tools/quiet-run.sh tools/e2e/gui-e2e.py ...
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
REAL_HOME="${HOME}"

if [ "${RN_QUIET_INNER:-0}" = "1" ]; then
    # ---- inner: runs inside the limiter scope, owns one private Xvfb ----
    D="${RN_TEST_DISPLAY:?quiet-run: RN_TEST_DISPLAY is not set}"
    NUM="${D#:}"
    NUM="${NUM%%.*}"
    WORK="${RN_QUIET_WORK:?quiet-run: RN_QUIET_WORK is not set}"
    OB_PID=""
    XVFB_PID=""

    Xvfb "$D" -screen 0 "${RN_XVFB_SCREEN:-2000x1200}x24" -nolisten tcp \
        -dpi "${RN_XVFB_DPI:-96}" >"${WORK}/xvfb-${NUM}.log" 2>&1 &
    XVFB_PID=$!

    cleanup_inner() {
        if [ -n "${OB_PID}" ]; then kill "${OB_PID}" 2>/dev/null || true; fi
        if [ -n "${XVFB_PID}" ]; then kill "${XVFB_PID}" 2>/dev/null || true; fi
        wait 2>/dev/null || true
    }
    trap cleanup_inner EXIT INT TERM

    for _ in $(seq 1 50); do
        if xdpyinfo -display "$D" >/dev/null 2>&1; then break; fi
        sleep 0.1
    done
    if ! xdpyinfo -display "$D" >/dev/null 2>&1; then
        echo "quiet-run: Xvfb on $D failed to start; see ${WORK}/xvfb-${NUM}.log" >&2
        exit 1
    fi

    # BUI reads the X resource Xft.dpi for its UI scale. Xvfb's -dpi only sets
    # the screen resolution, so set Xft.dpi on the private display too. This
    # only touches the private Xvfb server, never the user's session.
    if [ -n "${RN_XVFB_DPI:-}" ] && command -v xrdb >/dev/null 2>&1; then
        printf 'Xft.dpi:\t%s\n' "${RN_XVFB_DPI}" | xrdb -display "$D" -merge >/dev/null 2>&1 || true
    fi

    if command -v openbox >/dev/null 2>&1; then
        DISPLAY="$D" openbox >"${WORK}/openbox-${NUM}.log" 2>&1 &
        OB_PID=$!
        sleep 0.3
    fi

    # Xvfb exposes a default 1280x1024 RandR output even for a larger -screen;
    # xdotool clamps pointer moves to it, so add a mode that matches the screen.
    if command -v xrandr >/dev/null 2>&1 && command -v cvt >/dev/null 2>&1; then
        SIZE="${RN_XVFB_SCREEN:-2000x1200}"
        W="${SIZE%x*}"
        H="${SIZE#*x}"
        if ! xrandr -display "$D" 2>/dev/null | grep -qE "^[[:space:]]+${W}x${H}[[:space:]]"; then
            OUTPUT="$(xrandr -display "$D" 2>/dev/null | awk '/ connected/{print $1; exit}')"
            if [ -n "${OUTPUT}" ]; then
                MODE_LINE="$(cvt "${W}" "${H}" 60 2>/dev/null | grep '^Modeline ' | head -1 || true)"
                if [ -n "${MODE_LINE}" ]; then
                    MODE_NAME="$(printf '%s\n' "${MODE_LINE}" | sed -n 's/^Modeline "\([^"]*\)".*/\1/p')"
                    MODELINE="$(printf '%s\n' "${MODE_LINE}" | sed -n 's/^Modeline "[^"]*" //p')"
                    if [ -n "${MODE_NAME}" ] && [ -n "${MODELINE}" ]; then
                        # shellcheck disable=SC2086
                        xrandr -display "$D" --newmode "${MODE_NAME}" ${MODELINE} >/dev/null 2>&1 || true
                        xrandr -display "$D" --addmode "${OUTPUT}" "${MODE_NAME}" >/dev/null 2>&1 || true
                        xrandr -display "$D" --output "${OUTPUT}" --mode "${MODE_NAME}" >/dev/null 2>&1 || true
                    fi
                fi
            fi
        fi
    fi

    set +e
    if command -v dbus-run-session >/dev/null 2>&1; then
        dbus-run-session -- "$@"
    else
        "$@"
    fi
    rc=$?
    set -e
    exit "$rc"
fi

if [ "${RN_POWER_DRYRUN:-}" != "1" ]; then
    echo "quiet-run: refusing to run without RN_POWER_DRYRUN=1." >&2
    echo "quiet-run: power actions must stay in dry-run for every local test." >&2
    exit 2
fi
if [ $# -eq 0 ]; then
    echo "usage: RN_POWER_DRYRUN=1 tools/quiet-run.sh <command> [args...]" >&2
    exit 2
fi

# Build disk guard, before.
"$ROOT_DIR/tools/disk-guard.sh"

# Pick a free private display in :99-:120. The user's display is never used.
D=""
for n in $(seq 99 120); do
    if [ -e "/tmp/.X${n}-lock" ]; then continue; fi
    if xdpyinfo -display ":${n}" >/dev/null 2>&1; then continue; fi
    D=":${n}"
    break
done
if [ -z "$D" ]; then
    echo "quiet-run: no free private display in :99-:120" >&2
    exit 1
fi

WORK="$(mktemp -d "${TMPDIR:-/tmp}/rn-quiet.XXXXXX")"
mkdir -p "${WORK}/home" "${WORK}/config" "${WORK}/data" "${WORK}/cache" \
    "${WORK}/runtime" "${WORK}/tmp"
chmod 700 "${WORK}" "${WORK}/runtime"
cleanup_outer() {
    rm -rf "${WORK}" 2>/dev/null || true
}
trap cleanup_outer EXIT INT TERM

TARGET_DIR="${CARGO_TARGET_DIR:-${REAL_HOME}/.cache/cargo-target/render-night}"
RUSTUP_HOME_DIR="${RUSTUP_HOME:-${REAL_HOME}/.rustup}"
CARGO_HOME_DIR="${CARGO_HOME:-${REAL_HOME}/.cargo}"

ENVV=(
    "PATH=${PATH}"
    "HOME=${WORK}/home"
    "XDG_CONFIG_HOME=${WORK}/config"
    "XDG_DATA_HOME=${WORK}/data"
    "XDG_CACHE_HOME=${WORK}/cache"
    "XDG_RUNTIME_DIR=${WORK}/runtime"
    "TMPDIR=${WORK}/tmp"
    "DISPLAY=${D}"
    "RN_TEST_DISPLAY=${D}"
    "RN_E2E_DISPLAY=${D}"
    "RN_TEST_MODE=1"
    "RN_AUDIO=off"
    "RN_POWER_DRYRUN=1"
    "RN_QUIET_INNER=1"
    "RN_QUIET_WORK=${WORK}"
    "CARGO_TARGET_DIR=${TARGET_DIR}"
    "RUSTUP_HOME=${RUSTUP_HOME_DIR}"
    "CARGO_HOME=${CARGO_HOME_DIR}"
    "CARGO_BUILD_JOBS=2"
    "RAYON_NUM_THREADS=2"
    "RUST_TEST_THREADS=2"
    "NEXTEST_TEST_THREADS=2"
)
# Optional values a caller may want to hand to the command under test.
for v in BUI_UI_SCALE RN_TEST_FILES RN_TEST_FOLDER RN_BLENDER_BIN RN_XVFB_DPI \
    RN_XVFB_SCREEN RN_MOCK_SCENARIO RUST_LOG RN_LOG_DIR TERM LANG LC_ALL \
    CARGO_INCREMENTAL; do
    if [ "${!v+x}" = x ]; then
        ENVV+=("${v}=${!v}")
    fi
done

INNER=(env -i "${ENVV[@]}" bash "${ROOT_DIR}/tools/quiet-run.sh" "$@")

set +e
if command -v systemd-run >/dev/null 2>&1 \
    && systemd-run --user --scope -p CPUQuota=200% -p MemoryHigh=6G -p MemoryMax=8G -- true >/dev/null 2>&1; then
    nice -n 19 ionice -c3 systemd-run --user --scope --quiet \
        -p CPUQuota=200% -p MemoryHigh=6G -p MemoryMax=8G -- \
        "${INNER[@]}"
    rc=$?
else
    nice -n 19 ionice -c3 bash -c 'ulimit -v 8388608 2>/dev/null || true; exec "$@"' _ "${INNER[@]}"
    rc=$?
fi
set -e

# Build disk guard, after.
"$ROOT_DIR/tools/disk-guard.sh" || true
exit "$rc"
