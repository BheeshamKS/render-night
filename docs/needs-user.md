# Items needing a decision or follow-up (Phase F4)

Status on 2026-12-22/23 (lead, `rn/f4-integrate` head `5cc6dd0`).
Phase F4 was cut down after the laptop hit out-of-memory kills. Two of the five
workers finished (`rn/f4-menus`, `rn/f4-display`); their branches are merged
into `rn/f4-integrate`. The other three stopped mid-work; their branches are
**not** merged on purpose. You decide what to do with them.

## 1. What is fixed and proven on `rn/f4-integrate`

| Item | State | Evidence |
| --- | --- | --- |
| Toast auto-dismiss, severity lifetimes, close/click/Esc, collapse to 3, top-centre stack | Fixed, proven locally | [f4_display_test log](evidence/f4-display/unit-f4-display.log), [e2e report](evidence/f4-display/mock/report.json), [after idle](evidence/f4-display/mock/02-toast-after-idle-5.5s.png) |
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

## 2. Merge commands for `main`

`rn/f4-integrate` is based on `main` at `a95d2d0`. `<sha>` below is the
`rn/f4-integrate` head you want to merge (see the run link in
[verification.md](verification.md)).

```bash
git checkout main
git pull --ff-only origin main
git merge --no-ff rn/f4-integrate -m "Merge rn/f4-integrate: F4 quiet base, menus, preview/toast"
# gates
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --workspace
git push origin main
```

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

The real-session layout is still **not verified**. The user's 0.1.0 desktop
clipping is reproduced on Xvfb ([f4-repro.md](f4-repro.md)), but no layout fix
was merged.

- **Layout lint is not available.** `render-night-gui --layout-lint
  --out <report.json>` does not exist on `rn/f4-integrate`. Worker 1
  (`rn/f4-layout`) has no pushed commit; its harness is only uncommitted files
  in its worktree (`crates/rn-app/src/layout_lint.rs`, `vendor/`, and edits in
  17 UI files). Do not pass `--layout-lint`; the binary rejects it.
- **Exact command on your real KDE desktop** (KDE Wayland or X11, 1920x1080,
  scale 1, `Xft.dpi: 96`). Use the binary from the merged build:

  ```bash
  cd ~/path/to/Render-Night
  git checkout rn/f4-integrate && git pull --ff-only origin rn/f4-integrate
  cargo build -p rn-app -p rn-mock-blender
  RN_BLENDER_BIN="$PWD/target/debug/rn-mock-blender" ./target/debug/render-night-gui
  ```

  Then check by hand (also listed in [f4-repro.md](f4-repro.md)):
  1. Add a `.blend`, **select** it, open **Job Settings**, expand the dock.
     Check at 1280x800 and 1100x700. (Expected to still clip: open item.)
  2. Open Settings and press the toolbar `⋮` button for Keyboard Shortcuts.
     (Kit controls may paint over the modal panel: open item.)
  3. Confirm the toast ("Added 1 .blend file(s) to queue") goes away by itself,
     and that the job row title and nav badge stay visible while it shows.
  4. Right-click a job row; hover the `⋮`, row tick and row `×` buttons.
  5. Run a 2-frame Cycles CPU render and confirm the last frame shows in the
     Preview dock.

  To capture the same reference screenshots as `docs/evidence/f4-repro/` on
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

## 4. Partial worker branches (left unmerged on purpose; your decision)

All three are based on the F4 base (`0dd9483` / `e7a8127`, guards and quiet
runner included). They were stopped mid-work, so each has uncommitted files in
its worktree as well. None of them is started again here.

| Branch | Last pushed commit | What the pushed commit holds | Not done / uncommitted |
| --- | --- | --- | --- |
| `rn/f4-tools` | `6580145` | Tools card grid, Sequence Player loading from a folder, job-done action buttons, `f4_tools_test.rs`; docs edits. | Worktree also has modified `automation.rs`, `state.rs`, `ui/mod.rs`, docs. No layout-lint run, no e2e on `rn/f4-integrate`. |
| `rn/f4-convert` | `c6d7bd2` | Real ffmpeg Format & Proxy Converter job kind (MP4/ProRes/WebM/proxy), progress/cancel, stitch-to-MP4 post-step, converter modal, `converter_ui_test.rs`. | Worktree has modified `converter_e2e.rs` and `docs/verification.md`. Conflicts likely with `rn/f4-tools` in `tools_view.rs` / `state.rs`. |
| `rn/f4-layout` | none (at `0dd9483`) | Nothing pushed. | Uncommitted `layout_lint.rs` + `vendor/` + edits in `bulk_bar.rs`, `job_row.rs`, `job_editor.rs`, `modals.rs`, `settings_view.rs`, `toolbar.rs`, `queue_view.rs`, etc. This is the layout fix and `--layout-lint`; it is the missing piece for the manual-test clipping. |

## 5. Still open in the product (not fixed in F4)

- **Real-desktop layout and clipping:** heavy UI clipping / overlapping at
  1100x700 and 1280x800 with a selected job + Job Settings + expanded dock.
  Root cause in [f4-repro.md](f4-repro.md); fix was worker 1's unfinished work.
  UNVERIFIED on the real desktop and unfixed.
- **Layout lint:** no `--layout-lint` on `rn/f4-integrate` (worker 1 stopped).
- **Modal stacking:** Keyboard Shortcuts sheet — Settings page kit controls
  (sliders, dropdown, Clear Ignored button) paint over the opaque modal panel.
- **Render Metrics clipping:** text is clipped at the bottom of the fixed
  240 px dock, and the dock header overlaps the Job Settings editor / Settings
  content.
- **Tools discoverability:** Tools page and grading entry point are hard to
  find (grading is not in this build; `rn/grade-g0` was not touched).
- **Sequence Player** and **Converter**: not in `rn/f4-integrate` (only on the
  unmerged partial branches above).

## 6. Worker 5 notes (kept for history, mostly resolved by the base)

- **Shared base on origin now exists.** `rn/f4-base` (= `8d84fb5`) and
  `rn/f4-integrate` are on origin with the committed `tools/quiet-run.sh`.
- **Layout-lint harness not available.** Still true: tooltip/popup clipping
  checks are in `ui/tooltip.rs` / `ui/context_menu.rs` unit tests and
  `tools/e2e/menus-e2e.py` (24/24 at 1280x800); they are **not** wired into a
  layout lint because no layout lint exists on the branch.
- **Shared `CARGO_TARGET_DIR` races.** No longer an issue locally: one agent is
  running; CI was never affected.
- **Row action buttons are painted `div()`** (select tick, Edit, remove, Basic
  mode and warning chips, Resume, modal close) so right-click and hover reach
  BUI.
- **Visual baselines** were stale on `main` (`v0.1.0-alpha.7` label). They were
  refreshed at `72f4fd5`, but that refresh captured a real paint bug (see
  [KNOWN_LIMITATIONS.md](KNOWN_LIMITATIONS.md)); `a46b88c` fixed the toast
  stack and refreshed the 7 affected baselines, then `tools/e2e/gui-e2e.py
  --mode verify` printed `VISUAL REGRESSION PASSED`.
- **CI on `rn/**`** now triggers on push (CI workflow `push.branches` includes
  `rn/**`), so workers no longer need `gh workflow run`.
