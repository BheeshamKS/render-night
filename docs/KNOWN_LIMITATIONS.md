# Known limitations

Current truth for `rn/f4-integrate` on 2026-12-22 (after Phase F4). Nothing
here is a hidden stub: the UI does not show a button that does nothing.

## Still open after F4

### Heavy UI clipping and overlapping (UNVERIFIED fix, root cause known)

The 0.1.0 manual-test clipping on the user's KDE desktop is reproduced on
private Xvfb and documented with the root causes in [f4-repro.md](f4-repro.md).
No layout fix is in `rn/f4-integrate`: worker 1's layout lint and clipping
fixes were never pushed (uncommitted in the `f4-layout` worktree). Still
broken at 1280x800 and 1100x700 when a job is selected and Job Settings is open:

- The bulk bar label `✓ 1 job(s) selected` wraps to three lines and the bulk
  buttons paint under the Job Settings drawer (`Deselect` is 36 px under the
  drawer at 1280x800 and 216 px at 1100x700).
- The expanded dock header covers the lower Job Settings / Settings content;
  the work area is missing `min_h(0)` so it does not shrink above the dock.
- The Render Metrics box is clipped at the bottom of the fixed 240 px dock at
  every size, including 1920x1080.
- On the Keyboard Shortcuts sheet, Settings page kit controls (sliders, the
  Crash Retry Policy dropdown, `Clear Ignored`) paint on top of the opaque
  modal panel.
- At `BUI_UI_SCALE` 1.25 / 1.5 / 2.0 the logical window shrinks while fixed
  heights stay, so the overlap gets worse. The user's desktop runs scale 1.0.

Reproduction evidence: [docs/evidence/f4-repro/](evidence/f4-repro/)
(`96dpi-1280x800/03-editor-and-dock.png`, `96dpi-1100x700/03-editor-and-dock.png`,
`scale1.5-1280x800/03-editor-and-dock.png`, `05-shortcuts-sheet.png`).

### No automatic layout lint yet

`render-night-gui --layout-lint --out <report.json>` does not exist on
`rn/f4-integrate`. Worker 1's harness is uncommitted in the `f4-layout`
worktree. Therefore:

- the size/scale matrix has no automatic lint;
- tooltip and context-menu bounds are covered by unit tests
  (`crates/rn-app/src/ui/tooltip.rs`, `ui/context_menu.rs`) and
  `tools/e2e/menus-e2e.py` (1280x800), not by a layout lint;
- preview and toast states are covered by `f4_display_test` and
  `tools/e2e/f4-display-e2e.py`, not by a layout lint;
- the real-desktop layout check stays UNVERIFIED.

### Tools page discoverability and the grading page

The user could not find the Tools page or the grading page from the main
screen. No Tools-grid or navigation change is in `rn/f4-integrate` (worker 3's
Tools grid is on the unmerged partial branch `rn/f4-tools`, commit `6580145`).
Quick Grade / the grading page is not in this build; `rn/grade-g0` was not
touched.

### Sequence Player and Format & Proxy Converter

Neither is in `rn/f4-integrate`. They were removed from the Tools tab in Phase
F3 when they had no handler.

| Tool | Why it is not in this branch | Where partial work is |
| --- | --- | --- |
| Sequence Player | Nothing loads frames into it on this branch. | Unmerged branch `rn/f4-tools` (`6580145`): folder scan + player loading, new e2e not run on the integration branch. |
| Format & Proxy Converter | No ffmpeg job kind on this branch. | Unmerged branch `rn/f4-convert` (`c6d7bd2`): real ffmpeg convert job kind, progress/cancel, stitch-to-MP4 post-step, converter modal. |
| Render Presets Manager | **Kept.** Real: create, export, import and copy overrides, driven by `state.presets`. | Nothing. |

The two unmerged branches are listed with their open files in
[needs-user.md](needs-user.md) section 3; the user decides whether to finish
and merge them.

## Output path previews

The preview in the job editor expands `{project}`, `{scene}` and `{camera}`
from the blend file name and the job overrides. A token inside a path that came
straight from the `.blend` is left for Blender, as the file intended.

## Popups, tooltips and context menu

