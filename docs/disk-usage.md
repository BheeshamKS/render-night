# Build disk usage

Measured 2026-12-11 on the developer machine (CachyOS, 173 GB build disk).
Every number here comes from `du -sh` / `df -Pk`, not from a guess.

## 1. What was on disk before the change

| Path | Size |
| --- | --- |
| `target/` | 1.9 GB |
| `target/release/` | 1.8 GB |
| `target/release/build/` | 1.7 GB |
| `target/draft-release-assets/` | 48 MB |
| `target/appimage/` | 31 MB |
| `target/doc/` | 20 MB |
| `target/e2e/` | 18 MB |
| `target/debian/` | 17 MB |
| `target/debug/` | absent at the time of measuring |
| `fuzz/target/` | absent |
| `~/.cargo/registry/` | 1.0 GB |
| free space on the build disk | 59 GB |

`git worktree list` showed one worktree: the main checkout. No second worktree
or second checkout existed.

The `target/` figure is not the 59 GB the user saw. That peak came from a build
run that has since been cleaned: it had `target/debug` with full debug info and
incremental artifacts, which the current tree does not have.

## 2. Diagnosis: where the size comes from

1. **Full debug info on every dependency.** The default `dev` profile uses
   `debug = 2`. The dependency tree (BUI, `zbus`, `blenderui-sys`, tokio and the
   image codecs) then dominates `target/debug`. Most of that information is
   never used: this workspace is debugged, not its dependencies.
2. **One executable per integration test file.** Each file in `tests/` is a
   separate test binary, and each binary links the whole dependency tree again.
   This workspace had 18 such files, so the same libraries were linked 18 times.
   That costs disk and link time.
3. **Incremental artifacts for the test profile.** They help interactive
   `cargo check`, but a full test run or CI build does not benefit.
4. **`target/release/build/`** is 1.7 GB because `blenderui-sys` builds a large
   CMake/C tree once per dependency hash. It is not incremental junk; deleting
   it only moves the cost to the next build.
5. **Coverage and fuzz builds** use their own target directories
   (`target/llvm-cov-target`, `fuzz/target`). They are large and are never
   cleaned automatically.

## 3. What changed

- `[profile.dev] debug = "line-tables-only"` and
  `[profile.test] debug = "line-tables-only"`: line numbers and file names stay,
  full type/variable debug info goes.
- `[profile.dev.package."*"] debug = false`: dependencies ship with no debug
  info.
- `[profile.test] incremental = false`: no incremental data for test builds.
- `rn-core` (5 files), `rn-cli` (3 files) and `rn-mock-blender` (1 file) now
  build one test binary each: `crates/<crate>/tests/it/main.rs` with one `mod`
  per old file. No test was removed.
- `rn-app` keeps its nine test files. Merging them was tried and reverted: the
  merged binary crashed at exit on Windows with `STATUS_ACCESS_VIOLATION` after
  every test passed, even when only the non-GUI files were merged. The Windows
  job must stay green, so the nine rn-app files unchanged.
- 18 integration binaries became 12.
- `cargo sweep` / `cargo llvm-cov clean` guidance below.
- CI sets `CARGO_INCREMENTAL=0` and only `main` writes the rust-cache.

Release builds are unchanged: they keep full debug info for crash reports.

## 4. Measured result

Full `cargo nextest run --workspace` from a clean target directory:

| | Before | After |
| --- | --- | --- |
| Integration test binaries | 18 | 12 (3 merged + 9 rn-app) |
| Tests run | 167 | 167 |
| `target/` after the build | 6.1 GB | 1.2 GB |

The two measurements use the same crate set on the same machine, from a clean
target directory. The after build is 4.9 GB (80%) smaller. It still contains
the full dependency tree, the C build of `blenderui-sys` and all test files.

Expected size of `target/` after a normal development cycle (debug build, one
test run, no coverage): about **1.5 GB**. A release build adds about 1.8 GB
(mostly `blenderui-sys`), and a coverage or fuzz run adds several GB until it
is cleaned.

With the new layout Cargo puts artifacts under `debug/build/<crate>/<hash>/`
rather than `debug/deps/`. The largest single directory is still
`debug/build/blenderui-sys-*`, the CMake build of BUI; that cost exists with
or without this change.

## 5. Keeping it small

Run the guard before and after any long job (full test, fuzz, coverage,
packaging):

```bash
tools/disk-guard.sh
```

It prints `du -sh` for `target/`, every top-level subdirectory, `fuzz/target`
and `~/.cargo/registry`, and it fails when free space is under 15 GB or
`target/` is over 12 GB. Set `RN_MIN_FREE_GB` / `RN_MAX_TARGET_GB` to change
the limits, and `CARGO_TARGET_DIR` if the build directory is elsewhere.

Remove stale artifacts (installed once with `cargo install cargo-sweep`):

```bash
cargo sweep --time 3        # delete artifacts not used in 3 days
cargo sweep --time 3 -v     # show what would go
cargo clean -p rn-app       # drop one crate's artifacts after a big change
```

Coverage and fuzz builds must not accumulate:

```bash
cargo llvm-cov clean --workspace   # after a coverage run
rm -rf fuzz/target                 # after a fuzz run
```

Keep coverage, fuzzing and long soaks in CI/nightly. Do not run them on the
developer machine unless asked.

### One target directory for every checkout

Use one shared build directory instead of a new one per worktree:

```bash
export CARGO_TARGET_DIR="$HOME/.cache/cargo-target/render-night"
```

`packaging/build-deb.sh` and `packaging/build-appimage.sh` honour
`CARGO_TARGET_DIR`. Do not create a second worktree or checkout without saying
so first: each one adds another copy of the build tree unless the variable is
set.
