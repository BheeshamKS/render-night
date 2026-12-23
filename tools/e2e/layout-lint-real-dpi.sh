#!/usr/bin/env bash
# Render Night - real-window layout lint at each Xft.dpi on private Xvfb.
# SPDX-License-Identifier: GPL-3.0-or-later
#
# The normal GUI window is opened on a private Xvfb (never the user's
# session), resized per matrix size, and the real BUI scale comes from
# Xft.dpi (96/120/144/192 = scale 1.0/1.25/1.5/2.0).
#
# Usage:
#   tools/e2e/layout-lint-real-dpi.sh <binary> <out-dir> [reduced|full]
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
BIN="${1:-$ROOT/target/debug/render-night-gui}"
OUT="${2:-$ROOT/target/e2e/layout-lint-real}"
MATRIX="${3:-reduced}"
rc=0

for dpi in 96 120 144 192; do
    if ! RN_POWER_DRYRUN=1 RN_AUDIO=off RN_XVFB_DPI="$dpi" "$ROOT/tools/quiet-run.sh" \
        python3 "$ROOT/tools/e2e/layout-lint.py" \
        --binary "$BIN" --matrix "$MATRIX" --real --timeout 900 \
        --dpi-tag "$dpi" --out "$OUT/dpi$dpi"; then
        rc=1
    fi
done
exit "$rc"