The 2026-12-22 clipping audit ([notes](clipping-audit-2026-12-22.md),
[report](evidence/clipping-audit-2026-12-22/report.json)) covers only the
reachable dropdown popups at 1100x700, 1280x800 and 1920x1080. It does not
cover the selected-job + Job Settings + expanded-dock state, which is the
clipping reported above.

- **Right-click context menu (BUG-11) fixed.** Right-click on a job row body
  or any painted row control opens a six-item menu clamped inside the window;
  Escape or a left click outside closes it. BUI kit `<button>` widgets swallow
  right-click and hover, so job row action buttons and modal close buttons are
  painted `div()` buttons. Menus exist only for job rows. Verified at 1280x800
  by `tools/e2e/menus-e2e.py` (24/24 checks); flip placement and tiny windows
  are unit-tested. See [evidence/f4-menus](evidence/f4-menus/README.md).
- **Tooltips.** BUI 0.5.1 has no tooltip widget, so icon-only buttons use a
  custom overlay (`crates/rn-app/src/ui/tooltip.rs`): 450 ms hover delay,
  placed below/above or beside the control, clamped inside the window with a
  6 px gap and never covering the control. Tooltips exist only on icon-only
  buttons (toolbar overflow, row select tick, row remove, modal close);
  labelled buttons and kit `<select>` / checkbox widgets have none.
- The context menu and tooltip overlays themselves can still be covered by
  page kit controls in the same way the modal is (open above), because BUI
  paints kit controls in scroll containers above later canvas layers.

## Resolved from the 0.1.0 manual test (2026-12-22)

The user ran the 0.1.0 GUI from `main` (`6c97ac3`) on a CachyOS KDE desktop.
Ground truth screenshots:
[Queue screen with Job Settings open](evidence/manual-ui-2026-12-22/01-queue-ui-clipping-job-settings.png),
[Settings screen with Keyboard Shortcuts sheet open](evidence/manual-ui-2026-12-22/02-settings-keyboard-shortcuts-clipping.png).

| Manual-test issue | Status | Evidence |
| --- | --- | --- |
| Notification toast ("Added 1 .blend file(s) to queue") stayed on screen | **Fixed** on `rn/f4-display`, merged in `rn/f4-integrate`. Info toasts auto-dismiss after about 4 s, warning after about 8 s, errors stay until closed; close button, click and Esc dismiss; at most 3 show, older ones collapse; toasts sit top-centre under the toolbar. A toast still covers the top queue rows while visible. The stack is a tight 420 px column: BUI 0.5.1 repaints the bounding box of an absolutely positioned overlay from the window background, so a transparent full-width wrapper erased the row title and nav badge on the first frame after "Add .blend" (fixed in `a46b88c`; baselines refreshed). | [after 5.5 s idle](evidence/f4-display/mock/02-toast-after-idle-5.5s.png), [queued-jobs baseline](../tests/visual/baseline/queued-jobs-1280x800.png), [e2e report](evidence/f4-display/mock/report.json), [unit log](evidence/f4-display/unit-f4-display.log) |
| Preview dock showed a placeholder instead of the frame | **Fixed** on `rn/f4-display`, merged. The dock shows the last finished frame (PNG/JPEG/WebP/BMP/TGA/TIFF natively, EXR tone-mapped and labelled); video shows a waiting text then an ffmpeg thumbnail after completion. No live sample buffer during a render; the image updates when a frame finishes. | [PNG](evidence/f4-display/mock/preview-png.png), [EXR](evidence/f4-display/mock/preview-exr.png), [real Blender frame](evidence/f4-display/mock/real/real-blender-preview.png), [README](evidence/f4-display/README.md) |
| Right-click context menu unreachable in BUI (BUG-11) | **Fixed** on `rn/f4-menus`, merged. | [evidence/f4-menus](evidence/f4-menus/README.md) |
| Heavy UI clipping and overlapping on Linux | **Open** (see the first section). | [f4-repro.md](f4-repro.md), [evidence/f4-repro](evidence/f4-repro/) |
| Tools page / grading page hard to find | **Open** (see above). | [needs-user.md](needs-user.md) |
