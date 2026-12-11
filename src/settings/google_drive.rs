//! Google Drive setup and mounting through rclone's OAuth and FUSE support.
use std::{
    fs::{self, OpenOptions},
    os::{fd::AsRawFd, unix::fs::OpenOptionsExt},
    path::{Path, PathBuf},
    process::Command,
};

use gpui_kit::component::{
    ActiveTheme as _, Disableable, Icon,
    button::{Button, ButtonVariants},
    input::{Input, InputState},
};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use gpui_kit_assets::IconName;

use crate::windows::MainWindow;

const REMOTE: &str = "veyra-google-drive";
const GUIDE: &str = "https://rclone.org/drive/#making-your-own-client-id";

pub struct Form {
    client_id: Entity<InputState>,
    client_secret: Entity<InputState>,
}

#[derive(Default)]
pub struct State {
    form: Option<Form>,
    busy: bool,
    error: Option<String>,
}

pub fn reset_form(state: &mut MainWindow) {
    state.google_drive.form = None;
}

fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
}

fn config_path() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join(".config"))
        .join("veyra/google-drive.conf")
}

pub fn mount_path() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join(".local/share"))
        .join("veyra/google-drive")
}

fn has_token(config: &str) -> bool {
    let mut in_remote = false;
    for line in config.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_remote = line == format!("[{REMOTE}]");
        } else if in_remote
            && line
                .split_once('=')
                .is_some_and(|(key, token)| key.trim() == "token" && !token.trim().is_empty())
        {
            return true;
        }
    }
    false
}

fn connected() -> bool {
    fs::read_to_string(config_path()).is_ok_and(|config| has_token(&config))
}

fn rclone_installed() -> bool {
    std::env::var_os("PATH").is_some_and(|path| {
        std::env::split_paths(&path).any(|directory| directory.join("rclone").is_file())
    })
}

fn decode_mount_path(path: &str) -> String {
    path.replace("\\040", " ")
        .replace("\\011", "\t")
        .replace("\\012", "\n")
        .replace("\\134", "\\")
}

fn mount_status(mountinfo: &str, path: &Path) -> bool {
    mountinfo.lines().any(|line| {
        let Some((left, right)) = line.split_once(" - ") else {
            return false;
        };
        left.split_whitespace()
            .nth(4)
            .is_some_and(|mount| decode_mount_path(mount) == path.to_string_lossy())
            && right.split_whitespace().next() == Some("fuse.rclone")
    })
}

fn mounted() -> bool {
    fs::read_to_string("/proc/self/mountinfo")
        .is_ok_and(|mountinfo| mount_status(&mountinfo, &mount_path()))
}

pub fn signature() -> String {
    let config = config_path();
    let modified = fs::metadata(config)
        .and_then(|metadata| metadata.modified())
        .ok();
    format!("google-drive:{modified:?}:{}", mounted())
}

fn rclone(args: &[&str]) -> Result<(), String> {
    let output = Command::new("rclone")
        .args(args)
        .output()
        .map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                "Install rclone first (on CachyOS: sudo pacman -S rclone).".to_owned()
            } else {
                format!("Could not start rclone: {error}")
            }
        })?;
    if output.status.success() {
        Ok(())
    } else {
        let detail = String::from_utf8_lossy(&output.stderr);
        Err(if detail.trim().is_empty() {
            format!("rclone exited with {}", output.status)
        } else {
            detail.trim().to_owned()
        })
    }
}

fn lock_config() -> Result<fs::File, String> {
    let directory = config_path().parent().unwrap().to_path_buf();
    fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .mode(0o600)
        .open(directory.join("google-drive.lock"))
        .map_err(|error| error.to_string())?;
    if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        return Err("Another Google Drive setup is already running.".into());
    }
    Ok(file)
}

