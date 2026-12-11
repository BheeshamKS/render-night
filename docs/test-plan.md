# Render Night test plan

Nine levels, each with the exact command. Level 1–6 run in required CI on every
push; 2, 7-long, 8 and 9 run nightly or by hand. A level is only "passed" when
its artifact is linked from `docs/test-report-<date>.md`.

Setup once: `cargo build --workspace` (the GUI/GUI suites also need
`target/debug/rn-mock-blender`). GUI-driving only ever runs under Xvfb through
`tools/e2e/xvfb-session.sh`.

## Level 1 — unit, property, coverage

```bash
cargo nextest run --workspace
cargo llvm-cov --workspace --summary-only     # report only, no threshold
```

Covers range/token parsing, the stdout parser, schemas and queue-state
migrations (property tests with `proptest`), plus the GUI state machine and the
engine lifecycle. Coverage is reported, never used as a gate.

## Level 2 — fuzz (nightly, 5 min per target)

```bash
cd fuzz
cargo +nightly fuzz run stdout_parser     -- -max_total_time=300
cargo +nightly fuzz run range_parser      -- -max_total_time=300
cargo +nightly fuzz run queue_state_loader -- -max_total_time=300
cargo +nightly fuzz run inspect_json      -- -max_total_time=300
```

Targets: stdout parser, range parser, queue-state/migration loader, inspect JSON
parser. Corpora are seeded from `tests/golden/`. Crashes are fixed in the product
with a regression test, and the artifact goes to `fuzz/artifacts/`.

## Level 3 — black-box CLI against rn-mock-blender

```bash
tools/e2e/cli-scenarios.sh
```

Scenarios: normal queue, crash at frame 114, GPU OOM, SIGTERM mid-render, missing
assets, inspect crash, inspect timeout, huge stdout, non-UTF-8 output, partial
inspect JSON, unicode/space paths. Each case gets its own `XDG_DATA_HOME` (a
shared one resumes finished jobs and silently skips work).

## Level 4 — GUI e2e against the packaged build

```bash
tools/e2e/xvfb-session.sh --display :99 -- \
  tools/e2e/gui-e2e.py --mode e2e \
  --binary target/debug/render-night-gui --out target/e2e/gui
```

Real X input through `xdotool` at `get_layout` bounds, assertions through the
automation socket plus screenshots, all inside a scratch `HOME`. In CI the same
suite runs against the extracted `.deb` binary and the AppImage (level 6 job).

## Level 5 — visual regression

```bash
# verify (CI): fails on differences
tools/e2e/xvfb-session.sh --display :99 -- \
  tools/e2e/gui-e2e.py --mode verify --out target/e2e/gui
# explicit baseline update (only when the UI change is intended)
tools/e2e/xvfb-session.sh --display :99 -- \
  tools/e2e/gui-e2e.py --mode baseline --out target/e2e/gui
```

Screens and states at 1100x700, 1280x800 and 1920x1080, compared with
`compare -metric AE -fuzz 2%`. Baselines live in `tests/visual/baseline/` and are
committed. Nothing updates them automatically.

## Level 6 — packaging in clean containers

```bash
tools/e2e/in-container.sh          # ubuntu:22.04 and ubuntu:24.04
```

Deb with minimal and full dependency sets, AppImage extract-and-run, `--doctor`
output clean. Requires docker or podman; not installed on the dev machine, so
this level is CI-only and stays `UNVERIFIED` locally.

## Level 7 — robustness and chaos

```bash
tools/e2e/chaos.sh        # CLI cases + the GUI chaos driver
```

kill -9 / SIGTERM mid-render, unwritable output directory, no `DISPLAY` (the CLI
must still work), missing or old Blender, unreadable files, spaces and
non-ASCII paths, a 500-job queue, double-click Start, resize storm. Long
variants (30 s inspect timeout, repeated kill -9) are nightly.

## Level 8 — soak

```bash
tools/e2e/soak.sh                        # 30 min busy + 60 s idle (nightly)
SOAK_SECONDS=120 tools/e2e/soak.sh       # short local run
```

Samples RSS and CPU every 5 s into `target/e2e/soak/soak.csv` during a mock
queue, then asserts the idle GUI stays under 1% CPU and that memory does not
grow without bound. The CSV is the artifact.

## Level 9 — real hardware (manual, Pop!_OS)

```bash
tools/manual-verify.sh
```

Runs `--doctor`, a real Blender inspect and one real EEVEE frame, and prints the
steps only a human can do (EEVEE + Cycles on the Quadro, device badge, sound).
EEVEE, Cycles and audio stay `UNVERIFIED` until the report and logs are
committed.
