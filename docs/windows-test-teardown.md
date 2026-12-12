# Windows test teardown crash (open investigation)

Status: **UNVERIFIED root cause**. The crash is reproducible in CI and does not
reproduce with a minimal window loop. The rn-app integration tests stay in
separate binaries until this is understood.

## What happens

One rn-app test binary that contains every test (9 modules, 62 tests) passes
all tests and then dies at process exit:

```
process didn't exit successfully: ...\it-403679b0409da099.exe (exit code: 0xc0000005, STATUS_ACCESS_VIOLATION)
```

Probe run: [48888049900](https://github.com/BheeshamKS/render-night/actions/runs/48888049900),
job `Windows Teardown Probe (experiment)`.

| Probe | Command | Result |
| --- | --- | --- |
| A | `cargo test -p rn-app --test it` (one process, all threads) | all tests pass, then exit `0xc0000005` (exit 139) |
| B | `cargo test -p rn-app --test it -- --test-threads=1` | same crash at exit |
| C | `cargo nextest run -p rn-app` (one process per test) | no crash at exit, but `r2_verification_test::test_preflight_non_modal_behavior` fails when run alone (tests share state, so isolation is not valid for this suite) |
| D | start `render-night-gui.exe`, send `WM_CLOSE`, wait | exit code 0 (real window close is clean on Windows) |

## Minimal repro attempts

| Probe | Command | Result |
| --- | --- | --- |
| G | `crates/rn-app/tests/teardown_probe.rs`: open + draw + close N headless windows, then exit, N = 1, 4, 8, 18, 36 | exit 0 for every N (run 48891315763) |
| E | one module per process | no crash (some modules fail alone: they need shared state) |
| I | `stage_d_inspect_pipeline_test` plus one other module | no crash (run 48894672089) |
| H | modules added one at a time, cumulative | first crash when `stage_d_inspect_pipeline_test` is added to the first six modules (rc 139, run 48892583476) |

So the crash needs several modules in one process, but not a large number of
BUI windows on its own. A single module or a pair with `stage_d` is clean.

## What is not yet known

Which global is torn down at exit: the queue engine runtimes/threads the stage
tests start, the tracer `OnceLock`, or a BUI/FFI resource. The next step is to
bisect inside the crashing cumulative set (per test, using `--exact`) and to
count live threads with `WaitForSingleObject`/`GetCurrentProcess` runs, or to
run the same set under Application Verifier.

The experiment branch `exp/rn-app-teardown` holds the probe tests and the
throwaway CI jobs A-D, E, F, G, H, I. It is not for merge.

## Linux

A real window close (WM_DELETE_WINDOW) makes the app exit with code 0 and
writes `window closed -> stopping render and quitting` to the event trace.
`xdotool windowclose` only destroys the X window; the app never sees it and
keeps running. The GUI e2e driver now closes with a real WM_DELETE and checks
the exit code.
