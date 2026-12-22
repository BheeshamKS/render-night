# Project: Render Night

Render Night is a fast local render queue for Blender with a Blender-native look.
It is a pure Rust workspace. The legacy TypeScript / Electron app was replaced by
the rewrite (Phases R0–R5, B–G, H, T and F3).

- Workspace version: `0.1.0-alpha.7` ([Cargo.toml](Cargo.toml))
- License: GPL-3.0-or-later
- Supports Blender 3.6 LTS, 4.2 LTS and 4.x / 5.x. Handles `BLENDER_EEVEE` and
  `BLENDER_EEVEE_NEXT`.
- Never opens Blender's GUI to inspect or render. Never modifies or saves a
  `.blend` file.

## Architecture

```
User / automation / scripts
        │
        ▼
┌──────────────────────┐   ┌──────────────────────┐
│ crates/rn-cli        │   │ crates/rn-app        │
│ bin: render-night    │   │ bin: render-night-gui│
│ clap CLI, terminal   │   │ BUI (blenderui 0.5.1)│
└──────────┬───────────┘   └──────────┬───────────┘
           │  typed commands / broadcast events (tokio)
           ▼                          ▼
┌─────────────────────────────────────────────────────────┐
│ crates/rn-core                                          │
│ blender, ranges, schemas, overrides, presets, render,   │
│ process, persistence, history, preflight, power, sound, │
│ queue, diagnostics                                      │
└──────────────────────────┬──────────────────────────────┘
                           ▼
                 Headless Blender subprocess
          (resources/python/inspect_blend.py, render_runner.py)
```

The UI is thin. All logic lives in `crates/rn-core` and emits typed events over
tokio channels. `rn-cli` and `rn-app` both consume core.

- JSON contracts (inspect output, override payload, runner events, queue state,
  history, preflight, presets, CLI) are serde structs in
  `crates/rn-core/src/schemas`; the contract is documented in
  [docs/protocol.md](docs/protocol.md).
- Overrides are stored as a diff against file defaults (`{rnaPath: value}`),
  never as full values. Reset removes the key.
- Blender stdout is parsed natively (`Fra:`, `Mem:`, `Time:`, `Remaining:`,
  `Sample x/y`, `Saved:`). The runner emits only structured lines prefixed
  `RN_EVENT` followed by a JSON object.
- Every property set in Python is in try/except and is reported back as applied
  or skipped with a reason.
- Dropdown options come from the inspected file's RNA enum items, never
  hardcoded.

## Crates

| Crate | Binary / role |
| --- | --- |
| `crates/rn-core` | All domain logic: Blender discovery, header reader and inspector; range parser, missing-frames filter and output tokens; override diff and compatibility filter; preset store; stdout and `RN_EVENT` parser; runner supervisor and GPU monitor; process lifetime isolation; queue engine; atomic persistence and session lock; JSONL history; preflight; keepawake sleep blocker and safe post-actions; to-DUNG sound; diagnostics. |
| `crates/rn-cli` | `render-night` headless CLI with `clap`. Commands and flags: `--queue`, `inspect <file>`, `list-blenders`, `doctor` / `--doctor`, `--blender`, `--post-action`, `--resume`, `--preset`, `--dry-run`, `--strict`, `--fail-on-warning`, `--smoke-test`. Exit codes 0 (ok), 1 (render / strict failure), 2 (bad args or input). |
| `crates/rn-app` | `render-night-gui` desktop app built with BUI. Thin state and UI, realtime sequence player, alarm/automation socket (Unix only), panic hook, watchdog, `--doctor`, `--smoke-test`, `--demo`. |
| `crates/rn-mock-blender` | Native mock Blender used by tests and e2e harnesses (normal, crash 114, GPU OOM, slow/control, missing assets, inspect failure, output scenarios). |
| `crates/rn-spike` | Phase R0 BUI feasibility spike. Not shipped or packaged. |
| `fuzz/` | Separate nightly fuzz workspace (stdout parser, range parser, queue-state loader, inspect JSON). |

The native Python scripts and the completion sound are shipped in
`resources/python/` and `resources/sounds/`.

## Current state (2026-12-22)

- Phases R0–R5: done. BUI feasibility, core and CLI parity, BUI UI, sequence
  player, packaging and release workflows.
- Stages B–G: done. Event tracer, native file picker chain, inspect pipeline,
  never-block preflight, real render check, anti-stuck watchdog, `--doctor`.
- Phase H: done. Verification honesty reset in
  [docs/verification.md](docs/verification.md).
