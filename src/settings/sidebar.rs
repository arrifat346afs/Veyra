//! Search and page navigation for the settings window.
use gpui_kit::*;
use gpui_kit::component::{ActiveTheme as _, Icon, input::Input, scroll::ScrollableElement};
use gpui_kit_assets::IconName;
use crate::windows::MainWindow;

#[derive(Clone, Copy)]
struct Page { title: &'static str, description: &'static str, icon: IconName }

const PAGES: [Page; 5] = [
    Page { title: "General", description: "Views, sorting, startup", icon: IconName::LayoutGrid },
    Page { title: "Appearance", description: "Theme, sizes, corners, menus", icon: IconName::Palette },
    Page { title: "Behaviour", description: "Thumbnails and search", icon: IconName::Settings },
    Page { title: "Devices", description: "Drives and connections", icon: IconName::HardDrive },
    Page { title: "About", description: "App details, updates, shortcuts", icon: IconName::Info },
];

pub fn title(index: usize) -> &'static str { PAGES[index].title }

pub fn view(state: &MainWindow, cx: &mut Context<MainWindow>) -> AnyElement {
    let palette = cx.theme().clone();
    let alpha = state.preferences.foreground_alpha();
    let searching = !state.settings_search.read(cx).value().is_empty();
    div().w(px(248.)).flex_shrink_0().h_full().p(px(10.)).flex().flex_col().gap(px(8.))
        .border_r_1().border_color(palette.border.opacity(0.5))
        .bg(palette.background.opacity(alpha))
        .child(search_box(state, cx))
        .child(div().flex_1().min_h(px(0.)).overflow_y_scrollbar().flex().flex_col().gap(px(5.))
            .children(PAGES.into_iter().enumerate().map(|(index, page)|
                page_row(index, page, state.settings_page == index && !searching, alpha, cx))))
        .into_any_element()
}

fn search_box(state: &MainWindow, cx: &mut Context<MainWindow>) -> AnyElement {
    let palette = cx.theme();
    div().h(px(40.)).flex_shrink_0().px(px(10.)).flex().items_center()
        .rounded(palette.radius).border_1().border_color(palette.primary.opacity(0.65))
        .bg(palette.muted.opacity(state.preferences.foreground_alpha()))
        .child(Input::new(&state.settings_search).appearance(false)
            .prefix(Icon::new(IconName::Search).size(px(15.))))
        .into_any_element()
}

fn page_row(index: usize, page: Page, selected: bool, alpha: f32, cx: &mut Context<MainWindow>) -> AnyElement {
    let palette = cx.theme().clone();
    let tint = match index { 0 | 1 => palette.primary, 2 => palette.success, 3 => palette.warning, _ => palette.info };
    div().id(format!("settings-page-{index}")).w_full().h(px(50.)).flex_shrink_0()
        .flex().items_center().gap(px(9.)).px(px(9.)).rounded(palette.radius).cursor_pointer()
        .bg(if selected { palette.primary.opacity(0.23) } else { palette.muted.opacity(alpha * 0.65) })
        .hover(|row| row.bg(if selected { palette.primary.opacity(0.30) } else { palette.list_hover.opacity(alpha) }))
        .on_click(cx.listener(move |state, _, window, cx| {
            state.settings_page = index;
            state.settings_search.update(cx, |input, cx| input.set_value("", window, cx));
            cx.notify();
        }))
        .child(div().size(px(28.)).flex_shrink_0().flex().items_center().justify_center()
            .rounded(palette.radius).bg(tint.opacity(if selected {0.40} else {0.25}))
            .text_color(tint).child(Icon::new(page.icon).size(px(16.))))
        .child(div().flex_1().min_w(px(0.)).flex().flex_col().gap(px(2.))
            .child(div().text_size(px(12.)).font_weight(FontWeight::MEDIUM).text_ellipsis().child(page.title))
            .child(div().text_size(px(10.)).text_color(palette.muted_foreground).text_ellipsis().child(page.description)))
        .into_any_element()
}
