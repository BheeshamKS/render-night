#!/usr/bin/env bash
# Verify a built Arch package: filename version, metadata, payload, and that
# the packaged binaries report the workspace version and the commit SHA.
#
# Usage: packaging/arch/verify-arch-package.sh target/arch/render-night-*.pkg.tar.zst
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT_DIR"

PKG="${1:?usage: verify-arch-package.sh <render-night-*.pkg.tar.zst>}"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
PKGVER="${VERSION//-/_}"
SHA="${RN_EXPECTED_SHA:-$(git rev-parse --short HEAD 2>/dev/null || true)}"
if [ -z "${SHA}" ]; then
    echo "verify-arch-package: cannot read the commit SHA (git says no; pass RN_EXPECTED_SHA)" >&2
    exit 1
fi

TMP="$(mktemp -d)"
trap 'rm -rf "${TMP}"' EXIT

fail() {
    echo "verify-arch-package: FAIL: $*" >&2
    exit 1
}

[ -f "${PKG}" ] || fail "missing package: ${PKG}"

case "$(basename "${PKG}")" in
    render-night-"${PKGVER}"-1-x86_64.pkg.tar.zst) : ;;
    *) fail "package filename does not match version: $(basename "${PKG}")" ;;
esac

echo "verify-arch-package: version=${VERSION} pkgver=${PKGVER} sha=${SHA}"

tar -xf "${PKG}" -C "${TMP}" .PKGINFO

grep -q "^pkgname = render-night$" "${TMP}/.PKGINFO" \
    || fail ".PKGINFO pkgname is not render-night"
grep -q "^pkgver = ${PKGVER}-[0-9]" "${TMP}/.PKGINFO" \
    || fail ".PKGINFO pkgver does not start with ${PKGVER}"

for dep in libx11 alsa-lib libgl; do
    grep -q "^depend = ${dep}$" "${TMP}/.PKGINFO" \
        || fail ".PKGINFO is missing dependency ${dep}"
done
for dep in zenity kdialog xdg-desktop-portal ffmpeg pipewire-alsa blender; do
    grep -q "^optdepend = ${dep}" "${TMP}/.PKGINFO" \
        || fail ".PKGINFO is missing optdepend ${dep}"
done

CONTENTS="$(tar -tf "${PKG}")"
for path in \
    "usr/bin/render-night" \
    "usr/bin/render-night-gui" \
    "usr/share/render-night/python/inspect_blend.py" \
    "usr/share/render-night/python/render_runner.py" \
    "usr/share/render-night/sounds/todung.wav" \
    "usr/share/applications/render-night.desktop" \
    "usr/share/icons/hicolor/256x256/apps/render-night.png"; do
    case "${CONTENTS}" in
        *"${path}"*) : ;;
        *) fail "package payload is missing ${path}" ;;
    esac
done

tar -xf "${PKG}" -C "${TMP}"

for binary in render-night render-night-gui; do
    out="$(env -i HOME="${TMP}/home" PATH=/usr/bin:/bin "${TMP}/usr/bin/${binary}" --version)" \
        || fail "${binary} --version failed"
    echo "verify-arch-package: ${binary} -> ${out}"
    case "${out}" in
        *"${VERSION}"*) : ;;
        *) fail "${binary} does not report ${VERSION}" ;;
    esac
    case "${out}" in
        *"${SHA}"*) : ;;
        *) fail "${binary} does not report sha ${SHA}" ;;
    esac
done

echo "verify-arch-package: OK"
