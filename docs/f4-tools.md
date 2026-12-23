# Phase F4 · Worker 3: Tools, Sequence Player, discoverability

Branch: `rn/f4-tools` (based on `rn/f4-integrate`).

## What ships

- **Sequence Player load step.** Choose a frames folder through the native
  folder picker (no in-app file browser). `crates/rn-app/src/player/scan.rs`
  groups the image files by prefix / digit width / suffix / extension, picks
  the biggest group and expands any `#` run in the pattern. The player then
  decodes real PNG frames through the existing decode pool, ring buffer and
  RAM cache.
  - Transport and view controls: `btn-seq-prev`, `btn-seq-play`,
    `btn-seq-next`, `btn-seq-fit`, `btn-seq-hud`, `btn-seq-choose-folder`,
    `btn-seq-close`.
  - Playback repaints on a 16 ms timer thread while the player is open
    (`rn-sequence-repaint`), so frames advance without mouse movement.
- **Real Tools card grid.** Sequence Player, Converter and Render Presets
  Manager. Each card has a working handler:
  `btn-open-sequence-player`, `btn-open-converter`, `btn-open-presets`.
  Presets Manager is the existing real presets screen.
- **No Grade card.** Base has no Grade screen, so no Grade card or action is
  shown. `tools_view::QUICK_GRADE_ENTRY_AVAILABLE = false` is the reserved
  entry point; a test asserts the card is absent. Quick Grade lives on the
  unmerged `rn/grade-g0` branch (`70782d2`), untouched here.
- **Discoverability.**
  - Tools is a top-level nav item (`nav-tools`).
  - First-run Queue hint (`tools-hint`) with `btn-open-tools-hint` and
    `btn-dismiss-tools-hint`; dismissal is remembered.
  - Completion toast has **Open Folder**, **View Frames**,
    **Convert to video** actions (`ToastActionKind::{OpenFolder,ViewFrames,ConvertToVideo}`).
  - History rows have `Folder` / `Frames` / `Convert` buttons.
  - Finished Queue job rows have `Folder` / `Frames` / `Convert` buttons.
  - Preview dock (Monitor Dock → Preview) has `btn-preview-choose-frames` and
    `btn-preview-view-frames`; last chosen frames folder is reused.

## Entry points for other F4 workers

| Worker | Owner | Interface / drop-in notes |
| --- | --- | --- |
| Converter (`rn.f4-convert`) | Worker 4 | `AppState::open_converter()` and `open_converter_for_folder(dir: PathBuf)` store `converter_request: Option<PathBuf>`. The Tools card, toast action, History row and job-row `Convert` buttons all call `open_converter_for_folder`. Worker 4 replaces the body of `open_converter` / `open_converter_for_folder` with the real converter screen or job enqueue; no callers need to change. |
| Toast widget | Worker 2 | Toasts now have `actions: Vec<ToastAction>`, `dismiss_toast(id)`, `prune_expired_toasts(now)` (8 s expiry) and a close button. The render lives in `ui/toasts.rs`; ids `btn-toast-{open-folder,view-frames,convert}-{idx}`, `btn-toast-close-{id}`, `btn-toast-undo-{id}`. Worker 2 can replace the widget layout and keep the state API. No Grade action is included. |
| Preview dock | Worker 2 | Preview tab has `btn-preview-choose-frames` and `btn-preview-view-frames` wired to `prompt_sequence_folder` / `open_sequence_for_job`. A real preview image in the dock was not added; Worker 2 can replace the placeholder body and keep these buttons. |
| Context menus / tooltips | Worker 5 | The new row and toast buttons are plain buttons with stable ids, so context-menu / tooltip wrappers can target them. No new context-menu or tooltip code was added. |
| Layout lint | Worker 1 | New controls use the same row / wrapping patterns as the existing UI; no layout-lint exceptions were added. |

## Output folder resolution

`resolve_output_dir` mirrors the supervisor and the mock runner:
`//` is relative to the `.blend` parent, the pattern is expanded with
`rn_core::ranges::{context_for,expand_output_pattern}`, and a relative pattern
is joined to the raw output dir. Because the mock runner resolves a `//` dir
twice while real Blender resolves it once, the resolver picks the candidate
folder that actually contains a detected frame sequence.

## Evidence

All in `docs/evidence/f4-tools/e2e/` from the run recorded in
`docs/evidence/f4-tools/e2e/gui.log` (PASS, exit 0).

| Check | Proof |
| --- | --- |
| First-run Queue hint and Tools nav | [01-empty.png](evidence/f4-tools/e2e/01-empty.png) |
| Tools cards, no Grade card | [01b-tools-cards.png](evidence/f4-tools/e2e/01b-tools-cards.png) |
| Real PNG folder loaded, pattern `shot_####.png`, 8 frames | [01c-sequence-frame-1.png](evidence/f4-tools/e2e/01c-sequence-frame-1.png) |
| Next / Prev step real frames | [01d-sequence-frame-2.png](evidence/f4-tools/e2e/01d-sequence-frame-2.png) |
| Play advances frames 1..8, then Pause | [01e-sequence-playing.png](evidence/f4-tools/e2e/01e-sequence-playing.png) |
| Preview dock opens the player | [01f-preview-dock-player.png](evidence/f4-tools/e2e/01f-preview-dock-player.png) |
| Completion toast actions | [04a-toast-actions.png](evidence/f4-tools/e2e/04a-toast-actions.png) |
| Toast View Frames opens player | [04b-toast-view-frames-player.png](evidence/f4-tools/e2e/04b-toast-view-frames-player.png) |
| History row View Frames opens player | [04c-history-view-frames-player.png](evidence/f4-tools/e2e/04c-history-view-frames-player.png) |
| Finished job row Frames opens player | [04d-job-row-view-frames-player.png](evidence/f4-tools/e2e/04d-job-row-view-frames-player.png) |

Commands:

```bash
RN_POWER_DRYRUN=1 tools/quiet-run.sh cargo test -p rn-app --test f4_tools_test --test tools_tab_test
RN_POWER_DRYRUN=1 tools/quiet-run.sh python3 tools/e2e/gui-e2e.py --mode e2e \
    --binary "$CARGO_TARGET_DIR/debug/render-night-gui" \
    --mock-blender "$CARGO_TARGET_DIR/debug/rn-mock-blender" \
    --out "$PWD/docs/evidence/f4-tools/e2e"
```

Unit / widget tests: `crates/rn-app/tests/f4_tools_test.rs` (7 passed) and
`crates/rn-app/tests/tools_tab_test.rs` (3 passed). Both suites were also
part of the `cargo test --workspace` gate.

## Not verified / limits

- The GUI e2e runs with the mock Blender and the native-picker test overrides
  (`RN_TEST_FOLDER` / `RN_TEST_FILES`), not a live desktop dialog. A real
  desktop native folder picker is **UNVERIFIED**.
- The mock frames from a finished job are 1x1 PNGs; stepping/playing real
  160x90 PNGs is verified with the scratch frame folder only.
- Converter is an entry point only (`rn.f4-convert` handled by Worker 4).
- No Grade card or Grade action (reserved as above).
- Preview dock still shows its existing placeholder image; only its buttons
  are wired.
