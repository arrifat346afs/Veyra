//! Shared download/install action for the popup and About settings.
use super::state;
use gpui_kit::{
    component::{Disableable, button::*},
    *,
};

pub(super) fn action(cx: &App) -> Option<Button> {
    let state = cx.try_global::<state::State>()?;
    if state.installed {
        return None;
    }
    state.release.as_ref()?;
    let ready = state.package.is_some();
    Some(
        Button::new("update-download-install")
            .label(if state.installing {
                "Installing…"
            } else if state.busy {
                "Downloading…"
            } else if ready {
                "Install update"
            } else {
                "Download update"
            })
            .primary()
            .disabled(state.busy || state.checking)
            .on_click(move |_, _, cx| {
                if ready {
                    state::install(cx)
                } else {
                    state::download(cx)
                }
            }),
    )
}
