//! Google Drive setup and mounting through rclone's OAuth and FUSE support.
use std::path::Path;

use crate::services::google_drive::{
    self, connected, mount, mounted, rclone_installed, setup, unmount,
};
pub use crate::services::google_drive::{mount_path, signature};

use gpui_kit::component::{
    ActiveTheme as _, Disableable, Icon,
    button::{Button, ButtonVariants},
    input::{Input, InputState},
    menu::{ContextMenuExt, PopupMenuItem},
};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use gpui_kit_assets::IconName;

use crate::windows::MainWindow;

const GUIDE: &str = "https://rclone.org/drive/#making-your-own-client-id";

pub struct Form {
    client_id: Entity<InputState>,
    client_secret: Entity<InputState>,
}

#[derive(Default)]
pub struct State {
    form: Option<Form>,
    busy: bool,
    confirm_remove: bool,
    error: Option<String>,
}

pub fn reset_form(state: &mut MainWindow) {
    state.google_drive.form = None;
    state.google_drive.confirm_remove = false;
}

fn run(
    state: &mut MainWindow,
    action: fn() -> Result<(), String>,
    stop_mount: bool,
    cx: &mut Context<MainWindow>,
) {
    if state.google_drive.busy {
        return;
    }
    let path = mount_path();
    let browsing_drive = state.current_dir.starts_with(&path)
        || state
            .tabs
            .locations()
            .iter()
            .any(|tab| tab.starts_with(&path))
        || state
            .split_view
            .as_ref()
            .is_some_and(|split| split.inactive.current_dir.starts_with(&path));
    if stop_mount && (state.file_operation_busy || browsing_drive) {
        state.google_drive.error =
            Some("Finish file operations and leave Google Drive before unmounting it.".into());
        cx.notify();
        return;
    }
    state.google_drive.busy = true;
    state.google_drive.error = None;
    cx.notify();
    let executor = cx.background_executor().clone();
    cx.spawn(async move |owner, cx| {
        let result = executor.spawn(async move { action() }).await;
        let _ = owner.update(cx, |state, cx| {
            state.google_drive.busy = false;
            state.google_drive.error = result.err();
            if state.google_drive.error.is_none() {
                state.google_drive.confirm_remove = false;
            }
            cx.notify();
        });
    })
    .detach();
}

fn start_setup(state: &mut MainWindow, cx: &mut Context<MainWindow>) {
    let Some(form) = &state.google_drive.form else {
        return;
    };
    let client_id = form.client_id.read(cx).value().trim().to_owned();
    let client_secret = form.client_secret.read(cx).value().trim().to_owned();
    if client_id.is_empty() || client_secret.is_empty() {
        state.google_drive.error = Some("Enter both OAuth fields.".into());
        cx.notify();
        return;
    }
    if state.google_drive.busy {
        return;
    }
    state.google_drive.busy = true;
    state.google_drive.error = None;
    cx.notify();
    let executor = cx.background_executor().clone();
    cx.spawn(async move |owner, cx| {
        let result = executor
            .spawn(async move { setup(client_id, client_secret) })
            .await;
        let _ = owner.update(cx, |state, cx| {
            state.google_drive.busy = false;
            state.google_drive.error = result.err();
            if connected() {
                state.google_drive.form = None;
            }
            cx.notify();
        });
    })
    .detach();
}

pub fn view(state: &MainWindow, cx: &mut Context<MainWindow>) -> AnyElement {
    let palette = cx.theme().clone();
    let drive = &state.google_drive;
    let mut card = div()
        .p(px(16.))
        .rounded(palette.radius)
        .border_1()
        .border_color(palette.border)
        .flex()
        .flex_col()
        .gap(px(10.))
        .child(div().text_size(px(18.)).child("Google Drive"));
    if !rclone_installed() {
        card = card.child(
            div()
                .text_color(palette.danger)
                .child("Install rclone first. On CachyOS: sudo pacman -S rclone"),
        );
    }
    if connected() || mounted() {
        card = card.child(connected_controls(drive, cx));
    } else if let Some(form) = &drive.form {
        card = card.child(setup_form(form, drive.busy, cx));
    } else {
        card = card.child(setup_intro(cx));
    }
    if let Some(error) = &drive.error {
        card = card.child(div().text_color(palette.danger).child(error.clone()));
    }
    card.into_any_element()
}

