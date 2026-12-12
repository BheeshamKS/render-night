#!/usr/bin/env bash
# Install and drive the Arch package inside a clean Arch container.
#
# Usage: tools/e2e/run-arch-container.sh
#
# Expects:
#   arch-dist/render-night-*.pkg.tar.zst   (from build-arch-package.sh)
#   target/debug/rn-mock-blender           (cargo build -p rn-mock-blender)
#
# Environment:
#   E2E_REPEAT     how many GUI e2e runs to do in a row (default 1)
#   EXPECTED_SHA   the commit the package must report (default: not checked)
#
# Writes logs and screenshots to ./e2e-output. Nothing is installed on the host.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT_DIR"

[ -d arch-dist ] || { echo "run-arch-container: ./arch-dist is missing (download the package first)" >&2; exit 2; }
MOCK="${ROOT_DIR}/target/debug/rn-mock-blender"
[ -x "$MOCK" ] || { echo "run-arch-container: build the mock first: cargo build -p rn-mock-blender" >&2; exit 2; }

mkdir -p e2e-output
OUT_ABS="$(cd e2e-output && pwd)"
DIST_ABS="$(cd arch-dist && pwd)"

docker build -t rn-e2e:arch -f tools/e2e/Dockerfile.arch tools/e2e

# pacman -U needs root inside the container. The script chowns /out back to
# the caller at the end, so the uploaded evidence is still readable.
docker run --rm --init \
    -e HOME=/tmp \
    -e HOST_UID="$(id -u)" \
    -e HOST_GID="$(id -g)" \
    -e E2E_REPEAT="${E2E_REPEAT:-1}" \
    -e EXPECTED_SHA="${EXPECTED_SHA:-}" \
    -v "${DIST_ABS}:/dist:ro" \
    -v "${ROOT_DIR}:/src:ro" \
    -v "${MOCK}:/mock/rn-mock-blender:ro" \
    -v "${OUT_ABS}:/out" \
    rn-e2e:arch \
    /bin/bash /src/tools/e2e/in-container-arch.sh
