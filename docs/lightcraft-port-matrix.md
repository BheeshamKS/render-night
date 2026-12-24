# LightCraft → Quick Grade port matrix (G0, G2 UI status)

Upstream: `storytold/lightcraft` @ `6b74c3027d0c2dd7c7c6c9dc600797cbe4ed6025`
(0.23.0). Control data: `docs/lightcraft-controls.json` (generated from
`lightcraft_develop::controls::CONTROLS` and `INDEXED` by
`crates/rn-grade-spike`; attribution and commit SHA in `_meta`).

Classification totals:

| Status | Controls (159 + 10 indexed) | Meaning |
| --- | ---: | --- |
| PORT-V1 | 86 (0 indexed) | In the first edit panel (G1 engine / G2 UI) |
| PORT-LATER | 34 controls + 8 indexed | Deliberately deferred (G5 or later) |
| NOT-APPLICABLE | 39 controls + 2 indexed | Photo/library/raw-only; not video grading |
| Total | 159 controls + 10 indexed | Every control classified below |

## 1. Upstream Edit panel order and behaviour (from `ui-egui/src/panels/edit*.rs`, engine commands)

Generator script: `crates/rn-grade-spike/src/main.rs` dumps `CONTROLS`/`INDEXED`
into `docs/lightcraft-controls.json`.

### Panel layout (top to bottom, upstream `panels/edit.rs`)

