//! Resolve a keystroke once, after any modal or text-editing controls have first refusal.
use super::{Shortcut, Shortcuts, navigation, path_location};
use crate::{context_menu::actions::{self, Command}, windows::{MainWindow, split_view}};
use gpui_kit::*;

pub(super) fn handle(state: &mut MainWindow, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<MainWindow>) {
    if crate::context_menu::application_chooser::handle_key(state,event,window,cx)
        || crate::picker::handle_key(state,event,window,cx)
        || super::dialogs::handle(state,event,window,cx)
        || path_location::handle(state,event,window,cx)
        || navigation::handle(state,event,window,cx) {return;}
    let Some(action) = cx.global::<Shortcuts>().bindings.resolve(&event.keystroke) else {return};
    let pane = state.focus.is_focused(window) && !state.path_bar.editing;
    if !pane && !in_input(action, &event.keystroke) {return;}
    if matches!(action, Shortcut::Split | Shortcut::FocusOther) && (state.picker.is_some() || state.file_operation_busy) {return;}
    cx.stop_propagation();
    if event.is_held && action != Shortcut::SwitchTab {return;}
    use Shortcut::*;
    let command = match action {
        NewWindow => return MainWindow::open_at(state.current_dir.clone(),cx),
        NewTab => return state.new_tab(window,cx),
        CloseTab => return state.close_tab(window,cx),
        SwitchTab => {
            if state.tabs.len() > 1 {state.switch_tab((state.tabs.active_index()+1)%state.tabs.len(),window,cx);}
            return;
        }
        Split => return split_view::toggle(state,window,cx),
        FocusOther => {
            if let Some(split) = &state.split_view {split_view::activate(state,1-split.active_side,window,cx);}
            return;
        }
        Preferences => return crate::settings::window::open(state,cx),
        Search => {state.search.update(cx, |input,cx| input.focus(window,cx)); return;}
        Location => {state.path_bar.start(&state.current_dir,window,cx);cx.notify();return;}
        Back => return state.go_back(window,cx),
        Forward => return state.go_forward(window,cx),
        Parent => {
            if let Some(parent) = state.current_dir.parent() {state.navigate_to(parent.to_path_buf(),window,cx);}
            return;
        }
        ViewMode => return state.cycle_view_mode(cx),
        Larger | Smaller | NormalSize => {
            let current = state.preferences.icon_size;
            let size = if action == NormalSize {112} else if action == Larger {current.saturating_add(16)} else {current.saturating_sub(16)}.clamp(48,192);
            state.preferences.icon_size = size;
            if let Some(slider) = state.settings_sliders.first() {
                slider.update(cx, |slider,cx| slider.set_value(size as f32,window,cx));
            }
            state.settings_error = state.preferences.save().err();
            cx.notify();
            return;
        }
        Hidden => Command::Hidden,
        Reload => Command::Reload,
        Preview => Command::Preview,
        Open => Command::Open,
        NewFolder => Command::NewFolder,
        Rename => Command::Rename,
        BatchRename => Command::BatchRename,
        SelectAll => Command::SelectAll,
        Copy => Command::Copy,
        Cut => Command::Cut,
        Paste => Command::Paste,
        Undo => Command::Undo,
        Redo => Command::Redo,
        Trash => Command::Trash,
        Delete => Command::Delete,
        Properties => Command::Properties,
        CopyPath => Command::CopyPath,
        Terminal => Command::Terminal,
    };
    actions::run(command,state,window,cx);
}

// Global actions must not steal typed characters or standard editing shortcuts.
fn in_input(action: Shortcut, key: &Keystroke) -> bool {
    use Shortcut::*;
    if !matches!(action, Search | Location | Preferences | Hidden | Split | FocusOther) { return false; }
    let m = key.modifiers;
    if m.control && !m.alt && matches!(key.key.as_str(),"c"|"v"|"x"|"a"|"z"|"y"|"left"|"right"|"backspace"|"delete") {return false;}
    m.control || m.alt || m.platform || key.key.strip_prefix('f').is_some_and(|n| n.parse::<u8>().is_ok())
}
