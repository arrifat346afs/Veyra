//! Modal controls take precedence over user-configured shortcuts.
use crate::{context_menu::dialog, windows::MainWindow};
use gpui_kit::*;
pub(super) fn handle(
    state: &mut MainWindow,
    event: &KeyDownEvent,
    window: &mut Window,
    cx: &mut Context<MainWindow>,
) -> bool {
    if state.batch_rename.is_some() {
        if event.keystroke.key == "escape" {
            crate::batch_rename::view::close(state, window, cx);
            cx.stop_propagation();
        }
        return true;
    }
    if state.file_dialog.is_some() {
        if event.keystroke.key == "escape" {
            dialog::close(state, window, cx);
            cx.stop_propagation();
        }
        if event.keystroke.key == "enter"
            && !event.is_held
            && state
                .file_dialog
                .as_ref()
                .is_some_and(|dialog| dialog.input.is_none())
        {
            dialog::submit(state, window, cx);
            cx.stop_propagation();
        }
        return true;
    }
    if state.properties_dialog.is_some() {
        if event.keystroke.key == "escape" {
            crate::properties::close(state, window, cx);
            cx.stop_propagation();
        }
        return true;
    }
    state.connect_dialog.is_some()
}
