//! Application-wide shortcut preferences. Modal dialogs keep their own keyboard controls.
mod bindings;
mod dispatch;
mod dialogs;
mod editor;
mod navigation;
mod path_location;

use crate::windows::MainWindow;
use bindings::Bindings;
pub(crate) use bindings::Shortcut;
pub(crate) use editor::open;
use gpui_kit::*;

struct Shortcuts {
    bindings: Bindings,
    editor: Option<AnyWindowHandle>,
    load_error: Option<String>,
}
impl Global for Shortcuts {}

pub(crate) fn init(cx: &mut App) {
    let (bindings, load_error) = match Bindings::load() {
        Ok(bindings) => (bindings, None),
        Err(error) => (Bindings::default(), Some(format!("Could not load shortcuts: {error}"))),
    };
    cx.set_global(Shortcuts { bindings, editor: None, load_error });
}

impl Shortcut {
    pub(crate) fn menu_item(self, cx: &App) -> (&'static str, SharedString) {
        let entry = self.entry();
        let hint = cx.global::<Shortcuts>().bindings.keys(entry).first().map_or_else(String::new, |key| key.label());
        (entry.label, hint.into())
    }
}

pub(crate) fn is_preview_key(key: &Keystroke, cx: &App) -> bool {
    cx.global::<Shortcuts>().bindings.resolve(key) == Some(Shortcut::Preview)
}

pub fn attach(root: Div, focus: &FocusHandle, cx: &mut Context<MainWindow>) -> Stateful<Div> {
    root.id("file-manager").track_focus(focus).capture_key_down(cx.listener(dispatch::handle))
}
