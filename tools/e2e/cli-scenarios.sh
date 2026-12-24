#!/usr/bin/env bash
# Render Night - black-box CLI scenarios against rn-mock-blender
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Every case runs the real CLI binary with the mock Blender and asserts on the
# exit code, the rendered frames on disk and the console log. One subdirectory
# per case holds the log, the queue file and the frames as evidence.
#
# Usage: tools/e2e/cli-scenarios.sh [--only NAME]
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
CLI="${ROOT}/target/debug/render-night"
MOCK="${ROOT}/target/debug/rn-mock-blender"
FIXTURES="${ROOT}/tests/fixtures"
OUT="${RN_E2E_OUT:-${ROOT}/target/e2e/cli}"
ONLY=""

while [ $# -gt 0 ]; do
    case "$1" in
        --only) ONLY="$2"; shift 2 ;;
        *) echo "unknown argument: $1" >&2; exit 2 ;;
    esac
done

if [ ! -x "${CLI}" ]; then
    echo "missing ${CLI}; run: cargo build -p rn-cli -p rn-mock-blender" >&2
    exit 2
fi
if [ ! -x "${MOCK}" ]; then
    echo "missing ${MOCK}; run: cargo build -p rn-mock-blender" >&2
    exit 2
fi

PASSED=0
FAILED=0
FAILED_NAMES=()
SUMMARY="${OUT}/summary.txt"
rm -rf "${OUT}"
mkdir -p "${OUT}"
: >"${SUMMARY}"

# write_queue <dir> <blend> <range-json> <extra-job-json>
write_queue() {
    local dir="$1" blend="$2" range="$3" extra="${4:-}"
    [ -n "${extra}" ] && extra=",${extra}"
    cat >"${dir}/queue.json" <<EOF
{"jobs":[{"id":"j1","blendPath":"${blend}","range":${range},"outputPattern":"${dir}/out/frame_####.png"${extra}}]}
EOF
}

# run_case <name> <scenario> <blend> <range> <extra-job-json> <expected: ok|fail>
run_case() {
    local name="$1" scenario="$2" blend="$3" range="$4" extra="${5:-}" expect="$6"
    if [ -n "${ONLY}" ] && [ "${ONLY}" != "${name}" ]; then
        return 0
    fi
    local dir="${OUT}/${name}"
    mkdir -p "${dir}"
    write_queue "${dir}" "${blend}" "${range}" "${extra}"
    local start end elapsed rc
    start=$(date +%s)
    XDG_DATA_HOME="${dir}/state/data" \
    XDG_CONFIG_HOME="${dir}/state/config" \
    XDG_CACHE_HOME="${dir}/state/cache" \
    RN_MOCK_SCENARIO="${scenario}" timeout 180 "${CLI}" \
        --queue "${dir}/queue.json" \
        --blender "${MOCK}" \
        --post-action none >"${dir}/cli.log" 2>&1
    rc=$?
    end=$(date +%s)
    elapsed=$((end - start))

    local ok=1 reason=""
    if [ "${expect}" = "ok" ] && [ "${rc}" -ne 0 ]; then
        ok=0; reason="expected exit 0, got ${rc}"
    elif [ "${expect}" = "fail" ] && [ "${rc}" -eq 0 ]; then
        ok=0; reason="expected non-zero exit, got 0"
    fi

    if [ "${ok}" -eq 1 ]; then
        PASSED=$((PASSED + 1))
        printf 'PASS %-22s rc=%s %ss\n' "${name}" "${rc}" "${elapsed}" | tee -a "${SUMMARY}"
    else
        FAILED=$((FAILED + 1))
        FAILED_NAMES+=("${name}")
        printf 'FAIL %-22s %s (log: %s)\n' "${name}" "${reason}" "${dir}/cli.log" | tee -a "${SUMMARY}"
    fi
}

# expect_pattern <dir> <grep-ere> <label>
expect_pattern() {
    local dir="$1" pattern="$2" label="$3"
    if grep -Eqi -- "${pattern}" "${dir}/cli.log"; then
        echo "  ok: ${label}" | tee -a "${SUMMARY}"
    else
        echo "  FAIL: ${label} (pattern ${pattern} not found)" | tee -a "${SUMMARY}"
        FAILED=$((FAILED + 1))
    fi
}

# expect_frames <dir> <count> <label> [assume-yes]
expect_frames() {
    local dir="$1" want="$2" label="$3"
    local got
    got=$(find "${dir}/out" -name 'frame_*.png' 2>/dev/null | wc -l | tr -d ' ')
    if [ "${got}" -eq "${want}" ]; then
        echo "  ok: ${label} (${got} frames)" | tee -a "${SUMMARY}"
    else
        echo "  FAIL: ${label} (wanted ${want} frames, found ${got})" | tee -a "${SUMMARY}"
        FAILED=$((FAILED + 1))
    fi
}

