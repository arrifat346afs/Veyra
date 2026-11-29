use crate::windows::MainWindow;
use gpui_kit::*;
use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};

#[derive(Clone, Copy)]
enum Change { Criterion(usize), Descending, FoldersFirst }

fn item(label: &'static str, checked: bool, change: Change, owner: WeakEntity<MainWindow>) -> PopupMenuItem {
    PopupMenuItem::new(label).checked(checked).on_click(move |_, _, cx| {
        let _ = owner.update(cx, |state, cx| {
            match change {
                Change::Criterion(index) => state.preferences.sort_by = index,
                Change::Descending => {
                    state.preferences.reverse_sort = !state.preferences.reverse_sort;
                    state.reverse_sort = state.preferences.reverse_sort;
                }
                Change::FoldersFirst => state.preferences.folders_first = !state.preferences.folders_first,
            }
            state.settings_error = state.preferences.save().err();
            cx.notify();
        });
    })
}

pub fn items(mut menu: PopupMenu, sort_by: usize, descending: bool, folders_first: bool, owner: WeakEntity<MainWindow>) -> PopupMenu {
    menu = menu.min_w(px(190.));
    for (index, label) in ["Name", "Size", "Modified", "Type"].into_iter().enumerate() {
        menu = menu.item(item(label, sort_by == index, Change::Criterion(index), owner.clone()));
    }
    menu.separator()
        .item(item("Descending order", descending, Change::Descending, owner.clone()))
        .item(item("Folders first", folders_first, Change::FoldersFirst, owner))
}