fn connected_controls(drive: &State, cx: &mut Context<MainWindow>) -> AnyElement {
    let is_mounted = mounted();
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(if is_mounted {
            "Connected and mounted"
        } else {
            "Connected. Mount to browse files."
        })
        .child(
            Button::new("google-drive-mount")
                .label(if is_mounted { "Unmount" } else { "Mount" })
                .disabled(drive.busy)
                .on_click(cx.listener(move |state, _, _, cx| {
                    run(
                        state,
                        if is_mounted { unmount } else { mount },
                        is_mounted,
                        cx,
                    )
                })),
        )
        .children(is_mounted.then(|| {
            div()
                .text_size(px(12.))
                .child("Finish uploads before unmounting.")
        }))
        .child(removal_controls(drive, cx))
        .into_any_element()
}

fn removal_controls(drive: &State, cx: &mut Context<MainWindow>) -> AnyElement {
    if !drive.confirm_remove {
        return Button::new("google-drive-remove")
            .label("Remove account…")
            .disabled(drive.busy)
            .on_click(cx.listener(|state, _, _, cx| {
                state.google_drive.confirm_remove = true;
                cx.notify();
            }))
            .into_any_element();
    }
    div().flex().flex_col().gap(px(8.))
        .child(div().whitespace_normal().child("Remove this Google Drive account from Veyra? Drive will be unmounted and its saved sign-in removed. Your files in Google Drive will not be deleted. Finish uploads and leave Drive in all tabs before continuing."))
        .child(div().flex().flex_wrap().gap(px(8.))
            .child(Button::new("google-drive-confirm-remove").label("Remove account")
                .disabled(drive.busy)
                .on_click(cx.listener(|state, _, _, cx| run(state, google_drive::remove, true, cx))))
            .child(Button::new("google-drive-cancel-remove").label("Cancel").disabled(drive.busy)
                .on_click(cx.listener(|state, _, _, cx| {
                    state.google_drive.confirm_remove = false;
                    cx.notify();
                }))))
        .into_any_element()
}

fn setup_form(form: &Form, busy: bool, cx: &mut Context<MainWindow>) -> AnyElement {
    let palette = cx.theme().clone();
    div().flex().flex_col().gap(px(8.))
        .child(div().text_size(px(12.)).text_color(palette.muted_foreground)
            .child("Create a Google OAuth Desktop client, enable the Drive API, and enter its ID and secret. Google sign-in opens in your browser."))
        .child(Button::new("google-drive-guide").label("How to create a client ID")
            .on_click(|_, _, cx| cx.open_url(GUIDE)))
        .child(Input::new(&form.client_id))
        .child(Input::new(&form.client_secret))
        .child(Button::new("google-drive-submit").label(if busy { "Waiting for Google sign-in…" } else { "Connect Google Drive" })
            .disabled(busy || !rclone_installed()).primary()
            .on_click(cx.listener(|state, _, _, cx| start_setup(state, cx))))
        .child(Button::new("google-drive-cancel").label("Cancel")
            .disabled(busy)
            .on_click(cx.listener(|state, _, _, cx| {
                state.google_drive.form = None;
                state.google_drive.error = None;
                cx.notify();
            })))
        .into_any_element()
}

