# Release Guide & Packaging Verification

This document describes the release workflow, the artifacts each platform
produces, and the smoke tests for the current Rust workspace.

Current workspace version: `0.1.0-alpha.7` ([Cargo.toml](../Cargo.toml)).
Packaging is done by shell scripts in `packaging/`; there is no npm or
electron-builder step.

---

## 1. Distribution Targets

`.github/workflows/release.yml` builds these artifacts:

| Platform | Format / target | Runner | Output file |
| --- | --- | --- | --- |
| Windows | NSIS installer | `windows-latest` | `render-night-<version>-windows-x64-setup.exe` |
| Windows | Portable ZIP | `windows-latest` | `render-night-<version>-windows-x64-portable.zip` |
| Linux | Debian package | `ubuntu-22.04` | `render-night_<version>_amd64.deb` |
| Linux | AppImage | `ubuntu-22.04` | `Render-Night-<version>-x86_64.AppImage` |
| Arch | Native package | Arch build container | `render-night-<pkgver>-1-x86_64.pkg.tar.zst` |
| macOS | DMG (arm64 / x64) | `macos-latest` (experimental) | `Render-Night-<version>-macos-arm64.dmg`, `Render-Night-<version>-macos-x64.dmg` |

There is no Linux `.tar.gz` build target or packaging script. Linux ships the
`.deb`, the AppImage and the native Arch package only. The source tarball that
`build-arch-package.sh` makes with `git archive` is temporary and is deleted
when the build ends.

Notes:

- `<version>` is the workspace version from `Cargo.toml` (for example
  `0.1.0-alpha.7`). The Arch `pkgver` replaces `-` with `_` because pacman
  versions cannot contain a hyphen (`0.1.0_alpha.7`).
- The macOS jobs use `continue-on-error: true` and are marked
  `[Experimental]` in the workflow. They are best-effort, not a release gate.
- The Linux and Windows binaries are built from source in the same job that
  packages them. `packaging/verify-packages.sh` checks filename version, control
  metadata, payload, embedded version and git SHA, and cwd independence for the
  `.deb` and AppImage.
- The Arch package is built with `packaging/arch/build-arch-package.sh` as an
  unprivileged user inside `tools/e2e/Dockerfile.arch-build`, then checked by
  `packaging/arch/verify-arch-package.sh`.
- The AUR candidate `packaging/arch/aur/render-night-bin/PKGBUILD` installs the
  prebuilt release AppImage. It is **not published**. Its `sha256sums` is still
  `SKIP` because the release asset it points to does not exist until a real
  `v0.1.0-alpha.7` release is published; a local build cannot give the checksum
  of the CI-built release asset. Fill it from the published asset before
  submitting to the AUR.

---

## 2. Release Steps

1. Set the intended version in `[workspace.package] version` in `Cargo.toml`.
   For the source Arch package also update `pkgver` in
   `packaging/arch/PKGBUILD` (`-` becomes `_`); `build-arch-package.sh` fails if
   the two do not match.
2. Run the local gates: `cargo fmt --check`,
   `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace`,
   `./tools/check-docs.sh`.
3. Push a tag `v<version>` (for example `git push origin v0.1.0-alpha.7`).
   The release workflow also has `workflow_dispatch`; a manual run uses the
   version from `Cargo.toml` for filenames and the draft tag.
4. The `verify` job runs formatting, clippy and workspace tests.
5. After `verify` passes, the matrix jobs run in parallel:
   - `build-windows` builds the two binaries, the portable ZIP and the NSIS
     installer.
   - `build-linux` builds the workspace, checks that the tag matches
     `Cargo.toml`, builds the `.deb` and AppImage, and runs
     `packaging/verify-packages.sh`.
   - `build-arch` builds and verifies the native Arch package and uploads
     `render-night-arch-package`.
   - `build-macos` builds the two DMGs and is allowed to fail without blocking
     the release.
6. `publish-release` downloads the artifacts that exist, generates release
   notes and SHA256 sums, and creates a **draft pre-release** on GitHub. It does
   not publish the release. Check the draft assets, then publish it by hand.

The CI workflow also runs the Arch container install and the packaged GUI e2e on
the `feat/arch-support-pr` / main CI path; these results are recorded in
[docs/verification.md](verification.md).

---

## 3. Local Packaging Commands

```bash
# Build the release binaries
cargo build --release --locked --workspace

# Linux .deb and AppImage from target/release
./packaging/build-deb.sh
./packaging/build-appimage.sh
./packaging/verify-packages.sh target/release/render-night_*.deb \
  target/release/Render-Night-*.AppImage

# Arch package from the current HEAD (run as a normal user)
packaging/arch/build-arch-package.sh
packaging/arch/verify-arch-package.sh target/arch/render-night-*.pkg.tar.zst

# Stage H packaged-artifact harness (extracts .deb/.pkg.tar.zst or runs
# AppImage/executable; checks provenance, doctor, title, add row, real click and
# rendered frames). Add --expected-sha when the package was built from another commit.
python3 tools/test-packaged-app.py --artifact target/arch/render-night-*.pkg.tar.zst \
  --out target/e2e/stage-h

# Windows portable ZIP and NSIS installer are assembled by the release workflow;
# the installer script is packaging/nsis/installer.nsi.

# macOS DMG (arm64 or x64)
./packaging/macos/build-dmg.sh arm64 0.1.0-alpha.7
```

