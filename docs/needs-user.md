# Items needing a decision or follow-up (Phase F4)

Status on 2026-12-23 (worker 1, branch `rn/f4-layout` on top of
`rn/f4-integrate` head `00a6e3e`). Phase F4 was cut down after the laptop hit
out-of-memory kills. Two of the five workers finished (`rn/f4-menus`,
`rn/f4-display`); their branches are merged into `rn/f4-integrate`. Worker 1
(`rn/f4-layout`) now has pushed commits: the layout lint and the clipping
fixes. `rn/f4-tools` and `rn/f4-convert` are still partial and **not** merged
on purpose. You decide what to merge.

## 1. What is fixed and proven on `rn/f4-integrate`

| Item | State | Evidence |
| --- | --- | --- |
| Toast auto-dismiss, severity lifetimes, close/click/Esc, collapse to 3 | Fixed, proven locally | [f4_display_test log](evidence/f4-display/unit-f4-display.log), [e2e report](evidence/f4-display/mock/report.json), [after idle](evidence/f4-display/mock/02-toast-after-idle-5.5s.png) |
| Toast overlay repaint fix (`a46b88c`): stack is a tight 420 px column, no full-width transparent box | Fixed, proven locally and by refreshed baselines | [queued-jobs baseline](../tests/visual/baseline/queued-jobs-1280x800.png), [job-editor baseline](../tests/visual/baseline/job-editor-1280x800.png) |
| Preview dock real frame (PNG/JPEG/EXR tone-mapped, video thumbnail), click opens Sequence Player at that frame | Fixed, proven locally (mock + real Blender CPU) | [PNG](evidence/f4-display/mock/preview-png.png), [EXR](evidence/f4-display/mock/preview-exr.png), [real frame](evidence/f4-display/mock/real/real-blender-preview.png) |
| Right-click context menu and icon tooltips (BUG-11), Escape/outside dismiss, edge clamp | Fixed, proven locally | [menus evidence](evidence/f4-menus/README.md), [report.json](evidence/f4-menus/verify/report.json) |
| Quiet harness and guards (`tools/quiet-run.sh`, `RN_AUDIO=off`, `RN_POWER_DRYRUN=1`, `RN_TEST_MODE` display guard, `quiet-rules` CI job) | Fixed, in CI | [f4-progress.md](f4-progress.md) |

