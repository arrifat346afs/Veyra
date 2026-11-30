//! File-manager actions collected behind the toolbar's three-dot menu.
use gpui_kit::*;
use gpui_kit::component::{ActiveTheme as _, Icon, button::{Button, ButtonCustomVariant, ButtonVariants}, menu::{DropdownMenu, PopupMenuItem}};
use gpui_kit_assets::IconName;
use crate::windows::MainWindow;

fn row(label: &'static str, shortcut: &'static str) -> PopupMenuItem {
    PopupMenuItem::element(move |_, cx| {
        div().h(px(34.)).w_full().pr(px(8.)).flex().items_center().justify_between().gap(px(24.))
            .child(label)
            .child(div().text_size(px(11.)).text_color(cx.theme().muted_foreground).child(shortcut))
    })
}

pub fn view(state: &MainWindow, cx: &mut Context<MainWindow>) -> AnyElement {
    let palette = cx.theme().clone();
    let button_alpha = (state.preferences.foreground_alpha().clamp(0., 1.) * 1.5).min(1.);
    let button_color = palette.muted.opacity(button_alpha);
    let hover_color = palette.list_hover.opacity((button_alpha + 0.10).min(1.));
    let owner = cx.entity().downgrade();
    let current_dir = state.current_dir.clone();
    let tabs: Vec<_> = state.tabs.locations().iter().enumerate().map(|(index, path)| {
        (index, path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().to_string())
    }).collect();
    let selected = state.tabs.active_index();
    let sort_by = state.preferences.sort_by;
    let descending = state.reverse_sort;
    let folders_first = state.preferences.folders_first;
    let can_undo = !state.undo_history.is_empty() && !state.file_operation_busy;
    let can_redo = !state.redo_history.is_empty() && !state.file_operation_busy;
    let terminal_open = state.terminal.is_some();
    let split_open = state.split_view.is_some();
    let picker_open = state.picker.is_some();

    Button::new("app-menu").custom(ButtonCustomVariant::new(cx)
        .color(button_color).foreground(palette.foreground).hover(hover_color).active(hover_color))
        .size(px(38.)).rounded(palette.radius)
        .bg(button_color)
        .border_1().border_color(palette.border.opacity(button_alpha * 0.35))
        .text_color(palette.foreground)
        .child(Icon::new(IconName::EllipsisVertical).size(px(16.)))
        .accessibility_label("Main menu").tooltip("Main menu")
        .dropdown_menu(move |menu, window, cx| {
            let new_tab_owner = owner.clone();
            let tabs_owner = owner.clone();
            let tabs = tabs.clone();
            let sort_owner = owner.clone();
            let undo_owner = owner.clone();
            let redo_owner = owner.clone();
            let preferences_owner = owner.clone();
            let terminal_owner = owner.clone();
            let split_owner = owner.clone();
            let other_pane_owner = owner.clone();
            let about_owner = owner.clone();
            menu.min_w(px(232.))
                .item(row("New Window", "Ctrl+N").on_click({
                    let current_dir = current_dir.clone();
                    move |_, _, cx| MainWindow::open_at(current_dir.clone(), cx)
                }))
                .item(row("New Tab", "Ctrl+T").on_click(move |_, window, cx| {
                    let _ = new_tab_owner.update(cx, |state, cx| state.new_tab(window, cx));
                }))
                .submenu("Show All Tabs", window, cx, move |mut menu, _, _| {
                    for (index, label) in &tabs {
                        let owner = tabs_owner.clone();
                        let index = *index;
                        menu = menu.item(PopupMenuItem::new(label.clone()).checked(index == selected)
                            .on_click(move |_, window, cx| {
                                let _ = owner.update(cx, |state, cx| state.switch_tab(index, window, cx));
                            }));
                    }
                    menu
                })
                .submenu("Sort by", window, cx, move |menu, _, _| {
                    super::sorting::items(menu, sort_by, descending, folders_first, sort_owner.clone())
                })
                .item(row("Terminal Panel", "F4").checked(terminal_open).on_click(move |_, window, cx| {
                    let _ = terminal_owner.update(cx, |state, cx| crate::windows::terminal::toggle(state, window, cx));
                }))
                .item(row("Split View", "F3").checked(split_open).disabled(picker_open).on_click(move |_, window, cx| {
                    let _ = split_owner.update(cx, |state, cx| crate::windows::split_view::toggle(state, window, cx));
                }))
                .item(row("Focus Other View", "Ctrl+F3").disabled(!split_open).on_click(move |_, window, cx| {
                    let _ = other_pane_owner.update(cx, |state, cx| {
                        if let Some(split) = &state.split_view {
                            crate::windows::split_view::activate(state, 1 - split.active_side, window, cx);
                        }
                    });
                }))
                .separator()
                .item(row("Undo", "Ctrl+Z").disabled(!can_undo).on_click(move |_, window, cx| {
                    let _ = undo_owner.update(cx, |state, cx| crate::context_menu::actions::run(crate::context_menu::actions::Command::Undo, state, window, cx));
                }))
                .item(row("Redo", "Ctrl+Shift+Z").disabled(!can_redo).on_click(move |_, window, cx| {
                    let _ = redo_owner.update(cx, |state, cx| crate::context_menu::actions::run(crate::context_menu::actions::Command::Redo, state, window, cx));
                }))
                .separator()
                .item(row("Preferences", "Ctrl+,").on_click(move |_, _, cx| {
                    let _ = preferences_owner.update(cx, |state, cx| crate::settings::window::open(state, cx));
                }))
                .submenu("Keyboard Shortcuts", window, cx, |menu, _, _| {
                    menu.min_w(px(232.))
                        .item(row("New Window", "Ctrl+N").disabled(true))
                        .item(row("New Tab", "Ctrl+T").disabled(true))
                        .item(row("Switch Tabs", "Ctrl+Tab").disabled(true))
                        .item(row("Close Tab", "Ctrl+W").disabled(true))
                        .item(row("Search", "Ctrl+F").disabled(true))
                        .item(row("Show Hidden Files", "Ctrl+H").disabled(true))
                        .item(row("Quick Preview", "Space").disabled(true))
                        .item(row("Terminal Panel", "F4").disabled(true))
                        .item(row("Split View", "F3").disabled(true))
                        .item(row("Focus Other View", "Ctrl+F3").disabled(true))
                })
                .item(row("Help", "").on_click(|_, _, cx| {
                    cx.open_url("https://github.com/arrifat346afs/Veyra#readme");
                }))
                .item(row("About Veyra", "").on_click(move |_, window, cx| {
                    let _ = about_owner.update(cx, |state, cx| {
                        state.settings_page = 4;
                        state.settings_search.update(cx, |input, cx| input.set_value("", window, cx));
                        crate::settings::window::open(state, cx);
                    });
                }))
        })
        .anchor(Anchor::TopRight)
        .into_any_element()
}
