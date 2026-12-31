//! One application-wide editor. Changes stay private until Save succeeds.
use super::{Shortcuts, bindings::{Bindings, Chord, ENTRIES, Entry, Shortcut}};
use gpui_kit::{
    component::{ActiveTheme as _, Disableable, Icon, button::*, input::{Input, InputEvent, InputState}},
    prelude::FluentBuilder,
    *,
};
use gpui_kit_assets::IconName;

pub(crate) fn open(cx: &mut App) {
    cx.defer(|cx| {
        if let Some(handle) = cx.global::<Shortcuts>().editor
            && handle.update(cx, |_,window,_| window.activate_window()).is_ok() {return;}
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::centered(size(px(610.), px(660.)), cx)),
            window_min_size: Some(size(px(460.),px(380.))),
            kind: WindowKind::Floating,
            app_id: Some("veyra-shortcuts".into()),
            ..Default::default()
        };
        let result = cx.open_window(options, |window,cx| {
            window.set_window_title("Keyboard Shortcuts — Veyra");
            let search = cx.new(|cx| InputState::new(window,cx).placeholder("Search actions"));
            search.update(cx,|input,cx| input.focus(window,cx));
            let editor = cx.new(|cx: &mut Context<Editor>| {
                cx.subscribe(&search, |editor, _, event: &InputEvent, cx| {
                    if matches!(event,InputEvent::Change) {
                        editor.scroll.set_offset(point(px(0.),px(0.)));
                        cx.notify();
                    }
                }).detach();
                let shortcuts = cx.global::<Shortcuts>();
                Editor { draft: shortcuts.bindings.clone(), error: shortcuts.load_error.clone(),
                    recording: None, focus: cx.focus_handle(), search, scroll: ScrollHandle::new() }
            });
            cx.new(|cx| gpui_kit::base::Root::new(editor,window,cx))
        });
        match result {
            Ok(handle) => cx.global_mut::<Shortcuts>().editor = Some(handle.into()),
            Err(error) => eprintln!("Could not open keyboard shortcuts: {error}"),
        }
    });
}

struct Editor {
    draft: Bindings,
    recording: Option<Shortcut>,
    error: Option<String>,
    focus: FocusHandle,
    search: Entity<InputState>,
    scroll: ScrollHandle,
}