The compatibility note for Blender is in the README: 3.6 LTS, 4.2 LTS and
current 4.x / 5.x.

Release notes for the `0.1.0` line are in
[release-notes-0.1.0.md](release-notes-0.1.0.md). The local tag prepared on
2026-12-22 is `v0.1.0-alpha.7`; it is not pushed and no GitHub release exists
until the user approves it. `packaging/arch/aur/render-night-bin/PKGBUILD`
keeps `sha256sums=('SKIP')` because the release AppImage asset it points to does
not exist yet; replace `SKIP` with the checksum of the published asset before
submitting that AUR package.

---

## 4. Smoke-Test Checklists

Commands below use `render-night` and `render-night-gui` from the package under
test. `--version` prints the workspace version and the short git SHA.

### Linux (`.deb`)

1. Install on Debian / Ubuntu (glibc 2.35 or newer):
   ```bash
   sudo apt install ./render-night_<version>_amd64.deb
   ```
2. **Verify:**
   - `render-night --version` and `render-night-gui --version` report the
     expected version and SHA.
   - `render-night --doctor` prints the report and names the audio backend.
   - `render-night-gui` opens a window; the window title is `Render Night`.
   - Add a `.blend` with the native file picker, and check that the desktop
     entry appears under Graphics.
3. Remove with `sudo apt remove render-night`.

### Linux (AppImage)

1. Make it executable and launch it:
   ```bash
   chmod +x Render-Night-<version>-x86_64.AppImage
   ./Render-Night-<version>-x86_64.AppImage
   # without FUSE:
   ./Render-Night-<version>-x86_64.AppImage --appimage-extract-and-run
   ```
2. **Verify:** both binaries report version and SHA from an unrelated working
   directory, the GUI opens, and `--doctor` runs. On Arch, install `fuse2` if
   FUSE 2 is needed.

### Arch / CachyOS (`pkg.tar.zst`)

1. Build and install:
   ```bash
   packaging/arch/build-arch-package.sh
   sudo pacman -U target/arch/render-night-*-x86_64.pkg.tar.zst
   ```
2. **Verify:**
   - `render-night --version` and `render-night-gui --version` report the same
     version and SHA as the checkout.
   - `render-night --doctor` reports the audio backend.
   - The desktop entry, icon, Python scripts and `todung.wav` are installed under
     `/usr/share/`.
   - The installed GUI opens and completes a mock-driven e2e in a clean Arch
     container (CI job `Clean Container (Arch · installed package)`).

### Windows (NSIS installer and portable ZIP)

1. Run `render-night-<version>-windows-x64-setup.exe` and follow the installer,
   or extract the portable ZIP to any folder.
2. **Verify:**
   - Both `render-night.exe --version` / `--doctor` and
     `render-night-gui.exe --version` start without extra runtime files.
   - Start the GUI and add a `.blend` file.
   - Uninstall from Windows Settings / Add or Remove Programs.

### macOS (DMG, experimental)

1. Open the DMG and drag `Render Night.app` to `/Applications`.
2. Alpha builds are ad-hoc signed. If Gatekeeper blocks the first launch,
   right-click the app and choose **Open**.
3. **Verify:** the app opens on arm64 and x64, and `--doctor` reports the audio
   backend and session. macOS results are not part of the release gate yet.

---

## 5. GitHub Actions Workflow

`.github/workflows/release.yml` is the release workflow. It is triggered by:

- a tag push matching `v*`, or
- manual `workflow_dispatch`.

Jobs:

| Job | Runner | Result |
| --- | --- | --- |
| `verify` | `ubuntu-latest` | `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace` under `xvfb` |
| `build-windows` | `windows-latest` | setup `.exe` + portable `.zip` |
| `build-linux` | `ubuntu-22.04` | `.deb` + `.AppImage`, tag/version assertion, provenance check |
| `build-arch` | `ubuntu-latest` with Arch container | `.pkg.tar.zst` + `verify-arch-package.sh` |
| `build-macos` | `macos-latest` | arm64 + x64 DMG, experimental |
| `publish-release` | `ubuntu-latest` | draft pre-release with artifacts, notes and SHA256 sums |

Per-platform verification status is tracked in
[docs/verification.md](verification.md). The `verify-packages.sh` and Arch
verification scripts fail on a version or SHA mismatch, missing payload file,
or missing dependency.
