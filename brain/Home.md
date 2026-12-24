# Render Night — Brain

Last updated: 2026-12-23

## Index

- [[State]]
- [[Structure]]
- [[Open items]]
- [[Decisions]]

## Quick state

- Render Night is a local Blender render queue in Rust: core library, CLI and BUI desktop app.
- Workspace version: `0.1.0-alpha.7`.
- Current branch: `main` (after the Phase F4 merge `e95e817`); `rn/deps-auto` adds the self-installing ffmpeg/ffprobe.
- The user installs nothing: the app finds ffmpeg on `PATH` or downloads a pinned static build (SHA-256 checked) into its own data folder. No package manager, no sudo.
- Rust phases R0–R5, Stages B–G, Phase T, Phase F3, Stage H and Phase F4 are done.
- Phase F4 merged into `main`: quiet harness, context menu + tooltips, preview dock + toast fixes, layout lint + clipping fixes, Tools grid + Sequence Player, and the real ffmpeg Format & Proxy Converter + optional Stitch to MP4 (24 fps, CRF 18 H.264).
- F4 is verified locally (fmt, clippy, workspace tests, 19-screen layout lint 0 issues, GUI verify, menus e2e, converter GUI e2e). Real KDE desktop check and local `ffmpeg` install remain for the user (`docs/needs-user.md`).
- Local gates on 2026-12-22: fmt/clippy clean, 238 tests passed, visual verify passed, clipping audit passed, Stage H passed on the real Arch package from `591db67`.
- Real hardware on CachyOS (Quadro M5000M, Blender 5.3.1): badge, Cycles from GUI and PipeWire sound verified; Wayland doctor verified, live Wayland GUI unverified.
- Local tag `v0.1.0-alpha.7` prepared on the final docs commit; not pushed, no GitHub release. Release notes: `docs/release-notes-0.1.0.md`.
- 2026-12-22: Published GitHub release `v0.1.0` (`Render-Night 0.1.0`, stable, latest) with 8 assets; Intel Mac x64 DMG is not included (hosted runner capacity), Apple silicon DMG is.
- AUR `render-night-bin` `sha256sums` filled from the release AppImage; `docs/release-notes-0.1.0.md` notes the missing Intel Mac DMG.