- Phase T: done. Nine-level test plan and evidence in
  [docs/test-report-2026-12-10.md](docs/test-report-2026-12-10.md) and
  `docs/evidence/phase-t/`.
- Phase F3: done. Output token expansion, frame-error handling, history, native
  pickers only, tools tab trimmed, Arch / CachyOS package and CI.
- Latest full CI: [run 49001482218](https://github.com/BheeshamKS/render-night/actions/runs/49001482218)
  — 22/22 jobs success on `feat/arch-support-pr` (head `060d54c`).
- Stage H (automation harness for packaged artifacts driven by real OS input):
  done. `tools/test-packaged-app.py` extracts a `.deb`/`.pkg.tar.zst`, runs an
  AppImage or executable, checks provenance and drives the GUI with real X11
  input. Local run against the Arch package from head `591db67` passed: 12
  Stage H checks, 16 GUI checks and 250 valid PNG frames; see
  [the Stage H report](docs/evidence/stage-h-2026-12-22/report.json). See
  `docs/KNOWN_LIMITATIONS.md` for current limits.
- Real hardware checks on 2026-12-22 (CachyOS, Quadro M5000M, Blender 5.3.1):
  GUI badge, Cycles from the GUI and the PipeWire completion sound are verified;
  see [hardware verification](docs/hardware-verification-2026-12-22.md).
- Latest published release is `v0.1.0-alpha.6`. The local tag
  `v0.1.0-alpha.7` is prepared for the user to approve; it is not pushed and no
  GitHub release exists. Release notes for the 0.1.0 line are in
  [docs/release-notes-0.1.0.md](docs/release-notes-0.1.0.md).

## Original Rust milestones

The M1–M7 plan predates the rewrite phases. All seven milestones have code and
tests in the workspace. Where the evidence is weaker, the verification registry
says so.

| # | Name | Status |
| --- | --- | --- |
| M1 | Foundation: golden fixtures, range parser, token expander, Blender discovery and header reader | DONE (tests in `crates/rn-core`, `tests/golden/`) |
| M2 | Protocol contracts: schemas, stdout / `RN_EVENT` parser, override diff, presets | DONE; parity checklist signed off in [docs/rust/parity.md](docs/rust/parity.md) |
| M3 | Process engine: runner supervisor, crash recovery, ETA, GPU monitor, OS process lifetime isolation | DONE |
| M4 | Queue system: actor engine, atomic persistence, migrations, legacy importer, history | DONE |
| M5 | Pre-flight and system control: fatal triad, warnings, Basic Mode, sleep blocker, post-actions, sound | DONE |
| M6 | CLI: `render-night --queue`, `inspect`, `list-blenders`, `doctor`, exit codes | DONE |
| M7 | Parity gate and chaos hardening | Parity report signed off; Kill-9 test runs in CI. `docs/verification.md` keeps the 48-feature parity matrix as UNVERIFIED because the report is a checklist, not evidence. |

## Code layout

```
crates/
├── rn-core/src/
│   ├── blender/       discovery, header reader, version compare, inspector, scripts
│   ├── diagnostics.rs doctor report
│   ├── history/       JSONL history store
│   ├── overrides/     diff engine, engine compatibility
│   ├── persistence/   atomic file, queue persistence, session lock
│   ├── power/         sleep blocker, post-actions
│   ├── preflight/     never-block checker, fatal triad, asset relevance
│   ├── presets/       preset store
│   ├── process/       env, killer, lifetime isolation
│   ├── queue/         queue engine actor
│   ├── ranges/        frame range, missing frames, output template, token expander
│   ├── render/        stdout parser, supervisor, GPU monitor
│   ├── schemas/       serde contracts and JSON schemas
│   └── sound/         to-DUNG synthesis and player
├── rn-cli/src/        args, main, runner, terminal
├── rn-app/src/        state, ui, player, automation, tracer, watchdog, panic hook
└── rn-mock-blender/   native test double
docs/                  protocol, verification, test plan, release guide, evidence
packaging/             deb, AppImage, Arch PKGBUILD, NSIS, macOS DMG, verify scripts
resources/             python inspector/runner, sounds, icons, desktop entry
tools/e2e/             CLI, GUI, chaos, soak and container harnesses
fuzz/                  nightly fuzz targets (excluded from the workspace)
```

## Quality gates

- `cargo fmt --check`
- `cargo clippy --all-targets -- -D warnings`
- `cargo test --workspace` (CI runs it under `xvfb` on Linux and with nextest on
  Windows)
- `tools/check-docs.sh`
- `tools/disk-guard.sh` before and after long jobs; one shared
  `CARGO_TARGET_DIR` as described in [CLAUDE.md](CLAUDE.md).
