use super::{Filter, Request, finish};
use crate::windows::MainWindow;
use gpui_kit::{
    component::{ActiveTheme as _, Disableable, button::*, input::Input, menu::{DropdownMenu, PopupMenuItem}},
    *,
};

fn filter_extension(filter: &Filter) -> Option<&str> {
    let [(0, pattern)] = filter.1.as_slice() else { return None; };
    let extension = pattern.strip_prefix("*.")?;
    (!extension.is_empty() && extension.chars().all(|ch| ch.is_ascii_alphanumeric()))
        .then_some(extension)
}

fn name_for_filter(name: &str, previous: &Filter, next: &Filter) -> Option<String> {
    let extension = filter_extension(next)?;
    if name.is_empty() { return None; }
    let stem = match name.rsplit_once('.') {
        Some((stem, current)) if previous.1.iter().any(|(kind, pattern)| *kind == 0 && pattern.strip_prefix("*.").is_some_and(|old| current.eq_ignore_ascii_case(old))) => stem,
        Some(_) => return None,
        None => name,
    };
    Some(format!("{stem}.{extension}"))
}

fn filter_control(request: &Request, cx: &mut Context<MainWindow>) -> Option<AnyElement> {
    let (name, _) = request.filters.get(request.filter_index)?;
    let filters: Vec<_> = request.filters.iter().map(|(label, _)| label.clone()).collect();
    let selected = request.filter_index;
    let owner = cx.entity().downgrade();
    Some(Button::new("picker-filter")
        .label(format!("File type: {name} ▾"))
        .dropdown_menu(move |mut menu, _, _| {
            for (index, label) in filters.iter().enumerate() {
                let owner = owner.clone();
                menu = menu.item(PopupMenuItem::new(label.clone()).checked(index == selected)
                    .on_click(move |_, window, cx| {
                        let _ = owner.update(cx, |state, cx| {
                            let picker = state.picker.as_mut().unwrap();
                            if picker.request.save {
                                let name = picker.filename.read(cx).value().to_string();
                                if let Some(updated) = name_for_filter(&name, &picker.request.filters[picker.request.filter_index], &picker.request.filters[index]) {
                                    picker.filename.update(cx, |input, cx| input.set_value(updated, window, cx));
                                }
                            }
                            picker.request.filter_index = index;
                            picker.error = None;
                            cx.notify();
                        });
                    }));
            }
            menu
        }).into_any_element())
}

pub fn accept(state: &mut MainWindow, window: &mut Window, cx: &mut Context<MainWindow>) {
    let Some(picker) = &state.picker else {
        return;
    };
    let name = picker.filename.read(cx).value().to_string();
    match picker
        .request
        .selected_paths(&state.current_dir, &state.selection.selected, &name)
    {
        Ok(paths) => {
            if picker.request.save && paths[0].exists() {
                crate::context_menu::dialog::show(
                    state,
                    crate::context_menu::dialog::Kind::PickerOverwrite(paths.clone()),
                    "Replace existing file?",
                    format!("{} already exists. Replace it?", paths[0].display()),
                    None,
                    window,
                    cx,
                );
                return;
            }
            if let Err(error) = finish(&picker.request, &paths, cx) {
                state.picker.as_mut().unwrap().error = Some(error);
                cx.notify();
            }
        }
        Err(error) => {
            state.picker.as_mut().unwrap().error = Some(error);
            cx.notify();
        }
    }
}

pub fn handle_key(
    state: &mut MainWindow,
    event: &KeyDownEvent,
    window: &mut Window,
    cx: &mut Context<MainWindow>,
) -> bool {
    if state.picker.is_none() || state.file_dialog.is_some() || state.path_bar.editing {
        return false;
    }
    if event.keystroke.key == "escape" {
        cx.quit();
        cx.stop_propagation();
        return true;
    }
    if event.keystroke.key == "enter" && !event.is_held && state.focus.is_focused(window) {
        let paths: Vec<_> = state.selection.selected.iter().cloned().collect();
        if paths.len() == 1
            && paths[0].is_dir()
            && !state.picker.as_ref().unwrap().request.directory
        {
            state.navigate_to(paths[0].clone(), window, cx);
        } else {
            accept(state, window, cx);
        }
        cx.stop_propagation();
        return true;
    }
    false
}

