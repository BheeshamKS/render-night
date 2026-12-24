// Render Night - Job Card Context Menu
// SPDX-License-Identifier: GPL-3.0-or-later
//
// Opened by right-click on a job row. BUI 0.5.1 delivers right-button presses
// as `on_mouse_down(MouseButton::Right, ..)` (window.rs maps button 3 to
// Right); `on_click` only fires for the left button, which is why the old
// menu never opened. The menu is clamped to the window on open and paints in
// the popup layer above rows but below modals. A left click anywhere or
// Escape dismisses it (see `ui/mod.rs`).

use blenderui::geometry::px;
use blenderui::html::*;
use blenderui::window::WeakEntity;
use blenderui::{ParentElement, Styled};

use super::theme;
use super::AppView;
use crate::state::AppState;

/// Menu geometry used to clamp the popup inside the window. The height is a
/// conservative upper bound for six 24 px rows plus padding and a separator.
pub const MENU_W: f32 = 190.0;
pub const MENU_H: f32 = 200.0;
const MARGIN: f32 = 4.0;
const ROW_H: f32 = 24.0;

/// Clamp a popup's top-left corner so the whole menu stays inside the window.
pub fn clamp_menu_position(x: f32, y: f32, vw: f32, vh: f32) -> (f32, f32) {
    let max_x = (vw - MARGIN - MENU_W).max(MARGIN);
    let max_y = (vh - MARGIN - MENU_H).max(MARGIN);
    (x.clamp(MARGIN, max_x), y.clamp(MARGIN, max_y))
}

type MenuAction = fn(&mut AppState, &str);

fn action_edit(state: &mut AppState, job_id: &str) {
    state.open_editor(job_id);
}

fn action_duplicate(state: &mut AppState, job_id: &str) {
    state.duplicate_job(job_id);
}

fn action_copy(state: &mut AppState, job_id: &str) {
    state.copy_overrides_from_job(job_id);
}

fn action_paste(state: &mut AppState, job_id: &str) {
    state.paste_overrides_to_job(job_id);
}

fn action_reveal(state: &mut AppState, job_id: &str) {
    state.reveal_job_in_folder(job_id);
}

fn action_remove(state: &mut AppState, job_id: &str) {
    state.remove_job_with_undo(job_id);
}

pub fn render_context_menu(state: &AppState, weak: WeakEntity<AppView>) -> blenderui::element::Div {
    let Some(ref menu) = state.context_menu else {
        return div();
    };
    let job_id = menu.job_id.clone();

    div()
        .id("context-menu")
        .styled()
        .absolute()
        .left(px(menu.x))
        .top(px(menu.y))
        .z_index(30)
        .w(px(MENU_W))
        .bg(theme::BG_PANEL)
        .rounded_md()
        .border_1()
        .border_color(theme::BORDER)
        .p(px(4.0))
        .flex()
        .flex_col()
        .gap(px(2.0))
        .child(render_menu_item(
            "menu-edit-job",
            "Edit Job Settings",
            job_id.clone(),
            weak,
            action_edit,
        ))
        .child(render_menu_item(
            "menu-duplicate-job",
            "Duplicate Job",
            job_id.clone(),
            weak,
            action_duplicate,
        ))
        .child(render_menu_item(
            "menu-copy-overrides",
            "Copy Overrides",
            job_id.clone(),
            weak,
            action_copy,
        ))
        .child(render_menu_item(
            "menu-paste-overrides",
            "Paste Overrides",
            job_id.clone(),
            weak,
            action_paste,
        ))
        .child(render_menu_item(
            "menu-reveal-folder",
            "Reveal in Folder",
            job_id.clone(),
            weak,
            action_reveal,
        ))
        .child(div().h(px(1.0)).w_full().bg(theme::BORDER).my(px(2.0)))
        .child(render_menu_item(
            "menu-remove-job",
            "Remove Job",
            job_id,
            weak,
            action_remove,
        ))
}

fn render_menu_item(
    id: &'static str,
    label: &'static str,
    job_id: String,
    weak: WeakEntity<AppView>,
    action: MenuAction,
) -> blenderui::element::Div {
    div().w_full().child(
        blenderui::components::Button()
            .id(id)
            .w_full()
            .h(px(ROW_H))
            .on_click(move |_e, _window, app| {
                let jid = job_id.clone();
                weak.update(app, |this, cx| {
                    action(&mut this.state, &jid);
                    this.state.close_context_menu();
                    cx.notify();
                });
                app.notify_all();
            })
            .child(label),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_clamps_at_right_and_bottom_edges() {
        let (x, y) = clamp_menu_position(1270.0, 790.0, 1280.0, 800.0);
        assert!(x + MENU_W <= 1280.0 - MARGIN + 0.01);
        assert!(y + MENU_H <= 800.0 - MARGIN + 0.01);
        assert!(x >= MARGIN && y >= MARGIN);
    }

    #[test]
    fn menu_clamps_at_top_left_edges() {
        let (x, y) = clamp_menu_position(-50.0, -10.0, 1280.0, 800.0);
        assert_eq!((x, y), (MARGIN, MARGIN));
    }

    #[test]
    fn menu_keeps_inside_tiny_window() {
        let (x, y) = clamp_menu_position(50.0, 50.0, 150.0, 120.0);
        assert!(x >= MARGIN && y >= MARGIN);
    }
}
