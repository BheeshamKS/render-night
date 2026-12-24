# Open items

## After Phase F4 (2026-12-23) — what is left for the user

- Run the real KDE desktop check from `docs/needs-user.md` section 3 (layout, Tools, Sequence Player, Converter with native folder dialogs, stitch toggle, 2-frame render, below-1000x640 hint).
- No ffmpeg install is needed any more: `rn/deps-auto` downloads a pinned build. Still unproven: the download on a real Windows and macOS machine (URLs and hashes are pinned; resolver and unpack are unit-tested with a fake fetcher).
- Nightly full layout lint matrix (5 sizes x 4 scales x 19 screens) has not run yet; only the reduced matrix runs in CI.
- Stitch to MP4 is fixed at 24 fps / CRF 18 H.264; not editable per job.
- Converter job Active at app quit returns Pending and converts again on restart.
- Grading page is not in this build (`rn/grade-g0` untouched; `QUICK_GRADE_ENTRY_AVAILABLE = false`).
- macOS hosted runner capacity: `Build Application (macos-latest)` was queued/cancelled on recent runs.
- Older release items: tag push / release workflow, AUR `sha256sums` (still pending the real release asset), Wayland real-desktop check, Windows/macOS real-machine tests, 48-feature parity matrix as evidence, real-Blender packaged CI.

## Done on 2026-12-23 (Phase F4)

- Merged `rn/f4-menus`, `rn/f4-display`, `rn/f4-layout`, `rn/f4-tools`, `rn/f4-convert` into `rn/f4-integrate`, then `main` (`e95e817`).
- Tools page: Tools nav item, first-run Queue hint, three real cards (Sequence Player, Format & Proxy Converter, Render Presets Manager), no Grade card.
- Sequence Player: real folder loading, pattern scan, decode pool/ring buffer/cache, step/play/scrub, opens from Tools, Preview dock, toast View Frames, History, finished job row.
- Converter: real ffmpeg job kind, native pickers, progress/ETA, Stop cancel, persistence, history, missing-ffmpeg hint; optional Stitch to MP4.
- Layout lint 19 screens 0 issues; tooltip menu rule-e; tooltip clears on click/focus/key/removal/5 s timeout.

## Done on 2026-12-22

- Stage H automation harness for real-OS-input e2e on packaged artifacts: built and passed against the real Arch package from head `591db67` (12 Stage H checks, 16 GUI checks, 250 valid PNG frames); evidence in `docs/evidence/stage-h-2026-12-22/`. CI packaged-e2e wired to run the harness on the `.deb` after the next push (not yet run in CI).
- GUI device badge on real hardware: VERIFIED, screenshot shows `GPU · Quadro M5000M`.
- Cycles render started from GUI: VERIFIED, 3 frames 32x32, mode GPU, computeDeviceType NONE (no preference passed; Quadro M5000M CUDA/OPTIX enabled).
- Completion sound and Test Sound button through PipeWire: VERIFIED with monitor capture on numeric node 53 (silence -> chime -> silence).
- Wayland doctor + `xorg-xwayland` 26.1.0-1.1: VERIFIED. Live Wayland desktop GUI stays UNVERIFIED (GUI checks used Xvfb X11).
- Clipping audit: VERIFIED for all 24 reachable dropdown captures at 1100x700, 1280x800, 1920x1080; tooltips do not exist and context menu is unreachable (BUG-11) and stay UNVERIFIED.
- PKGBUILD AUR `sha256sums=('SKIP')`: handled honestly; still waits for the real published release asset checksum.
- Stale docs: PROJECT.md and docs/RELEASING.md rewritten; docs/verification.md Arch container row fixed; README platform status and KNOWN_LIMITATIONS clipping section updated; package smoke report no longer calls RELEASING legacy.
- Release notes for the `0.1.0` line: `docs/release-notes-0.1.0.md`; local tag `v0.1.0-alpha.7` prepared on the final docs commit, not pushed and no GitHub release.

## Still open / needs the user

- Push the branch and local tag `v0.1.0-alpha.7` (or approve a pushed tag) and run the release workflow; check the draft release assets, then publish it.
- Fill `sha256sums` in `packaging/arch/aur/render-night-bin/PKGBUILD` from the published AppImage asset before submitting to AUR.
- Run/observe the new CI packaged-e2e Stage H step and visual baseline verify after the next push; local gates passed, but the new CI step has not run on GitHub yet.
- Live Wayland desktop GUI check (open and resize on the real session).
- System-wide `pacman -U` on a real Arch host (local checks used extraction and an isolated pacman root; CI clean Arch container covers pacman install).
- Real-Blender CI with the packaged `.deb` and Cycles-CPU fixtures is still not implemented.
- EEVEE render in CI on a GPU is out of scope and unverified.
- 48-feature parity matrix in `docs/rust/parity.md` is still a checklist, not evidence.
- Windows and macOS real-machine install/GUI tests remain untested.
- Old hardware checklist `docs/manual-verification-2026-12-11.md` remains as a template; the 2026-12-22 evidence is in `docs/hardware-verification-2026-12-22.md`.

## From `docs/KNOWN_LIMITATIONS.md`

- Sequence Player is removed from Tools: needs a frame-folder picker, frame loading and an e2e with real PNGs.
- Format & Proxy Converter is removed from Tools: needs an ffmpeg worker, job queue entry, progress, cancel and fixture e2e.
- Output path preview leaves tokens from a `.blend` for Blender to expand.
- No tooltip widgets exist; context menu is not reachable in BUI (BUG-11).

## From `fixed.md` (branch `fix/ship-working-app`, 2026-11-29)

- BUG-06 / UI-42: emoji glyphs render as tofu; needs vector glyphs.
- UI-44: file-browser empty-state buttons paint over the modal.
- BUG-15/16/17: some tools, settings controls and About section were inert; Phase F3 removed dead tools and wired some controls, Test Sound now wired; recheck others against current code.
- BUG-18: toasts never expire (`expires_at` written, never read).
- BUG-19 / UI-53: duplicate `btn-toggle-dock` id, Expand dock inert.
- UI-46: shortcuts modal opens once, then does not reopen.
- BUG-03 residual: resume under the mock does not continue frames (mock ignores `control.json`); needs real Blender check.
- UI-39 / UI-52 / UI-56–58: polish items (About clipping, monitor bar, type scale, radii, contrast).
- UI-54 root: no minimum window size enforced (BUI 0.5.1 resize bug).

## Quick Grade follow-ups (2026-12-24)

- No real 24-frame EEVEE/Cycles sequence in repo; repeat preset review and
  perf numbers on real animation. G5 features (masks, crop, Point Color,
  Calibration) not built.
- Manual desktop checks listed in `docs/needs-user.md` Quick Grade section.