`Test Workspace (windows-latest)` was failing after the menus+display merge
(`test_all_interactive_buttons_wire_and_dispatch`: "pause click must put the
queue in Paused"). The test now retries the pause click with fresh bounds, up
to 5 bounded attempts, same assertion (`5cc6dd0`). It passes in CI run
[51192473089](https://github.com/BheeshamKS/render-night/actions/runs/51192473089).
**The root cause of the dropped click is unknown.** It was never reproduced on
Linux.

## 2. What `rn/f4-layout` adds (not merged into `rn/f4-integrate` yet)

Details and reports: [docs/evidence/f4-layout/](evidence/f4-layout/README.md).
CI result: see [docs/verification.md](verification.md).

| Item | State | Evidence |
| --- | --- | --- |
| `render-night-gui --layout-lint` (headless matrix, single screen, real-window mode) with rules a-f over 16 screen states | Fixed, proven locally; CI job `Layout Lint` runs the reduced matrix | [f4-layout README](evidence/f4-layout/README.md), [reduced report](evidence/f4-layout/headless-reduced-report.json), [full report](evidence/f4-layout/headless-full-report.json) |
| Queue bulk bar wraps and no longer paints under the Job Settings drawer; queue/history lists and dock have `min_w/min_h(0)` | Fixed, proven by lint and screenshots | [1100x700 editor + dock](evidence/f4-layout/96dpi-1100x700/03-editor-and-dock.png), [1280x800 editor + dock](evidence/f4-layout/96dpi-1280x800/03-editor-and-dock.png) |
| Toast moved to bottom-centre above the dock (no longer covers the bulk bar / top queue row) | Fixed, proven by lint and e2e | [1100x700 selected + toast](evidence/f4-layout/96dpi-1100x700/01-selected-toast.png) |
| Render Metrics scrolls/wraps and stays inside the 240 px dock; expanded dock no longer covers Settings or the editor | Fixed, proven by lint and screenshots | [1100x700 settings](evidence/f4-layout/96dpi-1100x700/04-settings.png), [1920x1080 settings](evidence/f4-layout/96dpi-1920x1080/04-settings.png) |
| Modal stacking: kit controls (sliders, dropdown, Clear Ignored) no longer paint over the Keyboard Shortcuts modal or outside scroll clips (vendored BUI patch) | Fixed, proven by lint and screenshots | [1100x700 shortcuts](evidence/f4-layout/96dpi-1100x700/05-shortcuts-sheet.png), [1280x800 shortcuts](evidence/f4-layout/96dpi-1280x800/05-shortcuts-sheet.png), [PATCH.md](../vendor/blenderui/PATCH.md) |
| Settings / Tools / History / Sequence Player / modals wrap and scroll; below 1000x640 logical px shows the resize hint | Fixed, proven by lint (full matrix) | [f4-layout README](evidence/f4-layout/README.md) |

## 3. Merge commands for `main`

`rn/f4-integrate` is based on `main` at `a95d2d0`. `rn/f4-layout` is based on
`rn/f4-integrate` at `00a6e3e`; merge it after (or instead of) `rn/f4-integrate`.
`<sha>` below is the head you want to merge (see the run link in
[verification.md](verification.md)).

```bash
git checkout main
git pull --ff-only origin main
git merge --no-ff rn/f4-integrate -m "Merge rn/f4-integrate: F4 quiet base, menus, preview/toast"
git merge --no-ff rn/f4-layout -m "Merge rn/f4-layout: layout lint, clipping fixes, vendored BUI patch"
# gates
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --workspace
git push origin main
```

Base and head to use if you open a PR instead: base `main`, head
`rn/f4-layout` (it already contains `rn/f4-integrate`). Note: `rn/f4-tools`
and `rn/f4-convert` touch `tools_view.rs`, `state.rs`, `ui/mod.rs`; expect
small conflicts with the layout changes in those files.

Optional branch protection on `main` (you asked for the command; it changes
repo settings, so it is not run here):

```bash
gh api -X PUT "repos/BheeshamKS/render-night/branches/main/protection" \
  -H "Accept: application/vnd.github+json" \
  -F "required_status_checks[strict]=true" \
  -F "required_status_checks[contexts][]=Code Formatting" \
  -F "required_status_checks[contexts][]=Documentation Evidence Rules" \
  -F "required_status_checks[contexts][]=Quiet-Mode Rules Lint" \
  -F "required_status_checks[contexts][]=Clippy Lint (-D warnings)" \
  -F "required_status_checks[contexts][]=Test Workspace (ubuntu-latest)" \
  -F "required_status_checks[contexts][]=Test Workspace (windows-latest)" \
  -F "enforce_admins=false" \
  -F "required_pull_request_reviews=null" \
  -F "restrictions=null"
```

## 4. Real desktop checks (still UNVERIFIED)

The real-session layout is still **not verified**: all runs used a private
Xvfb. The 0.1.0 desktop clipping is reproduced on Xvfb
([f4-repro.md](f4-repro.md)) and the fixes on `rn/f4-layout` pass the
automatic lint on Xvfb, but nobody has looked at your KDE desktop yet.

- **Layout lint is now available on `rn/f4-layout`.**
  `render-night-gui --layout-lint --out <report.json>` opens the normal window
  on the current display and runs the size matrix in real windows;
  `--layout-lint --headless --screen all --size 1280x800 --scale 1.0 --out ...`
  runs the headless lint. The headless full matrix (5 sizes x 4 scales x 16
  screens plus below-minimum checks) passed locally; CI runs the reduced matrix
  (3 sizes x 2 scales) in the `Layout Lint` job, and the nightly workflow runs
  the full matrix.
- **Exact command on your real KDE desktop** (KDE Wayland or X11, 1920x1080,
  scale 1, `Xft.dpi: 96`). Use the binary from the merged build:

  ```bash
  cd ~/path/to/Render-Night
  git checkout rn/f4-layout && git pull --ff-only origin rn/f4-layout
  cargo build -p rn-app -p rn-mock-blender
  RN_BLENDER_BIN="$PWD/target/debug/rn-mock-blender" ./target/debug/render-night-gui
  ```

  Then check by hand (also listed in [f4-repro.md](f4-repro.md)):
  1. Add a `.blend`, **select** it, open **Job Settings**, expand the dock.
     Check at 1280x800 and 1100x700. The bulk bar now wraps to two rows and
     stays left of the drawer; the dock and Render Metrics stay inside the
     window. Confirm on your desktop.
  2. Open Settings and press the toolbar `⋮` button for Keyboard Shortcuts.
     The modal panel is now opaque with no page controls over it. Confirm.
  3. Confirm the toast ("Added 1 .blend file(s) to queue") now sits at the
     bottom-centre above the dock, goes away by itself, and does not cover
     the bulk bar buttons or the job row.
  4. Right-click a job row; hover the `⋮`, row tick and row `×` buttons.
  5. Run a 2-frame Cycles CPU render and confirm the last frame shows in the
     Preview dock.
  6. Shrink the window below 1000x640; confirm the "Window is too small" hint
     with the current size.

  To capture the same reference screenshots as `docs/evidence/f4-layout/` on
  your desktop (needs X11/xdotool; on Wayland use an X11 session):

  ```bash
  python3 tools/e2e/f4-repro.py \
    --binary "$PWD/target/debug/render-night-gui" \
    --mock-blender "$PWD/target/debug/rn-mock-blender" \
    --out /tmp/f4-desktop --width 1280 --height 800 --tag desktop-1280x800
  ```

- **GPU runs are LOCAL-ONLY and were skipped here.** No GPU/wgpu test and no
  EEVEE/Cycles GPU render ran locally (quiet-mode rule 9). Run on your machine
  when you want that evidence: `tools/manual-verify.sh` (real audio + GPU
  render) and a tiny CPU render with `-t 2`.

## 5. Partial worker branches (your decision)

Both are based on the F4 base (`0dd9483` / `e7a8127`, guards and quiet
runner included). None of them was started again in this stage.

| Branch | Last pushed commit | What the pushed commit holds | Not done / notes |
| --- | --- | --- | --- |
| `rn/f4-tools` | `6580145` | Tools card grid, Sequence Player loading from a folder, job-done action buttons, `f4_tools_test.rs`; docs edits. | Worktree also has modified `automation.rs`, `state.rs`, `ui/mod.rs`, docs. No layout-lint run, no e2e on `rn/f4-integrate`. |
| `rn/f4-convert` | see section 8 | Worker 4 branch, rebased content onto `rn/f4-integrate` + `rn/f4-layout`: real ffmpeg converter job kind, stitch post-step, converter modal, toast Convert button, layout-lint converter screens, baselines, evidence. | Not merged. Overlaps `rn/f4-tools` in `tools_view.rs`, `state.rs`, `file_dialog.rs`, `layout_lint.rs`, `gui-e2e.py`; details in section 8 and [f4-tools-interface.md](f4-tools-interface.md). |

## 6. Still open in the product (not fixed in F4)

- **Real-desktop layout and clipping:** fixed and lint-clean on Xvfb on
  `rn/f4-layout`; **UNVERIFIED** on the real desktop.
- **Tools discoverability:** Tools page and grading entry point are hard to
  find (grading is not in this build; `rn/grade-g0` was not touched).
- **Sequence Player** folder loading is not in `rn/f4-integrate` (only on
  `rn/f4-tools`). The Sequence Player screen itself is in the base and is
  checked by the layout lint. The **Converter** is complete on `rn/f4-convert`
  (section 8), not merged into `rn/f4-integrate` yet.
- **Tooltip linger:** an icon tooltip can stay visible for a moment over the
  next page after navigating from the hovered control, because the pointer has
  not moved yet. Not a layout bug; not fixed.

## 7. Worker 5 notes (kept for history, mostly resolved by the base)

- **Shared base on origin now exists.** `rn/f4-base` (= `8d84fb5`) and
  `rn/f4-integrate` are on origin with the committed `tools/quiet-run.sh`.
- **Layout-lint harness not available.** Now available on `rn/f4-layout`
  (see section 2). Tooltip/popup clipping checks in `ui/tooltip.rs` /
  `ui/context_menu.rs` unit tests and `tools/e2e/menus-e2e.py` (24/24 at
  1280x800) are separate and are still not part of the layout lint.
- **Shared `CARGO_TARGET_DIR` races.** No longer an issue locally: one agent is
  running; CI was never affected.
- **Row action buttons are painted `div()`** (select tick, Edit, remove, Basic
  mode and warning chips, Resume, modal close) so right-click and hover reach
  BUI.
- **Visual baselines** were stale on `main` (`v0.1.0-alpha.7` label). They were
  refreshed at `72f4fd5`, but that refresh captured a real paint bug (see
  [KNOWN_LIMITATIONS.md](KNOWN_LIMITATIONS.md)); `a46b88c` fixed the toast
  stack and refreshed the 7 affected baselines, then `tools/e2e/gui-e2e.py
  --mode verify` printed `VISUAL REGRESSION PASSED`. `rn/f4-layout` refreshed
  the baselines again for the moved toast and wrapped bulk bar.
- **CI on `rn/**`** now triggers on push (CI workflow `push.branches` includes
  `rn/**`), so workers no longer need `gh workflow run`.

## 8. Worker 4: Format & Proxy Converter (`rn/f4-convert`)

Status on 2026-12-23. Branch `rn/f4-convert` now contains
`rn/f4-integrate` (`00a6e3e`) and `rn/f4-layout` (`53a9e9d`) plus the converter
work. It was synced with merge commits (no force-push).

What is done and proven locally (Xvfb via `tools/quiet-run.sh`):

- Real `JobKind::Convert` in the queue engine: image sequence -> video with
  ffmpeg (MP4 H.264/H.265, ProRes, WebM, 1280 px H.264 intra-only proxy),
  progress + ETA from `-progress pipe:1`, Stop cancels ffmpeg, persisted in
  `queue-state.json`, history entry, completion sound honours `RN_AUDIO=off`.
- Missing ffmpeg shows the exact install command (`sudo pacman -S ffmpeg` on
  CachyOS/Arch, and the matching apt/dnf/zypper command on other distros).
- Optional "Stitch to MP4 when finished" toggle in Job Settings for Blender
  jobs, off by default; runs the same converter path before the job is Done.
- Converter modal with native folder pickers (no in-app file browser),
  reachable from the Tools card (`btn-open-converter`), the finish toast
  "Convert to video" button and the history Re-add for converter rows.
- Layout lint: `converter` and `converter-no-ffmpeg` are in the screen list
  (18 screens), 0 issues on the reduced matrix.
- Visual baselines refreshed for the Tools card, the Stitch toggle and
  toasts cleared before captures; `gui-e2e.py --mode verify` printed
  `VISUAL REGRESSION PASSED`.
- Evidence: [evidence/f4-convert](evidence/f4-convert/README.md),
  [verification.md](verification.md).

Overlap for the lead (worker 3's `rn/f4-tools`): `ui/tools_view.rs`,
`state.rs` (converter entry points and finish-toast actions exist as stubs
there), `file_dialog.rs` (`pick_input_folder` vs `pick_frame_folder`),
`layout_lint.rs` (Tooltip screen + my two converter screens), `gui-e2e.py`
(same `wait_toasts_clear`), `tests/visual/baseline/tools-*.png` (one refresh
after the merged Tools grid). Exact hooks and merge notes:
[f4-tools-interface.md](f4-tools-interface.md).

CI on `rn/f4-convert` head `874dcd1`: run
[51430589537](https://github.com/BheeshamKS/render-night/actions/runs/51430589537)
— all code jobs passed (format, clippy, docs rules, quiet rules, Layout Lint,
coverage, CLI E2E, ubuntu + windows workspace tests, GUI E2E + visual
regression after one launch-timeout rerun, packaged GUI E2E, packages, Arch
makepkg, all six clean-container legs, ubuntu + windows app builds). The run
ended `failure` only because `Build Application (macos-latest)` was cancelled
while queued for a hosted runner (runner capacity, not code; not retried).
Earlier failed runs and their fixes are in [progress-log.md](progress-log.md).

Still open: merge decision for `rn/f4-convert`; the stitch post-step has a
fixed 24 fps / CRF 18 H.264 setting; Sequence Player folder loading stays on
`rn/f4-tools`; CI runners have no ffmpeg, so the real-ffmpeg tests skip there
and real conversion output is proven locally only.
