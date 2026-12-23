# Phase F4 progress (lead + 5 workers)

Shared base for all F4 branches: `main` at `a95d2d0` (pushed to origin).
Lead integration branch: `rn/f4-integrate` (created from `a95d2d0`).

## Use the quiet runner for every local command

`tools/quiet-run.sh` is on `main`? No: it is on `rn/f4-integrate`, commit
"feat(tools): quiet-run sandbox and app-side quiet-mode guards". Workers can
copy it from `rn/f4-integrate` (`git show rn/f4-integrate:tools/quiet-run.sh`)
or rebase on `rn/f4-integrate`.

```bash
RN_POWER_DRYRUN=1 tools/quiet-run.sh cargo test --workspace
RN_POWER_DRYRUN=1 tools/quiet-run.sh tools/e2e/gui-e2e.py --mode e2e \
    --binary "$CARGO_TARGET_DIR/debug/render-night-gui" --out /tmp/rn-e2e
```

What it does:

- private Xvfb display in `:99-:120` (`-nolisten tcp`, `-dpi 96` by default,
  `RN_XVFB_DPI` / `RN_XVFB_SCREEN` override), `DISPLAY` = that display,
  `WAYLAND_DISPLAY` unset, `RN_TEST_DISPLAY` = same, `RN_TEST_MODE=1`
- private D-Bus (`dbus-run-session`)
- `RN_AUDIO=off`, `RN_POWER_DRYRUN=1` (refuses to run without it)
- isolated `HOME`, `XDG_CONFIG_HOME`, `XDG_DATA_HOME`, `XDG_CACHE_HOME`,
  `XDG_RUNTIME_DIR`, `TMPDIR` in a temp folder removed on exit
- `systemd-run --user --scope` with `CPUQuota=200%`, `MemoryHigh=6G`,
  `MemoryMax=8G`, plus `nice -n 19 ionice -c3`, `CARGO_BUILD_JOBS=2`,
  `RUST_TEST_THREADS=2`, `NEXTEST_TEST_THREADS=2`, `RAYON_NUM_THREADS=2`
- `CARGO_TARGET_DIR=$HOME/.cache/cargo-target/render-night` by default
- `tools/disk-guard.sh` before and after
- kills only PIDs it started (own Xvfb/openbox); no `pkill`/`killall`

App-side guards (soon on `rn/f4-integrate`):

- `RN_TEST_MODE=1`: the GUI exits with code 2 unless `DISPLAY` equals
  `RN_TEST_DISPLAY` and that display is in `:99-:120`, and `WAYLAND_DISPLAY`
  is unset (`crates/rn-app/src/guards.rs`).
- `RN_AUDIO=off`: `play_finish_sound` logs `audio disabled (RN_AUDIO=off)` and
  opens no audio device (`crates/rn-core/src/sound/sound_player.rs`).
- `RN_POWER_DRYRUN=1`: power actions go through the `PowerBackend` trait and
  the dry-run backend only logs/records them (`crates/rn-core/src/power/post_actions.rs`).
- `python3 tools/check-quiet-rules.py` fails on `pkill`/`killall`, real audio
  device use, real power commands, or a `DISPLAY` outside `:99-:120`.

## Worker 3 progress (`rn/f4-tools`)

Delivered: Sequence Player load step with pattern detection, real Tools card
grid, first-run Queue hint, toast / History / job-row / Preview dock actions,
Converter entry point for Worker 4, GUI e2e with real PNGs, evidence under
`docs/evidence/f4-tools/e2e/`. No Grade card (base has no Grade screen;
`QUICK_GRADE_ENTRY_AVAILABLE = false` reserves the entry point).

See [f4-tools.md](f4-tools.md) for details and drop-in notes for Workers 1, 2,
4 and 5.
