# Render Night — fixes applied against `bugs.md`

Branch: `fix/ship-working-app` · Base for this work: `140fce9` · Updated 2026-11-29 (second pass: selection, BUG-02, BUG-03)

This file reports only what was **changed and checked**. Nothing here is inferred from reading code alone: each row names the evidence. Items that are still broken are in [Still open](#still-open).

---

## 1. Fixed and verified by driving the running app

| Report ID | What was wrong | What changed | How it was verified |
|---|---|---|---|
| **BUG-01** | The title-bar X did nothing; the app could not be quit and an in-flight Blender child could outlive the window | `App::on_window_closed` is now registered: it stops the engine **synchronously** (a detached stop would be torn down by process exit), persists the queue and calls `app.quit()` | Launched with `--demo`, clicked the real X at the button centre → process disappeared from `tasklist` (repeated on two separate launches) |
| **BUG-12** | The drawer's Close did nothing and it could not be dismissed by any route | `Close` is wired to `AppState::close_editor()` | Opened the drawer via `Edit`, clicked `Close` → panel gone, row keeps its `1 modified` chip |
| **BUG-13** | Every control in the job drawer was read-only | Wired: engine, compute device, resolution X/Y, resolution scale, frame start/end/step, samples (engine-aware key), output pattern, and the per-setting `Reset` button. All write through `set_job_override` / `set_job_frame_range`, so overrides stay diffs | Changed engine to EEVEE → label switched to "EEVEE TAA Samples", "modified" + Reset appeared, row chip became `1 modified`; clicked `Reset` → back to Cycles, badges cleared |
| **UI-01 / UI-12** | A Queued job showed a 35 % progress bar and the queue claimed to be rendering | The bar only renders for Active/Paused/Done/Failed; `apply_inspect_result` no longer overwrites the status of a job that has started; the acceptance scenario runs preflight *before* marking job 1 active | Live app now shows `Rendering` + green bar on job 1 and bare Queued rows 2–3 (matches the headless audit) |
| **UI-02 / UI-08 / UI-54 (symptoms)** | At ~980 px the wordmark wrapped to two lines, "When finished:" collided with `Stop`, and file names vanished entirely | Brand block is `flex_shrink_0` + `whitespace_nowrap`, label is nowrap, the file name is a block-level `flex_1` + `min_w(0)` item so it keeps its space and clips at a sensible point | Resized to 980×720 and captured: one-line header, no overlap, all three names visible |
| **UI-10 / UI-27 / BUG-05 / BUG-08** | Mojibake in user-visible strings (`Â·`, `â€"`, `â€¢`) | All 9 damaged literals in `state.rs` replaced with `·`, `—`, `•` | Source grep for the damaged sequences returns nothing; UI shows `Cycles · GPU · OptiX`, `• Frames …` |
| **UI-11** | The Urdu fixture was itself double-encoded, so the row could only ever show garbage | Fixture replaced with the real name `منظر_رینڈر_رات_01.blend`; `init_fonts` now loads a platform Arabic face on Windows (`segoeui`/`tahoma`/`arial`) and the row uses the `arabic` family for non-Latin names | Live row renders the name with real glyphs (no tofu). Shaping/bidi is still absent — see [limits](#still-open) |
| **BUG-10** (history) | `Clear History`, `+ Re-add to Queue`, `Reveal` had no handlers | Wired to `clear_history`, `readd_history_entry`, `reveal_in_file_manager` | Clicked `+ Re-add to Queue` on the first entry → queue count went 3 → 4, the row appeared with `Basic mode` + `! 1 warning` chips and the toast "Re-added … to queue" |
| **UI-48** | Queue and Settings used the same three-line glyph; History looked like an alert dot | History is now a clock face with hands; Settings is a three-track slider bank with offset knobs | Captured the rail at 1280×800: four visually distinct icons |
| **UI-15 / UI-16 / UI-59** | Expanding ALL SETTINGS pushed content past the window bottom with no scroller; field order changed between renders | The panel body is now `flex_1` + `min_h(0)` + `overflow_y_scroll` (header outside the scroller); RNA maps are iterated in sorted key order | Structure verified by reopening the drawer repeatedly: the field order is identical every time. The scroll gesture itself was **not** exercised |

## 1b. Second pass — selection, start guard, resume

| Report ID | What was wrong | What changed | Evidence from the running app |
|---|---|---|---|
| **BUG-09** | Nothing in the queue could be selected, so the bulk bar never appeared | Root cause found: BUI's `Checkbox` paints its own tick and **consumes the press**, and a wrapper `div` inside `uniform_list` is never hit-tested. The tick is now a text `Button` (`btn-select-<job>`) that the list does register | Clicked two rows → "2 job(s) selected", both rows tinted; then `Set EEVEE` → both summaries switched to `EEVEE` with a `1 modified` chip while the unselected row stayed on Cycles |
| **BUG-02** | Start Queue with no Blender flipped the queue to Running and left job 1 "Rendering" at 0 % forever | Two causes: the GUI **never constructed the queue engine**, and `start_queue` never checked that Blender existed. The engine is now attached (own runtime, event bridge, repaint on event) and a start refuses with a toast when no candidate binary can be launched. An explicit `RN_BLENDER_BIN` is authoritative — no silent fallback. `Stop` no longer claims Idle before the engine confirms it | With `RN_BLENDER_BIN=/no/such/blender`: Start Queue ⇒ toast "No Blender found…", queue stays **Idle**, all rows stay Queued, no Active row. With a launchable binary (the mock) the same click actually renders: `Rendering`, monitor `Frame 240/250 · Sample 64/128`, and the run completed all three jobs to `Completed` with history entries |
| **BUG-03** | Resume left the job Paused while the queue said Running | The UI no longer marks jobs Active before the engine starts them (that also made the engine skip job 1); resume now revives the paused job explicitly, and Stop → Stopping → Idle follows the engine | Pause ⇒ row `Paused`, counter frozen at 88/250. Resume ⇒ row reads **Rendering** again. Caveat: under `rn-mock-blender` the child render does not actually continue (frame stays 88) because the mock ignores the runner's `control.json`; see `docs/KNOWN_LIMITATIONS.md` §11 |

Supporting change: `QueueEngine` now reports `Idle` when `Stop` arrives with nothing running (it used to park in `Stopping` forever), and the UI shows a disabled "Stopping…" label instead of a Start button during that window.

Tests: `test_start_refuses_without_a_runnable_blender` added; the acceptance test now asserts the engine-driven `JobStart` transition and the resume assertion checks the row reads `Active`. The tests that start a queue point `RN_BLENDER_BIN` at the workspace mock under a process-wide lock so they no longer depend on the host having Blender.

## 2. Fixed, checked by build/headless render only

| Report ID | Change | Evidence |
|---|---|---|
| UI-07 / UI-09 | Truncation now happens at a usable boundary instead of collapsing to nothing | Captures at 1280 and 980 show full-length names clipped at the row edge |
| BUG-09 | The bulk bar's seven buttons are wired (`bulk_set_engine`, `bulk_set_samples`, `bulk_set_resolution_percentage`, `bulk_reset_overrides`, `bulk_remove_with_undo`, `deselect_all`) | Headless audit with `select_all()` renders the bar; the live path is covered in §1b after the selection control was replaced |
| Repo hygiene | Removed `job_editor_COMMIT2.rs`, `job_editor_HEAD_backup.rs`, orphan `option.rs`, `state_commit1_blocks/`, `state_commit2_helpers.txt` and six one-shot splice scripts from `src/` | `cargo build` green afterwards; `src/ui` now contains only modules referenced by `mod.rs` |

## 3. Commits

```
140fce9  fix(ui): repair double-encoded strings and the non-Latin fixture
9a4eb18  fix(app): quit when the window closes and stop the render first
69f5bc9  fix(ui): stop the header and job rows collapsing at narrow widths
543f1fc  fix(app): load an Arabic-capable fallback font on Windows
6febdd3  fix(queue): keep a rendering job's status when inspect results arrive
60f7b90  feat(editor): make the job drawer functional and closable
0d4e4af  feat(ui): wire history actions, bulk actions and distinct nav icons
f87de32  chore(repo): drop dead build scaffolding and refresh audit screenshots
c7ffd41  docs: report the verified fixes and the remaining defects
b71216d  fix(ui): give each queue row a selectable tick that receives clicks
f0a5ad8  fix(queue): start the real engine and stop faking a render
```

Every commit passed `cargo fmt --check`, `cargo clippy -p rn-app --all-targets -- -D warnings` and `cargo test -p rn-app`. The last full run executed every test binary in the workspace — 9, 10, 11, 2, 6, 7, 7, 4 and 5 tests — with 0 failures. Note: the gates must be run with the GUI **closed** — a running `render-night-gui.exe` locks the binary and `cargo` fails with "Access is denied", which silently skips the tests.

## 4. Design decisions worth knowing

- **Overrides stay diffs.** Nothing writes full values; the drawer writes `{rnaPath: value}` entries only, and `Reset` removes the key so the file default applies again.
- **Drawer summary reads overrides.** The row summary previously showed the inspected engine even after an override, so the drawer and the row disagreed. It now prefers the override.
- **No enforced window minimum.** `window_min_size` was implemented, tested, and reverted: in BUI 0.5.1 it breaks resizing on Windows (window grows, surface keeps the old size, unpainted band). The layout was made resilient instead. Documented as `docs/KNOWN_LIMITATIONS.md` §9.
- **Status ownership.** `apply_inspect_result` may only set `Pending` for a job that has not started; this fixed "Rendering" flipping back to "Queued" mid-render.

## Resolved in Phase F4

| Report ID | What was wrong | What changed | How it was verified |
|---|---|---|---|
| **BUG-11** | Right-click on a job row never opened the context menu. No listener set `state.context_menu`, BUI kit `<button>` widgets swallowed button 3 and hover, and BUI `on_click` is left-button only | Row right-click uses `on_mouse_down(MouseButton::Right, ..)`; the menu is clamped inside the window and closes on Escape or a left click outside; all six items are wired (Edit, Duplicate, Copy/Paste Overrides, Reveal in Folder, Remove). Row icon/action buttons and modal close buttons are painted `div()` buttons so right-click and hover reach BUI; icon-only buttons got a custom tooltip overlay (450 ms delay, clamped, flips, never covers its control) | `tools/e2e/menus-e2e.py` at 1280x800: 24/24 checks pass, screenshots + `report.json` in `docs/evidence/f4-menus/verify/` (repro in `.../repro/`) |

---

## Still open

Not attempted in this pass, in the order I would take them next:

| Report ID | Issue | Note |
|---|---|---|
| **BUG-06 / UI-42** | `✕ 📁 📄 ⌂` still render as tofu in the file browser and modal headers | Needs vector glyphs instead of emoji |
| **UI-44** | File-browser empty-state buttons paint over the modal | Modal mounting/z-order |
| **BUG-15 / BUG-16 / BUG-17** | Tools cards, most Settings controls and the clipped About section are still inert | Settings About is a scroll-container issue like the drawer; Tools needs the sequence player / presets / converter entry points wired |
| **BUG-18** | Toasts still never expire (`expires_at` is written, never read) | Needs a repaint source to retire them |
| **BUG-19 / UI-53** | Duplicate `btn-toggle-dock` id, Expand dock inert | |
| **UI-46** | Shortcuts modal opened once and then refused to reopen | Needs the modal state traced |
| **BUG-03 residual** | A resumed render does not actually continue under the mock (frame stays put) | The state fix is in; the child-process resume needs a real Blender run to confirm (`docs/KNOWN_LIMITATIONS.md` §11) |
| **UI-39 / UI-52 / UI-56–58** | Settings About clipping, monitor-bar emphasis, type scale, corner radii, contrast | Polish pass |
| **UI-54** (root) | No minimum window size is enforced | Not fixable in-app: `window_min_size` breaks resizing in BUI 0.5.1 (`docs/KNOWN_LIMITATIONS.md` §9). The layout now degrades instead of collapsing, which is the symptom-level fix |

### Verification that was not possible

- **Real rendering, queue completion, shutdown countdown, crash recovery, skip-report, basic-mode/warnings dialogs, sequence player playback, presets, converter, diagnostics report, dock tabs/sparkline** — no real Blender or renders in this environment; entry points were dead in the build under test.
- **Hover / focus / pressed styling** — the UI is a GPU canvas with no accessibility tree, so only clicks and resulting pixels can be observed.
- **Drawer scrolling gesture** — the scroller is structurally correct but I did not wheel inside it; the field order and bottom reachability were checked by reopening.
- **History filtering** — the status dropdown still has no handler (unchanged).

## Assumptions

- The acceptance scenario (`--demo`) is the intended showcase state; I corrected its internal consistency (preflight ordering) rather than leaving a fixture that contradicts itself.
- Truncation is accepted as edge-clipping rather than ellipsis: BUI 0.5.1 exposes `truncate()` but no `text-overflow` control, and it does not ellipsize a block-level flex item. Adding `…` by measuring text was out of scope.
- `--headless-audit` output in `docs/screenshots/` is treated as a generated artefact and refreshed with the UI changes.
