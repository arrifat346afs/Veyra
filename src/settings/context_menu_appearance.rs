//! Appearance controls and live GPU configuration for shared popup menus.
use super::preferences::Preferences;
use crate::windows::MainWindow;
use gpui_kit::component::{
    ActiveTheme as _,
    Sizable as _,
    button::{Button, ButtonVariants},
    slider::{SliderEvent, SliderState},
};
use gpui_kit::*;

const LABELS: [&str; 5] = [
    "Blur size",
    "Blur passes",
    "Blur vibrancy",
    "Blur noise",
    "Background opacity",
];
const DESCRIPTIONS: [&str; 5] = [
    "Sampling distance for blurred menus, dialogs, and popup panels.",
    "Downsample and upsample iterations; more passes diffuse popup backdrops further.",
    "Boost blurred popup colors while protecting darker shades.",
    "Add subtle, stable grain to blurred popup surfaces.",
    "Set menu and dialog surface opacity independently of backdrop blur.",
];
const SPECS: [(f32, f32, f32); 5] = [
    (1.0, 20.0, 1.0),
    (1.0, 8.0, 1.0),
    (0.0, 1.0, 0.01),
    (0.0, 0.15, 0.005),
    (0.0, 1.0, 0.01),
];

pub(crate) fn appearance(
    preferences: &Preferences,
) -> gpui_kit::component::menu::PopupMenuAppearance {
    gpui_kit::component::menu::PopupMenuAppearance {
        backdrop_blur: BackdropBlurConfig {
            enabled: preferences.context_menu_blur_enabled,
            size: preferences.context_menu_blur_size,
            passes: preferences.context_menu_blur_passes,
            vibrancy: preferences.context_menu_blur_vibrancy,
            noise: preferences.context_menu_blur_noise,
        },
        background_opacity: preferences.context_menu_background_opacity,
    }
}

pub(crate) fn sync(preferences: &Preferences, cx: &mut App) {
    cx.set_global(appearance(preferences));
}

pub(crate) fn create(
    preferences: &Preferences,
    cx: &mut Context<MainWindow>,
) -> Vec<Entity<SliderState>> {
    let values = [
        preferences.context_menu_blur_size,
        preferences.context_menu_blur_passes as f32,
        preferences.context_menu_blur_vibrancy,
        preferences.context_menu_blur_noise,
        preferences.context_menu_background_opacity,
    ];
    SPECS
        .into_iter()
        .enumerate()
        .map(|(index, (min, max, step))| {
            let slider = cx.new(|_| {
                SliderState::new()
                    .min(min)
                    .max(max)
                    .step(step)
                    .default_value(values[index].clamp(min, max))
            });
            cx.subscribe(&slider, move |state, _, event: &SliderEvent, cx| {
                let (value, save) = match event {
                    SliderEvent::Change(value) => (value.start(), false),
                    SliderEvent::Release(value) => (value.start(), true),
                };
                let value =
                    (min + ((value.clamp(min, max) - min) / step).round() * step).clamp(min, max);
                match index {
                    0 => state.preferences.context_menu_blur_size = value,
                    1 => state.preferences.context_menu_blur_passes = value.round() as u32,
                    2 => state.preferences.context_menu_blur_vibrancy = value,
                    3 => state.preferences.context_menu_blur_noise = value,
                    _ => state.preferences.context_menu_background_opacity = value,
                }
                sync(&state.preferences, cx);
                if save {
                    state.settings_error = state.preferences.save().err();
                }
                cx.notify();
            })
            .detach();
            slider
        })
        .collect()
}

pub(crate) fn view(state: &MainWindow, cx: &mut Context<MainWindow>) -> AnyElement {
    let palette = cx.theme().clone();
    let query = state.settings_search.read(cx).value().to_lowercase();
    let enabled = state.preferences.context_menu_blur_enabled;
    let rows = state
        .menu_appearance_sliders
        .iter()
        .enumerate()
        .filter(|(index, _)| {
            query.is_empty()
                || format!("{} {}", LABELS[*index], DESCRIPTIONS[*index])
                    .to_lowercase()
                    .contains(&query)
        })
        .map(|(index, slider)| {
            let value = slider.read(cx).value().start();
            let value = match index {
                0 => format!("{value:.0} px"),
                1 => format!("{value:.0}"),
                2 | 4 => format!("{value:.2}"),
                _ => format!("{value:.3}"),
            };
            div()
                .p(px(18.))
                .rounded(cx.theme().radius)
                .bg(palette.muted.opacity(state.preferences.foreground_alpha()))
                .flex()
                .flex_col()
                .gap(px(10.))
                .child(
                    div()
                        .flex()
                        .justify_between()
                        .child(LABELS[index])
                        .child(value),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(palette.muted_foreground)
                        .child(DESCRIPTIONS[index]),
                )
                .child(super::material_slider::view_disabled(
                    slider,
                    LABELS[index],
                    !enabled && index < 4,
                    cx,
                ))
        })
        .collect::<Vec<_>>();
    let mut section = div().flex().flex_col().gap(px(12.));
    if query.is_empty()
        || "context menu appearance".contains(&query)
        || "customize backdrop blur and transparency for context menus dropdown menus dialogs and popup panels"
            .contains(&query)
    {
        section = section.child(div().flex().flex_col().gap(px(5.))
            .child(div().text_size(px(18.)).font_weight(FontWeight::SEMIBOLD).child("Context Menu Appearance"))
                .child(div().text_size(px(12.)).text_color(palette.muted_foreground)
                    .child("Customize backdrop blur and transparency for context menus, dropdown menus, dialogs, and popup panels.")));
    }
    section
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(24.))
                .p(px(18.))
                .rounded(cx.theme().radius)
                .bg(palette.muted.opacity(state.preferences.foreground_alpha()))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(5.))
                        .child("Backdrop blur")
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(palette.muted_foreground)
                                .child("Blur the application content behind popup menus."),
                        ),
                )
                .child(super::toggle::toggle(
                    "Backdrop blur",
                    enabled,
                    |preferences, value| preferences.context_menu_blur_enabled = value,
                    cx,
                )),
        )
        .children(rows)
        .child(
            Button::new("reset-context-menu-appearance")
                .label("Reset to Defaults")
                .secondary()
                .small()
                .on_click(cx.listener(|state, _, _, cx| {
                    state.preferences.context_menu_blur_enabled = true;
                    state.preferences.context_menu_blur_size = 6.0;
                    state.preferences.context_menu_blur_passes = 4;
                    state.preferences.context_menu_blur_vibrancy = 0.12;
                    state.preferences.context_menu_blur_noise = 0.035;
                    state.preferences.context_menu_background_opacity = 0.65;
                    state.menu_appearance_sliders = create(&state.preferences, cx);
                    sync(&state.preferences, cx);
                    state.settings_error = state.preferences.save().err();
                    cx.notify();
                })),
        )
        .into_any_element()
}

pub(crate) fn matches(query: &str) -> bool {
    "context menu appearance customize backdrop blur transparency popup menus".contains(query)
        || LABELS.iter().zip(DESCRIPTIONS).any(|(label, description)| {
            format!("{label} {description}")
                .to_lowercase()
                .contains(query)
        })
}

