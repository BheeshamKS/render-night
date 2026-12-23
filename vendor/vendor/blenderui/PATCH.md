# blenderui 0.5.1 local patch

This folder is the `blenderui` 0.5.1 crate source (GPL-3.0-or-later, see
`LICENSE` and `THIRD_PARTY_NOTICES.md`) with small Render Night fixes. The
root `Cargo.toml` redirects the crate here with `[patch.crates-io]`.

Changes:

1. `src/introspect.rs` (new): a public `LayoutNode` snapshot of the laid-out
   frame (`Window::layout_nodes()`) with bounds, clip, id, text, font size,
   measured text width/height, interactive flag and stacking order. The layout
   lint in `crates/rn-app/src/layout_lint.rs` reads it.
2. `Window::set_size(width, height)`: resize the window programmatically
   (logical pixels) for the layout lint matrix.
3. Widget placement (`widget_placements`): the kit paints form controls
   (Button, Dropdown, TextField, NumberField, NumberSlider, Checkbox) after
   the custom raster, so they used to draw over modals and outside scroll
   clips. A control is now hidden when a later paint layer with a background
   covers it, or when an ancestor clip cuts it off.

Everything else is unchanged from the crates.io release.
