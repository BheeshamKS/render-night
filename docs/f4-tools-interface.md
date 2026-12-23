# Tools grid and Converter hooks (worker 4 <-> worker 3 <-> lead)

`rn/f4-convert` is built on `rn/f4-integrate` + `rn/f4-layout` (layout lint).
It adds the converter screen, the `convert` job kind and the optional
stitch-to-MP4 post-step. This file lists the exact hooks so the lead can resolve
the overlap with worker 3's `rn/f4-tools` branch.

## Tool card registry (in `rn/f4-convert`)

`crates/rn-app/src/tool_kinds.rs` defines `ToolKind`, `ToolModal`, `ToolSpec`
and `TOOL_SPECS` (two cards: Converter and Presets). `ui/tools_view.rs` maps
over `TOOL_SPECS` and calls `state.open_tool(spec.kind)`; the Converter card
button keeps test id `btn-open-converter` and opens `ModalState::Converter`.
`tools_tab_test.rs` checks every `TOOL_SPECS` entry opens its modal.

Worker 3's `ui/tools_view.rs` draws its own grid and calls
`this.state.open_converter()` for `btn-open-converter`. That works with this
branch as-is: `open_converter()` opens the converter modal. When merging,
take worker 3's `tools_view.rs` and keep `tool_kinds.rs` (or delete it and
keep this test list) — do not keep two Converter cards.

## Converter entry points implemented in `crates/rn-app/src/state.rs`

| Hook | What it does |
| --- | --- |
| `AppState::open_converter()` | Probe ffmpeg encoders, clear the form error, open `ModalState::Converter`. |
| `AppState::open_converter_for_folder(&Path)` | Same, with the input sequence already detected (used by the toast and history). |
| `AppState::prompt_converter_folder()` | Native folder picker (`FileDialogService::pick_input_folder`), result `PickerResultMsg::ConverterFolder`. |
| `PickerResultMsg::ConverterFolder(Option<PathBuf>)` | `Some(dir)` -> `open_converter_for_folder(&dir)`; `None` -> "No frames folder selected." toast. |
| `ToastActionKind::ConvertToVideo { job_id }` | Find the job's frames folder and call `open_converter_for_folder`; dismiss the toast. |
| `AppState::open_tool(ToolKind)` / `tool_modal_is_open(ToolModal)` | Tool-card registry entry point and test helper. |

The completion toast in `QueueEvent::JobDone` adds `Open Folder` and
`Convert to video` actions (`ToastAction { id: "convert", kind:
ConvertToVideo { job_id } }`) for finished Blender jobs. Worker 3's branch has
the same action ids and labels; keep one copy at merge time.

The frames folder for the toast is resolved by `job_output_dir` (expands
`//` against the `.blend` folder) and `frames_dir_for_job` (looks one level
down when the frames sit in a subfolder, as the mock Blender does).

## Overlap with worker 3 (`rn/f4-tools`, head `fcbed26`)

Files both branches touch:

- `crates/rn-app/src/ui/tools_view.rs` — worker 3's grid wins; my change is
  only the Converter card + registry.
- `crates/rn-app/src/state.rs` — `open_converter`,
  `open_converter_for_folder`, `prompt_converter_folder`,
  `PickerResultMsg::ConverterFolder`, `ToastActionKind::ConvertToVideo`
  handler, the `JobDone` finish toast/actions, and the picker result arms
  already exist on worker 3's branch as stubs. Merge: keep worker 3's field
  `converter_request` / `last_frames_dir` if their code uses them, and keep my
  `ConvertForm` + `converter*` fields and methods.
- `crates/rn-app/src/file_dialog.rs` — both add
  `FileDialogService::pick_input_folder`, `MockFileDialog::set_input_folder`
  and `pick_input_calls`; worker 3 has a separate `pick_frame_folder` method.
  Keep one trait method; worker 3's `pick_frame_folder` call can call
  `pick_input_folder`.
- `crates/rn-app/src/layout_lint.rs` — worker 3 adds `Tooltip`; I add
  `Converter` and `ConverterNoFfmpeg`. Keep both in `LintScreen::ALL`.
- `tools/e2e/gui-e2e.py` — both add `wait_toasts_clear()`; same code.
- `tests/visual/baseline/tools-*.png` — whichever Tools grid is merged needs
  one baseline refresh after that merge.
- `docs/verification.md`, `docs/KNOWN_LIMITATIONS.md`, `docs/needs-user.md`,
  `docs/progress-log.md` — both edit; keep both results.

Files only in `rn/f4-convert` (new): `crates/rn-core/src/schemas/convert.rs`,
`crates/rn-core/src/convert/mod.rs`, `crates/rn-core/tests/converter_e2e.rs`,
`crates/rn-app/src/ui/converter.rs`, `crates/rn-app/tests/converter_ui_test.rs`,
`tools/e2e/f4-converter-gui.py`, `docs/evidence/f4-convert/`,
`docs/f4-tools-interface.md`.

## Job-kind interface (rn-core)

- `JobKind { Blender (default), Convert }` in
  `crates/rn-core/src/schemas/queue_state.rs`; serde `snake_case`.
- `Job.convert: Option<ConvertJobConfig>` and `Job.stitch_to_mp4: bool`
  (serde `stitchToMp4`, default false).
- `crates/rn-core/src/queue/engine.rs` dispatches `execute_job` on
  `job.kind`; `convert` jobs run `run_convert` (ffmpeg `-progress pipe:1`,
  ETA, `CancelToken`, Stop kills the child). A Blender job with
  `stitch_to_mp4` runs `stitch_job_output` before it is marked Done.
- Converter jobs skip Blender preflight and a convert-only queue does not
  require a Blender binary.