expect_frame_png() {
    local dir="$1" frame="$2"
    local f
    f=$(find "${dir}/out" -name "frame_${frame}.png" 2>/dev/null | head -1)
    if [ -n "${f}" ] && [ "$(head -c 4 "${f}" | xxd -p)" = "89504e47" ]; then
        echo "  ok: frame ${frame} is a PNG" | tee -a "${SUMMARY}"
    else
        echo "  FAIL: frame ${frame} missing or not a PNG" | tee -a "${SUMMARY}"
        FAILED=$((FAILED + 1))
    fi
}

expect_no_frame() {
    local dir="$1" frame="$2"
    if find "${dir}/out" -name "frame_${frame}.png" 2>/dev/null | grep -q .; then
        echo "  FAIL: frame ${frame} must not exist" | tee -a "${SUMMARY}"
        FAILED=$((FAILED + 1))
    else
        echo "  ok: frame ${frame} absent" | tee -a "${SUMMARY}"
    fi
}

BASIC="${FIXTURES}/eevee-basic.blend"

echo "== CLI scenarios ==" | tee -a "${SUMMARY}"

# 1. Normal render.
run_case normal normal "${BASIC}" '{"start":1,"end":3,"step":1}' "" ok
expect_frames "${OUT}/normal" 3 "normal render writes every frame"
expect_frame_png "${OUT}/normal" 0003

# 2. Crash at frame 114: the recovery policy retries, then skips 114 and
# continues, so every other frame lands and the job still reports failure.
run_case crash114 crash_114 "${BASIC}" '{"start":110,"end":116,"step":1}' "" fail
expect_frames "${OUT}/crash114" 6 "every frame except the crashed one renders"
expect_no_frame "${OUT}/crash114" 0114
expect_pattern "${OUT}/crash114" "out of memory|failed" "crash is reported"

# 3. GPU OOM with retry-then-CPU-fallback: the run recovers and completes.
run_case gpu_oom gpu_oom "${BASIC}" '{"start":113,"end":116,"step":1}' \
    '"crashPolicy":"retry_then_cpu_fallback"' ok
expect_pattern "${OUT}/gpu_oom" "cpu|fallback|failed" "OOM is reported"
if find "${OUT}/gpu_oom/out" -name 'frame_0115.png' -o -name 'frame_0116.png' 2>/dev/null | grep -q .; then
    echo "  ok: frames after the OOM were rendered" | tee -a "${SUMMARY}"
else
    echo "  FAIL: no frame after the OOM was rendered" | tee -a "${SUMMARY}"
    FAILED=$((FAILED + 1))
fi

# 4. Slow render stopped by SIGTERM: the CLI exits promptly and leaves no mock behind.
if [ -z "${ONLY}" ] || [ "${ONLY}" = "sigterm" ]; then
    dir="${OUT}/sigterm"
    mkdir -p "${dir}"
    write_queue "${dir}" "${BASIC}" '{"start":1,"end":50,"step":1}' ""
    # setsid gives the CLI its own process group so the test can clean up only
    # the children it started (pid == pgid).
    RN_MOCK_SCENARIO=slow_control setsid "${CLI}" --queue "${dir}/queue.json" \
        --blender "${MOCK}" --post-action none >"${dir}/cli.log" 2>&1 &
    cli_pid=$!
    sleep 3
    kill -TERM "${cli_pid}" 2>/dev/null
    t0=$(date +%s)
    wait "${cli_pid}" 2>/dev/null
    rc=$?
    elapsed=$(( $(date +%s) - t0 ))
    if [ "${elapsed}" -le 15 ] && [ "${rc}" -ne 0 ]; then
        PASSED=$((PASSED + 1))
        printf 'PASS %-22s rc=%s %ss\n' "sigterm" "${rc}" "${elapsed}" | tee -a "${SUMMARY}"
    else
        FAILED=$((FAILED + 1)); FAILED_NAMES+=(sigterm)
        printf 'FAIL %-22s rc=%s after %ss\n' "sigterm" "${rc}" "${elapsed}" | tee -a "${SUMMARY}"
    fi
    sleep 1
    if pgrep -f "rn-mock-blender.*--python.*render_runner" >/dev/null; then
        echo "  FAIL: mock Blender child survived the SIGTERM" | tee -a "${SUMMARY}"
        FAILED=$((FAILED + 1))
        kill -KILL -- "-${cli_pid}" 2>/dev/null || true
    else
        echo "  ok: no orphaned Blender child" | tee -a "${SUMMARY}"
    fi
fi