pub fn footer(state: &MainWindow, cx: &mut Context<MainWindow>) -> AnyElement {
    let picker = state.picker.as_ref().unwrap();
    let request = &picker.request;
    let name = picker.filename.read(cx).value().to_string();
    let valid = request
        .selected_paths(&state.current_dir, &state.selection.selected, &name)
        .is_ok();
    let label = if request.accept_label.is_empty() {
        if request.save {
            "Save"
        } else if request.directory {
            "Select folder"
        } else {
            "Open"
        }
    } else {
        &request.accept_label
    };
    let mut footer = div()
        .w_full()
        .flex_shrink_0()
        .flex()
        .flex_col()
        .gap(px(8.))
        .px(px(12.))
        .py(px(10.));
    if request.save {
        footer = footer.child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child("File name")
                .child(div().flex_1().min_w(px(0.)).child(Input::new(&picker.filename))),
        );
    }
    if let Some(error) = &picker.error {
        footer = footer.child(div().text_color(cx.theme().danger).child(error.clone()));
    }
    let mut options = div().flex().flex_wrap().gap(px(8.));
    options = options.children(filter_control(request, cx));
    for (index, (_, name, values, value)) in request.choices.iter().enumerate() {
        let display = values
            .iter()
            .find(|(id, _)| id == value)
            .map(|(_, label)| label.as_str())
            .unwrap_or(value);
        options = options.child(
            Button::new(("picker-choice", index))
                .label(format!("{name}: {display}"))
                .on_click(cx.listener(move |state, _, _, cx| {
                    let (_, _, values, value) =
                        &mut state.picker.as_mut().unwrap().request.choices[index];
                    if values.is_empty() {
                        *value = if value == "true" { "false" } else { "true" }.into();
                    } else {
                        let index = values.iter().position(|(id, _)| id == value).unwrap_or(0);
                        *value = values[(index + 1) % values.len()].0.clone();
                    }
                    cx.notify();
                })),
        );
    }
    footer
        .child(options)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .flex_1()
                        .text_size(px(12.))
                        .text_color(cx.theme().muted_foreground)
                        .child(if request.directory {
                            "Choose a folder".into()
                        } else if request.multiple {
                            format!(
                                "{} selected · Ctrl/Shift-click to select multiple files",
                                state.selection.selected.len()
                            )
                        } else {
                            "Choose a file".into()
                        }),
                )
                .child(
                    Button::new("picker-cancel")
                        .label("Cancel")
                        .on_click(cx.listener(|_, _, _, cx| cx.quit())),
                )
                .child(
                    Button::new("picker-accept")
                        .label(label.to_owned())
                        .primary()
                        .disabled(!valid)
                        .on_click(cx.listener(|s, _, w, c| accept(s, w, c))),
                ),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::name_for_filter;

    #[test]
    fn save_filter_changes_only_known_extensions() {
        let png = ("PNG".into(), vec![(0, "*.png".into())]);
        let jpg = ("JPEG".into(), vec![(0, "*.jpg".into())]);
        let images = ("Images".into(), vec![(0, "*.png".into()), (0, "*.jpg".into())]);
        let all = ("All files".into(), vec![(0, "*".into())]);
        assert_eq!(name_for_filter("photo.png", &png, &jpg), Some("photo.jpg".into()));
        assert_eq!(name_for_filter("photo.jpg", &images, &png), Some("photo.png".into()));
        assert_eq!(name_for_filter("photo", &png, &jpg), Some("photo.jpg".into()));
        assert_eq!(name_for_filter("photo.webp", &png, &jpg), None);
        assert_eq!(name_for_filter("photo.png", &png, &all), None);
    }

}
