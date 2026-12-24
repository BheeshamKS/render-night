# G2 UI evidence: Quick Grade Edit panel

Date: 2026-12-22. Branch: `rn/grade-g0`. Scope: Phase G2 only (no timeline
playback, no export).

## Commands run

```sh
# real GUI input on Xvfb :97
tools/e2e/grade-e2e.py --binary ~/.cache/cargo-target/render-night/debug/render-night-gui --out /tmp/rn_grade_test/e2e

# visual regression at three sizes
tools/e2e/gui-e2e.py --mode verify --size <WxH> ...
```

Gates: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
`cargo test --workspace`, `tools/check-docs.sh`, `tools/disk-guard.sh`.

## Results

| Check | Result | Evidence |
| --- | --- | --- |
| Quick Grade real-input e2e | 90 checks, exit 0 | [ui-e2e.log](ui-e2e.log) |
| Visual verify 1100x700, 1280x800, 1920x1080 | 3/3 passed | [visual-verify.log](visual-verify.log) |
| fmt, clippy, workspace tests, check-docs, disk guard | all exit 0 | [checks-ui.txt](checks-ui.txt), [workspace-tests.log](workspace-tests.log) |

The e2e covers: open from the Tools card, 6-frame discovery, 41 built-in
presets, section open/close, histogram, preview off the UI thread,
`Applying...` after 100 ms, slider drag (one undo step), fine drag with
Shift, double-click reset, typed value, zoom/pan/fit, Original, Y side by
side, Shift+Y split, Clipping and J, Auto, B&W, WB eyedropper, three colour
wheels and wheel eye, 8-band mixer, Tone Curve click/drag/double-click
delete, Effects texture/vignette/grain, Detail sharpen, B&W mix, preset apply
and Amount, favourite, Save, export/import `.lcpreset`, copy/paste by group,
undo/redo, named versions v1/v2, A/B slots, sidecar under `.rn-grade/`, and
restart persistence. Source frame SHA-256 values are unchanged.

## Screenshots

Baselines are committed at `tests/visual/baseline/`:

- 1100x700: [grade-edit](../../../tests/visual/baseline/grade-edit-1100x700.png), [grade-popup](../../../tests/visual/baseline/grade-popup-1100x700.png), [tools](../../../tests/visual/baseline/tools-1100x700.png)
- 1280x800: [grade-edit](../../../tests/visual/baseline/grade-edit-1280x800.png), [grade-popup](../../../tests/visual/baseline/grade-popup-1280x800.png), [tools](../../../tests/visual/baseline/tools-1280x800.png)
- 1920x1080: [grade-edit](../../../tests/visual/baseline/grade-edit-1920x1080.png), [grade-popup](../../../tests/visual/baseline/grade-popup-1920x1080.png), [tools](../../../tests/visual/baseline/tools-1920x1080.png)

All three Edit and Copy Settings popup screenshots were viewed. Fixes from
the review: the viewer toolbar wraps at 1100 px, mixer labels fit
"Saturation"/"Luminance", the queue toast no longer lingers over Tools/Edit,
and elapsed timing text was removed from static labels so screenshots are
stable. Fixture frames are generated deterministically by `gui-e2e.py`.

## Notes and limits

- The folder picker and preset import/export use the native picker service;
  the headless e2e substitutes `RN_TEST_GRADE_DIR`, `RN_TEST_PRESET_IMPORT`
  and `RN_TEST_PRESET_EXPORT` in automation mode. Live desktop dialogs were
  not clicked.
- The 1920 capture opens the popup at 1280 then resizes with the popup open,
  because xdotool grows past 1280 px in the headless session while the X
  pointer stays confined to the old width. The 1920 Edit screenshot is a
  normal full-size capture; open via automation after the real click did not
  land past the confined pointer.
- Preview ran on CPU in this headless run (`device: cpu`); GPU preview in the
  GUI was not exercised here.
