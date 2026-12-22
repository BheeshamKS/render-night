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

## Worker 4 - Format & Proxy Converter (branch `rn/f4-convert`)

- Core: `rn_core::schemas::convert` (`ConvertPreset`, `ConvertJobConfig`) and
  `rn_core::convert` (ffmpeg detection + install command, sequence detection,
  `build_ffmpeg_args`, `run_convert` with `-progress pipe:1`, ETA, cancel token).
- Queue engine: real `JobKind::Convert` jobs (progress, ETA, cancel via Stop,
  persistence in queue-state.json, history entry), plus the optional
  `stitchToMp4` post-step on Blender jobs using the same converter path.
- GUI: Tools card through `tool_kinds::TOOL_SPECS` (interface for worker 3 in
  `docs/f4-tools-interface.md`), converter modal with native pickers
  (`RN_TEST_FILES` for the input sequence, `RN_TEST_FOLDER` for output),
  progress/ETA/cancel, exact ffmpeg install command when ffmpeg is missing,
  Job Settings "Stitch to MP4 when finished" toggle (off by default).
- Tests: `crates/rn-core/tests/converter_e2e.rs` (real ffmpeg + ffprobe for all
  five presets, engine job, stitch post-step, missing ffmpeg),
  `crates/rn-app/tests/converter_ui_test.rs`, updated `tools_tab_test.rs`.
- GUI e2e: `tools/e2e/f4-converter-gui.py`; evidence in
  `docs/evidence/f4-convert/gui/` (screenshots + report.json, ffprobe frames=6
  fps=24, real GUI click flow).
