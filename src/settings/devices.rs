//! Device and network connection controls for Settings.
use std::process::Command;

use gpui_kit::component::{ActiveTheme as _, button::Button};
use gpui_kit::*;

use crate::windows::MainWindow;

pub fn view(state: &MainWindow, cx: &mut Context<MainWindow>) -> AnyElement {
    let palette = cx.theme().clone();
    div().p(px(20.)).flex().flex_col().gap(px(18.))
        .child(div().text_size(px(18.)).child("Network connections"))
        .child(div().text_color(palette.muted_foreground).child(
            "Add an account or connect to a server here. Available drives and connected locations appear in the sidebar.",
        ))
        .child(super::google_drive::view(state, cx))
        .child(div().flex().flex_col().gap(px(8.))
            .child(Button::new("add-online-account").label("Manage online accounts")
                .on_click(cx.listener(|state, _, _, cx| {
                    state.settings_error = launch_online_accounts().err();
                    cx.notify();
                })))
            .child(div().text_size(px(12.)).text_color(palette.muted_foreground).child(
                "Add or remove accounts managed by GNOME in its Online Accounts panel. Supported file providers appear in the sidebar. Manage Veyra’s own Google Drive connection above.",
            )))
        .child(if state.connect_dialog.is_some() {
            crate::places::connect_view(state, cx)
        } else {
            Button::new("connect-server-settings").label("Connect to Server…")
                .on_click(cx.listener(|state, _, window, cx| crate::places::open_connect(state, window, cx)))
                .into_any_element()
        })
        .into_any_element()
}

fn launch_online_accounts() -> Result<(), String> {
    for (program, args) in [
        ("gnome-online-accounts-gtk", &[][..]),
        ("gnome-control-center", &["online-accounts"][..]),
    ] {
        match Command::new(program).args(args).spawn() {
            Ok(_) => return Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(format!("Could not open Online Accounts: {error}")),
        }
    }
    Err("Install GNOME Online Accounts GTK or GNOME Control Center for supported online file accounts.".into())
}
