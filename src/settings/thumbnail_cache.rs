//! Clear only Veyra's generated thumbnail cache.
use crate::windows::MainWindow;
use gpui_kit::{component::{ActiveTheme as _, Disableable, button::Button}, *};

#[derive(Default)]
pub struct State { pub busy: bool, pub message: Option<String> }

fn clear(state: &mut MainWindow, cx: &mut Context<MainWindow>) {
    if state.thumbnail_cache.busy { return; }
    state.thumbnail_cache.busy = true;
    state.thumbnail_cache.message = None;
    cx.notify();
    let executor = cx.background_executor().clone();
    cx.spawn(async move |state, cx| {
        let result = executor.spawn(async { crate::thumbnails::clear_cache() }).await;
        let _ = state.update(cx, |state, cx| {
            state.thumbnail_cache.busy = false;
            state.thumbnail_cache.message = Some(match result {
                Ok(()) => {
                    crate::thumbnails::forget_recent(cx);
                    state.thumbnail_generation = state.thumbnail_generation.wrapping_add(1);
                    "Thumbnail cache cleared.".into()
                }
                Err(error) => format!("Could not clear thumbnail cache: {error}"),
            });
            cx.notify();
        });
    }).detach();
}

pub fn view(state: &MainWindow, cx: &mut Context<MainWindow>) -> AnyElement {
    let palette = cx.theme().clone();
    div().p(px(18.)).rounded(palette.radius)
        .bg(palette.muted.opacity(state.preferences.foreground_alpha()))
        .flex().flex_col().gap(px(10.))
        .child(div().flex().items_center().justify_between().gap(px(20.))
            .child(div().flex().flex_col().gap(px(6.))
                .child("Thumbnail cache")
                .child(div().text_size(px(12.)).text_color(palette.muted_foreground)
                    .child("Remove generated previews. They will be recreated as needed.")))
            .child(Button::new("clear-thumbnail-cache")
                .label(if state.thumbnail_cache.busy { "Clearing…" } else { "Clear cache" })
                .disabled(state.thumbnail_cache.busy)
                .on_click(cx.listener(|state, _, _, cx| clear(state, cx)))))
        .children(state.thumbnail_cache.message.clone().map(|message| div().text_size(px(12.)).child(message)))
        .into_any_element()
}

pub fn matches(query: &str) -> bool {
    "thumbnail cache clear generated previews".contains(query)
}
