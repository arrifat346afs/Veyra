//! Native mouse side-button navigation for the main file-manager window.
use gpui_kit::{Context, MouseDownEvent, Window};

use super::MainWindow;

pub(crate) fn back(
    state: &mut MainWindow,
    _: &MouseDownEvent,
    window: &mut Window,
    cx: &mut Context<MainWindow>,
) {
    navigate(state, window, cx, true);
}

pub(crate) fn forward(
    state: &mut MainWindow,
    _: &MouseDownEvent,
    window: &mut Window,
    cx: &mut Context<MainWindow>,
) {
    navigate(state, window, cx, false);
}

fn navigate(state: &mut MainWindow, window: &mut Window, cx: &mut Context<MainWindow>, back: bool) {
    cx.stop_propagation();

    // Extra buttons should not act through an open dialog or while editing a path.
    if state.file_dialog.is_some()
        || state.connect_dialog.is_some()
        || state.properties_dialog.is_some()
        || state.batch_rename.is_some()
        || state.application_chooser.is_some()
        || state.path_bar.editing
    {
        return;
    }

    if back {
        state.go_back(window, cx);
    } else {
        state.go_forward(window, cx);
    }
}
