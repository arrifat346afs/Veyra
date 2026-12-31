//! Veyra-owned Quick Preview window for every supported content type.
use super::MainWindow;
mod controls;
use crate::services::quick_preview::{self, Content};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    component::{ActiveTheme as _, Disableable, button::*, scroll::ScrollableElement},
    *,
};
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Default)]
pub struct State {
    window: Option<AnyWindowHandle>,
    path: Option<PathBuf>,
    opening: bool,
}

pub fn toggle(state: &mut MainWindow, _window: &mut Window, cx: &mut Context<MainWindow>) {
    if state.quick_preview.opening || state.selection.selected.len() != 1 {
        return;
    }
    let path = state.selection.selected.iter().next().unwrap().clone();
    if !path.is_file() {
        return;
    }
    if let Some(handle) = state.quick_preview.window.take() {
        let closed = handle
            .update(cx, |_, window, _| window.remove_window())
            .is_ok();
        if closed && state.quick_preview.path.as_ref() == Some(&path) {
            state.quick_preview.path = None;
            return;
        }
    }
    state.quick_preview.opening = true;
    let owner = cx.entity().downgrade();
    // Opening can render immediately; let the main entity update finish first.
    cx.defer(move |cx| {
        let Some(preview_owner) = owner.upgrade() else {
            return;
        };
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::centered(size(px(1120.), px(780.)), cx)),
            titlebar: None,
            window_background: WindowBackgroundAppearance::Transparent,
            window_min_size: Some(size(px(440.), px(340.))),
            kind: WindowKind::Floating,
            app_id: Some("veyra-preview".into()),
            ..Default::default()
        };
        let preview_path = path.clone();
        let result = cx.open_window(options, move |window, cx| {
            window.set_window_title(&format!(
                "{} — Veyra Preview",
                preview_path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
            ));
            let view = cx.new(|cx| {
                let focus = cx.focus_handle();
                focus.focus(window, cx);
                let released = cx.observe_release_in(&preview_owner, window, |_, _, window, _| {
                    window.remove_window()
                });
                let mut preview = QuickPreview {
                    path: preview_path,
                    owner: preview_owner.downgrade(),
                    content: None,
                    page_image: None,
                    page: 1,
                    zoom: 1.,
                    rotation: 0,
                    rotated: None,
                    info: false,
                    busy: true,
                    error: None,
                    focus,
                    _changed: cx.observe(&preview_owner, |_, _, cx| cx.notify()),
                    _released: released,
                    _task: None,
                };
                preview.load(cx);
                preview
            });
            cx.new(|cx| gpui_kit::base::Root::new(view, window, cx).bg(transparent_black()))
        });
        let _ = owner.update(cx, |state, cx| {
            state.quick_preview.opening = false;
            match result {
                Ok(handle) => {
                    state.quick_preview.window = Some(handle.into());
                    state.quick_preview.path = Some(path);
                }
                Err(error) => state.error = Some(format!("Could not open preview: {error}")),
            }
            cx.notify();
        });
    });
}
struct QuickPreview {
    path: PathBuf,
    owner: WeakEntity<MainWindow>,
    content: Option<Content>,
    page_image: Option<PathBuf>,
    page: u32,
    zoom: f32,
    rotation: u8,
    rotated: Option<Arc<Image>>,
    info: bool,
    busy: bool,
    error: Option<String>,
    focus: FocusHandle,
    _changed: Subscription,
    _released: Subscription,
    _task: Option<Task<()>>,
}
impl QuickPreview {
    fn load_path(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        self.path = path;
        self.content = None;
        self.page_image = None;
        self.page = 1;
        self.zoom = 1.;
        self.rotation = 0;
        self.rotated = None;
        self.busy = true;
        self.error = None;
        self.load(cx);
        cx.notify();
    }

    fn load(&mut self, cx: &mut Context<Self>) {
        let path = self.path.clone();
        let executor = cx.background_executor().clone();
        self._task = Some(cx.spawn(async move |view, cx| {
            let result = executor
                .spawn(async move { quick_preview::prepare(&path) })
                .await;
            let _ = view.update(cx, |view, cx| {
                view.busy = false;
                match result {
                    Ok(content) => {
                        view.page_image = match &content {
                            Content::Image { path, .. } => Some(path.clone()),
                            Content::Video { path, .. } => Some(path.clone()),
                            Content::Document { image, .. } => Some(image.clone()),
                            _ => None,
                        };
                        view.content = Some(content);
                    }
                    Err(error) => view.error = Some(error),
                }
                cx.notify();
            });
        }));
    }
    fn page(&mut self, page: u32, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let Some(Content::Document { document, .. }) = &self.content else {
            return;
        };
        if page == 0 || page > document.pages || page == self.page {
            return;
        }
        let document = document.clone();
        let executor = cx.background_executor().clone();
        self.busy = true;
        self.error = None;
        cx.notify();
        self._task = Some(cx.spawn(async move |view, cx| {
            let result = executor
                .spawn(async move { document.render_page(page) })
                .await;
            let _ = view.update(cx, |view, cx| {
                view.busy = false;
                match result {
                    Ok(image) => {
                        view.page_image = Some(image);
                        view.page = page;
                    }
                    Err(error) => view.error = Some(error),
                }
                cx.notify();
            });
        }));
    }
    fn rotate(&mut self, cx: &mut Context<Self>) {
        let turns = (self.rotation + 1) % 4;
        self.error = None;
        cx.notify();
        if turns == 0 {
            self.rotation = 0;
            self.rotated = None;
            return;
        }
        let path = self.path.clone();
        self.busy = true;
        let task = cx.background_executor().spawn(async move {
            quick_preview::rotated_png(&path, turns)
                .map(|bytes| Arc::new(Image::from_bytes(ImageFormat::Png, bytes)))
        });
        self._task = Some(cx.spawn(async move |view, cx| {
            let result = task.await;
            let _ = view.update(cx, |view, cx| {
                view.busy = false;
                match result {
                    Ok(image) => {
                        view.rotated = Some(image);
                        view.rotation = turns;
                    }
                    Err(error) => view.error = Some(error.to_string()),
                }
                cx.notify();
            });
        }));
    }

