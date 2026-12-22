# Local package smoke report - 2026-12-22

Local smoke test of the packaged Render Night app on CachyOS (Arch based), branch
`rn/pkg-smoke`, commit `e7316c3`. Host and tool details are in
[host.txt](evidence/pkg-smoke-2026-12-22/host.txt).

Scope: build the Linux packages from this commit, verify their provenance, run
`render-night --doctor`, start the GUI, and drive the installed/extracted GUI
with the existing `tools/e2e` harness. Windows and macOS were not tested.

## Artifacts built

| Artifact | Path in worktree | Size | Built with |
| --- | --- | --- | --- |
| Arch package | `target/arch/render-night-0.1.0_alpha.7-1-x86_64.pkg.tar.zst` | 7,671,642 bytes | `makepkg` with the repo `PKGBUILD` |
| Debian package | `target/arch-build/render-night/src/target/release/render-night_0.1.0-alpha.7_amd64.deb` | 6,839,116 bytes | `packaging/build-deb.sh` |
| AppImage | `target/arch-build/render-night/src/target/release/Render-Night-0.1.0-alpha.7-x86_64.AppImage` | 10,540,224 bytes | `packaging/build-appimage.sh` |

Checksums: [sha256sums.txt](evidence/pkg-smoke-2026-12-22/sha256sums.txt).
Whitespace and size listing: [artifact-sizes.txt](evidence/pkg-smoke-2026-12-22/artifact-sizes.txt).
Build log tails: [arch-build-tail.log](evidence/pkg-smoke-2026-12-22/arch-build-tail.log),
[appimage-build-tail.log](evidence/pkg-smoke-2026-12-22/appimage-build-tail.log).

There is no Linux `.tar.gz` packaging script in the repository. `docs/RELEASING.md`
is still the legacy electron-builder guide and states that Linux ships AppImage
and `.deb` only; the current Rust packaging scripts are `packaging/arch/PKGBUILD`,
`packaging/build-deb.sh` and `packaging/build-appimage.sh`. The temporary source
tarball made by `git archive` for the Arch build was deleted after the build.

## What was run

### Arch package

Build deviation: local Rust is from rustup (`cargo 1.100.1`, `rustc 1.100.1`),
and the pacman packages `rust` and `cargo` are not installed. `makepkg` therefore
needed `--nodeps`; all other `makedepends` and `depends` are installed. CI runs
the same `PKGBUILD` in `tools/e2e/Dockerfile.arch-build`, where `rust` and `cargo`
are pacman packages. The package was built with
`PKGDEST=target/arch BUILDDIR=target/arch-build RN_GIT_SHA=e7316c3 makepkg --noconfirm --cleanbuild --nodeps`.

Provenance check passed: [verify-arch.log](evidence/pkg-smoke-2026-12-22/verify-arch.log)
shows `render-night 0.1.0-alpha.7 (sha e7316c3)` for both binaries and
`verify-arch-package: OK`.

System-wide `pacman -U` could not run: the administrator approval prompt timed
out twice and the runner does not allow direct root commands. The old system
package stays installed at `/usr/bin` (it reports `sha ff9704a` from 2026-12-12;
see [host.txt](evidence/pkg-smoke-2026-12-22/host.txt)).

To still exercise a package-manager install, `pacman -U` was run into an isolated
temporary root with `fakeroot` (copied host package DB, no system files changed):
[fakeroot log](evidence/pkg-smoke-2026-12-22/arch-pacman-fakeroot.log) shows
`reinstalling render-night` and exit 0; [pacroot Qi](evidence/pkg-smoke-2026-12-22/arch-pacroot-qi.txt)
shows version `0.1.0_alpha.7-1`. From that isolated install:

- `render-night --version` and `render-night-gui --version`: `sha e7316c3`
  ([CLI](evidence/pkg-smoke-2026-12-22/arch-pacroot-version-cli.txt),
  [GUI](evidence/pkg-smoke-2026-12-22/arch-pacroot-version-gui.txt)).
- `render-night --doctor` exited 0 and reported session `Wayland (XWayland available)`,
  Blender 5.3.1 at `/usr/bin/blender`, `ALSA via rodio/cpal`, audio device
  `Available`, GPU `Quadro M5000M`, and writable storage with 74.5 GB free
  ([doctor](evidence/pkg-smoke-2026-12-22/arch-pacroot-doctor.txt)).
- GUI e2e against the installed binary passed all 15 checks
  ([log](evidence/pkg-smoke-2026-12-22/gui-arch-pacroot.log),
  [report](evidence/pkg-smoke-2026-12-22/gui-arch-pacroot-report.json),
  [screenshot](evidence/pkg-smoke-2026-12-22/arch-01-empty.png),
  [done screen](evidence/pkg-smoke-2026-12-22/arch-04-done.png)).
  Log ends with `PASS window close exits 0 code=0` and `GUI E2E PASSED`.

The same e2e passed against the package extracted with `tar --zstd`
([log](evidence/pkg-smoke-2026-12-22/gui-arch-extracted.log)).

### Debian package

`dpkg-deb` is not installed and the administrator approval prompt timed out, so
`dpkg-deb` was extracted from the Arch `dpkg` package into `/tmp` for this build
only (no system package was installed). `packaging/build-deb.sh` succeeded, and
`packaging/verify-packages.sh` passed with both relative and absolute paths
([verify log](evidence/pkg-smoke-2026-12-22/verify-packages.log),
[absolute path log](evidence/pkg-smoke-2026-12-22/verify-packages-abs-path.log)),
reporting `render-night 0.1.0-alpha.7 (sha e7316c3)` for both binaries and
`verify-packages: OK`.

