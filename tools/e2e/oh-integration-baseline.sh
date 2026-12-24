#!/usr/bin/env bash
# Render Night - regenerate the overhaul visual baselines and keep evidence.
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Runs the canonical GUI capture in baseline mode through the quiet harness,
# copies every baseline for all sizes, then saves the 1280x800 shots that show
# the overhaul UI as evidence.
#
# Usage:
#   tools/e2e/oh-integration-baseline.sh [binary] [out-dir] [evidence-dir]
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
BIN="${1:-$ROOT/target/debug/render-night-gui}"
OUT="${2:-$ROOT/target/e2e/oh-integration}"
EVID="${3:-$ROOT/docs/evidence/oh-integration}"

RN_POWER_DRYRUN=1 RN_AUDIO=off "$ROOT/tools/quiet-run.sh" \
    python3 "$ROOT/tools/e2e/gui-e2e.py" \
    --mode baseline --binary "$BIN" --out "$OUT" \
    --baseline "$ROOT/tests/visual/baseline"

mkdir -p "$EVID"
for name in queue tools viewer-player viewer-grade export-modal; do
    cp "$OUT/1280x800/$name-1280x800.png" "$EVID/"
done
echo "evidence written to $EVID"