fn setup(client_id: String, client_secret: String) -> Result<(), String> {
    if client_id.is_empty()
        || client_secret.is_empty()
        || client_id.contains(['\n', '\r'])
        || client_secret.contains(['\n', '\r'])
    {
        return Err("Enter the client ID and secret from a Google OAuth Desktop app.".into());
    }
    let _lock = lock_config()?;
    if connected() {
        return Err("Google Drive is already connected.".into());
    }
    let config = config_path();
    if config.exists() {
        fs::remove_file(&config).map_err(|error| error.to_string())?;
    }
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&config)
        .map_err(|error| error.to_string())?;
    drop(file);
    let config_arg = config.to_string_lossy().to_string();
    let result = rclone(&[
        "config",
        "create",
        REMOTE,
        "drive",
        "client_id",
        &client_id,
        "client_secret",
        &client_secret,
        "scope",
        "drive",
        "--auto-confirm",
        "--no-output",
        "--config",
        &config_arg,
    ])
    .map_err(|error| {
        error
            .replace(&client_id, "[client ID]")
            .replace(&client_secret, "[client secret]")
    });
    if !connected() {
        let _ = fs::remove_file(config);
    }
    result?;
    if !connected() {
        return Err("Google authorization did not finish. Try Connect again.".into());
    }
    mount()
}

fn mount() -> Result<(), String> {
    if !connected() {
        return Err("Connect Google Drive before mounting it.".into());
    }
    if mounted() {
        return Ok(());
    }
    let path = mount_path();
    fs::create_dir_all(&path).map_err(|error| error.to_string())?;
    if fs::read_dir(&path)
        .map_err(|error| error.to_string())?
        .next()
        .is_some()
    {
        return Err("The Google Drive mount folder is not empty.".into());
    }
    let config = config_path();
    let path_arg = path.to_string_lossy().to_string();
    let config_arg = config.to_string_lossy().to_string();
    rclone(&[
        "mount",
        &format!("{REMOTE}:"),
        &path_arg,
        "--config",
        &config_arg,
        "--vfs-cache-mode",
        "writes",
        "--daemon",
    ])?;
    if mounted() {
        Ok(())
    } else {
        Err("rclone finished, but Google Drive did not mount.".into())
    }
}

fn unmount() -> Result<(), String> {
    if !mounted() {
        return Ok(());
    }
    let output = Command::new("fusermount3")
        .arg("-u")
        .arg(mount_path())
        .output()
        .map_err(|error| format!("Could not unmount Google Drive: {error}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_owned())
    }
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
    if connected() {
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
    if !connected() {
        return None;
    }
    let path = mount_path();
    let is_mounted = mounted();
    let selected = is_mounted && current == path;
    let palette = cx.theme().clone();
    let label = "Google Drive".to_owned();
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
        .when(selected, |row| row.bg(palette.primary.opacity(0.22)))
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
    Some(("place:google-drive".into(), label, row.into_any_element()))
}

pub fn error_view(state: &MainWindow, cx: &mut Context<MainWindow>) -> Option<AnyElement> {
    let error = state.google_drive.error.clone()?;
    let palette = cx.theme().clone();
    Some(
        crate::components::menu_surface::style(div()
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
            .gap(px(8.)), cx)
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

#[cfg(test)]
mod tests {
    use super::{has_token, mount_status};
    use std::path::Path;

    #[test]
    fn token_requires_a_nonempty_value() {
        assert!(!has_token("[veyra-google-drive]\ntype = drive\ntoken = \n"));
        assert!(!has_token("[other]\ntoken = abc\n"));
        assert!(has_token(
            "[veyra-google-drive]\ntype = drive\ntoken = {\"access_token\":\"x\"}\n"
        ));
        assert!(has_token(
            "[veyra-google-drive]\ntoken={\"access_token\":\"x\"}\n"
        ));
    }

    #[test]
    fn only_rclone_mount_at_the_exact_path_counts() {
        let path = Path::new("/home/a b/.local/share/veyra/google-drive");
        let mountinfo = "30 20 0:45 / /home/a\\040b/.local/share/veyra/google-drive rw - fuse.rclone veyra-google-drive: rw\n";
        assert!(mount_status(mountinfo, path));
        assert!(!mount_status(mountinfo, Path::new("/home/a b/other")));
        assert!(!mount_status(
            &mountinfo.replace("fuse.rclone", "ext4"),
            path
        ));
    }
}
