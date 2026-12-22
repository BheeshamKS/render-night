# Render Night 0.1.0

Released on 2026-12-22. This is the first stable release of the pure Rust
Render Night app.

## Highlights

- Pure Rust workspace replaces the legacy Electron / TypeScript app:
  `rn-core` (domain logic), `render-night` CLI, `render-night-gui` desktop app
  built with BUI, and the native mock Blender test double.
- Headless-only Blender use: inspection and rendering never open Blender's UI
  and never modify or save the user's `.blend` file.
- Queue engine with typed events, crash recovery, GPU-to-CPU fallback,
  atomic queue state, session lock, JSONL history, pre-flight checks, presets,
  native file pickers, safe post-actions and the synthesized to-DUNG sound.
- Realtime sequence player with off-thread decode, memory-budgeted cache and
  H.264 proxy fallback.
- Packaging for Linux (`.deb`, AppImage, Arch `pkg.tar.zst`), Windows (NSIS and
  portable ZIP) and the experimental Apple silicon macOS DMG.
- The Intel Mac (x64) DMG is not included in this release yet; the Apple
  silicon DMG is included.
- Linux output tokens `{project}`, `{scene}` and `{camera}` are expanded before
  Blender runs; unknown tokens block pre-flight.
- UI fixes in this release: shorter inspected GPU badge, modal/toast/context-menu
  layering above virtual lists, job row and preflight text ellipsis/wrap, Arabic
  and Urdu font fallback, and a wired Test Sound button.
- Verification and packaging fixes in this release: Stage H packaged-artifact
  harness, real input checks with real Blender option, true-size visual captures,
  clipping audit, Xvfb RandR pointer fix, absolute artifact paths in
  `verify-packages.sh`, and Arch package rebuild overwrite.

## Verified on 2026-12-22 (local host)

- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and
  `cargo test --workspace` passed for `0.1.0`; 238 tests passed, 0 failed.
- `tools/check-docs.sh` passed.
- Visual regression verify passed for all 18 baseline screenshots at 1100x700,
  1280x800 and 1920x1080.
- Clipping audit passed for all reachable dropdowns at the three sizes; see
  [clipping-audit-2026-12-22.md](clipping-audit-2026-12-22.md).
- Real Arch package built from head `591db67`, `verify-arch-package.sh` passed,
  and Stage H passed 12 checks with 16 GUI checks and 250 valid PNG frames; see
  [stage-h report](evidence/stage-h-2026-12-22/report.json).
- Real hardware (CachyOS, Quadro M5000M, Blender 5.3.1): GPU badge, Cycles
  render started from the GUI, completion sound and Test Sound button verified;
  see [hardware-verification-2026-12-22.md](hardware-verification-2026-12-22.md).

## Not verified

- Windows installer/portable and the Apple silicon macOS DMG on real machines.
- Clean-container Stage H legs on the release host (Docker/Podman absent); CI
  covers containers.
- Live Wayland desktop GUI (the test host session is Wayland and `--doctor`
  detects XWayland; GUI checks used Xvfb X11).
- System-wide `pacman -U` on the test host; local package checks used extraction
  and an isolated pacman root. CI installs the package in a clean Arch container.

## Checksums

The release assets and their SHA-256 checksums are listed on this release page.
The checksums are generated from the exact uploaded files.
