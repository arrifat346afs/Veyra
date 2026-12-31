//! A clear program permission control alongside the detailed Unix mode grid.
use crate::windows::MainWindow;
use gpui_kit::{component::switch::Switch, *};

pub(super) fn control(mode: u32, cx: &mut Context<MainWindow>) -> Div {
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
                    super::advanced::update_permissions(state, cx, |path| {
                        super::system::set_executable(path, *enabled)
                    });
                })),
        )
}
