//! Floating preview chrome and file navigation.
use super::*;
use gpui_kit::component::{
    Icon,
    menu::{DropdownMenu, PopupMenuItem},
};
use gpui_kit_assets::IconName;

fn tool(id: &'static str, icon: IconName, label: &'static str) -> Button {
    Button::new(id)
        .ghost()
        .size(px(38.))
        .icon(icon)
        .tooltip(label)
        .accessibility_label(label)
}

impl QuickPreview {
    pub(super) fn position(&self, state: &MainWindow) -> (usize, usize) {
        let visible = &state.selection.visible;
        visible
            .iter()
            .position(|p| p == &self.path)
            .map_or((0, 1), |i| (i, visible.len()))
    }

    pub(super) fn step(&mut self, delta: isize, window: &mut Window, cx: &mut Context<Self>) {
        let next = self.owner.update(cx, |state, cx| {
            let visible = &state.selection.visible;
            let i = visible.iter().position(|p| p == &self.path)?;
            let path = visible.get(i.checked_add_signed(delta)?)?.clone();
            state.selection.select_path(&path);
            state.quick_preview.path = Some(path.clone());
            cx.notify();
            Some(path)
        });
        if let Ok(Some(path)) = next {
            window.set_window_title(&format!(
                "{} — Veyra Preview",
                path.file_name().unwrap_or_default().to_string_lossy()
            ));
            self.load_path(path, cx);
        }
    }

    pub(super) fn arrow(&self, delta: isize, disabled: bool, cx: &mut Context<Self>) -> Div {
        let (id, icon, label) = if delta < 0 {
            ("prev-file", IconName::ChevronLeft, "Previous file")
        } else {
            ("next-file", IconName::ChevronRight, "Next file")
        };
        div()
            .w(px(72.))
            .flex_shrink_0()
            .flex()
            .justify_center()
            .child(
                tool(id, icon, label)
                    .size(px(42.))
                    .disabled(disabled)
                    .on_click(cx.listener(move |v, _, w, cx| v.step(delta, w, cx))),
            )
    }

    pub(super) fn header(&self, description: &str, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = cx.theme().clone();
        let wide = window.viewport_size().width > px(660.);
        let path = self.path.clone();
        let icon = if matches!(self.content, Some(Content::Image { .. })) {
            IconName::Image
        } else {
            IconName::Files
        };
        div()
            .h(px(82.))
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(16.))
            .px(px(26.))
            .when(wide, |bar| {
                bar.child(
                    div()
                        .size(px(40.))
                        .rounded(theme.radius)
                        .bg(theme.primary.opacity(0.32))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(Icon::new(icon).size(px(22.))),
                )
            })
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .h_full()
                    .flex()
                    .flex_col()
                    .justify_center()
                    .gap(px(4.))
                    .on_mouse_down(MouseButton::Left, |_, w, _| w.start_window_move())
                    .child(
                        div()
                            .text_size(px(17.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_ellipsis()
                            .child(
                                path.file_name()
                                    .unwrap_or_default()
                                    .to_string_lossy()
                                    .into_owned(),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(theme.muted_foreground)
                            .text_ellipsis()
                            .child(description.to_owned()),
                    ),
            )
            .child(
                tool("preview-info", IconName::Info, "File information").on_click(cx.listener(
                    |v, _, _, cx| {
                        v.info = !v.info;
                        cx.notify();
                    },
                )),
            )
            .child(
                Button::new("preview-open")
                    .primary()
                    .h(px(38.))
                    .icon(IconName::ExternalLink)
                    .accessibility_label("Open file")
                    .when(wide, |b| {
                        b.label(if matches!(self.content, Some(Content::Video { .. })) {
                            "Play video"
                        } else {
                            "Open file"
                        })
                    })
                    .on_click(cx.listener(move |v, _, _, cx| {
                        if let Err(e) = crate::services::applications::open_default(&path) {
                            v.error = Some(e.to_string());
                            cx.notify();
                        }
                    })),
            )
            .child(
                tool("preview-close", IconName::X, "Close preview")
                    .on_click(|_, w, _| w.remove_window()),
            )
    }

    pub(super) fn details(&self, description: &str, cx: &App) -> Div {
        let theme = cx.theme();
        crate::components::menu_surface::style(div(), cx)
            .absolute()
            .top(px(90.))
            .right(px(22.))
            .w(px(320.))
            .rounded(theme.radius)
            .p(px(18.))
            .shadow_lg()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(description.to_owned())
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(theme.muted_foreground)
                    .child(self.path.display().to_string()),
            )
    }

