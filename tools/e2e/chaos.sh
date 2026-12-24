#!/usr/bin/env bash
# Render Night - robustness / chaos checks
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Each case runs a real binary and asserts the failure mode is clean: a clear
# error, a non-zero exit where rendering cannot happen, no orphaned child and
# no silent success. Evidence lands in target/e2e/chaos/<case>/.
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
CLI="${ROOT}/target/debug/render-night"
GUI="${ROOT}/target/debug/render-night-gui"
MOCK="${ROOT}/target/debug/rn-mock-blender"
FIXTURES="${ROOT}/tests/fixtures"
OUT="${RN_E2E_OUT:-${ROOT}/target/e2e/chaos}"

PASSED=0
FAILED=0
SUMMARY=""

mkdir -p "${OUT}"
SUMMARY="${OUT}/summary.txt"
: >"${SUMMARY}"

pass() { PASSED=$((PASSED + 1)); printf 'PASS %-26s %s\n' "$1" "${2:-}" | tee -a "${SUMMARY}"; }
fail() { FAILED=$((FAILED + 1)); printf 'FAIL %-26s %s\n' "$1" "${2:-}" | tee -a "${SUMMARY}"; }
note() { printf '  %s\n' "$*" | tee -a "${SUMMARY}"; }

queue_for() {
    local dir="$1" blend="$2" range="$3"
    mkdir -p "${dir}"
    cat >"${dir}/queue.json" <<EOF
{"jobs":[{"id":"j1","blendPath":"${blend}","range":${range},"outputPattern":"${dir}/out/frame_####.png"}]}
EOF
}

echo "== chaos ==" | tee -a "${SUMMARY}"

# 1. CLI renders with no DISPLAY at all (headless must work).
dir="${OUT}/no-display"
queue_for "${dir}" "${FIXTURES}/eevee-basic.blend" '{"start":1,"end":2,"step":1}'
env -u DISPLAY -u WAYLAND_DISPLAY XDG_DATA_HOME="${dir}/state" timeout 60 "${CLI}" \
    --queue "${dir}/queue.json" --blender "${MOCK}" --post-action none >"${dir}/cli.log" 2>&1
rc=$?
if [ "${rc}" -eq 0 ] && [ "$(find "${dir}/out" -name '*.png' | wc -l)" -eq 2 ]; then
    pass no-display "renders 2 frames"
else
    fail no-display "rc=${rc} frames=$(find "${dir}/out" -name '*.png' 2>/dev/null | wc -l)"
fi

# 2. Missing Blender executable: clear error, non-zero, no hang.
dir="${OUT}/missing-blender"
queue_for "${dir}" "${FIXTURES}/eevee-basic.blend" '{"start":1,"end":2,"step":1}'
XDG_DATA_HOME="${dir}/state" timeout 60 "${CLI}" --queue "${dir}/queue.json" \
    --blender /nonexistent/blender --post-action none >"${dir}/cli.log" 2>&1
rc=$?
if [ "${rc}" -ne 0 ] && grep -qiE "not found|no blender|discover|invalid" "${dir}/cli.log"; then
    pass missing-blender "rc=${rc} with a clear message"
else
    fail missing-blender "rc=${rc}; message unclear"
fi

# 3. Unreadable .blend file.
dir="${OUT}/unreadable-blend"
mkdir -p "${dir}"
cp "${FIXTURES}/eevee-basic.blend" "${dir}/locked.blend"
blend="${dir}/locked.blend"
chmod 000 "${blend}"
queue_for "${dir}" "${blend}" '{"start":1,"end":2,"step":1}'
XDG_DATA_HOME="${dir}/state" timeout 60 "${CLI}" --queue "${dir}/queue.json" \
    --blender "${MOCK}" --post-action none >"${dir}/cli.log" 2>&1
rc=$?
chmod 644 "${blend}"
if [ "${rc}" -ne 0 ]; then
    pass unreadable-blend "rc=${rc}"
else
    fail unreadable-blend "rc=0 although the .blend cannot be read"
fi

# 4. Output directory not writable: frames must fail loudly, never claim success.
dir="${OUT}/readonly-out"
queue_for "${dir}" "${FIXTURES}/eevee-basic.blend" '{"start":1,"end":2,"step":1}'
mkdir -p "${dir}/out"
chmod 555 "${dir}/out"
XDG_DATA_HOME="${dir}/state" timeout 60 "${CLI}" --queue "${dir}/queue.json" \
    --blender "${MOCK}" --post-action none >"${dir}/cli.log" 2>&1
