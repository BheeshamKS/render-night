# Quick Grade built-in preset review (G6)

Evidence: [docs/evidence/grade-g6/preset-review.json](evidence/grade-g6/preset-review.json)
Reproduce (manual; the test is `#[ignore]` so CI stays fast):

```bash
cargo test -p rn-grade --test preset_review -- --ignored --nocapture
```

## Inputs

- **test chart**: synthetic 128x96 frame with a grey ramp, a skin-tone patch
  (200,150,120), near-clipped highlights, deep shadows and saturated colour
  patches. CI-safe and deterministic.
- **eevee-fixture**: `docs/evidence/phase-t/eevee/frame_0001.png`, the one real
  EEVEE render in the repo (32x32; it already has a clipped white background).
- **cycles-fixture**: `docs/evidence/f3/cycles-frame-0001.png`, the real Cycles
  render fixture (32x32; also with clipped background).

There is no real 24-frame EEVEE/Cycles sequence in the repo. The review uses
the two real fixtures above plus the synthetic chart, and every metric is
compared against the identity (default grade) render of the same input so the
fixtures' already-clipped backgrounds do not flag every preset.

## Rule

A preset is flagged when, on any input:

- it adds more than 5 percentage points of clipped channel samples
  (`<= 2` or `>= 253`) over identity, or
- mean display luma is below 0.5x or above 1.6x the identity mean, or
- on the chart, the skin patch adds more than 10 points of clipping or its mean
  luma leaves 40..225.

## Result

All 41 built-in presets were rendered on the three inputs. **20 presets are
flagged** by the conservative rule; 21 pass. Most flags are small clipping
increases on the tiny fixtures or on the deliberately saturated chart.

Five presets add heavy clipping on the test chart (more than about 12 points)
or crush the image, and are **hidden in the Quick Grade preset list**:

| Preset id | Name | Main reason |
| --- | --- | --- |
| `lc.teal-orange` | Teal & Orange | +21.2 pp clipping on the test chart; +10.6 pp on Cycles fixture |
| `lc.blue-hour` | Blue Hour Boost | +13.5 pp clipping on the test chart |
| `lc.moody` | Moody | +16.4 pp clipping on the test chart; +20.9 pp on Cycles; mean luma 11 on Cycles |
| `lc.cinematic` | Cinematic | +17.9 pp clipping on the test chart |
| `lc.bw-high-contrast` | High Contrast B&W | +11.6 pp on the test chart; +29.9 pp on Cycles fixture |

The remaining 15 flagged presets stay visible: their extra clipping is mild
(about 5-10 points) and appears mainly on inputs that are already clipped
(white background fixtures) or on the synthetic extreme patches. They are
listed with their reasons in the JSON evidence. User presets are never hidden.

The filter lives in `crates/rn-app/src/grade/mod.rs`
(`HIDDEN_GRADE_PRESETS`). `grade-e2e.py` checks the resulting built-in count
of 36.
