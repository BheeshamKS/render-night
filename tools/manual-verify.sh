#!/usr/bin/env bash
# Level 9: real-hardware check for the Pop!_OS machine (GPU + audio).
# Run this on the desktop itself, not over ssh without a DISPLAY.
#
#   tools/manual-verify.sh
#
# It writes target/manual-verify/report-<date>.md plus logs and screenshots.
# Commit that report to mark EEVEE/Cycles/audio as VERIFIED: until a committed
# log exists, those claims stay UNVERIFIED in docs/test-report-*.md.
set -euo pipefail
cd "$(dirname "$0")/.."

OUT="target/manual-verify"
STAMP=$(date +%Y-%m-%d)
mkdir -p "$OUT"
REPORT="$OUT/report-$STAMP.md"
CLI="${CLI:-target/release/render-night}"
GUI="${GUI:-target/release/render-night-gui}"
BLENDER="${BLENDER:-$(command -v blender || echo /usr/bin/blender)}"

say() { echo "$*" | tee -a "$REPORT"; }
run() { # title command...
    local title=$1; shift
    local log="$OUT/$(echo "$title" | tr ' /' '__').log"
    if "$@" >"$log" 2>&1; then
        say "- PASS **$title** -> \`$log\`"
    else
        say "- FAIL **$title** (rc=$?) -> \`$log\`"
    fi
}

: >"$REPORT"
say "# Render Night manual verification — $STAMP"
say ""
say "Host: $(hostnamectl --static 2>/dev/null || hostname) — $(uname -sr)"
say "Blender: $BLENDER"
[ -x "$BLENDER" ] && say "Blender version: $("$BLENDER" --version 2>/dev/null | head -1)"
say "GPU: $(nvidia-smi --query-gpu=name,driver_version,memory.total --format=csv,noheader 2>/dev/null || echo 'nvidia-smi unavailable')"
say ""
say "## Automated checks"

run "doctor" "$CLI" --doctor
[ -x "$BLENDER" ] && run "real blender inspect" "$CLI" inspect tests/fixtures/eevee-basic.blend --blender "$BLENDER"

# One frame through the real Blender (EEVEE, whatever the fixture uses).
if [ -x "$BLENDER" ] && [ -x "$CLI" ]; then
    dir="$OUT/eevee"
    mkdir -p "$dir"
    python3 - "$dir" "$(realpath tests/fixtures/eevee-basic.blend)" <<'PY'
import json, sys
out, blend = sys.argv[1], sys.argv[2]
json.dump({"jobs": [{"id": "eevee", "blendPath": blend,
                     "range": {"start": 1, "end": 1, "step": 1},
                     "outputPattern": out + "/frame_####.png"}]},
          open(out + "/queue.json", "w"))
PY
    run "real blender EEVEE 1 frame" env XDG_DATA_HOME="$dir/state" "$CLI" \
        --queue "$dir/queue.json" --blender "$BLENDER" --post-action none
    ls -1 "$dir"/*.png 2>/dev/null | sed 's/^/  - /' >>"$REPORT" || say "  - no frame written"
fi

say ""
say "## Only a human at the machine can confirm"
say ""
say "1. Start the GUI with the real Blender: \`RN_BLENDER_BIN=$BLENDER $GUI\`"
say "2. Add \`tests/fixtures/eevee-basic.blend\`, start the queue, watch the device badge."
say "3. Confirm the completion sound plays and the notification appears."
say "4. Take a screenshot of the running queue and save it as \`$OUT/queue-running.png\`."
say ""
say "Then commit \`$OUT/\` so the claims in the test report link to evidence."

echo "report: $REPORT"
