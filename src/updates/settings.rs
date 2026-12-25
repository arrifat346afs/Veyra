//! Updates region of Settings → About, also reachable through settings search.
use super::{controls, state};
use gpui_kit::{
    component::{ActiveTheme as _, Disableable, button::*},
    *,
};

pub(crate) fn matches(query: &str) -> bool {
    "updates check for updates version download install pacman".contains(query)
}

pub(crate) fn view(alpha: f32, cx: &App) -> AnyElement {
    let state = cx.try_global::<state::State>();
    let checking = state.is_some_and(|state| state.checking);
    let busy = state.is_some_and(|state| state.busy);
    let status = if state.is_some_and(|state| state.installing) {
        "Authorize the update in the administrator-password popup. Installing…"
    } else if checking {
        "Checking for updates…"
    } else {
        state
            .and_then(|state| state.status.as_deref())
            .unwrap_or("Automatically checks at startup and every six hours.")
    };
    div().p(px(18.)).rounded(cx.theme().radius).bg(cx.theme().muted.opacity(alpha))
        .flex().flex_col().gap(px(12.))
        .child(div().text_size(px(18.)).child("Updates"))
        .child(div().text_size(px(13.)).child(format!("Current version: {}", env!("CARGO_PKG_VERSION"))))
        .child(if let Some(progress) = state.and_then(|state| state.download_progress) {
            super::progress::view("update-settings-progress", progress)
        } else {
            div().text_size(px(13.)).whitespace_normal().child(status.to_owned()).into_any_element()
        })
        .children(state.and_then(|state| state.error.as_ref()).map(|error| div().text_size(px(12.)).text_color(cx.theme().danger).whitespace_normal().child(error.clone())))
        .child(div().flex().flex_wrap().gap(px(8.))
            .child(Button::new("check-for-updates").label(if checking { "Checking…" } else { "Check for updates" })
                .disabled(checking || busy).on_click(|_, _, cx| state::check_now(true, cx)))
            .children(controls::action(cx))
            .child(Button::new("update-release-page").label("GitHub Releases").ghost()
                .on_click(|_, _, cx| cx.open_url("https://github.com/arrifat346afs/Veyra/releases"))))
        .child(div().text_size(px(12.)).text_color(cx.theme().muted_foreground)
            .child("Install update confirms installation of the downloaded package. Enter your administrator password in the system popup when requested. Restart Veyra after installation."))
        .into_any_element()
}
