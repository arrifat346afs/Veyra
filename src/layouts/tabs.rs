//! File tabs use the kit's animated selection indicator.
use gpui_kit::*;
use gpui_kit::component::{ActiveTheme as _, tab::{Tab, TabBar}};
use crate::windows::MainWindow;

pub fn view(state: &MainWindow, cx: &mut Context<MainWindow>) -> AnyElement {
    let owner = cx.entity().downgrade();
    let tabs = state.tabs.locations().iter().enumerate().map(|(index, path)| {
        let label = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().to_string();
        Tab::new().label(label).suffix(
            div().id(format!("close-tab-{index}")).px(px(3.)).rounded(cx.theme().radius)
                .text_color(cx.theme().muted_foreground).child("×")
                .hover(|el| el.bg(cx.theme().primary.opacity(0.12)).text_color(cx.theme().foreground))
                .on_click(cx.listener(move |s, _, window, cx| {
                    cx.stop_propagation();
                    s.close_tab_at(index, window, cx);
                }))
        )
    });
    div().id("tab-strip").w_full().h(px(42.)).flex_shrink_0().flex().items_center()
        .border_b_1().border_color(cx.theme().border.opacity(0.55))
        .child(TabBar::new("file-tabs").underline().w_full().h_full()
            .selected_index(state.tabs.active_index()).max_width(px(180.))
            .children(tabs)
            .on_click(move |index, window, cx| {
                let _ = owner.update(cx, |state, cx| state.switch_tab(*index, window, cx));
            })
            .suffix(div().id("new-tab").size(px(30.)).rounded(cx.theme().radius)
                .flex().items_center().justify_center().cursor_pointer().text_size(px(17.))
                .text_color(cx.theme().muted_foreground).child("+")
                .hover(|el| el.bg(cx.theme().primary.opacity(0.12)).text_color(cx.theme().foreground))
                .on_click(cx.listener(|s, _, window, cx| s.new_tab(window, cx)))))
        .into_any_element()
}
