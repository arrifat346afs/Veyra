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
            } else if let Some(progress) = state.download_progress {
                match progress {
                    crate::services::updates::DownloadProgress::Transferring(_) => "Downloading…",
                    crate::services::updates::DownloadProgress::Verifying => "Verifying…",
                }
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
