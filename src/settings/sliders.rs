//! Numeric appearance preferences and their slider state.
use gpui_kit::*;
use gpui_kit::component::{ActiveTheme as _, slider::{SliderState, SliderEvent}};
use crate::windows::MainWindow;
use super::preferences::Preferences;
const LABELS: [&str; 5] = ["Icon size", "File name size", "Window opacity", "Foreground opacity", "Corner radius"];
const DESCRIPTIONS: [&str; 5] = ["Size of Papirus icons in grid view.", "Size of file labels.", "Set background opacity for the whole window, context menus, and pop-ups. Text and icons stay solid.", "Set opacity for the sidebar, toolbar, buttons, breadcrumbs, and settings cards above the background. Text and controls stay solid.", "Round buttons, hover highlights, drag selections, menus, and settings panels. Set to 0 for square corners."];
pub fn create(p: &Preferences, cx: &mut Context<MainWindow>) -> Vec<Entity<SliderState>> {
    let specs = [(48.,192.,8.,p.icon_size),(10.,24.,1.,p.filename_size),(0.,100.,1.,p.window_opacity),(0.,100.,1.,p.sidebar_opacity),(0.,24.,1.,p.corner_radius)];
    specs.into_iter().enumerate().map(|(index,(min,max,step,value))| {
        let slider = cx.new(|_| SliderState::new().min(min).max(max).step(step).default_value((value as f32).clamp(min,max)));
        cx.subscribe(&slider, move |state,_,event: &SliderEvent,cx| {
            let (value,save) = match event { SliderEvent::Change(value)=>(value.start(),false), SliderEvent::Release(value)=>(value.start(),true) };
            let value = value.round() as usize;
            match index {
                0 => state.preferences.icon_size = value,
                1 => state.preferences.filename_size = value,
                2 => {
                    state.preferences.window_opacity = value;
                    super::context_menu_appearance::sync(&state.preferences, cx);
                    cx.refresh_windows();
                }
                3 => state.preferences.sidebar_opacity = value,
                _ => {
                    state.preferences.corner_radius = value;
                    super::rounding::apply(value, cx);
                }
            }
            if save {state.settings_error=state.preferences.save().err();}
            cx.notify();
        }).detach();
        slider
    }).collect()
}
pub fn rows(state: &MainWindow, query: &str, cx: &mut Context<MainWindow>) -> AnyElement {
    let palette = cx.theme().clone();
    div().flex().flex_col().gap(px(12.)).children(state.settings_sliders.iter().enumerate().filter(|(i,_)| format!("{} {}",LABELS[*i],DESCRIPTIONS[*i]).to_lowercase().contains(query)).map(|(index,slider)| {
        let value = slider.read(cx).value().start().round() as usize;
        let label = match index {0|1|4=>format!("{value} px"),_=>format!("{value}%")};
        div().p(px(18.)).rounded(cx.theme().radius).bg(palette.muted.opacity(state.preferences.foreground_alpha())).flex().flex_col().gap(px(12.))
            .child(div().flex().justify_between().child(LABELS[index]).child(label))
            .child(div().text_size(px(12.)).text_color(palette.muted_foreground).child(DESCRIPTIONS[index]))
            .child(super::material_slider::view(slider, LABELS[index], cx))
    })).into_any_element()
}

pub fn matches(query: &str) -> bool {
    LABELS.iter().zip(DESCRIPTIONS).any(|(title,description)| format!("{title} {description}").to_lowercase().contains(query))
}
