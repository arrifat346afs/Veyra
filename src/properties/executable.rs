//! A clear program permission control alongside the detailed Unix mode grid.
use crate::windows::MainWindow;
use gpui_kit::{component::switch::Switch, *};
use std::path::Path;

pub(super) fn control(path: &Path, mode: u32, cx: &mut Context<MainWindow>) -> impl IntoElement {
    let path = path.to_path_buf();
    div()
        .w_full()
        .px(px(12.))
        .py(px(8.))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(16.))
        .text_size(px(12.))
        .child("Allow executing file as program")
        .child(
            Switch::new("allow-executing-file")
                .checked(mode & 0o111 != 0)
                .accessibility_label("Allow executing file as program")
                .on_change(cx.listener(move |state, enabled: &bool, _, cx| {
                    state.properties_error = super::system::set_executable(&path, *enabled).err();
                    cx.notify();
                })),
        )
}
