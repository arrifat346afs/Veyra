//! Custom JSON theme import, shown directly below the Theme choice.
use crate::windows::MainWindow;
use gpui_kit::*;
use gpui_kit::component::{ActiveTheme as _, button::{Button, ButtonVariants}, input::Input, Sizable};

pub fn view(state: &MainWindow, cx: &mut Context<MainWindow>) -> AnyElement {
    let palette = cx.theme().clone();
    div().p(px(18.)).rounded(cx.theme().radius)
        .bg(palette.muted.opacity(state.preferences.foreground_alpha()))
        .flex().flex_col().gap(px(10.))
        .child("Import custom theme JSON")
        .child(div().text_size(px(12.)).text_color(palette.muted_foreground)
            .child("Enter the path to a GPUI Kit theme or Noctalia/Matugen palette JSON file. File changes apply automatically."))
        .child(Input::new(&state.custom_theme_path))
        .child(Button::new("load-custom-theme").label("Load theme").small().ghost()
            .on_click(cx.listener(|state, _, window, cx| {
                let path = state.custom_theme_path.read(cx).value().trim().to_owned();
                match super::theme::apply(&path, cx) {
                    Ok(()) => {
                        state.preferences.custom_theme_path = path;
                        state.preferences.custom_theme_enabled = true;
                        state.theme_error = None;
                        state.apply_preferences(window, cx);
                    }
                    Err(error) => state.settings_error = Some(error),
                }
                cx.notify();
            })))
        .into_any_element()
}
