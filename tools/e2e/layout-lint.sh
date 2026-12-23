#!/usr/bin/env bash
# Render Night - run the layout lint matrix through the quiet harness.
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Usage:
#   tools/e2e/layout-lint.sh <binary> <out-dir> [reduced|full]
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
BIN="${1:-$ROOT/target/debug/render-night-gui}"
OUT="${2:-$ROOT/target/e2e/layout-lint}"
MATRIX="${3:-reduced}"

RN_POWER_DRYRUN=1 RN_AUDIO=off "$ROOT/tools/quiet-run.sh" \
    python3 "$ROOT/tools/e2e/layout-lint.py" \
    --binary "$BIN" --matrix "$MATRIX" --out "$OUT"
