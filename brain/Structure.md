# Structure

## Main folders

- `crates/rn-core/` — all domain logic: ranges, blender discovery, schemas, render supervisor, queue engine, preflight, power, post-actions, sound, persistence, history, presets.
- `crates/rn-cli/` — headless CLI binary `render-night` (queue, inspect, list-blenders, `--doctor`).
- `crates/rn-app/` — BUI desktop app `render-night-gui`; thin UI over core.
- `crates/rn-mock-blender/` — native mock Blender for tests (5 scenarios plus inspect/output failures).
- `crates/rn-spike/` — Phase R0 feasibility spike.
- `legacy/` — old TypeScript/Electron app.
- `resources/python/` — `inspect_blend.py` and `render_runner.py`.
- `tests/` — golden fixtures, shared test dirs, visual baselines.
- `fuzz/` — separate workspace with 4 fuzz targets.
- `docs/` — protocol, CLI, verification registry, known limitations, evidence, test plan.
- `tools/` — disk guard, docs check, manual verify, e2e harnesses, test blend maker.
- `packaging/` — Linux AppImage/deb, Arch PKGBUILD, NSIS, macOS DMG, verify scripts.
- `.github/workflows/` — `ci.yml`, `nightly.yml`, `release.yml`, `e2e-real-blender.yml`.
- `graphify-out/` — code knowledge graph.
- `brain/` — this vault.

## Scripts and how work runs

- Quality gates: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace` (CI also uses `cargo nextest`).
- Disk guard before/after long jobs: `tools/disk-guard.sh`.
- Docs check: `tools/check-docs.sh` (needs Python script `tools/check_docs.py`).
- Test levels (`docs/test-plan.md`):
  - L1: `cargo nextest run --workspace`, coverage with `cargo llvm-cov` (report only).
  - L2: fuzz, `cargo +nightly fuzz run <target>` (nightly, 300 s each).
  - L3: `tools/e2e/cli-scenarios.sh`.
  - L4: `tools/e2e/xvfb-session.sh -- tools/e2e/gui-e2e.py --mode e2e`.
  - L5: visual verify with `gui-e2e.py --mode verify` against `tests/visual/baseline/`.
  - L6: `tools/e2e/in-container.sh` for Ubuntu/Arch containers.
  - L7: `tools/e2e/chaos.sh` and `tools/e2e/gui-chaos.py`.
  - L8: `tools/e2e/soak.sh`.
  - L9: `tools/manual-verify.sh` and `docs/manual-verification-2026-12-11.md`.
- Packaging: `packaging/build-deb.sh`, `packaging/build-appimage.sh`, `packaging/build-arch-package.sh` + `verify-arch-package.sh`, `packaging/macos/build-dmg.sh`, `packaging/nsis/installer.nsi`, `packaging/verify-packages.sh`.
- CI: `ci.yml` runs gates, e2e, packages and containers on push; `nightly.yml` runs fuzz, soak and long checks; `release.yml` builds assets on tags; `e2e-real-blender.yml` runs real Blender checks.
- Phase workflow: one feature at a time, run gates, commit with Conventional Commit, push.
