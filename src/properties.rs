//! File properties dialog. Background work belongs to the open dialog.
mod advanced;
mod executable;
pub mod image_metadata;
mod summary;
pub mod system;

use crate::windows::MainWindow;
use gpui_kit::{
    component::{
        ActiveTheme as _, Icon,
        button::{Button, ButtonVariants},
    },
    prelude::FluentBuilder,
    *,
};
use gpui_kit_assets::IconName;
use std::{fs, path::PathBuf};

pub(crate) struct Dialog {
    path: PathBuf,
    metadata: Option<fs::Metadata>,
    folder: Option<Result<system::FolderSummary, String>>,
    expanded: bool,
    details: Option<advanced::Details>,
    error: Option<String>,
    _folder_task: Option<Task<()>>,
    details_task: Option<Task<()>>,
}

pub fn open(path: PathBuf, state: &mut MainWindow, _: &mut Window, cx: &mut Context<MainWindow>) {
    let metadata = fs::symlink_metadata(&path).ok();
    let folder_task = metadata
        .as_ref()
        .is_some_and(fs::Metadata::is_dir)
        .then(|| {
            let directory = path.clone();
            let work = cx
                .background_executor()
                .spawn(async move { system::folder_summary(&directory) });
            cx.spawn(async move |owner, cx| {
                let result = work.await;
                let _ = owner.update(cx, |state, cx| {
                    if let Some(dialog) = &mut state.properties_dialog {
                        dialog.folder = Some(result);
                        cx.notify();
                    }
                });
            })
        });
    state.properties_dialog = Some(Dialog {
        path,
        metadata,
        folder: None,
        expanded: false,
        details: None,
        error: None,
        _folder_task: folder_task,
        details_task: None,
    });
    cx.notify();
}

pub(crate) fn close(state: &mut MainWindow, window: &mut Window, cx: &mut Context<MainWindow>) {
    state.properties_dialog = None;
    state.focus.focus(window, cx);
    cx.notify();
}

impl Dialog {
    pub(crate) fn view(&self, generation: u64, cx: &mut Context<MainWindow>) -> Div {
        let theme = cx.theme().clone();
        let header = div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_size(px(21.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Properties"),
            )
            .child(
                Button::new("close-properties")
                    .ghost()
                    .icon(IconName::X)
                    .accessibility_label("Close properties")
                    .on_click(cx.listener(|state, _, window, cx| close(state, window, cx))),
            );
        let body = div()
            .id("properties-scroll")
            .min_h(px(0.))
            .overflow_y_scroll()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(17.))
                    .px(px(8.))
                    .py(px(4.))
                    .child(summary::view(self, generation, cx))
                    .child(advanced::disclosure(self.expanded, cx))
                    .when(self.expanded, |body| body.child(advanced::view(self, cx))),
            );
        let footer = div().flex().flex_shrink_0().justify_end().child(
            Button::new("properties-done")
                .primary()
                .label("Done")
                .px(px(16.))
                .on_click(cx.listener(|state, _, window, cx| close(state, window, cx))),
        );
        let panel = crate::components::menu_surface::style(div(), cx)
            .w(px(496.))
            .max_w(relative(0.94))
            .max_h(relative(0.88))
            .p(px(22.))
            .rounded(theme.radius)
            .shadow_lg()
            .flex()
            .flex_col()
            .gap(px(18.))
            .child(header)
            .child(body)
            .child(footer);
        div()
            .absolute()
            .inset_0()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgba(0x00000066))
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(panel)
    }
}

fn row(label: &'static str, value: impl IntoElement, cx: &App) -> Div {
    div()
        .w_full()
        .min_h(px(36.))
        .flex()
        .items_center()
        .text_size(px(15.))
        .child(
            div()
                .w(relative(0.42))
                .flex_shrink_0()
                .text_color(cx.theme().muted_foreground)
                .child(label),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .flex()
                .items_center()
                .gap(px(6.))
                .child(value),
        )
}
