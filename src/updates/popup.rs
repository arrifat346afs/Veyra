//! Update offer and explicit download/install controls.
use super::state;
use gpui_kit::{
    component::{ActiveTheme as _, Disableable, button::*},
    *,
};

pub(crate) fn view(cx: &App) -> Option<AnyElement> {
    let state = cx.try_global::<state::State>()?;
    if !state.show_offer {
        return None;
    }
    let release = state.release.as_ref()?;
    let ready = state.package.is_some();
    let busy = state.busy;
    let text = if state.installing {
        "Authorize the update in the desktop's administrator-password popup. Installation will continue here."
    } else if state.installed {
        "Update installed successfully. Restart Veyra to use the new version."
    } else if ready {
        "Install update will install the downloaded Veyra package after you authorize it in the desktop's administrator-password popup."
    } else {
        "A newer Veyra release is available. Download the Arch Linux package to update."
    };
    Some(
        crate::components::menu_surface::style(
            div()
                .absolute()
                .bottom(px(16.))
                .right(px(16.))
                .w(px(400.))
                .max_w(relative(0.95))
                .p(px(18.))
                .rounded(cx.theme().radius)
                .border_1()
                .border_color(cx.theme().border),
            cx,
        )
        .id("update-offer")
        .occlude()
        .flex()
        .flex_col()
        .gap(px(12.))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(div().text_size(px(18.)).child(if state.installed {
            "Update installed".into()
        } else {
            format!("Veyra {} is available", release.version)
        }))
        .children(if let Some(progress) = state.download_progress {
            Some(super::progress::view("update-popup-progress", progress))
        } else {
            Some(div().text_size(px(13.)).child(text).into_any_element())
        })
        .children(state.error.as_ref().map(|error| {
            div()
                .text_size(px(12.))
                .text_color(cx.theme().danger)
                .whitespace_normal()
                .child(error.clone())
        }))
        .child(
            div()
                .flex()
                .justify_end()
                .gap(px(8.))
                .child(
                    Button::new("update-later")
                        .label(if state.installed { "Close" } else { "Later" })
                        .disabled(busy)
                        .on_click(|_, _, cx| state::dismiss(cx)),
                )
                .children(super::controls::action(cx)),
        )
        .into_any_element(),
    )
}
