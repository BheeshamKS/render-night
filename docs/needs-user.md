# Items needing a decision or follow-up (Phase F4)

## Worker 5 — menus and tooltips

- **Shared base `rn/f4-base` not on origin.** `git ls-remote` showed only
  `rn/f4-display`, `rn/f4-integrate` and `rn/f4-tools`. `tools/quiet-run.sh` was
  copied locally in this worktree (untracked, not committed) to obey the quiet
  rules; when `rn/f4-base` lands it should replace this local copy.
- **Layout-lint harness not available.** Worker 1's `layout_lint` /
  `render-night-gui --layout-lint` was still uncommitted in the layout worktree
  when this branch finished. Popup/tooltip clipping checks are therefore in
  `ui/tooltip.rs` + `ui/context_menu.rs` unit tests and
  `tools/e2e/menus-e2e.py`; they should be added to `--layout-lint` during
  integration once it exists.
- **Shared `CARGO_TARGET_DIR` races.** Concurrent workers overwrite rn-core
  artifacts and test/GUI binaries in the shared `$CARGO_TARGET_DIR`
  (`render-night`). Mitigation used here:
  `cargo clean -p rn-core` before a gate/build and copy `render-night-gui` +
  `rn-mock-blender` to a private path before an e2e. CI is not affected.
- **Row action buttons changed from kit `<button>` to painted `div()`** so
  right-click and hover reach BUI (select tick, Edit, remove, Basic mode and
  warning chips, Resume, modal close buttons). Visual baselines (if any check
  these screens) may need regeneration on the integration branch.