impl Editor {
    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let escape = event.keystroke.key == "escape";
        if self.recording.is_none() && !escape {return;}
        cx.stop_propagation();
        window.prevent_default();
        if event.is_held {return;}
        if escape {
            if self.recording.take().is_none() {window.remove_window();}
            self.error = None;
        } else if let Some(action) = self.recording {
            self.error = self.draft.assign(action,Some(Chord::from(&event.keystroke))).err();
            if self.error.is_none() {self.recording = None;}
        }
        cx.notify();
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Err(error) = self.draft.save() {
            self.error = Some(format!("Could not save shortcuts: {error}"));
            cx.notify();
            return;
        }
        let shortcuts = cx.global_mut::<Shortcuts>();
        shortcuts.bindings = std::mem::take(&mut self.draft);
        shortcuts.load_error = None;
        cx.refresh_windows();
        window.remove_window();
    }

    fn row(&self, entry: &Entry, cx: &mut Context<Self>) -> Div {
        let action = entry.action;
        let listening = self.recording == Some(action);
        let keys = self.draft.keys(entry);
        let custom = self.draft.customized(action);
        let label = if listening {"Press keys…".to_owned()} else if keys.is_empty() {"Not set".to_owned()}
            else {keys.iter().map(Chord::label).collect::<Vec<_>>().join(" / ")};
        let theme = cx.theme();
        div().flex().items_center().h(px(44.)).gap(px(6.)).px(px(6.)).rounded(theme.radius)
            .when(listening, |row|row.bg(theme.primary.opacity(0.12)))
            .child(div().flex_1().min_w(px(0.)).text_ellipsis().child(entry.label))
            .child(Button::new(("record",action as usize)).ghost().label(label)
                .accessibility_label(format!("Change {} shortcut",entry.label))
                .bg(theme.muted).text_color(if custom || listening {theme.primary} else {theme.foreground})
                .on_click(cx.listener(move |editor,_,window,cx| {
                    editor.recording = if listening {None} else {Some(action)};
                    editor.error = None;
                    editor.focus.focus(window,cx);
                    cx.notify();
                })))
            .child(Button::new(("clear",action as usize)).ghost().icon(IconName::X).tooltip("Clear shortcut")
                .accessibility_label(format!("Clear {} shortcut",entry.label)).disabled(keys.is_empty())
                .on_click(cx.listener(move |editor,_,_,cx| {
                    editor.recording = None;
                    editor.error = editor.draft.assign(action,None).err();
                    cx.notify();
                })))
            .child(Button::new(("restore",action as usize)).ghost().icon(IconName::RotateCw).tooltip("Restore default")
                .accessibility_label(format!("Restore {} default",entry.label)).disabled(!custom)
                .on_click(cx.listener(move |editor,_,_,cx| {
                    editor.recording = None;
                    editor.error = editor.draft.reset(action).err();
                    cx.notify();
                })))
    }

    fn list(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let query = self.search.read(cx).value().trim().to_lowercase();
        let mut list = div().id("shortcut-list").flex_1().min_h(px(0.)).overflow_y_scroll().track_scroll(&self.scroll);
        let mut last = None;
        for entry in ENTRIES.iter() {
            if !query.is_empty() && !entry.label.to_lowercase().contains(&query) && !entry.group.to_lowercase().contains(&query) {continue;}
            if last != Some(entry.group) {
                list = list.child(div().px(px(6.)).pt(px(14.)).pb(px(6.)).text_color(cx.theme().primary)
                    .text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).child(entry.group));
                last = Some(entry.group);
            }
            list = list.child(self.row(entry,cx));
        }
        list.when(last.is_none(), |list| list.child(div().p(px(20.)).text_center().child("No matching actions")))
    }

    fn footer(&self,cx: &mut Context<Self>) -> Div {
        div().flex().items_center().flex_shrink_0().gap(px(10.))
            .child(Button::new("reset-shortcuts").ghost().label("Restore Defaults").on_click(cx.listener(|editor,_,_,cx| {
                editor.draft = Bindings::default(); editor.error=None; editor.recording=None; cx.notify();
            })))
            .child(div().flex_1())
            .child(Button::new("discard-shortcuts").ghost().label("Cancel").on_click(|_,window,_|window.remove_window()))
            .child(Button::new("save-shortcuts").primary().label("Save").disabled(self.recording.is_some())
                .on_click(cx.listener(|editor,_,window,cx|editor.save(window,cx))))
    }
}

impl Render for Editor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let message = if let Some(error) = &self.error {error.clone()}
            else if let Some(action) = self.recording {format!("Press a shortcut for {} or Esc to cancel.",action.entry().label)}
            else {"Click a shortcut, then press the new key combination.".into()};
        div().id("keyboard-shortcuts").track_focus(&self.focus).capture_key_down(cx.listener(Self::key))
            .size_full().p(px(22.)).flex().flex_col().gap(px(12.)).bg(theme.background).text_color(theme.foreground)
            .text_size(px(14.))
            .child(div().text_size(px(21.)).font_weight(FontWeight::SEMIBOLD).child("Keyboard Shortcuts"))
            .child(div().text_size(px(13.)).text_color(if self.error.is_some() {theme.danger} else {theme.muted_foreground}).child(message))
            .child(div().on_mouse_down(MouseButton::Left,cx.listener(|editor,_,_,cx|{editor.recording=None;editor.error=None;cx.notify();}))
                .child(Input::new(&self.search).prefix(Icon::new(IconName::Search).text_color(theme.primary))))
            .child(self.list(cx))
            .child(self.footer(cx))
    }
}
