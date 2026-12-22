# Tools grid interface (worker 3 <-> worker 4)

The Tools grid does not own tool state or handlers. It renders one card per
entry in `crates/rn-app/src/tool_kinds.rs`:

```rust
pub struct ToolSpec {
    pub kind: ToolKind,          // Converter | Presets
    pub badge: &'static str,     // "MEDIA" | "PROFILES"
    pub title: &'static str,     // "Format & Proxy Converter"
    pub description: &'static str,
    pub button_id: &'static str, // "btn-open-converter" | "btn-open-presets"
    pub button_label: &'static str,
    pub modal: ToolModal,        // Converter | Presets
}
pub const TOOL_SPECS: [ToolSpec; 2] = [ ... ];
```

A grid card needs only this:

```rust
for spec in TOOL_SPECS {
    let kind = spec.kind;
    // draw the card (badge, title, description, button with id = spec.button_id)
    Button().id(spec.button_id).child(spec.button_label)
        .on_click(cx.listener(move |this, _, _, cx| {
            this.state.open_tool(kind); // opens the real modal
            cx.notify();
        }))
}
```

- `AppState::open_tool(ToolKind)` is the single entry point.
- `AppState::tool_modal_is_open(ToolModal)` tells a test or the grid whether
  the modal is open.
- The converter card keeps test id `btn-open-converter` (e2e clicks it) and
  opens `ModalState::Converter`, rendered by `crates/rn-app/src/ui/converter.rs`.
- The presets card keeps test id `btn-open-presets` and opens
  `ModalState::PresetsManager`.
- No card may exist without a working handler; `tools_tab_test.rs` enforces
  that every `TOOL_SPECS` entry opens its modal.

## Job-kind interface (queue engine)

Converter work is a real queue job kind, not a UI-only action:

- `rn_core::schemas::queue_state::JobKind`: `blender` (default, old queues load
  unchanged) or `convert` (`#[serde(rename_all = "snake_case")]`).
- `Job.convert: Option<ConvertJobConfig>` holds the converter settings
  (`inputDir`, `inputPattern`, `startNumber`, `frameCount`, `fps`, `preset`,
  `quality`, `outputPath`).
- `Job.stitchToMp4: bool` is the optional post-step for Blender image-sequence
  jobs (default `false`). It uses the same `rn_core::convert::run_convert` code
  path after a successful render.
- The engine dispatches on `Job.kind`: Blender jobs go to `RunnerSupervisor`;
  `convert` jobs call `rn_core::convert::run_convert`, emit `JobStart`,
  `JobProgress` (percent + ETA), `JobDone` and `JobHistory`, and honour Stop by
  cancelling the ffmpeg child process.
- Converter jobs are skipped by Blender preflight (`run_preflight_check`) and a
  queue with only converter jobs does not require a Blender binary.
