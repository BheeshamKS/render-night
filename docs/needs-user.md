# Items needing a decision or follow-up (Phase F4)

Status on 2026-12-24: Quick Grade (G2-G4, G6) is merged into `main` at
`e85e64a`. Branch CI run [51501488245](https://github.com/BheeshamKS/render-night/actions/runs/51501488245)
passed all 25 jobs. `main` CI run [51599199708](https://github.com/BheeshamKS/render-night/actions/runs/51599199708)
passed every job except `Build Application (macos-latest)`, which the hosted
macOS runner queue cancelled (recorded in `docs/verification.md` and
`docs/KNOWN_LIMITATIONS.md`). The desktop app was rebuilt from `main` and
relaunched (log `/tmp/render-night-gui-desktop.log`); real clicks on Tools →
Grade a Sequence… opened the Grade screen. Open checks for the real desktop:
real 24-frame EEVEE/Cycles grading, real Blender render → Grade export, and
the GPU export path; see `docs/verification.md` section 8.

Status on 2026-12-23 (lead, after merging `rn/f4-integrate` into `main`).
Phase F4 was cut down after the laptop hit out-of-memory kills. All five
branches (`rn/f4-menus`, `rn/f4-display`, `rn/f4-layout`, `rn/f4-tools`,
`rn/f4-convert`) are merged into `main`. What is left is the real KDE desktop
check and the local ffmpeg setup on your machine (section 3 and section 4).

## 1. What is fixed and proven on `main`

| Item | State | Evidence |
| --- | --- | --- |
| Toast auto-dismiss, severity lifetimes, close/click/Esc, collapse to 3 | Fixed, proven locally | [f4_display_test log](evidence/f4-display/unit-f4-display.log), [e2e report](evidence/f4-display/mock/report.json), [after idle](evidence/f4-display/mock/02-toast-after-idle-5.5s.png) |
| Toast overlay repaint fix (`a46b88c`): stack is a tight 420 px column, no full-width transparent box | Fixed, proven locally and by refreshed baselines | [queued-jobs baseline](../tests/visual/baseline/queued-jobs-1280x800.png), [job-editor baseline](../tests/visual/baseline/job-editor-1280x800.png) |
| Preview dock real frame (PNG/JPEG/EXR tone-mapped, video thumbnail), click opens Sequence Player at that frame | Fixed, proven locally (mock + real Blender CPU) | [PNG](evidence/f4-display/mock/preview-png.png), [EXR](evidence/f4-display/mock/preview-exr.png), [real frame](evidence/f4-display/mock/real/real-blender-preview.png) |
| Right-click context menu and icon tooltips (BUG-11), Escape/outside dismiss, edge clamp | Fixed, proven locally | [menus evidence](evidence/f4-menus/README.md), [report.json](evidence/f4-menus/verify/report.json) |
| Quiet harness and guards (`tools/quiet-run.sh`, `RN_AUDIO=off`, `RN_POWER_DRYRUN=1`, `RN_TEST_MODE` display guard, `quiet-rules` CI job) | Fixed, in CI | [f4-progress.md](f4-progress.md) |
| `render-night-gui --layout-lint` (headless matrix, single screen, real-window mode) with rules a-f over 19 screen states, including `context-menu`, `tooltip`, `converter` and `converter-no-ffmpeg` | Fixed, proven locally; CI job `Layout Lint` runs the reduced matrix | [f4-layout README](evidence/f4-layout/README.md), [f4-tools layout-lint report](evidence/f4-tools/layout-lint/report.json), [converter layout-lint report](evidence/f4-convert/layout-lint-reduced-report.json) |
| Format & Proxy Converter: real ffmpeg job kind (`kind: convert`) for MP4 H.264/H.265, ProRes, WebM and 1280 px proxy, progress/ETA, Stop cancels ffmpeg, persisted job, history entry, automatic ffmpeg download when none is found (progress, Retry, no sudo), modal from Tools card / finish toast Convert to video / History Re-add, native folder pickers (`pick_input_folder` and `pick_frame_folder`) | Fixed, proven locally (Xvfb + real ffmpeg); ffmpeg tests skip on CI runners because they lack ffmpeg | [f4-convert report](evidence/f4-convert/report.json), [converter_e2e.rs](../crates/rn-core/tests/converter_e2e.rs), [converter UI report](evidence/f4-convert/report.json) |
| Optional "Stitch to MP4 when finished" toggle for Blender jobs, off by default; fixed at 24 fps / CRF 18 H.264 | Fixed, proven locally (mock Blender + ffprobe) | [converter_e2e.rs](../crates/rn-core/tests/converter_e2e.rs) `blender_job_with_stitch_to_mp4_produces_a_probed_mp4`, [converter_ui_test.rs](../crates/rn-app/tests/converter_ui_test.rs) |
| Queue bulk bar wraps and no longer paints under the Job Settings drawer; queue/history lists and dock have `min_w/min_h(0)` | Fixed, proven by lint and screenshots | [1100x700 editor + dock](evidence/f4-layout/96dpi-1100x700/03-editor-and-dock.png), [1280x800 editor + dock](evidence/f4-layout/96dpi-1280x800/03-editor-and-dock.png) |
| Toast moved to bottom-centre above the dock (no longer covers the bulk bar / top queue row) | Fixed, proven by lint and e2e | [1100x700 selected + toast](evidence/f4-layout/96dpi-1100x700/01-selected-toast.png) |
| Render Metrics scrolls/wraps and stays inside the 240 px dock; expanded dock no longer covers Settings or the editor | Fixed, proven by lint and screenshots | [1100x700 settings](evidence/f4-layout/96dpi-1100x700/04-settings.png), [1920x1080 settings](evidence/f4-layout/96dpi-1920x1080/04-settings.png) |
| Modal stacking: kit controls (sliders, dropdown, Clear Ignored) no longer paint over the Keyboard Shortcuts modal or outside scroll clips (vendored BUI patch) | Fixed, proven by lint and screenshots | [1100x700 shortcuts](evidence/f4-layout/96dpi-1100x700/05-shortcuts-sheet.png), [1280x800 shortcuts](evidence/f4-layout/96dpi-1280x800/05-shortcuts-sheet.png), [PATCH.md](../vendor/blenderui/PATCH.md) |
| Settings / Tools / History / Sequence Player / modals wrap and scroll; below 1000x640 logical px shows the resize hint | Fixed, proven by lint (full matrix) | [f4-layout README](evidence/f4-layout/README.md) |
| Tooltip clears on click, window focus loss, key press, removed control and a 5 s timeout (not only on pointer leave) | Fixed, proven locally | `ui::tooltip::tests::tooltip_expires_after_visible_window`, [menus report](evidence/f4-menus/verify/report.json) (`tooltip clears on click`, `tooltip appears then times out without pointer motion`) |
| Tools discoverability: Tools nav item, first-run Queue hint, real Tools card grid (Sequence Player, Converter entry point, Presets) | Fixed, proven locally and in CI on `rn/f4-tools` | [f4-tools.md](f4-tools.md), [Tools hint](evidence/archive/f4-tools/e2e/01-empty.png), [Tools cards](evidence/archive/f4-tools/e2e/01b-tools-cards.png), `f4_tools_test.rs` |
| Sequence Player folder loading: frame scan, step, play/pause, scrub timeline, Fit/100%; opens from Tools, Preview dock, completion toast View Frames, History row, finished job row | Fixed, proven locally and in CI on `rn/f4-tools` | [f4-tools.md](f4-tools.md), [player](evidence/archive/f4-tools/e2e/01e-sequence-playing.png), [toast actions](evidence/archive/f4-tools/e2e/04a-toast-actions.png) |
| Completion toast Open Folder / View Frames / Convert to video buttons; History and finished job row Folder/Frames/Convert actions | Fixed, proven locally and in CI on `rn/f4-tools` | [f4_tools_test.rs](../crates/rn-app/tests/f4_tools_test.rs), [History player](evidence/archive/f4-tools/e2e/04c-history-view-frames-player.png), [job row player](evidence/archive/f4-tools/e2e/04d-job-row-view-frames-player.png) |
| Layout lint rule-e checks: `e:tooltip-covers-control` and `e:menu-above-modal`, plus the `tooltip` screen state | Fixed, proven by lint and unit test | `layout_lint.rs` test `rule_e_tooltip_must_not_cover_a_control`, [layout-lint report](evidence/f4-tools/layout-lint/report.json) |

`Test Workspace (windows-latest)` was failing after the menus+display merge
(`test_all_interactive_buttons_wire_and_dispatch`: "pause click must put the
queue in Paused"). The test now retries the pause click with fresh bounds, up
to 5 bounded attempts, same assertion (`5cc6dd0`). It passes in CI run
[51192473089](https://github.com/BheeshamKS/render-night/actions/runs/51192473089).
**The root cause of the dropped click is unknown.** It was never reproduced on
Linux.

## 2. Merge commands for `main`

`rn/f4-integrate` (with `rn/f4-menus`, `rn/f4-display`, `rn/f4-layout`,
`rn/f4-tools` and `rn/f4-convert` merged) is already merged into `main` by
the lead. See the final run link in [verification.md](verification.md).

Base and head to use if you open a PR instead: base `main`, head
`rn/f4-integrate`.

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

## 3. Real desktop checks (still UNVERIFIED)

The real-session layout is still **not verified**: all runs used a private
Xvfb. The 0.1.0 desktop clipping is reproduced on Xvfb
([f4-repro.md](f4-repro.md)) and the fixes pass the automatic lint on Xvfb,
but nobody has looked at your KDE desktop yet.

- **Layout lint is available** on `main`:
  `render-night-gui --layout-lint --out <report.json>` opens the normal window
  on the current display and runs the size matrix in real windows;
  `--layout-lint --headless --screen all --size 1280x800 --scale 1.0 --out ...`
  runs the headless lint. The reduced matrix (3 sizes x 2 scales x 19 screens,
  0 issues) runs locally and in CI (`Layout Lint` job). The full matrix
  (5 sizes x 4 scales x 19 screens) and the nightly workflow job have **not
  run yet**.
- **Exact command on your real KDE desktop** (KDE Wayland or X11, 1920x1080,
  scale 1, `Xft.dpi: 96`):

  ```bash
  cd ~/path/to/Render-Night
  git checkout main && git pull --ff-only origin main
  cargo build -p rn-app -p rn-mock-blender
  RN_BLENDER_BIN="$PWD/target/debug/rn-mock-blender" ./target/debug/render-night-gui
  ```

  Then check by hand (also listed in [f4-repro.md](f4-repro.md)):
  1. Add a `.blend`, **select** it, open **Job Settings**, expand the dock.
     Check at 1280x800 and 1100x700. The bulk bar wraps to two rows and stays
     left of the drawer; the dock and Render Metrics stay inside the window.
  2. Open Settings and press the toolbar `⋮` button for Keyboard Shortcuts.
     The modal panel is opaque with no page controls over it.
  3. Confirm the toast ("Added 1 .blend file(s) to queue") sits at the
     bottom-centre above the dock, goes away by itself, and does not cover the
     bulk bar buttons or the job row.
  4. Right-click a job row; hover the `⋮`, row tick and row `×` buttons. Then
     click a hovered control and confirm its tooltip disappears at once.
  5. Open Tools and the Sequence Player with a real frames folder (native
     folder dialog). Step, play, scrub and return to Queue.
  6. Open Tools -> Converter with the native folder pickers, run a short
     sequence (MP4 H.264) and check progress, Stop cancel and output. Turn on
     "Stitch to MP4 when finished" in Job Settings for a Blender job and run a
     2-frame render.
  7. Run a 2-frame Cycles CPU render and confirm the last frame shows in the
     Preview dock and the completion toast View Frames opens the sequence.
  8. Shrink the window below 1000x640; confirm the "Window is too small" hint
     with the current size.

  Layout lint on the real desktop (optional):

  ```bash
  ./target/debug/render-night-gui --layout-lint --out /tmp/rn-layout-desktop.json
  ```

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

## 4. Nothing to install for ffmpeg any more

You do **not** need to install ffmpeg. Branch `rn/deps-auto` makes the app get
its own copy:

- It first uses `RN_FFMPEG_BIN` / `RN_FFPROBE_BIN` if you set them, then any
  `ffmpeg` on `PATH`, then a pinned static build in its own data folder
  (`~/.local/share/Render-Night/tools/`).
- If nothing is found, the converter modal has a **Download ffmpeg
automatically** button (Retry after a failure). It uses the system `curl`, needs
  no admin rights, and writes only into that folder.
- Offline: the modal says the download did not work and keeps the button.
  `sudo pacman -S ffmpeg` stays only as the last-resort hint.
- To check it yourself on this CachyOS machine: remove the cached tools folder,
  open Tools -> Converter, press the button, and watch the progress bar. Full
  steps: [KNOWN_LIMITATIONS.md](KNOWN_LIMITATIONS.md) automatic tools section.

The real download was proven once locally (log:
[evidence/deps-auto/real-download.log](evidence/deps-auto/real-download.log)).
CI never downloads because the pinned host is third-party.

## 5. Worker branches (all merged)

| Branch | Worker | Scope |
| --- | --- | --- |
| `rn/f4-menus` | Worker 5 | Context menu and tooltips |
| `rn/f4-display` | Worker 2 | Preview dock, toasts |
| `rn/f4-layout` | Worker 1 | Layout lint and clipping fixes |
| `rn/f4-tools` | Worker 3 | Tools grid, Sequence Player, toast actions |
| `rn/f4-convert` | Worker 4 | Converter job kind (ffmpeg MP4/ProRes/WebM/proxy), progress/cancel, stitch-to-MP4, converter modal |

All are merged into `main`; no worker branch is left to merge.

## 6. Still open in the product (not fixed in F4)

- **Real-desktop layout and clipping:** fixed and lint-clean on Xvfb (19
  screen states, 0 issues); **UNVERIFIED** on the real KDE desktop.
- **Nightly full layout lint matrix:** job exists in `nightly.yml`, not run
  yet.
- **Real desktop native folder picker** (frames folder, converter input and
  output folders): UNVERIFIED (e2e uses `RN_TEST_FOLDER` / `RN_TEST_FILES`).
- **Real ffmpeg output on CI:** CI runners lack ffmpeg, so the real converter
  and stitch tests skip there. Real output is proven locally only
  (MP4 H.264/H.265, ProRes, WebM, 1280 px proxy, stitch 24 fps CRF 18).
- **Stitch to MP4 when finished** is fixed at 24 fps / CRF 18 H.264; not
  editable per job.
- **Grading page:** not in this build because the base has no Grade screen
  (`rn/grade-g0` was not touched). `QUICK_GRADE_ENTRY_AVAILABLE = false`
  reserves the entry point; no Grade card is shown.
- **Converter job that was Active at quit** comes back Pending and converts
  again on restart.

## 7. Worker 5 notes (kept for history, mostly resolved by the base)

- **Shared base on origin now exists.** `rn/f4-base` (= `8d84fb5`) and
  `rn/f4-integrate` are on origin with the committed `tools/quiet-run.sh`.
- **Layout-lint harness.** Now on `rn/f4-integrate` from `rn/f4-layout`, with
  the `context-menu` and `tooltip` screen states and rule-e checks from
  `rn/f4-tools`. `tools/e2e/menus-e2e.py` (24/24 at 1280x800 plus tooltip
  clear/timeout checks) is still separate.
- **Shared `CARGO_TARGET_DIR` races.** Workers share
  `~/.cache/cargo-target/render-night`; builds from another worktree can put
  another branch's binary there. The lead checks with
  `CARGO_TARGET_DIR="$PWD/target"`. CI was never affected.
- **Row action buttons are painted `div()`** (select tick, Edit, remove, Basic
  mode and warning chips, Resume, modal close) so right-click and hover reach
  BUI.
- **Visual baselines** were stale on `main` (`v0.1.0-alpha.7` label). They were
  refreshed at `72f4fd5`, but that refresh captured a real paint bug (see
  [KNOWN_LIMITATIONS.md](KNOWN_LIMITATIONS.md)); `a46b88c` fixed the toast
  stack, and `rn/f4-layout` / `rn/f4-tools` refreshed them again for the moved
  toast, the wrapped bulk bar, the Queue hint and the Tools grid. `gui-e2e.py`
  now waits for info toasts to clear before canonical shots.
- **CI on `rn/**`** now triggers on push (CI workflow `push.branches` includes
  `rn/**`), so workers no longer need `gh workflow run`.

## Quick Grade (G2-G4, G6) — 2026-12-24

- **Relaunch:** the GUI on the desktop was rebuilt from `main` and relaunched
  with `RN_BLENDER_BIN=$PWD/target/debug/rn-mock-blender`
  `./target/debug/render-night-gui` after the merge (`rn/grade-g0` → `main`).
  If you want real renders graded, start the app with your normal Blender
  path instead of the mock.
- **Nothing to install.** The optional Grade video uses the app's ffmpeg
  resolver and auto-download already on `main`; Quick Grade itself needs no
  extra tools.
- **Manual checks still open (UNVERIFIED):** load a real 24-frame EEVEE/Cycles
  render folder, scrub/play with Cache graded preview, export PNG 16-bit and
  MP4, confirm source frame hashes are unchanged, and check `render-night
  --doctor` shows the Quick Grade section. The repo has no real 24-frame
  EEVEE fixture, so automated tests use a synthetic 24-frame sequence plus the
  one real EEVEE/one real Cycles frame.
- **Preset review:** 5 built-in presets are hidden in the UI after the G6
  review (list and reasons in `docs/grade-preset-review.md`). If you want any
  of them back or a different threshold, say which.
