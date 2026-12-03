//! File chooser context actions stay separate from the file manager's edit menu.
use std::path::PathBuf;

use crate::{context_menu::actions::{self, Command}, windows::MainWindow};
use gpui_kit::{component::menu::{ContextMenuExt, PopupMenuItem}, *};

pub fn attach(body: Stateful<Div>, cx: &mut Context<MainWindow>) -> AnyElement {
    attach_to(body, None, cx)
}

pub fn attach_entry(body: Stateful<Div>, path: PathBuf, cx: &mut Context<MainWindow>) -> AnyElement {
    attach_to(body, Some(path), cx)
}

fn attach_to(body: Stateful<Div>, path: Option<PathBuf>, cx: &mut Context<MainWindow>) -> AnyElement {
    let owner = cx.entity().downgrade();
    body.context_menu(move |menu, window, cx| {
        if let Some(path) = &path {
            let _ = owner.update(cx, |state, cx| {
                if !state.selection.selected.contains(path) {
                    state.selection.selected.clear();
                    state.selection.selected.insert(path.clone());
                }
                state.focus.focus(window, cx);
                cx.notify();
            });
        }
        let Some(state) = owner.upgrade() else { return menu; };
        let state = state.read(cx);
        let directory = state.current_dir.clone();
        let hidden = state.show_hidden;
        let can_create = directory.is_dir() && !state.file_operation_busy;
        let selecting_folder = state.picker.as_ref().is_some_and(|picker| picker.request.directory);
        let saving = state.picker.as_ref().is_some_and(|picker| picker.request.save);
        let mut menu = menu.min_w(px(220.));
        if let Some(path) = &path {
            if path.is_dir() {
                let target = path.clone();
                let open_owner = owner.clone();
                menu = menu.item(PopupMenuItem::new("Open folder").on_click(move |_, window, cx| {
                    let _ = open_owner.update(cx, |state, cx| state.navigate_to(target.clone(), window, cx));
                }));
                if selecting_folder {
                    let owner = owner.clone();
                    menu = menu.item(PopupMenuItem::new("Select folder").on_click(move |_, window, cx| {
                        let _ = owner.update(cx, |state, cx| crate::picker::accept(state, window, cx));
                    }));
                }
            } else if saving {
                let target = path.clone();
                let owner = owner.clone();
                menu = menu.item(PopupMenuItem::new("Use file name").on_click(move |_, window, cx| {
                    let _ = owner.update(cx, |state, cx| {
                        if let Some(picker) = &state.picker {
                            picker.filename.update(cx, |input, cx| input.set_value(target.file_name().unwrap_or_default().to_string_lossy().to_string(), window, cx));
                        }
                    });
                }));
            } else {
                let owner = owner.clone();
                menu = menu.item(PopupMenuItem::new("Select file").on_click(move |_, window, cx| {
                    let _ = owner.update(cx, |state, cx| crate::picker::accept(state, window, cx));
                }));
            }
            menu = menu.separator();
        }
        let new_folder_owner = owner.clone();
        let hidden_owner = owner.clone();
        let reload_owner = owner.clone();
        menu.item(PopupMenuItem::new("New folder…").disabled(!can_create).on_click(move |_, window, cx| {
            let _ = new_folder_owner.update(cx, |state, cx| actions::run(Command::NewFolder, state, window, cx));
        }))
        .item(PopupMenuItem::new("Show hidden files").checked(hidden).on_click(move |_, window, cx| {
            let _ = hidden_owner.update(cx, |state, cx| actions::run(Command::Hidden, state, window, cx));
        }))
        .item(PopupMenuItem::new("Reload").on_click(move |_, window, cx| {
            let _ = reload_owner.update(cx, |state, cx| actions::run(Command::Reload, state, window, cx));
        }))
    }).into_any_element()
}
