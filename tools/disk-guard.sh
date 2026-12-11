#!/usr/bin/env bash
# Render Night - build disk guard.
#
# Run before and after every long job (full test run, fuzz, coverage,
# packaging). It prints the size of each build directory and fails when free
# space on the build disk is under 15 GB or the target directory is over 12 GB.
#
# Override the limits with RN_MIN_FREE_GB / RN_MAX_TARGET_GB.
# Override the build directory with CARGO_TARGET_DIR (default: ./target).
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TARGET_DIR="${CARGO_TARGET_DIR:-${ROOT_DIR}/target}"
FUZZ_TARGET="${ROOT_DIR}/fuzz/target"
MIN_FREE_GB="${RN_MIN_FREE_GB:-15}"
MAX_TARGET_GB="${RN_MAX_TARGET_GB:-12}"

size_bytes() {
    local bytes=""
    if [ -e "$1" ]; then
        # A broken or unreadable entry must not abort the guard: du exits
        # non-zero but still prints the total it could measure.
        bytes="$({ du -sb "$1" 2>/dev/null || true; } | cut -f1)"
    fi
    echo "${bytes:-0}"
}

human() {
    local bytes="$1"
    awk -v b="${bytes}" 'BEGIN { printf "%.1f GB", b / 1024 / 1024 / 1024 }'
}

echo "== Render Night disk guard =="

TARGET_BYTES="$(size_bytes "${TARGET_DIR}")"
echo "target dir:     ${TARGET_DIR} = $(human "${TARGET_BYTES}")"

if [ -d "${TARGET_DIR}" ]; then
    { du -sh "${TARGET_DIR}"/* 2>/dev/null || true; } | sort -h | tail -10 | sed 's/^/  /'
fi

FUZZ_BYTES=0
if [ -d "${FUZZ_TARGET}" ]; then
    FUZZ_BYTES="$(size_bytes "${FUZZ_TARGET}")"
    echo "fuzz/target:    $(human "${FUZZ_BYTES}")"
fi

if [ -d "$HOME/.cargo/registry" ]; then
    REGISTRY_BYTES="$(size_bytes "$HOME/.cargo/registry")"
    echo "cargo registry: $(human "${REGISTRY_BYTES}")"
fi

FREE_KB="$(df -Pk "${TARGET_DIR}" 2>/dev/null | awk 'NR==2 {print $4}')"
if [ -z "${FREE_KB}" ]; then
    FREE_KB="$(df -Pk "${ROOT_DIR}" | awk 'NR==2 {print $4}')"
fi
FREE_GB=$((FREE_KB / 1024 / 1024))
echo "free space:     ${FREE_GB} GB (minimum ${MIN_FREE_GB} GB)"

STATUS=0
TARGET_GB=$((TARGET_BYTES / 1024 / 1024 / 1024))
if [ "${TARGET_GB}" -ge "${MAX_TARGET_GB}" ]; then
    echo "FAIL: target dir is ${TARGET_GB} GB, limit is ${MAX_TARGET_GB} GB" >&2
    echo "      Run: cargo sweep --time 3   (or: cargo clean)" >&2
    STATUS=1
fi
if [ "${FREE_GB}" -lt "${MIN_FREE_GB}" ]; then
    echo "FAIL: only ${FREE_GB} GB free, minimum is ${MIN_FREE_GB} GB" >&2
    STATUS=1
fi

if command -v cargo-sweep >/dev/null 2>&1; then
    echo "tip: cargo sweep --time 3 removes artifacts older than 3 days"
else
    echo "tip: install cargo-sweep (cargo install cargo-sweep) for stale-artifact cleanup"
fi

if [ "${STATUS}" -eq 0 ]; then
    echo "OK"
fi
exit "${STATUS}"
