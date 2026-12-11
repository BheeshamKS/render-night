# Test report — 2026-12-10 (Phase T)

Every row links a log or artifact under `docs/evidence/phase-t/`. A row without
evidence is `UNVERIFIED`, never "tested".

## Results

| Level | Command | Result | Evidence | Status |
| --- | --- | --- | --- | --- |
| 1 unit + property | `cargo nextest run --workspace` | 167 tests, 0 failed | [level1-nextest.log](evidence/phase-t/level1-nextest.log) | VERIFIED |
| 1 coverage (report only) | `cargo llvm-cov --workspace --summary-only` | 62.58% lines, 58.71% functions | [level1-coverage.log](evidence/phase-t/level1-coverage.log) | VERIFIED |
| 2 fuzz | `cargo +nightly fuzz run <target> -- -max_total_time=60` ×4 | 4 targets, 1 crash found and fixed, re-run clean (126k execs) | [level2-fuzz.log](evidence/phase-t/level2-fuzz.log), [crash repro](evidence/phase-t/level2-fuzz-crash-range_parser.bin) | VERIFIED (60 s per target here, 300 s nightly) |
| 3 CLI black-box | `tools/e2e/cli-scenarios.sh` | 11 / 11 scenarios | [level3-cli-scenarios.log](evidence/phase-t/level3-cli-scenarios.log) | VERIFIED |
| 4 GUI e2e (headless X) | `tools/e2e/xvfb-session.sh --display :99 -- tools/e2e/gui-e2e.py --mode e2e` | 15 checks incl. restart after completion | [level4-gui-e2e.log](evidence/phase-t/level4-gui-e2e.log), [queued](evidence/phase-t/02-queued.png), [running](evidence/phase-t/03-running.png), [done](evidence/phase-t/04-done.png) | VERIFIED |
| 4 GUI e2e (packaged .deb) | `tools/e2e/gui-e2e.py --binary /usr/bin/render-night-gui` after `apt install ./dist/*.deb` | CI job `Packaged GUI E2E (.deb, level 4)`: pass | [CI run 48750945353](https://github.com/BheeshamKS/render-night/actions/runs/48750945353) | VERIFIED in CI, not run on this machine |
| 5 visual regression | `... --mode verify` | 0 pixel differences at 1100x700, 1280x800, 1920x1080 | [level5-visual-verify.log](evidence/phase-t/level5-visual-verify.log), baselines in `tests/visual/baseline/` | VERIFIED |
| 6 clean containers | `tools/e2e/in-container.sh` in ubuntu:22.04 / 24.04 | CI `Clean Container` matrix: 6 / 6 pass | [CI run 48750956562](https://github.com/BheeshamKS/render-night/actions/runs/48750956562) | VERIFIED in CI, not run on this machine |
| 7 chaos | `tools/e2e/chaos.sh` | 8 / 8 cases | [level7-chaos.log](evidence/phase-t/level7-chaos.log) | VERIFIED |
| 8 soak | `SOAK_SECONDS=60 IDLE_SECONDS=20 tools/e2e/soak.sh` | 544 frames, RSS 14.0→14.3 MB, idle CPU max 0.6% | [soak.csv](evidence/phase-t/soak.csv), [summary](evidence/phase-t/summary.txt) | VERIFIED (60 s here, 30 min nightly) |
| 9 real hardware | `tools/manual-verify.sh` with Blender 5.3.0 on a Quadro M5000M | `--doctor`, real inspect and one real EEVEE frame | [report](evidence/phase-t/report-2026-12-11.md), [EEVEE log](evidence/phase-t/real_blender_EEVEE_1_frame.log), [frame](evidence/phase-t/eevee/frame_0001.png) | VERIFIED for CLI/EEVEE; GUI device badge + sound UNVERIFIED (needs a human) |

## CI runs

The first push failed two jobs. Both causes were real and are fixed:

| Run | Result | What it covers |
| --- | --- | --- |
| [48749436294](https://github.com/BheeshamKS/render-night/actions/runs/48749436294) | failure | First push. `Test Workspace (windows-latest)` stopped on `cannot find unix in os`; `CLI E2E` stopped with exit 126. |
| [48750945353](https://github.com/BheeshamKS/render-night/actions/runs/48750945353) | success | Push run of `fix/ship-working-app`. All jobs green, including the six clean containers, the packaged `.deb` e2e and the Windows build. |
| [48750956562](https://github.com/BheeshamKS/render-night/actions/runs/48750956562) | success | Pull request #7. All jobs green, including macOS. |

The two causes:

- The automation socket is a Unix socket, and its module was compiled on
  Windows. `crates/rn-app/src/lib.rs` and `main.rs` now gate it with
  `#[cfg(unix)]`.
- The harness scripts were committed with mode 644, so `./tools/e2e/…` gave exit
  126 on a fresh checkout. The index now stores mode 755.

## Bugs found and fixed

Each fix has a regression test; none of them relaxed an existing check.

1. **Non-UTF-8 stdout killed the render.** The supervisor used `lines()`, so one
   invalid byte aborted the reader and the frame was lost.
   `crates/rn-core/src/render/supervisor.rs` now reads bytes with `read_until` and
   `from_utf8_lossy`. Tests: `test_supervisor_non_utf8_stdout_still_completes`,
   `test_supervisor_huge_stdout_still_reports_every_frame` (level 3 `non_utf8`,
   `huge_stdout`).
2. **CLI exited early on a busy channel.** A `broadcast::RecvError::Lagged`
   ended the run with a green summary and 0 frames; the runner now warns,
   continues, and reconciles the summary from the engine state
   (`crates/rn-cli/src/runner.rs`, level 3 `huge_stdout`).
3. **Double click on Start cancelled the render.** Start and Stop share one
   spot. A 400 ms `queue_started_at` guard ignores the second click
   (`crates/rn-app/src/state.rs`, `mod double_click_stop_tests`, level 7
   `gui-chaos`).
4. **A finished inspection never landed.** The window only repaints when it is
   dirty, so a background inspect result waited for the next mouse move and the
   row stayed "Inspecting". The worker now asks for one frame through a
   `FrameSender` (`crates/rn-app/src/state.rs`, level 4 queued screenshot).
5. **Start while inspecting did nothing.** The engine only picks Pending jobs,
   so the press was lost. It is now remembered (`start_after_inspect`) and
   dispatched when the last inspection finishes; Stop cancels it
   (`mod deferred_start_tests`, `r2_verification_test`, `r3_verification_test`).
6. **The queue could not start again after finishing.** `run_queue` could still
   be winding down, so a second Start was dropped. The engine now accepts a
   start when no runner is alive and re-runs at the end of the previous queue
   (`crates/rn-core/src/queue/engine.rs`, `tests/engine_restart.rs`, level 4
   "queue restarts after completion").
7. **A huge custom range allocated millions of frames (fuzz).** `1-8000000`
   built an eight-million entry list on the UI thread.
   `parse_custom_range` now rejects more than `MAX_CUSTOM_FRAMES` (100 000) with
   `RangeParseError::TooManyFrames` (`crates/rn-core/src/ranges/frame_range.rs`,
   `tests/range_properties.rs::huge_expansion_is_rejected`).
8. **The mock Blender reported success on an unwritable output path.** That
   made the chaos "readonly output" case pass while every frame failed. The
   mock now writes `Error: Could not write: …` and exits 1, and the case asserts
   a non-zero exit with zero frames (`crates/rn-mock-blender/src/runner.rs`,
   level 7 `readonly-out`).

## Flaky tests and how they were stabilised

Nothing was skipped or weakened.

- **`gui-chaos` double Start**: the mock can finish a two-frame queue between
  two polls, so "wait for Running" raced completion. The check now accepts
  Running *or* a finished queue with one Done job, and still proves one run.
- **`runtime_ui_interaction_test`**: it clicked Pause within the new 400 ms
  double-click guard. The test now waits 450 ms before Pause and says why.
- **`stage_d_inspect_pipeline_test`**: passed alone but failed in the suite
  because it ran while the mock binary was being rebuilt mid-run. Rebuilt the
  workspace first; the suite is green (167/167).
- **Visual baselines** were re-captured once, with the explicit
  `--mode baseline` command, because fix 4 intentionally changed the queued row
  from "Inspecting" to "Queued" with the inspected metadata.

## Gaps

- Level 6 containers and the packaged `.deb` e2e ran in CI only: docker and
  podman are not installed on this machine.
- `Nightly QA` runs on a schedule, but GitHub only lists a workflow after its
  file is on the default branch (`main`). It becomes active when this branch
  merges.
- The soak here ran 60 s, not 30 min. The 30-minute run is the nightly workflow.
- Fuzzing ran 60 s per target. The nightly workflow uses 300 s per target.
- GUI device badge, completion sound and a real EEVEE + Cycles GUI queue need a
  human at the machine (level 9 report lists the steps).

## What only the user can verify

On the Pop!_OS / Quadro M5000M machine: start the GUI with the real Blender, add
`tests/fixtures/eevee-basic.blend`, run a queue, and confirm the GPU badge, EEVEE
and Cycles output, and the completion sound. Save the screenshot to
`target/manual-verify/` and commit it; until then those GUI claims stay
UNVERIFIED.
