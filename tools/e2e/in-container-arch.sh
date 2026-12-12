#!/usr/bin/env bash
# Runs inside the clean Arch container. Installs the built package with
# pacman -U, checks --doctor, then drives the installed GUI under Xvfb.
#
# Mounts:
#   /dist  read-only  the .pkg.tar.zst
#   /src   read-only  the checkout (fixtures and gui-e2e.py)
#   /mock  read-only  a prebuilt rn-mock-blender binary
#   /out   writable   logs and screenshots
set -euo pipefail

PKG="$(ls /dist/*.pkg.tar.zst | head -1)"
[ -n "${PKG}" ] || { echo "no .pkg.tar.zst in /dist" >&2; exit 1; }
mkdir -p /out

log() { printf '\n=== %s ===\n' "$*"; }

log "container: $(. /etc/os-release && echo "${PRETTY_NAME}")"
uname -m

log "installing ${PKG}"
pacman -U --noconfirm --needed "${PKG}" 2>&1 | tee /out/install.log

log "package metadata"
pacman -Qip "${PKG}" | tee /out/pkg-info.txt
pacman -Qip render-night | tee /out/pkg-info-installed.txt
pacman -Qlp "${PKG}" | tee /out/pkg-files.txt

log "namcap"
pacman -S --noconfirm --needed namcap >/dev/null 2>&1 || true
namcap "${PKG}" 2>&1 | tee /out/namcap.txt || true

log "version provenance"
render-night --version | tee /out/version-cli.txt
render-night-gui --version | tee /out/version-gui.txt
VER="$(sed -n 's/^[^0-9]*\([0-9][^ ]*\).*/\1/p' /out/version-cli.txt | head -1)"
echo "binary version: ${VER}"
if [ -n "${EXPECTED_SHA:-}" ]; then
    grep -q "${EXPECTED_SHA}" /out/version-cli.txt \
        || { echo "FAIL: render-night --version does not report sha ${EXPECTED_SHA}" >&2; exit 1; }
    grep -q "${EXPECTED_SHA}" /out/version-gui.txt \
        || { echo "FAIL: render-night-gui --version does not report sha ${EXPECTED_SHA}" >&2; exit 1; }
    echo "package and binaries report sha ${EXPECTED_SHA}"
fi
for path in /usr/bin/render-night /usr/bin/render-night-gui \
    /usr/share/render-night/python/inspect_blend.py \
    /usr/share/render-night/python/render_runner.py \
    /usr/share/render-night/sounds/todung.wav \
    /usr/share/applications/render-night.desktop \
    /usr/share/icons/hicolor/256x256/apps/render-night.png; do
    [ -e "${path}" ] || { echo "FAIL: installed package is missing ${path}" >&2; exit 1; }
done

echo "installed payload OK"

log "doctor"
render-night --doctor 2>&1 | tee /out/doctor.txt
if ! grep -q "Audio Backend:" /out/doctor.txt; then
    echo "FAIL: --doctor does not report the audio backend" >&2
    exit 1
fi

log "starting X"
Xvfb :99 -screen 0 1600x1000x24 >/out/xvfb.log 2>&1 &
XVFB_PID=$!
export DISPLAY=:99
sleep 1
openbox >/out/openbox.log 2>&1 &
OB_PID=$!
sleep 1
trap 'kill "${OB_PID}" "${XVFB_PID}" 2>/dev/null || true; chown -R "${HOST_UID:-0}:${HOST_GID:-0}" /out 2>/dev/null || true' EXIT

REPEAT="${E2E_REPEAT:-1}"
PASSED=0
FAILED=0
for i in $(seq 1 "${REPEAT}"); do
    log "GUI e2e against the installed package: run ${i}/${REPEAT}"
    if python3 /src/tools/e2e/gui-e2e.py \
        --mode e2e \
        --binary /usr/bin/render-night-gui \
        --mock-blender /mock/rn-mock-blender \
        --out "/out/gui/run-${i}" \
        2>&1 | tee "/out/gui-e2e-${i}.log"; then
        PASSED=$((PASSED + 1))
        echo "GUI E2E run ${i}/${REPEAT}: PASS"
    else
        FAILED=$((FAILED + 1))
        echo "GUI E2E run ${i}/${REPEAT}: FAIL"
    fi
done
printf 'GUI E2E repeat: %d/%d passed, %d failed\n' "${PASSED}" "${REPEAT}" "${FAILED}" \
    | tee /out/gui-e2e-summary.txt
[ "${FAILED}" -eq 0 ] || { echo "FAIL: ${FAILED} of ${REPEAT} GUI e2e runs failed" >&2; exit 1; }

log "PASS: Arch package on $(. /etc/os-release && echo "${PRETTY_NAME}") ($([ -n "${EXPECTED_SHA:-}" ] && echo "sha ${EXPECTED_SHA}"))"
