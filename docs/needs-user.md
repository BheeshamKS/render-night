# Items needing a decision or follow-up (Phase F4)

Status on 2026-12-22 (lead, `rn/f4-integrate` at the tip of this branch).
Phase F4 was cut down after the laptop hit out-of-memory kills. Two of the five
workers finished (`rn/f4-menus`, `rn/f4-display`); their branches are merged
into `rn/f4-integrate`. The other three stopped mid-work; their branches are
**not** merged and need your decision.

## 1. Merge commands for `main`

`rn/f4-integrate` is based on `main` at `a95d2d0`. After the CI run on
`rn/f4-integrate` is green:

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

## 2. Real desktop checks (still UNVERIFIED)

The real-session layout is still **not verified**. The user's 0.1.0 desktop
clipping is reproduced on Xvfb ([f4-repro.md](f4-repro.md)), but no fix for
the layout was merged.

- **Layout lint command is not available.** `render-night-gui --layout-lint
  --out <report.json>` does not exist on `rn/f4-integrate`. Worker 1's harness
  is only uncommitted files in the `f4-layout` worktree
  (`crates/rn-app/src/layout_lint.rs`, `vendor/`, and edits in 17 UI files).
  It was not pushed, so it is not in this branch and cannot be run. Until it
  is finished and merged, the size/scale matrix cannot be run on your desktop.
- **Manual check on your KDE desktop** (after merging `rn/f4-integrate`):
  1. Add a `.blend`, **select** it, open **Job Settings**, expand the dock.
     Check at 1280x800 and 1100x700.
  2. Open Settings and press the toolbar `⋮` button for Keyboard Shortcuts.
  3. Confirm the toast ("Added 1 .blend file(s) to queue") goes away by itself.
  4. Right-click a job row; hover the `⋮`, row tick and row `×` buttons.
  5. Run a 2-frame Cycles CPU render and confirm the last frame shows in the
     Preview dock.
- **GPU runs are LOCAL-ONLY and were skipped here.** No GPU/wgpu test and no
  EEVEE/Cycles GPU render ran locally (quiet-mode rule 9). Run on your machine
  when you want that evidence: `tools/manual-verify.sh` (real audio + GPU
  render) and a tiny CPU render with `-t 2`.

## 3. Partial worker branches (not merged; your decision)

All three are based on the F4 base (`0dd9483` / `e7a8127`, guards and quiet
runner included). They were stopped mid-work, so each has uncommitted files in
its worktree as well.

| Branch | Last pushed commit | What the pushed commit holds | Not done / uncommitted |
| --- | --- | --- | --- |
| `rn/f4-tools` | `6580145` | Tools card grid, Sequence Player loading from a folder, job-done action buttons, `f4_tools_test.rs`; docs edits. | Worktree also has modified `automation.rs`, `state.rs`, `ui/mod.rs`, docs. No layout-lint run, no e2e on `rn/f4-integrate`. |
| `rn/f4-convert` | `c6d7bd2` | Real ffmpeg Format & Proxy Converter job kind (MP4/ProRes/WebM/proxy), progress/cancel, stitch-to-MP4 post-step, converter modal, `converter_ui_test.rs`. | Worktree has modified `converter_e2e.rs` and `docs/verification.md`. Conflicts likely with `rn/f4-tools` in `tools_view.rs` / `state.rs`. |
| `rn/f4-layout` | none (at `0dd9483`) | Nothing pushed. | Uncommitted `layout_lint.rs` + `vendor/` + edits in `bulk_bar.rs`, `job_row.rs`, `job_editor.rs`, `modals.rs`, `settings_view.rs`, `toolbar.rs`, `queue_view.rs`, etc. This is the layout fix and `--layout-lint`; it is the missing piece for the manual-test clipping. |

## 4. Worker 5 notes (kept for history, mostly resolved by the base)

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
- **Visual baselines** were stale on `main` (`v0.1.0-alpha.7` label) and after
  the merges. They are refreshed once on `rn/f4-integrate` (18 files,
  `tools/e2e/gui-e2e.py --mode baseline`, then `--mode verify` printed
  `VISUAL REGRESSION PASSED`).
- **CI on `rn/**`** now triggers on push (CI workflow `push.branches` includes
  `rn/**`), so workers no longer need `gh workflow run`.

## 5. Still open in the product (not fixed in F4)

- Heavy UI clipping / overlapping at 1100x700 and 1280x800 with a selected
  job + Job Settings + expanded dock (root cause in [f4-repro.md](f4-repro.md);
  fix was worker 1's unfinished work).
- Keyboard Shortcuts sheet: Settings page kit controls (sliders, dropdown,
  Clear Ignored button) paint over the opaque modal panel.
- Render Metrics text is clipped at the bottom of the fixed 240 px dock, and
  the dock header overlaps the Job Settings editor / Settings content.
- Tools page discoverability and the grading page (grading is not in this
  build; `rn/grade-g0` was not touched).
- Sequence Player and Format/Proxy Converter are not in `rn/f4-integrate`
  (only on the unmerged partial branches above).
