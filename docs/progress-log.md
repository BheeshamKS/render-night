# Progress log

## 2026-12-22 · Phase F4 · Worker 3 (`rn/f4-tools`)

- Sequence Player load step: native frames-folder picker, prefix / digit-width
  / suffix pattern detection (`player/scan.rs`), real PNG decode through the
  decode pool / ring buffer / RAM cache, transport controls, 16 ms repaint
  thread while open.
- Real Tools card grid: Sequence Player, Converter entry point, Presets
  Manager. No Grade card (`QUICK_GRADE_ENTRY_AVAILABLE = false`; reserved for
  the unmerged `rn/grade-g0` branch).
- Discoverability: Tools nav, first-run Queue hint (dismissible), completion
  toast actions (Open Folder / View Frames / Convert to video), History row
  actions, finished job row actions, Preview dock buttons.
- Converter entry point for Worker 4 (`rn.f4-convert`): `open_converter`,
  `open_converter_for_folder`, `converter_request`.
- Output folder resolution mirrors supervisor/mock runner and picks the folder
  that actually contains frames.
- Tests: `f4_tools_test` 7 passed, `tools_tab_test` 3 passed, GUI e2e PASSED
  with real 160x90 PNGs. Evidence under `docs/evidence/f4-tools/e2e/`.
- Details and worker drop-in notes: [f4-tools.md](f4-tools.md).
- Open: native folder picker on a live desktop UNVERIFIED (e2e uses
  `RN_TEST_FOLDER` / `RN_TEST_FILES`); Converter conversion is Worker 4;
  Quick Grade is not in this build.
