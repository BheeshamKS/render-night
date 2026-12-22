#!/usr/bin/env bash
# Build the native Arch package (render-night-<version>-1-x86_64.pkg.tar.zst)
# from this checkout. Used by CI and by Arch/CachyOS users.
#
# makepkg refuses to run as root, so run this as your normal user.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
ARCH_DIR="${ROOT_DIR}/packaging/arch"
cd "$ROOT_DIR"

VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
if [ -z "${VERSION}" ]; then
    echo "build-arch-package: could not determine version" >&2
    exit 1
fi
# pacman versions may not contain a hyphen.
PKGVER="${VERSION//-/_}"
TARBALL="render-night-${PKGVER}.tar.gz"

PKGBUILD_VER="$(sed -n 's/^pkgver=//p' "${ARCH_DIR}/PKGBUILD")"
if [ "${PKGBUILD_VER}" != "${PKGVER}" ]; then
    echo "build-arch-package: PKGBUILD pkgver=${PKGBUILD_VER} but Cargo.toml gives ${PKGVER}" >&2
    exit 1
fi

if ! command -v makepkg >/dev/null 2>&1; then
    echo "build-arch-package: makepkg not found; install base-devel" >&2
    exit 1
fi
if [ "$(id -u)" -eq 0 ]; then
    echo "build-arch-package: makepkg refuses to run as root; use a normal user" >&2
    exit 1
fi

# Use the version of the source that is committed, so the package reports the
# same git SHA as the resulting binary.
rm -f "${ARCH_DIR}/${TARBALL}"
git archive --format=tar.gz --prefix="render-night-${PKGVER}/" \
    -o "${ARCH_DIR}/${TARBALL}" HEAD
trap 'rm -f "${ARCH_DIR}/${TARBALL}"' EXIT
# git archive only adds the current directory when run from a subdirectory.
# Read the listing first: `grep -q` closes the pipe early, and with pipefail tar
# then fails with SIGPIPE even when the file is there.
LISTING="$(tar tzf "${ARCH_DIR}/${TARBALL}")"
if ! grep -qxF "render-night-${PKGVER}/Cargo.toml" <<<"${LISTING}"; then
    echo "build-arch-package: the source tarball has no Cargo.toml (run from the repo root)" >&2
    exit 1
fi

# The tarball has no .git, so tell build.rs which commit it is building.
SHA="$(git rev-parse --short HEAD)"
echo "build-arch-package: building ${VERSION} at commit ${SHA}"

# Keep srcdir/pkgdir and the Cargo build under target/ so the checkout stays clean.
(
    cd "${ARCH_DIR}"
    PKGDEST="${ROOT_DIR}/target/arch" \
        BUILDDIR="${ROOT_DIR}/target/arch-build" \
        RN_GIT_SHA="${SHA}" \
        makepkg --noconfirm --cleanbuild --force
)

echo "build-arch-package: wrote $(ls "${ROOT_DIR}"/target/arch/render-night-*.pkg.tar.zst)"
