//! Shared appearance for custom dropdowns that do not render a PopupMenu.
use gpui_kit::component::{ActiveTheme as _, menu::PopupMenuAppearance};
use gpui_kit::{App, Div, Styled};

pub(crate) fn style(surface: Div, cx: &App) -> Div {
    let appearance = cx
        .try_global::<PopupMenuAppearance>()
        .copied()
        .unwrap_or_default();

    surface
        .backdrop_blur_with(appearance.backdrop_blur)
        .bg(cx
            .theme()
            .popover
            .opacity(appearance.background_opacity.clamp(0., 1.)))
        .text_color(cx.theme().popover_foreground)
}
