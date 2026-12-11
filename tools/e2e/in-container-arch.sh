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

log "version provenance"
render-night --version | tee /out/version-cli.txt
render-night-gui --version | tee /out/version-gui.txt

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
trap 'kill "${OB_PID}" "${XVFB_PID}" 2>/dev/null || true' EXIT

log "GUI e2e against the installed package"
python3 /src/tools/e2e/gui-e2e.py \
    --mode e2e \
    --binary /usr/bin/render-night-gui \
    --mock-blender /mock/rn-mock-blender \
    --out /out/gui \
    2>&1 | tee /out/gui-e2e.log

log "PASS: Arch package on $(. /etc/os-release && echo "${PRETTY_NAME}")"