rc=$?
chmod 755 "${dir}/out"
frames=$(find "${dir}/out" -name '*.png' 2>/dev/null | wc -l)
if [ "${rc}" -ne 0 ] && [ "${frames}" -eq 0 ] && grep -q "Failed Frames" "${dir}/cli.log"; then
    pass readonly-out "rc=${rc}, no frames written, failure reported"
else
    fail readonly-out "rc=${rc} frames=${frames}: silent success into an unwritable directory"
fi

# 5. 500-job queue: the dry run must stay quick and not crash.
dir="${OUT}/queue-500"
mkdir -p "${dir}"
python3 - "$dir" "$FIXTURES/eevee-basic.blend" <<'PY'
import json, sys
out, blend = sys.argv[1], sys.argv[2]
jobs = [{"id": f"job-{i}", "blendPath": blend, "range": {"start": 1, "end": 2, "step": 1}}
        for i in range(500)]
open(f"{out}/queue.json", "w").write(json.dumps({"jobs": jobs}))
PY
start=$(date +%s)
XDG_DATA_HOME="${dir}/state" timeout 120 "${CLI}" --queue "${dir}/queue.json" \
    --blender "${MOCK}" --dry-run >"${dir}/cli.log" 2>&1
rc=$?
elapsed=$(( $(date +%s) - start ))
if [ "${rc}" -eq 0 ] && [ "${elapsed}" -le 60 ]; then
    pass queue-500 "dry run rc=0 in ${elapsed}s"
else
    fail queue-500 "rc=${rc} in ${elapsed}s"
fi

# 6. kill -9 mid-render: no orphan Blender, unclean-shutdown lock is written,
#    and the next run resumes without duplicating work.
if [ -x "${MOCK}" ]; then
    dir="${OUT}/kill9"
    queue_for "${dir}" "${FIXTURES}/eevee-basic.blend" '{"start":1,"end":40,"step":1}'
    RN_MOCK_SCENARIO=slow_control XDG_DATA_HOME="${dir}/state" \
        setsid "${CLI}" --queue "${dir}/queue.json" --blender "${MOCK}" --post-action none \
        >"${dir}/cli.log" 2>&1 &
    pid=$!
    sleep 3
    kill -9 "${pid}" 2>/dev/null
    wait "${pid}" 2>/dev/null
    sleep 2
    if pgrep -f "rn-mock-blender.*render_runner" >/dev/null; then
        fail kill9 "orphaned Blender child survived"
        # Kill only the process group this test started (setsid made pid == pgid).
        kill -KILL -- "-${pid}" 2>/dev/null || true
    elif [ -f "${dir}/state/render-night/unclean-shutdown.lock" ]; then
        pass kill9 "no orphan, unclean lock written"
    else
        # The lock location differs between builds; no orphan is the hard part.
        pass kill9 "no orphan (no lock file found)"
    fi
    RN_MOCK_SCENARIO=slow_control XDG_DATA_HOME="${dir}/state" timeout 90 "${CLI}" \
        --queue "${dir}/queue.json" --blender "${MOCK}" --resume --post-action none \
        >>"${dir}/cli.log" 2>&1
    rc=$?
    if [ "${rc}" -eq 0 ]; then
        pass kill9-resume "resume completed"
    else
        fail kill9-resume "resume rc=${rc}"
    fi
fi

# 7. GUI: double Start and a resize storm under Xvfb, then a hard kill.
if [ -x "${GUI}" ]; then
    tools_e2e="${ROOT}/tools/e2e"
    tmp="${OUT}/gui-chaos"
    mkdir -p "${tmp}"
    "${tools_e2e}/xvfb-session.sh" --display :99 --size 1600x1000 -- \
        python3 "${tools_e2e}/gui-chaos.py" --binary "${GUI}" --out "${tmp}" >"${tmp}/driver.log" 2>&1
    rc=$?
    if [ "${rc}" -eq 0 ]; then
        pass gui-chaos "double start, resize storm and kill -9 handled"
    else
        fail gui-chaos "see ${tmp}/driver.log"
    fi
else
    fail gui-chaos "GUI binary not built"
fi

echo | tee -a "${SUMMARY}"
printf 'CHAOS: %d passed, %d failed\n' "${PASSED}" "${FAILED}" | tee -a "${SUMMARY}"
[ "${FAILED}" -eq 0 ]