1. **Header**: "Edit" title; buttons **Auto** (`develop.auto`, Shift+A, "light
   and colour cast in one step"), **B&W** (`develop.treatment`, V), **HDR**
   (`hdr` controls), **Reset** (`develop.reset`, Cmd/Ctrl+Shift+R), **Auto Fix**
   (`develop.autoFix`, Alt+Shift+A). Profile dropdown + **Amount** slider
   (`profile.amount`, 0–200, default 100) + Browse Profiles.
2. **Light**: HDR row (when enabled); Exposure, Contrast, Highlights, Shadows,
   Whites, Blacks. Tone Curve lives in a flyout inside Light (parametric curve +
   point curves + refine saturation). HDR SDR-rendition flyout when HDR is on.
3. **Color** (or **Black & White** when B&W is on): White Balance row (preset
   dropdown + eyedropper button W; Temp/Tint — Kelvin for raw, relative
   −100..100 scale for rendered files via `REL_TEMP`/`REL_TINT`), Vibrance,
   Saturation (hidden in B&W under Advanced Mix); Color Mixer flyout (or B&W
   Mixer in B&W); Color Grading flyout.
4. **Effects**: Texture, Clarity, Dehaze; Vignette subsection (style radio +
   amount, midpoint, feather, roundness, highlights); Grain subsection
   (amount, size, roughness).
5. **Detail**: Sharpen (Amount, Radius, Detail, Masking); AI Denoise subsection
   (`enhance.denoise` + AI Denoise control); manual Noise Reduction (Noise
   Reduction, Detail, Contrast, Color Noise Reduction, Color Detail, Color
   Smoothness).
6. **Optics**: Remove CA, Enable Lens Corrections, lens profile picker,
   distortion/vignetting, defringe, CA sliders; AI Defringe section.
7. **Lens Blur**.
8. **Channel Mixer** (9 entries + picker + Swap Red and Blue).
9. **Calibration** (last).

Other Edit features: masking (`M`), crop/straighten (`C`), Point Color,
Red Eye, film negative conversion (`Negative`), geometry/level.

### Reset and slider behaviour

- Slider gestures (framework `SliderField`, `widgets/slider.rs`): drag/click
  track; **Shift-drag = 1/10 distance** (fine); click value to type a number
  (Return applies, Escape restores); drag value or caption to scrub;
  **double-click caption or thumb resets** the control; arrow keys on a
  hovered/focused row nudge (Shift: five nudges); wheel nudge; accessible
  increment/decrement.
- Slider drag is **one undo step**: `develop.beginInteraction` on drag start,
  live `develop.set`, `develop.endInteraction` on release; cancel restores
  only its own interaction. Typed value / arrow reset is one immediate
  `develop.set` step (`panels/edit/sliders.rs`).
- Header Reset resets all edits (`develop.reset`), per-control reset uses the
  slider reset; tone curve has per-channel reset (double-click curve name,
  right-click context menu "Reset <channel> / Reset All Curves"); section and
  control resets exist for sliders (`develop.resetControl`).
- Slider `step`/`decimals`/`track` come from `ControlSpec`; there is no per
  control tooltip in `ControlSpec` (UI strings live in the egui panel/i18n).

### Keyboard shortcuts (from `ui-egui/src/menus/ui_commands.rs`)

| Command | Default | Action |
| --- | --- | --- |
| `view.showOriginal` | `\` | Show original (hold/toggle) |
| `view.beforeAfter` | `Y` | Before/after side by side |
| `view.beforeAfterSplit` | `Shift+Y` | Split before/after |
| `view.beforeAfterTopBottom` | `Alt+Y` | Before/after top/bottom |
| `view.beforeAfterSplitTopBottom` | `Alt+Shift+Y` | Split top/bottom |
| `view.clipping` | `J` | Clipping overlay |
| `develop.treatment` | `V` | Toggle Black & White |
| `develop.wbPick` | `W` | White-balance eyedropper |
| `develop.auto` | `Shift+A` | Auto light/colour |
| `develop.autoFix` | `Alt+Shift+A` | Auto Fix |
| `develop.reset` | `Cmd/Ctrl+Shift+R` | Reset all edits |
| `edit.undo` / `edit.redo` | `Cmd/Ctrl+Z` / `Ctrl/Cmd+Shift+Z` | Undo / redo |
| `dialog.copySettings` / `dialog.pasteSettings` | `Cmd/Ctrl+Shift+C` / `Cmd/Ctrl+Shift+V` | Copy / paste chosen setting groups |
| `view.histogram` | `Cmd/Ctrl+Shift+H` | Show histogram |
| `view.zoomFit` / `view.zoom100` / `view.zoomToggle` | `Cmd/Ctrl+0` / `Cmd/Ctrl+Alt+0` / `Z` | Zoom fit / 100% / toggle |
| `E` / `G` / `D` / `C` / `M` / `Shift+P` / `/` | — | Edit / Grid / Detail / Crop / Masking / Presets / Filmstrip |
| `S` / `A` / `O` | — | Soft proof / Visualize spots / Mask overlay |

Engine commands behind the panel (usable by the adapter, not the UI):
`develop.controls`, `develop.get`, `develop.merge`, `develop.set`,
`develop.reset`, `develop.resetControl`, `develop.sectionEnabled`,
`develop.adjust`, `develop.beginInteraction`/`endInteraction`,
`develop.copy`/`paste`/`pastePrevious`, `develop.wb`, `develop.treatment`,
`develop.auto`, `develop.autoFix`, `curve.*`, `preset.*`, `presets.list`,
`beforeAfter.*`.

### Presets (41 built-in) and profiles (22)

- Built-in presets: 41 (`crates/engine/src/presets.rs:443`), groups:
  **Color** (Warm Glow, Cool Morning, Teal & Orange, Vivid Pop, Soft Pastel),
  **Film** (Faded Matte, Warm Film, Muted Film), **B&W** (High Contrast B&W,
  Soft B&W, Selenium Tone, Sepia Tone), **Landscape** (Crisp Landscape, Golden
  Hour, Blue Hour Boost, Crisp Vista, Deep Sky, Lush Greens, Desert Warmth,
  Misty Morning), **Portrait** (Soft Skin, Bright & Airy, Moody Portrait,
  Golden Glow, Clean Studio), **Style** (Moody, Cinematic), **Urban** (Gritty
  Street, Neon Night, Concrete Cool, Faded Urban), **Food** (Fresh & Bright,
  Warm Table, Dark & Moody), **Seasons** (Autumn Gold, Winter Blue, Spring
  Fresh, Summer Haze), **Vintage** (Instant ’70s, Cross Process, Bleach Bypass).
- Preset panel: grouped list, **Amount slider 0–200 %** (default 100) applied to
  the last preset; partial application keeps controls the preset does not name;
  Amount slider replaces only its preset's undo step; favourites; create /
  rename / move / delete / new group; import/export user presets
  (`.lcpreset`/XMP via `preset_files.rs`); live thumbnails.
- Profiles: 22 (`PROFILES`): Basic (Color, Neutral, Vivid, Landscape, Portrait,
  Monochrome), Film (Warm Print, Cool Fade, Golden Hour, Faded Slide),
  Cinematic (Teal & Amber, Night Blue, Desert Heat, Neon Dusk), Muted (Matte
  Soft, Bleached, Pastel Haze, Quiet Green), B&W (Mono Rich, Mono Red Filter,
  Mono Soft, Sepia Tone). Profile has an Amount control (`profile.amount`).

### Custom widgets and interactions

- **Tone Curve**: parametric (Highlights, Lights, Darks, Shadows + split
  points Shadows split 10–70, Midtones split 20–80, Highlights split 30–90 +
  Refine Saturation 0–100) and point curves RGB/R/G/B. Click empty curve area to
  add a point; drag a point; **double-click a point deletes it**; double-click
  the curve name resets that channel; right-click context menu resets channel
  or all curves; point-curve presets (save/import/export/delete, apply via
  `curve.applyPreset`).
- **Color Mixer**: 8 bands (Red, Orange, Yellow, Green, Aqua, Blue, Purple,
  Magenta) × Hue/Saturation/Luminance. Band swatch picker; targeted adjustment
  tools (`tat:hue|sat|lum`) drag on the photo; B&W mode uses the B&W Mixer
  (8 luminance-only weights), Point Color has its own picker.
- **Color Grading**: tabs 3-Way / Shadows / Midtones / Highlights; 3 wheels
  (shadows, midtones, highlights) drawn in one panel, drag-anywhere; per-wheel
  eye button show/hide effect (UI state); global hue/sat/lum plus Blending
  (0–100, default 50) and Balance (−100..100); wheel luminance sliders under
  the wheels.
- **White Balance eyedropper**: press `W` / click the picker icon, click image
  to neutralise (cursor crosshair for `wbPicker`, `mixerPicker`, `colorRange`,
  `pointColor`, `negBase`, `negGray`). WB presets (actions, not live preview):
  As Shot, Auto, Daylight, Cloudy, Shade, Tungsten, Fluorescent, Flash, Custom.
  Rendered (non-raw) files show relative Temp/Tint −100..100 via mired shift
  instead of 2000–50000 K (`REL_TEMP`, `REL_TINT` in `sliders.rs`). Auto WB
  works on a 512 px proxy (`pipeline/src/auto.rs`).
- **Before/after**: `\` original, `Y` side by side, `Shift+Y` split,
  `Alt+Y` top/bottom, `Alt+Shift+Y` split top/bottom. Clipping overlay `J`.
  Histogram panel.

## 2. Feature matrix

| Feature | Status | Reason / G-phase |
| --- | --- | --- |
| Light: Exposure, Contrast, Highlights, Shadows, Whites, Blacks | PORT-V1 | Core tonal controls (G2) |
| Tone Curve: parametric (4 regions, 3 splits, refine saturation) + point RGB/R/G/B | PORT-V1 | Core grading widget (G2) |
| Color: White Balance (Temp/Tint, presets, eyedropper W, Auto), Vibrance, Saturation | PORT-V1 | Relative scale for rendered files (G2) |
| Color Mixer: 8 bands × hue/sat/lum + targeted picker + B&W mixer | PORT-V1 | (G2) |
| Color Grading: 3-way wheels + global + blending + balance | PORT-V1 | (G2) |
| Effects: Texture, Clarity, Dehaze | PORT-V1 | (G2); sequence-stable mode for dehaze airlight |
| Vignette (5 sliders + style) | PORT-V1 | (G2) |
| Grain (amount, size, roughness) + per-frame seed | PORT-V1 | Seed = frame number set by engine, not a UI slider |
| Detail: Sharpen (4), manual Noise Reduction (6) | PORT-V1 | (G2); sequence-stable noise fit |
| HDR controls (7) + HDR SDR rendition | PORT-LATER | HDR display/edit not in V1 scope |
| Black & White treatment (V) + B&W mixer (8) | PORT-V1 | (G2) |
| Presets: 41 built-in, groups, Amount 0–200 %, favourites, user presets, import/export | PORT-V1 | G2; G6 reviews presets on real renders and hides clipping ones |
| Profiles: 22 profiles + Amount | PORT-V1 | G2; `profile.amount` control |
| Before/after (\, Y, Shift+Y, Alt+Y, Alt+Shift+Y) | PORT-V1 | (G2) |
| Clipping overlay (J), Histogram | PORT-V1 | (G2) |
| Undo/redo, drag = one step, reset control/reset all | PORT-V1 | Engine commands + BUI undo (G1/G2) |
| Copy/paste settings by chosen groups (Cmd/Ctrl+Shift+C/V) | PORT-V1 | "Copy Settings…" / "Paste Selected Settings…" dialogs (G2) |
| Named versions A/B, sidecar | PORT-V1 | Our own layer over develop settings (G1) |
| Auto WB / Auto tone / Auto Fix / Auto B&W | PORT-V1 | Frozen in sequence-stable mode (G1) |
| Slider gestures: typed value, Shift fine drag, double-click reset, arrows | PORT-V1 | BUI widget must mirror (G2) |
| Color grading eye show/hide per wheel | PORT-V1 | UI-only state (G2) |
| Masking: brush, linear, radial, luminance range, colour range | PORT-LATER | G5; static masks only |
| Sky / Subject / Background heuristic masks | PORT-LATER | G5 only if flicker audit shows stable; otherwise exclude |
| Masking: AI masks (SAM 3 Object/Describe) | NOT-APPLICABLE | Separate model weights/terms; out of scope |
| Crop / straighten / aspect / geometry (8 controls + crop UI) | PORT-LATER | G5 (static across sequence, consistent dimensions) |
| Point Color (8 indexed controls) | PORT-LATER | G5 (after G1–G4 verified) |
| Calibration (7 controls) | PORT-LATER | G5 |
| Lens Blur (3 controls, subject estimate) | PORT-LATER | Content-analysis photo effect; not V1 |
| Channel Mixer (9 controls) | PORT-LATER | IR-style extra; outside G1–G4 scope |
| Spot removal / heal / clone / fill | NOT-APPLICABLE | Photo retouch, not video grading |
| Red eye / pet eye | NOT-APPLICABLE | Photo repair; 2 indexed controls |
| Lens optics profiles: distortion/vignetting profile, Remove CA, defringe, AI Defringe (14 controls) | NOT-APPLICABLE | No lens metadata for rendered frames; lens-profile optics |
| RAW-only controls and raw decode/WB Kelvin scale | NOT-APPLICABLE | Rendered frames only (fast video/sequence grade) |
| AI Denoise (`enhance.denoise`) | NOT-APPLICABLE | Optional ONNX model/weights, raw-oriented; manual NR is PORT-V1 |
| Film negative conversion (24 controls + indexed pickers) | NOT-APPLICABLE | Scan workflow, not rendered frames |
| Library/catalog/import/RAW decode/XMP sidecars/faces/maps/print/slideshow/merge/XMP/metadata editing | NOT-APPLICABLE | Photo library features; Render Night has its own queue |
| Soft proof (`S`), grid (`G`), detail (`D`), filmstrip (`/`) views | NOT-APPLICABLE | Photo-app navigation; Render Night has its own viewer/timeline |
| MCP server / control protocol | NOT-APPLICABLE | Development automation, not shipped UI |

## 2.1 G2 UI implementation status (2026-12-22)

The BUI Edit panel is built in `crates/rn-app/src/ui/grade_edit.rs` and
`crates/rn-app/src/grade/`:

- **Layout:** left presets column (41 built-in presets in 10 groups, Amount
  0-200 %, favourites, Save/Delete user presets, import/export via native
  pickers, profile dropdown with 22 profiles); centre viewer with zoom, pan,
  Fit, 100 %, Original, Side-by-Side (Y), Split (Shift+Y), Clipping (J) and
  histogram; right Edit panel with Light, Color, Effects, Tone Curve, Detail
  and B&W sections; bottom strip reserved for the G3 timeline.
- **Generated controls:** all 86 PORT-V1 controls are rendered from
  `rn_grade::controls::CONTROLS` and `docs/lightcraft-controls.json` data;
  ranges, defaults, steps, decimals, labels and strings are not typed in the
  UI. Render files use the relative Temp/Tint scale with a 1-unit Temp step.
- **Custom widgets:** point curve editor with RGB/R/G/B channels (click adds,
  drag moves, double-click deletes, right-click or double-click channel resets
  the channel); three color wheels with drag-anywhere hue/sat and per-wheel
  eye toggle; 8-band Color Mixer rows; WB eyedropper (click the image); Auto
  light/colour button and Auto WB preset; per-slider typed value, Shift fine
  drag, double-click reset; section and reset-all buttons.
- **Session:** off-UI-thread proxy preview (640 px max, latest-wins, CPU or
  GPU per Auto/GPU/CPU device setting; `Applying...` only past 100 ms), one
  undo step per drag, undo/redo, copy/paste chosen groups, named versions and
  A/B slots, per-user presets file, `.rn-grade/` sidecar, and restart
  restore. Source frames are read-only. Keys implemented: `\`, `Y`,
  `Shift+Y`, `J`, `V`, `W`, `Shift+A`, `Z`, Ctrl+Z, Ctrl+Shift+Z/Ctrl+Y,
  Ctrl+Shift+C/V, Ctrl+Shift+R, Ctrl+0, Ctrl+Alt+0.
- **Not implemented in G2 (tracked for later phases):** targeted adjustment
  tools on the image for the mixer; Alt+Y/Alt+Shift+Y top-bottom compare;
  preset rename/move/new-group management (save goes to User Presets);
  Auto Fix and Auto B&W buttons; point-curve presets; verified profile look
  application (the dropdown stores the profile id and re-renders, but the 22
  profile looks are not reviewed until G6); live desktop picker clicks.
- **Evidence:** [G2 UI evidence](evidence/grade-g2/ui.md),
  [e2e log](evidence/grade-g2/ui-e2e.log),
  [three-size verify](evidence/grade-g2/visual-verify.log), and
  [gates](evidence/grade-g2/checks-ui.txt).

## 3. Scope for phases

- **G1 engine**: PORT-V1 rendering via upstream pipeline; frame I/O (PNG 8/16,
  JPEG, TIFF 8/16, EXR via `exr` crate); identity pass-through; device
  selection (Auto benchmark CPU vs GPU per resolution, CPU fallback); sequence-
  stable frozen analysis; per-frame grain seed; flicker test.
- **G2 edit panel**: PORT-V1 controls generated from
  `docs/lightcraft-controls.json`; custom widgets (curve, wheels, mixer,
  eyedropper); presets column; before/after; clipping; histogram; copy/paste;
  undo/redo; versions; shortcuts from the table above.
- **G5**: PORT-LATER masking (static), crop/straighten/geometry, Point Color,
  Calibration; update this matrix.
- **G6**: preset review on real EEVEE/Cycles renders, tooltips, attribution,
  docs, license checks.

## 4. Control-by-control classification

Counts from `docs/lightcraft-controls.json`: 159 controls, 10 indexed.
Every id is listed below (generated from the JSON, checked against the 17
sections: profile 1, color 4, light 13, curve 8, mixer 24, bwMix 8, grading 14,
effects 3, vignette 5, grain 3, detail 11, optics 14, geometry 8, lensBlur 3,
calibration 7, channelMixer 9, negative 24; plus 10 indexed: pointColor 8,
redEye 2).

### PORT-V1 (86)

- **profile (1)**: `profile.amount` — PROFILE AMOUNT: 0–200 %, default 100.
- **color (4)**: `wb.temp`, `wb.tint`, `color.vibrance`, `color.saturation` —
  white balance (relative −100..100 UI scale for rendered files; Kelvin range
  in JSON is the raw scale), vibrance, saturation.
- **light (6)**: `light.exposure`, `light.contrast`, `light.highlights`,
  `light.shadows`, `light.whites`, `light.blacks` — core tone controls.
- **curve (8)**: `curve.highlights`, `curve.lights`, `curve.darks`,
  `curve.shadows`, `curve.splitShadows`, `curve.splitMid`,
  `curve.splitHighlights`, `curve.refineSaturation` — parametric tone curve;
  point RGB/R/G/B curves are a non-scalar settings array, also PORT-V1.
- **mixer (24)**: `mixer.{red,orange,yellow,green,aqua,blue,purple,magenta}.{hue,sat,lum}`
  — 8-band Color Mixer.
- **bwMix (8)**: `bw.{red,orange,yellow,green,aqua,blue,purple,magenta}` —
  B&W mix weights.
- **grading (14)**: `grading.{shadows,midtones,highlights,global}.{hue,sat,lum}`,
  `grading.blending`, `grading.balance` — 3-way + global color grading.
- **effects (3)**: `effects.texture`, `effects.clarity`, `effects.dehaze`.
- **vignette (5)**: `vignette.amount`, `vignette.midpoint`,
  `vignette.roundness`, `vignette.feather`, `vignette.highlights` (+ vignette
  style enum, PORT-V1).
- **grain (3)**: `grain.amount`, `grain.size`, `grain.roughness` (plus hidden
  `grain.seed` = frame number, engine-set).
- **detail (10)**: `detail.sharpenAmount`, `detail.sharpenRadius`,
  `detail.sharpenDetail`, `detail.sharpenMasking`, `detail.nrLuminance`,
  `detail.nrDetail`, `detail.nrContrast`, `detail.nrColor`,
  `detail.nrColorDetail`, `detail.nrColorSmoothness`.
- **channel/other**: none else in V1.

### PORT-LATER (34 controls + 8 indexed)

- **light HDR (7)**: `hdr.maxEv`, `hdr.sdrBrightness`, `hdr.sdrContrast`,
  `hdr.sdrHighlights`, `hdr.sdrShadows`, `hdr.sdrWhites`, `hdr.sdrClarity` —
  HDR editing/display deferred; SDR workflow does not need them.
- **geometry (8)**: `geometry.vertical`, `geometry.horizontal`,
  `geometry.rotate`, `geometry.aspect`, `geometry.scale`, `geometry.offsetX`,
  `geometry.offsetY`, `crop.angle` — G5 crop/straighten/geometry.
- **calibration (7)**: `calibration.shadowsTint`, `calibration.redHue`,
  `calibration.redSat`, `calibration.greenHue`, `calibration.greenSat`,
  `calibration.blueHue`, `calibration.blueSat` — G5.
- **channelMixer (9)**: `channelMixer.{red,green,blue}.{red,green,blue}` —
  outside G1–G4 grading scope.
- **lensBlur (3)**: `lensBlur.amount`, `lensBlur.boost`, `lensBlur.transition` —
  photo depth effect with subject estimation.
- **pointColor indexed (8)**: `pointColor.{hueShift,satShift,lumShift,variance,range,hueRange,satRange,lumRange}`
  — G5 Point Color.

### NOT-APPLICABLE (39 controls + 2 indexed)

- **detail AI Denoise (1)**: `enhance.denoise` — requires optional ONNX model
  and is raw/photo-oriented; manual NR is PORT-V1.
- **optics (14)**: `optics.distortion`, `optics.vignetting`,
  `optics.vignettingMidpoint`, `optics.profileDistortion`,
  `optics.profileVignetting`, `optics.aiDefringe`, `optics.defringePurple`,
  `optics.defringePurpleHueLo`, `optics.defringePurpleHueHi`,
  `optics.defringeGreen`, `optics.defringeGreenHueLo`,
  `optics.defringeGreenHueHi`, `optics.caRed`, `optics.caBlue` — lens-profile
  optics for camera files; not applicable to finished rendered frames.
- **negative (24)**: `negative.exposure`, `negative.brightness`,
  `negative.contrast`, `negative.temp`, `negative.tint`, `negative.saturation`,
  `negative.highlights`, `negative.shadows`, `negative.whites`,
  `negative.blacks`, `negative.fade`, `negative.glow`, `negative.range`,
  `negative.separation`, `negative.highlightHue`,
  `negative.highlightAmount`, `negative.highlightReach`,
  `negative.shadowHue`, `negative.shadowAmount`, `negative.shadowReach`,
  `negative.midHue`, `negative.midAmount`, `negative.highlightRolloff`,
  `negative.shadowRolloff` — film negative scan conversion (photo workflow).
- **redEye indexed (2)**: `redEye.pupilSize`, `redEye.darken` — photo repair.

Ids verified against `docs/lightcraft-controls.json`; counts:
PORT-V1 86 + PORT-LATER 34 + NOT-APPLICABLE 39 = 159 controls;
PORT-LATER 8 + NOT-APPLICABLE 2 = 10 indexed.
