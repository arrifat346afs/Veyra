//! Shared motion policy and entrance effects for Veyra-owned UI.
use std::time::Duration;

use gio::prelude::SettingsExt as _;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::{
    Animation, AnimationElement, AnimationExt as _, App, ElementId, IntoElement, Styled,
};

use crate::settings::preferences::AnimationPreference;

pub(crate) const DIRECTORY: Duration = Duration::from_millis(90);
pub(crate) const SUGGESTIONS: Duration = Duration::from_millis(130);
pub(crate) const DIALOG: Duration = Duration::from_millis(170);
pub(crate) const PREVIEW: Duration = Duration::from_millis(150);

pub(crate) fn system_animations_enabled() -> Option<bool> {
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").ok()?.to_lowercase();
    if !desktop
        .split(':')
        .any(|name| name.contains("gnome") || name.contains("ubuntu"))
    {
        return None;
    }
    let schema =
        gio::SettingsSchemaSource::default()?.lookup("org.gnome.desktop.interface", true)?;
    if !schema.has_key("enable-animations") {
        return None;
    }
    Some(
        gio::Settings::new_full(&schema, None::<&gio::SettingsBackend>, None)
            .boolean("enable-animations"),
    )
}

pub(crate) fn sync(preference: AnimationPreference, cx: &mut App) {
    match preference {
        AnimationPreference::SystemDefault => match system_animations_enabled() {
            Some(enabled) => cx.set_reduce_motion(!enabled),
            None => gpui_kit::base::apply_system_reduce_motion(cx),
        },
        AnimationPreference::Enabled => cx.set_reduce_motion(false),
        AnimationPreference::Disabled => cx.set_reduce_motion(true),
    }
}

pub(crate) fn fade_in<E>(
    element: E,
    id: impl Into<ElementId>,
    duration: Duration,
    cx: &App,
) -> AnimationElement<E>
where
    E: IntoElement + Styled + 'static,
{
    let easing = cx.theme().motion_tokens().easing_enter.clone();
    element.with_animation(
        id,
        Animation::new(duration)
            .with_easing(move |progress| easing.sample(progress).clamp(0.0, 1.0)),
        |element, progress| element.opacity(progress),
    )
}

pub(crate) fn fade_slide_in<E>(
    element: E,
    id: impl Into<ElementId>,
    duration: Duration,
    distance: f32,
    cx: &App,
) -> AnimationElement<E>
where
    E: IntoElement + Styled + 'static,
{
    let easing = cx.theme().motion_tokens().easing_enter.clone();
    element.with_animation(
        id,
        Animation::new(duration)
            .with_easing(move |progress| easing.sample(progress).clamp(0.0, 1.0)),
        move |element, progress| {
            element
                .relative()
                .opacity(progress)
                .top(gpui_kit::px(distance * (1.0 - progress)))
        },
    )
}

#[cfg(test)]
mod tests {
    use super::system_animations_enabled;
    use crate::settings::preferences::AnimationPreference;

    #[test]
    fn preference_has_three_persistable_modes() {
        for mode in [
            AnimationPreference::SystemDefault,
            AnimationPreference::Enabled,
            AnimationPreference::Disabled,
        ] {
            let value = serde_json::to_value(mode).unwrap();
            assert_eq!(
                serde_json::from_value::<AnimationPreference>(value).unwrap(),
                mode
            );
        }
    }

    #[test]
    fn system_detection_is_optional_outside_gnome_desktops() {
        let _ = system_animations_enabled();
    }
}
