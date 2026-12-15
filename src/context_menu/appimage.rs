//! Explicit execution action for a selected, executable AppImage.
use crate::{services::appimage, windows::MainWindow};
use gpui_kit::{
    WeakEntity,
    component::{Icon, menu::PopupMenuItem},
    *,
};
use gpui_kit_assets::IconName;
use std::path::PathBuf;

pub(super) fn run_item(path: PathBuf, owner: WeakEntity<MainWindow>) -> PopupMenuItem {
    PopupMenuItem::element(|_, _| {
        div()
            .h(px(36.))
            .pr(px(8.))
            .flex()
            .items_center()
            .child("Run")
    })
    .icon(Icon::new(IconName::Play).mx(px(4.)).my(px(12.)))
    .on_click(move |_, window, cx| {
        let _ = owner.update(cx, |state, cx| {
            if state.file_operation_busy || state.picker.is_some() {
                return;
            }
            if let Err(error) = appimage::run(&path) {
                super::actions::message(state, "Could not run AppImage", error, window, cx);
            } else {
                crate::services::navigation::record_recent(&path);
            }
        });
    })
}