# 5. Missing texture asset: pre-flight must report it before any frame.
run_case missing_assets missing_assets "${FIXTURES}/eevee-missing-used-texture.blend" \
    '{"start":1,"end":2,"step":1}' "" ok
expect_pattern "${OUT}/missing_assets" "missing|warning|blocking" "missing asset is reported"

# 6-7. Inspect failures use the `inspect` subcommand (queue runs never inspect).
run_inspect_case() {
    local name="$1" scenario="$2" blend="$3" expect="$4" pattern="$5"
    if [ -n "${ONLY}" ] && [ "${ONLY}" != "${name}" ]; then
        return 0
    fi
    local dir="${OUT}/${name}"
    mkdir -p "${dir}"
    local start elapsed rc
    start=$(date +%s)
    XDG_DATA_HOME="${dir}/state/data" \
    XDG_CONFIG_HOME="${dir}/state/config" \
    RN_MOCK_SCENARIO="${scenario}" timeout 120 "${CLI}" inspect "${blend}" \
        --blender "${MOCK}" >"${dir}/cli.log" 2>&1
    rc=$?
    elapsed=$(( $(date +%s) - start ))
    local ok=1
    if [ "${expect}" = "ok" ] && [ "${rc}" -ne 0 ]; then ok=0; fi
    if [ "${expect}" = "fail" ] && [ "${rc}" -eq 0 ]; then ok=0; fi
    if [ "${ok}" -eq 1 ]; then
        PASSED=$((PASSED + 1))
        printf 'PASS %-22s rc=%s %ss\n' "${name}" "${rc}" "${elapsed}" | tee -a "${SUMMARY}"
    else
        FAILED=$((FAILED + 1)); FAILED_NAMES+=("${name}")
        printf 'FAIL %-22s rc=%s\n' "${name}" "${rc}" | tee -a "${SUMMARY}"
    fi
    expect_pattern "${dir}" "${pattern}" "${name} message"
}

run_inspect_case inspect_crash inspect_failure "${FIXTURES}/inspect-crash.blend" fail "inspect|error|failed"
run_inspect_case inspect_timeout inspect_hang "${BASIC}" fail "timed out|timeout"
run_inspect_case partial_inspect partial_inspect "${BASIC}" fail "json|parse|inspect|error"

# 8. Huge stdout flood: the summary must still count the frames it rendered.
run_case huge_stdout huge_stdout "${BASIC}" '{"start":1,"end":3,"step":1}' "" ok
expect_frames "${OUT}/huge_stdout" 3 "frames still render under a stdout flood"
expect_pattern "${OUT}/huge_stdout" "Completed Frames:\s*3" "summary counts all frames after the flood"

# 9. Non-UTF-8 stdout bytes.
run_case non_utf8 non_utf8 "${BASIC}" '{"start":1,"end":3,"step":1}' "" ok
expect_frames "${OUT}/non_utf8" 3 "frames still render with invalid UTF-8 stdout"

# 11. Spaces and non-ASCII (Urdu, CJK, emoji) in the path.
if [ -z "${ONLY}" ] || [ "${ONLY}" = "unicode_paths" ]; then
    dir="${OUT}/unicode_paths"
    mkdir -p "${dir}/مثال 场景 🎬"
    cp "${BASIC}" "${dir}/مثال 场景 🎬/صحنه.blend"
    write_queue "${dir}" "${dir}/مثال 场景 🎬/صحنه.blend" '{"start":1,"end":2,"step":1}' ""
    XDG_DATA_HOME="${dir}/state/data" XDG_CONFIG_HOME="${dir}/state/config" \
    RN_MOCK_SCENARIO=normal timeout 120 "${CLI}" --queue "${dir}/queue.json" \
        --blender "${MOCK}" --post-action none >"${dir}/cli.log" 2>&1
    rc=$?
    got=$(find "${dir}/out" -name 'frame_*.png' 2>/dev/null | wc -l | tr -d ' ')
    if [ "${rc}" -eq 0 ] && [ "${got}" -eq 2 ]; then
        PASSED=$((PASSED + 1))
        printf 'PASS %-22s rc=0 2 frames\n' "unicode_paths" | tee -a "${SUMMARY}"
    else
        FAILED=$((FAILED + 1)); FAILED_NAMES+=(unicode_paths)
        printf 'FAIL %-22s rc=%s frames=%s\n' "unicode_paths" "${rc}" "${got}" | tee -a "${SUMMARY}"
    fi
fi

echo | tee -a "${SUMMARY}"
printf 'CLI SCENARIOS: %d passed, %d failed\n' "${PASSED}" "${FAILED}" | tee -a "${SUMMARY}"
if [ "${FAILED}" -ne 0 ]; then
    printf 'failed: %s\n' "${FAILED_NAMES[*]}" | tee -a "${SUMMARY}"
    exit 1
fi
exit 0