    fn zoom(&mut self, factor: f32, cx: &mut Context<Self>) {
        self.zoom = (self.zoom * factor).clamp(0.25, 4.);
        cx.notify();
    }
}
impl Render for QuickPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.theme().clone();
        let Some(owner) = self.owner.upgrade() else {
            window.remove_window();
            return div().into_any_element();
        };
        let state = owner.read(cx);
        let (index, count) = self.position(state);
        let window_alpha = state.preferences.window_alpha();
        let foreground_alpha = state.preferences.foreground_alpha();
        let description = match &self.content {
            Some(Content::Image { description, .. })
            | Some(Content::Video { description, .. })
            | Some(Content::Audio { description })
            | Some(Content::Document { description, .. })
            | Some(Content::Text { description, .. }) => description.as_str(),
            _ => "",
        };
        let body = if let Some(Content::Audio { description }) = &self.content {
            let play_path = self.path.clone();
            div()
                .flex_1()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(16.))
                .child(
                    div()
                        .text_size(px(15.))
                        .text_color(palette.muted_foreground)
                        .child(description.clone()),
                )
                .child(
                    Button::new("preview-play-audio")
                        .primary()
                        .label("Play audio")
                        .on_click(move |_, _, _| {
                            if let Err(error) =
                                crate::services::applications::open_default(&play_path)
                            {
                                eprintln!("Could not open file: {error}");
                            }
                        }),
                )
                .into_any_element()
        } else if let Some(image) = &self.page_image {
            let width = (f32::from(window.viewport_size().width) - 144.).max(1.);
            let height = (f32::from(window.viewport_size().height) - 176.).max(1.);
            let image_width = width * self.zoom;
            let image_height = height * self.zoom;
            div()
                .id("preview-image-scroll")
                .flex_1()
                .min_h(px(0.))
                .min_w(px(0.))
                .overflow_scroll()
                .child(
                    div()
                        .w(px(image_width.max(width)))
                        .h(px(image_height.max(height)))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            self.rotated
                                .as_ref()
                                .map_or_else(|| img(image.clone()), |data| img(data.clone()))
                                .w(px(image_width))
                                .h(px(image_height))
                                .flex_shrink_0()
                                .object_fit(ObjectFit::Contain)
                                .with_fallback(|| {
                                    div()
                                        .p(px(20.))
                                        .child("Could not display this image.")
                                        .into_any_element()
                                }),
                        ),
                )
                .into_any_element()
        } else if let Some(Content::Text { paragraphs, .. }) = &self.content {
            div()
                .flex_1()
                .min_h(px(0.))
                .min_w(px(0.))
                .overflow_y_scrollbar()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(10.))
                        .p(px(28.))
                        .text_size(px(16.))
                        .children(
                            paragraphs
                                .iter()
                                .map(|paragraph| div().min_h(px(12.)).child(paragraph.clone())),
                        ),
                )
                .into_any_element()
        } else {
            div().flex_1().min_h(px(0.)).flex().items_center().justify_center().p(px(28.))
                .child(if self.busy {"Loading preview…".to_owned()} else if let Some(Content::Info {description})=&self.content {description.clone()} else {"A preview could not be displayed. You can open the original file using the button above.".into()}).into_any_element()
        };
        crate::animations::fade_slide_in(
            div()
                .id("veyra-quick-preview")
                .relative()
                .track_focus(&self.focus)
                .size_full()
                .flex()
                .flex_col()
                .bg(palette.muted.opacity(window_alpha))
                .rounded(palette.radius)
                .overflow_hidden()
                .text_color(palette.foreground)
                .capture_key_down(cx.listener(|view, event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "escape" || crate::keyboard_shortcuts::is_preview_key(&event.keystroke, cx) {
                        if !event.is_held {
                            window.remove_window();
                        }
                        cx.stop_propagation();
                        return;
                    }
                    if event.keystroke.modifiers != Modifiers::default() {
                        return;
                    }
                    match event.keystroke.key.as_str() {
                        "left" | "right" => {
                            view.step(
                                if event.keystroke.key == "left" { -1 } else { 1 },
                                window,
                                cx,
                            );
                            cx.stop_propagation();
                        }
                        _ => {}
                    }
                })),
            "quick-preview-enter",
            crate::animations::PREVIEW,
            4.,
            cx,
        )
        .child(self.header(description, window, cx))
        .children(self.error.as_ref().map(|error| {
            div()
                .flex_shrink_0()
                .p(px(12.))
                .text_size(px(13.))
                .text_color(palette.danger)
                .child(error.clone())
        }))
        .child(
            div()
                .flex_1()
                .min_h(px(0.))
                .flex()
                .items_center()
                .py(px(16.))
                .child(self.arrow(-1, index == 0, cx))
                .child(
                    div()
                        .h_full()
                        .flex_1()
                        .min_w(px(0.))
                        .flex()
                        .overflow_hidden()
                        .child(body),
                )
                .child(self.arrow(1, index + 1 >= count, cx)),
        )
        .child(self.footer(index, count, foreground_alpha, window, cx))
        .when(self.info, |root| root.child(self.details(description, cx)))
        .into_any_element()
    }
}