fn setup_intro(cx: &mut Context<MainWindow>) -> AnyElement {
    let palette = cx.theme().clone();
    div().flex().flex_col().gap(px(8.))
        .child(div().text_size(px(12.)).text_color(palette.muted_foreground)
            .child("If your GNOME account has no Files service, connect here through rclone with your own Google OAuth Desktop client."))
        .child(Button::new("google-drive-start").label("Set up Google Drive")
            .on_click(cx.listener(|state, _, window, cx| {
                let client_id = cx.new(|cx| InputState::new(window, cx).placeholder("OAuth client ID"));
                let client_secret = cx.new(|cx| InputState::new(window, cx).placeholder("OAuth client secret").masked(true));
                state.google_drive.form = Some(Form { client_id, client_secret });
                state.google_drive.error = None;
                cx.notify();
            })))
        .into_any_element()
}

pub fn sidebar_place(
    current: &Path,
    cx: &mut Context<MainWindow>,
) -> Option<(String, String, AnyElement)> {
    if !connected() && !mounted() {
        return None;
    }
    let path = mount_path();
    let is_mounted = mounted();
    let selected = is_mounted && current == path;
    let palette = cx.theme().clone();
    let label = "Google Drive".to_owned();
    let owner = cx.entity().downgrade();
    let row = div()
        .id("google-drive-place")
        .h(px(52.))
        .w_full()
        .flex()
        .items_center()
        .gap(px(10.))
        .px(px(12.))
        .rounded(palette.radius)
        .cursor_pointer()
        .when(selected, |row| crate::layouts::sidebar::selected_row(row, palette.primary))
        .hover(|row| row.bg(palette.primary.opacity(0.14)))
        .on_click(cx.listener(move |state, _, window, cx| {
            if mounted() {
                state.navigate_to(mount_path(), window, cx);
            } else {
                run(state, mount, false, cx);
            }
        }))
        .child(
            Icon::new(IconName::Globe)
                .size(px(18.))
                .text_color(palette.primary),
        )
        .child(
            div().flex().flex_col().child(label.clone()).child(
                div()
                    .text_size(px(10.))
                    .text_color(palette.muted_foreground)
                    .child(if is_mounted {
                        "Mounted"
                    } else {
                        "Click to mount"
                    }),
            ),
        );
    let row = row.context_menu(move |menu, _, _| {
        let mount_owner = owner.clone();
        let settings_owner = owner.clone();
        menu.item(
            PopupMenuItem::new(if is_mounted { "Unmount" } else { "Mount" }).on_click(
                move |_, _, cx| {
                    let _ = mount_owner.update(cx, |state, cx| {
                        run(
                            state,
                            if is_mounted { unmount } else { mount },
                            is_mounted,
                            cx,
                        );
                    });
                },
            ),
        )
        .item(
            PopupMenuItem::new("Account settings…").on_click(move |_, window, cx| {
                let _ = settings_owner.update(cx, |state, cx| {
                    state.settings_page = 3;
                    state
                        .settings_search
                        .update(cx, |input, cx| input.set_value("", window, cx));
                    super::window::open(state, cx);
                    cx.notify();
                });
            }),
        )
    });
    Some(("place:google-drive".into(), label, row.into_any_element()))
}

pub fn error_view(state: &MainWindow, cx: &mut Context<MainWindow>) -> Option<AnyElement> {
    let error = state.google_drive.error.clone()?;
    let palette = cx.theme().clone();
    Some(
        crate::components::menu_surface::style(
            div()
                .absolute()
                .bottom(px(16.))
                .right(px(16.))
                .max_w(px(420.))
                .p(px(12.))
                .rounded(palette.radius)
                .border_1()
                .border_color(palette.danger)
                .flex()
                .items_center()
                .gap(px(8.)),
            cx,
        )
        .child(div().flex_1().child(error))
        .child(
            Button::new("dismiss-google-drive-error")
                .label("Dismiss")
                .on_click(cx.listener(|state, _, _, cx| {
                    state.google_drive.error = None;
                    cx.notify();
                })),
        )
        .into_any_element(),
    )
}