    fn zoom_bar(&self, foreground_alpha: f32, cx: &mut Context<Self>) -> Div {
        let owner = cx.entity().downgrade();
        let theme = cx.theme();
        let label = if self.zoom == 1. {
            "Fit".to_owned()
        } else {
            format!("{:.0}%", self.zoom * 100.)
        };
        div()
            .flex()
            .items_center()
            .rounded(theme.radius)
            .bg(theme.background.opacity(foreground_alpha))
            .child(
                tool("zoom-out", IconName::Minus, "Zoom out")
                    .disabled(self.zoom <= 0.25)
                    .on_click(cx.listener(|v, _, _, cx| v.zoom(0.8, cx))),
            )
            .child(
                Button::new("zoom-menu")
                    .ghost()
                    .label(label)
                    .child(Icon::new(IconName::ChevronDown).size(px(14.)))
                    .dropdown_menu(move |mut menu, _, _| {
                        for (name, scale) in [
                            ("25%", 0.25),
                            ("50%", 0.5),
                            ("Fit", 1.),
                            ("150%", 1.5),
                            ("200%", 2.),
                            ("400%", 4.),
                        ] {
                            let owner = owner.clone();
                            menu = menu.item(PopupMenuItem::new(name).on_click(move |_, _, cx| {
                                let _ = owner.update(cx, |v, cx| {
                                    v.zoom = scale;
                                    cx.notify();
                                });
                            }));
                        }
                        menu
                    }),
            )
            .child(
                tool("zoom-in", IconName::Plus, "Zoom in")
                    .disabled(self.zoom >= 4.)
                    .on_click(cx.listener(|v, _, _, cx| v.zoom(1.25, cx))),
            )
            .child(
                tool("zoom-fit", IconName::SquareDashed, "Fit to window").on_click(cx.listener(
                    |v, _, _, cx| {
                        v.zoom = 1.;
                        cx.notify();
                    },
                )),
            )
    }

    pub(super) fn footer(
        &self,
        index: usize,
        count: usize,
        foreground_alpha: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let wide = window.viewport_size().width > px(680.);
        let pages = match &self.content {
            Some(Content::Document { document, .. }) => Some(document.pages),
            _ => None,
        };
        let rotate = matches!(&self.content, Some(Content::Image { _files: None, .. }));
        div()
            .h(px(62.))
            .flex_shrink_0()
            .flex()
            .items_center()
            .px(px(if wide { 24. } else { 6. }))
            .child(
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .text_size(px(14.))
                    .when_some(pages, |bar, n| {
                        bar.child(
                            tool("prev-page", IconName::ChevronLeft, "Previous page")
                                .disabled(self.page <= 1 || self.busy)
                                .on_click(
                                    cx.listener(|v, _, _, cx| v.page(v.page.saturating_sub(1), cx)),
                                ),
                        )
                        .child(format!("{}/{}", self.page, n))
                        .child(
                            tool("next-page", IconName::ChevronRight, "Next page")
                                .disabled(self.page >= n || self.busy)
                                .on_click(cx.listener(|v, _, _, cx| v.page(v.page + 1, cx))),
                        )
                    })
                    .when(pages.is_none(), |bar| {
                        bar.child(format!("{} of {}", index + 1, count))
                            .when(wide, |bar| {
                                bar.child(
                                    tool("back-file", IconName::ArrowLeft, "Previous file")
                                        .disabled(index == 0)
                                        .on_click(cx.listener(|v, _, w, cx| v.step(-1, w, cx))),
                                )
                                .child(
                                    tool("forward-file", IconName::ArrowRight, "Next file")
                                        .disabled(index + 1 >= count)
                                        .on_click(cx.listener(|v, _, w, cx| v.step(1, w, cx))),
                                )
                            })
                    }),
            )
            .when(self.page_image.is_some(), |bar| {
                bar.child(self.zoom_bar(foreground_alpha, cx))
            })
            .child(
                div()
                    .flex_1()
                    .flex()
                    .justify_end()
                    .items_center()
                    .gap(px(8.))
                    .when(rotate, |bar| {
                        bar.child(
                            tool("rotate", IconName::RotateCw, "Rotate clockwise")
                                .disabled(self.busy)
                                .on_click(cx.listener(|v, _, _, cx| v.rotate(cx))),
                        )
                    })
                    .child(
                        tool("fullscreen", IconName::Maximize, "Toggle fullscreen")
                            .on_click(|_, w, _| w.toggle_fullscreen()),
                    ),
            )
    }
}
