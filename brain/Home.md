# Render Night — Brain

Last updated: 2026-12-22

## Index

- [[State]]
- [[Structure]]
- [[Open items]]
- [[Decisions]]

## Quick state

- Render Night is a local Blender render queue in Rust: core library, CLI and BUI desktop app.
- Workspace version: `0.1.0-alpha.7`.
- Current branch: `feat/arch-support-pr`.
- Rust phases R0–R5, Stages B–G, Phase T, Phase F3 and Stage H are done.
- Local gates on 2026-12-22: fmt/clippy clean, 238 tests passed, visual verify passed, clipping audit passed, Stage H passed on the real Arch package from `591db67`.
- Real hardware on CachyOS (Quadro M5000M, Blender 5.3.1): badge, Cycles from GUI and PipeWire sound verified; Wayland doctor verified, live Wayland GUI unverified.
- Local tag `v0.1.0-alpha.7` prepared on the final docs commit; not pushed, no GitHub release. Release notes: `docs/release-notes-0.1.0.md`.
- 2026-12-22: Published GitHub release `v0.1.0` (`Render-Night 0.1.0`, stable, latest) with 8 assets; Intel Mac x64 DMG is not included (hosted runner capacity), Apple silicon DMG is.
- AUR `render-night-bin` `sha256sums` filled from the release AppImage; `docs/release-notes-0.1.0.md` notes the missing Intel Mac DMG.
