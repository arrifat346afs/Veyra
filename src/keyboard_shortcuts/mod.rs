//! Application keyboard shortcuts. Add new bindings and handlers here.
mod navigation;
mod hidden_files;
mod settings;
mod path_location;
mod file_operations;
mod search;

use gpui_kit::*;
use crate::windows::MainWindow;

/// Capture app shortcuts before child inputs handle their own bindings.
pub fn attach(root: Div, focus: &FocusHandle, cx: &mut Context<MainWindow>) -> Stateful<Div> {
    root.id("file-manager").track_focus(focus)
        .capture_key_down(cx.listener(|state,event,window,cx| {
            if crate::windows::split_view::handle_key(state,event,window,cx) {return;}
            if crate::windows::terminal::handle_key(state,event,window,cx) {return;}
            if crate::context_menu::application_chooser::handle_key(state,event,window,cx) {return;}
            if crate::picker::handle_key(state,event,window,cx) {return;}
            if file_operations::handle(state,event,window,cx) {return;}
            if navigation::handle(state,event,window,cx) {return;}
            if !settings::handle(state,event,window,cx) && !path_location::handle(state,event,window,cx) && !search::handle(state,event,window,cx) { hidden_files::handle(state,event,window,cx); }
        }))
}
