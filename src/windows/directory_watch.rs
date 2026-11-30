//! Keep the visible directory in sync with filesystem changes made elsewhere.
use std::time::Duration;

use gpui_kit::{Context, Task};

use super::MainWindow;

pub fn start(cx: &mut Context<MainWindow>) -> Task<()> {
    let executor = cx.background_executor().clone();
    let mut places = crate::places::signature();
    cx.spawn(async move |state, cx| loop {
        executor.timer(Duration::from_millis(500)).await;
        let Ok((path, other)) = state.update(cx, |state, cx| {
            let changed = crate::places::signature();
            if changed != places { places = changed; cx.notify(); }
            (state.current_dir.clone(), state.split_view.as_ref().map(|split| split.inactive.current_dir.clone()))
        }) else {
            break;
        };
        let read_path = path.clone();
        let (entries, error) = executor
            .spawn(async move { super::main_window::read_directory(&read_path) })
            .await;
        let other_contents = if let Some(other) = &other {
            let path = other.clone();
            Some(executor.spawn(async move { super::main_window::read_directory(&path) }).await)
        } else { None };
        if state
            .update(cx, |state, cx| {
                if state.current_dir == path && (state.entries != entries || state.error != error) {
                    state.entries = entries;
                    state.error = error;
                    cx.notify();
                }
                if let (Some(other), Some((entries, error)), Some(split)) = (other.as_ref(), other_contents, &mut state.split_view) {
                    if split.inactive.current_dir == *other && (split.inactive.entries != entries || split.inactive.error != error) {
                        split.inactive.entries = entries;
                        split.inactive.error = error;
                        cx.notify();
                    }
                }
            })
            .is_err()
        {
            break;
        }
    })
}
