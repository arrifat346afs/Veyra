//! Material-style appearance slider, backed by the kit's accessible slider behavior.
use gpui_kit::*;
use gpui_kit::base::{Slider as BaseSlider, SliderIndicator, SliderThumb, SliderTrack};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, button::{Button, ButtonVariants}, slider::{SliderEvent, SliderState}};
use crate::windows::MainWindow;

pub fn view(slider: &Entity<SliderState>, label: &'static str, cx: &mut Context<MainWindow>) -> AnyElement {
    view_disabled(slider, label, false, cx)
}

pub fn view_disabled(slider: &Entity<SliderState>, label: &'static str, disabled: bool, cx: &mut Context<MainWindow>) -> AnyElement {
    let palette = cx.theme().clone();
    let radius = palette.radius;
    let value = slider.read(cx);
    let fraction = value.percentage().end.clamp(0., 1.);
    let at_min = value.value().end() <= value.min_value();
    let at_max = value.value().end() >= value.max_value();
    let step = value.step_value();
    let decrease = slider.clone();
    let increase = slider.clone();

    div().w_full().flex().items_center().gap(px(4.))
        .child(Button::new(format!("{label}-decrease")).label("−").accessibility_label(format!("Decrease {label}"))
            .small().ghost().disabled(disabled || at_min)
            .on_click(cx.listener(move |_, _, window, cx| step_by(&decrease, -step, window, cx))))
        .child(BaseSlider::new(slider).accessibility_label(label).disabled(disabled)
            .h(px(28.)).flex().flex_1().min_w(px(0.)).items_center()
            .child(SliderTrack::new(slider).w_full().h_full().flex().items_center().cursor_pointer()
                .child(SliderIndicator::new(slider).relative().w_full().h(px(16.))
                    .rounded(radius).bg(palette.border.opacity(0.6))
                    .child(div().absolute().left_0().top_0().bottom_0()
                        .w(relative(fraction)).rounded(radius).bg(palette.primary))
                    .child(SliderThumb::new(slider).absolute().top(px(-4.))
                        .left(relative(fraction)).ml(px(-4.)).w(px(8.)).h(px(24.))
                        .flex().justify_center().cursor_pointer().bg(palette.muted)
                        .child(div().w(px(3.)).h_full().rounded(radius).bg(palette.primary))))))
        .child(Button::new(format!("{label}-increase")).label("+").accessibility_label(format!("Increase {label}"))
            .small().ghost().disabled(disabled || at_max)
            .on_click(cx.listener(move |_, _, window, cx| step_by(&increase, step, window, cx))))
        .into_any_element()
}

fn step_by(slider: &Entity<SliderState>, delta: f32, window: &mut Window, cx: &mut App) {
    slider.update(cx, |slider, cx| {
        let before = slider.value();
        slider.step_thumb(false, delta, window, cx);
        let after = slider.value();
        debug_assert!((slider.min_value()..=slider.max_value()).contains(&after.end()));
        if after != before { cx.emit(SliderEvent::Release(after)); }
    });
}
