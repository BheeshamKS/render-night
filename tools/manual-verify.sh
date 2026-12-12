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

# F3: the default output pattern must expand in Rust before Blender 5 sees it.
# These are the exact commands for a CachyOS machine with Blender 5.3.0.
say ""
say "## F3: default output pattern on real Blender"
say ""
say "Run these by hand if the automated part below fails:"
say ""
say '```'
say "blender -b --factory-startup -P tools/make-test-blend.py -- /tmp/f3/eevee.blend --eevee --frame-start 1 --frame-end 3"
say "printf '%s' '{\"jobs\":[{\"id\":\"f3\",\"blendPath\":\"/tmp/f3/eevee.blend\",\"range\":{\"start\":1,\"end\":3,\"step\":1},\"outputPattern\":\"{scene}_{camera}_####.png\"}]}' > /tmp/f3/queue.json"
say "target/release/render-night --queue /tmp/f3/queue.json --blender /usr/bin/blender"
say "ls /tmp/f3/Scene_Camera_000*.png   # three files, no Blender 'Unknown variable' error"
say '```'
say ""
if [ -x "$BLENDER" ] && [ -x "$CLI" ]; then
    dir="$OUT/f3-default-pattern"
    mkdir -p "$dir"
    "$BLENDER" -b --factory-startup -P tools/make-test-blend.py -- \
        "$dir/f3.blend" --eevee --frame-start 1 --frame-end 3 >"$dir/make.log" 2>&1 || true
    python3 - "$dir" <<'PY'
import json, sys
out = sys.argv[1]
json.dump({"jobs": [{"id": "f3", "blendPath": out + "/f3.blend",
                     "range": {"start": 1, "end": 3, "step": 1},
                     "outputPattern": "{scene}_{camera}_####.png"}]},
          open(out + "/queue.json", "w"))
PY
    if [ -f "$dir/f3.blend" ]; then
        run "F3 default pattern 3 frames" env XDG_DATA_HOME="$dir/state" "$CLI" \
            --queue "$dir/queue.json" --blender "$BLENDER" --post-action none
        ls -1 "$dir"/Scene_Camera_*.png 2>/dev/null | sed 's/^/  - /' >>"$REPORT" || say "  - no frame written"
    else
        say "- SKIP **F3 default pattern** (fixture not created)"
    fi
fi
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