The `.deb` is for Debian/Ubuntu and was not installed with `apt` on this Arch host.
It was extracted with `dpkg-deb -x` and smoke-tested from the extracted root:

- `render-night --version` and `render-night-gui --version`: `sha e7316c3`
  ([CLI](evidence/pkg-smoke-2026-12-22/deb-version-cli.txt),
  [GUI](evidence/pkg-smoke-2026-12-22/deb-version-gui.txt)).
- `render-night --doctor` exited 0 with the same session, Blender, audio and GPU
  lines ([doctor](evidence/pkg-smoke-2026-12-22/deb-doctor.txt)).
- GUI e2e passed all 15 checks
  ([log](evidence/pkg-smoke-2026-12-22/gui-deb-extracted.log),
  [report](evidence/pkg-smoke-2026-12-22/gui-deb-extracted-report.json),
  [screenshot](evidence/pkg-smoke-2026-12-22/deb-01-empty.png)).

### AppImage

`packaging/build-appimage.sh` downloaded `appimagetool` and wrote the image.
`packaging/verify-packages.sh` extracted it without FUSE and passed provenance
checks (see above).

FUSE 2 is installed on this host (`fuse2 2.9.9`), and `/dev/fuse` is present.
- Direct FUSE `./Render-Night-0.1.0-alpha.7-x86_64.AppImage --version` exited 0
  ([output](evidence/pkg-smoke-2026-12-22/appimage-version-direct.txt)).
- Direct FUSE GUI launch under Xvfb showed a window titled `Render Night`
  ([test log](evidence/pkg-smoke-2026-12-22/appimage-fuse-test.log),
  [screenshot](evidence/pkg-smoke-2026-12-22/appimage-fuse-launch.png)).
- `--appimage-extract-and-run --version` exited 0
  ([output](evidence/pkg-smoke-2026-12-22/appimage-version-extractrun.txt)).
- The extracted CLI (`LD_LIBRARY_PATH` to the bundled `usr/lib`) printed `sha e7316c3`
  and `--doctor` exited 0 with the same session, Blender, audio and GPU lines
  ([version](evidence/pkg-smoke-2026-12-22/appimage-version-cli.txt),
  [doctor](evidence/pkg-smoke-2026-12-22/appimage-doctor.txt)).
- GUI e2e (harness runs the AppImage with `--appimage-extract-and-run`) passed
  all 15 checks
  ([log](evidence/pkg-smoke-2026-12-22/gui-appimage.log),
  [report](evidence/pkg-smoke-2026-12-22/gui-appimage-report.json),
  [screenshot](evidence/pkg-smoke-2026-12-22/appimage-01-empty.png)).

### Installed-app e2e harness

Reused the existing harness commands used by CI and `tools/e2e/in-container-arch.sh`:
`tools/e2e/xvfb-session.sh --display :99 -- python3 tools/e2e/gui-e2e.py --mode e2e --binary <gui> --mock-blender target/debug/rn-mock-blender --out <dir>`.
Each run passed 15 checks: window title search, empty queue, default test ids,
job add over socket, Start Queue via real X11 click, running/stop controls,
queue completion, restart, resizes at 1100x700, 1280x800 and 1920x1080, and clean
window close. `tools/e2e/in-container-arch.sh` and `tools/e2e/run-container.sh` could
not be run because Docker and Podman are not installed on this host.

## Quality gates

Run from the worktree with `CARGO_TARGET_DIR=$HOME/.cache/cargo-target/render-night`
and `CMAKE_GENERATOR=Ninja`:
`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and
`xvfb-run --auto-servernum cargo test --workspace` all passed
([summary](evidence/pkg-smoke-2026-12-22/quality-gates.txt), 35 test result lines,
0 failed). Note: `crates/rn-cli/tests/cli_integration.rs` looks for the debug
binaries at `<worktree>/target/debug/`, so they were copied there from the shared
target dir before the test run. One intermediate test run hit the load-sensitive
cache assertion in `r4_sequence_player_test` (`cached=3` vs 10) while another
build used the machine; a rerun passed without changes.

## Packaging issue found and fixed

`packaging/verify-packages.sh` prefixed `ROOT_DIR` to the AppImage path even when
the argument was already absolute, producing a doubled path and failing with
`AppImage could not be extracted without FUSE`. Fixed in this branch to use
absolute arguments unchanged; verified with both relative and absolute paths.

Observation, not fixed: `tools/disk-guard.sh` exits 1 when the target directory
does not exist yet (its `df` call runs under `set -e`). Creating the target
directory first makes it pass. This is a build tool, not a packaging script.

## What stays unverified

- System-wide `pacman -U` into `/usr` on this machine (admin approval timed out);
  the installed system package remains the older `sha ff9704a` build.
- True `.deb` install with `apt` on Debian/Ubuntu (not run on Arch; only extracted
  payload was tested).
- Clean-container legs (`tools/e2e/run-container.sh`, `tools/e2e/run-arch-container.sh`)
  because Docker/Podman are absent.
- Real Blender render from the packaged GUI: e2e used `rn-mock-blender`; `--doctor`
  did detect the real Blender 5.3.1 installation.
- Windows installer/portable and macOS DMG: cannot be built or tested on this host.

## Assumptions

- The Windows and macOS artifacts were out of scope on this Linux host.
- The system packages and `/usr` installation were left untouched; all install
  tests used an isolated `fakeroot` pacman root or extraction under `/tmp`.
- `dpkg-deb` and `appimagetool` were run from temporary/extracted locations, not
  installed system-wide.
- The existing committed `tools/e2e/gui-e2e.py` from `e7316c3` is the e2e
  harness; it uses the mock Blender for jobs.
