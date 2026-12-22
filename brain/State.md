# State

## What exists now (2026-12-22)

- 2026-12-22: Docs cleanup on branch `rn/docs-cleanup` (worktree `~/rn-worktrees/docs`). Added `docs/quick-grade-prompts.md` byte-for-byte (new LightCraft-based G0–G5 prompt pack; the old prompts are not present in any tracked markdown, so nothing else was linked or removed). Rewrote stale `PROJECT.md` and `docs/RELEASING.md` to match the Rust workspace, workflows and artifacts. Fixed `docs/verification.md`: the Arch container install row in section 3 is now VERIFIED, matching section 0 and CI run 49001482218 (22/22 jobs success, verified via GitHub API; head `060d54c`).
- 2026-12-22: `packaging/arch/aur/render-night-bin/PKGBUILD` still has `sha256sums=('SKIP')`. No `v0.1.0-alpha.7` tag, release or AppImage asset exists (GitHub releases stop at `v0.1.0-alpha.6`; asset URL returns 404), so no real release checksum can be filled in yet. Packaging was not edited (docs-only task).
- 2026-12-22: Local package smoke on CachyOS (`rn/pkg-smoke` @ `e7316c3`): built Arch package (7.4 MB), .deb (6.6 MB) and AppImage (11 MB); `--doctor` and GUI e2e passed from isolated package installs; system-wide `pacman -U` not done (admin approval timed out); report in `docs/package-smoke-2026-12-22.md`.
- 2026-12-22: Fixed `packaging/verify-packages.sh` to accept absolute artifact paths; no app code changed.
- 2026-12-12: Last commit `f3ea960` — "docs(verification): mark the Arch package and container jobs verified".
- 2026-12-12: Phase F3 is done: output token expansion fix, runner frame-error fix, history fix, native pickers only, tools tab trimmed, Arch package and CI.
- 2026-12-11: Real Blender 5.3.0 check on CachyOS (Quadro M5000M): doctor, inspect and one EEVEE frame pass. GUI device badge, Cycles from GUI and sound are unverified.
- 2026-12-10: Phase T is done: 9-level test plan, e2e harnesses, evidence in `docs/evidence/phase-t/`, CI runs green.
- 2026-11-29: `fix/ship-working-app` pass fixed BUG-01, BUG-02, BUG-03 (state part), BUG-09, BUG-12, BUG-13 and UI bugs; notes in `fixed.md`.
- 2026-11-27: Phase H honesty reset of `docs/verification.md`; weak claims downgraded to LOCAL-ONLY or UNVERIFIED.
- 2026-11-23: Stages B–G done: event tracer, file picker chain, inspect pipeline, never-block preflight, real render check, anti-stuck watchdog and `--doctor`.
- 2026-11-23: Rust phases R2–R5 done: BUI UI, sequence player, packaging.
- 2026-11-22: Phase R0 (BUI feasibility) and Phase R1 (Rust core and CLI parity) reports in `docs/rust/`.
- 2026-11-21: Golden fixtures, native `rn-mock-blender` and legacy TS `0.1.0-alpha.6` baseline.
- 2026-11-11: Legacy TypeScript/Electron app started (releases `0.1.0-alpha.1` to `alpha.6`).

## Phases found in the repo

### Legacy TypeScript app (in `legacy/`, plans in `docs/superpowers/plans/`)

- Phase 1/2: Scaffold, Blender discovery, inspect bridge, queue UI — done (legacy).
- Phases 3–13: legacy features (runner, ranges, persistence, power, history, post-actions, sound, CLI, tools, desk UI) — done (legacy).

### Rust rewrite (CHANGELOG, `docs/rust/`, git log)

- Phase R0: BUI feasibility spike (`docs/rust/feasibility.md`) — COMPLETE (2026-11-22).
- Phase R1: Core and CLI port with parity gate (`docs/rust/parity.md`) — COMPLETE (2026-11-22).
- Phase R2: BUI desktop layout and headless visual audit (`docs/ui-audit.md`) — COMPLETE (2026-11-23).
- Phase R3: Remaining screens, modals, shortcuts, presets — COMPLETE (2026-11-23).
- Phase R4: Realtime sequence player and benchmarks (`docs/sequence-perf.md`) — COMPLETE (2026-11-23).
- Phase R5: Packaging automation, parity sign-off, release workflows — COMPLETE (2026-11-23).
- Stages B–G: Tracer, file picker, inspect pipeline, preflight, render verification, anti-stuck watchdog — COMPLETE (2026-11-23).
- Phase H: Verification honesty reset — COMPLETE (2026-11-27).
- Phase T: Test infrastructure and evidence report (`docs/test-report-2026-12-10.md`) — COMPLETE (2026-12-10, CI verified).
- Phase F3: Real Blender fixes, history, tools, pickers, Arch package — COMPLETE (2026-12-12, CI run 49001482218).
- Stage H: Automation harness for packaged artifacts — NOT STARTED.

### Milestones in `PROJECT.md`

- M1 Foundation — DONE.
- M2 Protocol Contracts — listed IN_PROGRESS.
- M3–M7 — listed PLANNED in `PROJECT.md`, but their code and tests exist and R1 parity was signed off. `PROJECT.md` is stale.
