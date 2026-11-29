//! A shell session in the file pane, backed by a Unix pseudoterminal.
use std::{
    ffi::OsStr,
    fs::File,
    io::{self, Read, Write},
    num::NonZeroU16,
    os::{
        fd::{AsRawFd, FromRawFd},
        unix::process::CommandExt,
    },
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
};

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use gpui_kit_assets::IconName;

use super::MainWindow;

const ROWS: u16 = 12;

fn spawn_shell(path: &Path, shell: &OsStr) -> io::Result<(File, File, Child)> {
    let size = libc::winsize {
        ws_row: ROWS,
        ws_col: 80,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    let (mut master_fd, mut slave_fd) = (0, 0);
    if unsafe {
        libc::openpty(
            &mut master_fd,
            &mut slave_fd,
            std::ptr::null_mut(),
            std::ptr::null(),
            &size,
        )
    } != 0
    {
        return Err(io::Error::last_os_error());
    }
    let master = unsafe { File::from_raw_fd(master_fd) };
    let slave = unsafe { File::from_raw_fd(slave_fd) };
    if unsafe { libc::fcntl(master.as_raw_fd(), libc::F_SETFD, libc::FD_CLOEXEC) } < 0 {
        return Err(io::Error::last_os_error());
    }
    let mut command = Command::new(shell);
    command
        .arg("-i")
        .current_dir(path)
        .env("TERM", "xterm-256color")
        .stdin(Stdio::from(slave.try_clone()?))
        .stdout(Stdio::from(slave.try_clone()?))
        .stderr(Stdio::from(slave));
    unsafe {
        command.pre_exec(|| {
            if libc::setsid() < 0 || libc::ioctl(0, libc::TIOCSCTTY, 0) < 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let reader = master.try_clone()?;
    let child = command.spawn()?;
    Ok((master, reader, child))
}

pub(crate) struct Terminal {
    parser: vt100::Parser,
    master: File,
    child: Option<Child>,
    focus: FocusHandle,
    path: PathBuf,
    exited: bool,
    error: Option<String>,
    _output: Task<()>,
}

impl Terminal {
    fn start(path: &Path, window: &mut Window, cx: &mut Context<MainWindow>) -> io::Result<Self> {
        let shell = std::env::var_os("SHELL")
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| "/bin/sh".into());
        let (master, mut reader, child) = spawn_shell(path, &shell)?;
        let (sender, receiver) = async_channel::bounded::<Vec<u8>>(64);
        std::thread::spawn(move || {
            let mut buffer = [0; 4096];
            loop {
                match reader.read(&mut buffer) {
                    Ok(0) => break,
                    Ok(n) if sender.send_blocking(buffer[..n].to_vec()).is_err() => break,
                    Ok(_) => {}
                    Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                    Err(_) => break,
                }
            }
        });
        let output = cx.spawn(async move |view, cx| {
            while let Ok(bytes) = receiver.recv().await {
                let _ = view.update(cx, |state, cx| {
                    if let Some(terminal) = &mut state.terminal {
                        terminal.parser.process(&bytes);
                        cx.notify();
                    }
                });
            }
            let _ = view.update(cx, |state, cx| {
                if let Some(terminal) = &mut state.terminal {
                    terminal.exited = true;
                    cx.notify();
                }
            });
        });
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        Ok(Self {
            parser: vt100::Parser::new(
                NonZeroU16::new(ROWS).unwrap(),
                NonZeroU16::new(80).unwrap(),
                1000,
            ),
            master,
            child: Some(child),
            focus,
            path: path.to_path_buf(),
            exited: false,
            error: None,
            _output: output,
        })
    }

    fn resize(&mut self, cols: u16) {
        let rows = NonZeroU16::new(ROWS).unwrap();
        let cols = NonZeroU16::new(cols).unwrap();
        if self.parser.screen().size() == (rows, cols) {
            return;
        }
        self.parser.set_size(rows, cols);
        let size = libc::winsize {
            ws_row: ROWS,
            ws_col: cols.get(),
            ws_xpixel: 0,
            ws_ypixel: 0,
        };
        unsafe {
            libc::ioctl(self.master.as_raw_fd(), libc::TIOCSWINSZ, &size);
        }
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            if child.try_wait().ok().flatten().is_none() {
                unsafe {
                    libc::kill(-(child.id() as i32), libc::SIGHUP);
                }
            }
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        }
    }
}

pub(crate) fn toggle(state: &mut MainWindow, window: &mut Window, cx: &mut Context<MainWindow>) {
    if state.terminal.take().is_some() {
        state.focus.focus(window, cx);
    } else if state.picker.is_none() {
        if !state.current_dir.is_dir() {
            crate::context_menu::actions::message(
                state,
                "Could not open terminal",
                "Choose a local folder first".into(),
                window,
                cx,
            );
        } else {
            match Terminal::start(&state.current_dir, window, cx) {
                Ok(terminal) => state.terminal = Some(terminal),
                Err(error) => crate::context_menu::actions::message(
                    state,
                    "Could not open terminal",
                    error.to_string(),
                    window,
                    cx,
                ),
            }
        }
    }
    cx.notify();
}

fn key_bytes(event: &KeyDownEvent) -> Option<Vec<u8>> {
    let key = event.keystroke.key.as_str();
    let mods = event.keystroke.modifiers;
    let special: &[u8] = match key {
        "enter" => b"\r",
        "backspace" => b"\x7f",
        "tab" if mods.shift => b"\x1b[Z",
        "tab" => b"\t",
        "escape" => b"\x1b",
        "up" => b"\x1b[A",
        "down" => b"\x1b[B",
        "right" => b"\x1b[C",
        "left" => b"\x1b[D",
        "home" => b"\x1b[H",
        "end" => b"\x1b[F",
        "delete" => b"\x1b[3~",
        "pageup" => b"\x1b[5~",
        "pagedown" => b"\x1b[6~",
        _ => b"",
    };
    let mut bytes = if !special.is_empty() {
        special.to_vec()
    } else if mods.control && key.len() == 1 && key.as_bytes()[0].is_ascii_alphabetic() {
        vec![key.as_bytes()[0].to_ascii_lowercase() - b'a' + 1]
    } else if mods.control || mods.platform {
        return None;
    } else {
        event
            .keystroke
            .key_char
            .as_deref()
            .or_else(|| (key.len() == 1).then_some(key))?
            .as_bytes()
            .to_vec()
    };
    if mods.alt {
        bytes.insert(0, 0x1b);
    }
    Some(bytes)
}

pub(crate) fn handle_key(
    state: &mut MainWindow,
    event: &KeyDownEvent,
    window: &mut Window,
    cx: &mut Context<MainWindow>,
) -> bool {
    if event.keystroke.key == "f4"
        && event.keystroke.modifiers == Modifiers::default()
        && state.file_dialog.is_none()
        && state.batch_rename.is_none()
    {
        if !event.is_held {
            toggle(state, window, cx);
        }
        cx.stop_propagation();
        return true;
    }
    let Some(terminal) = state
        .terminal
        .as_mut()
        .filter(|terminal| terminal.focus.is_focused(window))
    else {
        return false;
    };
    if event.keystroke.modifiers.control && event.keystroke.modifiers.shift {
        if event.keystroke.key == "v" {
            if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                let bytes = if terminal.parser.screen().bracketed_paste() {
                    format!("\x1b[200~{text}\x1b[201~").into_bytes()
                } else {
                    text.into_bytes()
                };
                if let Err(error) = terminal.master.write_all(&bytes) {
                    terminal.error = Some(error.to_string());
                    cx.notify();
                }
            }
            cx.stop_propagation();
            return true;
        }
        if event.keystroke.key == "c" {
            cx.stop_propagation();
            return true;
        }
    }
    if let Some(bytes) = key_bytes(event) {
        terminal.parser.screen_mut().set_scrollback(0);
        if let Err(error) = terminal.master.write_all(&bytes) {
            terminal.error = Some(error.to_string());
            cx.notify();
        }
    }
    cx.stop_propagation();
    true
}

pub(crate) fn view(
    state: &mut MainWindow,
    window: &mut Window,
    cx: &mut Context<MainWindow>,
) -> AnyElement {
    let terminal = state.terminal.as_mut().unwrap();
    let width = f32::from(window.viewport_size().width)
        - if state.show_sidebar {
            crate::layouts::sidebar::sidebar::WIDTH
        } else {
            0.
        };
    let cols = ((width - 48.).max(160.) / 8.).floor().clamp(20., 240.) as u16;
    terminal.resize(cols);
    let screen = terminal.parser.screen();
    let cursor = screen.cursor_position();
    let show_cursor = screen.scrollback() == 0 && !screen.hide_cursor() && !terminal.exited;
    let rows: Vec<_> = screen
        .rows(0, cols)
        .enumerate()
        .map(|(index, contents)| {
            div()
                .relative()
                .h(px(16.))
                .flex_shrink_0()
                .overflow_hidden()
                .child(contents)
                .when(show_cursor && cursor.0 as usize == index, |row| {
                    row.child(
                        div()
                            .absolute()
                            .left(px(cursor.1 as f32 * 8.))
                            .top(px(1.))
                            .w(px(8.))
                            .h(px(14.))
                            .bg(cx.theme().primary.opacity(0.6)),
                    )
                })
        })
        .collect();
    let palette = cx.theme().clone();
    let label = if terminal.exited {
        "Shell exited".to_owned()
    } else {
        terminal.path.display().to_string()
    };
    div()
        .id("embedded-terminal")
        .track_focus(&terminal.focus)
        .w_full()
        .h(px(236.))
        .flex_shrink_0()
        .flex()
        .flex_col()
        .bg(palette.background)
        .border_t_1()
        .border_color(palette.border)
        .child(header(label, cx))
        .child(screen_view(rows, terminal.error.clone(), cx))
        .into_any_element()
}

fn header(label: String, cx: &mut Context<MainWindow>) -> impl IntoElement {
    div()
        .h(px(32.))
        .flex_shrink_0()
        .px(px(10.))
        .flex()
        .items_center()
        .justify_between()
        .text_size(px(12.))
        .text_color(cx.theme().muted_foreground)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(gpui_kit::component::Icon::new(IconName::Terminal).size(px(14.)))
                .child(label),
        )
        .child(
            div()
                .id("close-terminal")
                .cursor_pointer()
                .px(px(6.))
                .child("×")
                .on_click(cx.listener(|state, _, window, cx| toggle(state, window, cx))),
        )
}

fn screen_view(
    rows: Vec<Div>,
    error: Option<String>,
    cx: &mut Context<MainWindow>,
) -> impl IntoElement {
    let palette = cx.theme().clone();
    div()
        .id("terminal-screen")
        .flex_1()
        .min_h(px(0.))
        .px(px(10.))
        .py(px(4.))
        .font_family(palette.mono_font_family.clone())
        .text_size(px(13.))
        .line_height(px(16.))
        .text_color(palette.foreground)
        .overflow_hidden()
        .children(rows)
        .children(error.map(|error| div().text_color(palette.danger).child(error)))
        .on_scroll(cx.listener(|state, event: &ScrollEvent, window, cx| {
            if let Some(terminal) = &mut state.terminal {
                let lines = (f32::from(event.delta.pixel_delta(window.line_height()).y) / 16.)
                    .round() as isize;
                let offset = terminal
                    .parser
                    .screen()
                    .scrollback()
                    .saturating_add_signed(lines);
                terminal.parser.screen_mut().set_scrollback(offset);
                cx.notify();
                cx.stop_propagation();
            }
        }))
        .on_click(cx.listener(|state, _, window, cx| {
            if let Some(terminal) = &state.terminal {
                terminal.focus.focus(window, cx);
            }
        }))
}

#[cfg(test)]
mod tests {
    use super::{key_bytes, spawn_shell};
    use gpui_kit::{KeyDownEvent, Keystroke, Modifiers};
    use std::{
        ffi::OsStr,
        io::{Read, Write},
        os::fd::AsRawFd,
        time::Duration,
    };

    #[test]
    fn terminal_key_mapping_covers_control_and_navigation() {
        let event = |key: &str, modifiers| KeyDownEvent {
            keystroke: Keystroke {
                key: key.into(),
                key_char: None,
                modifiers,
            },
            is_held: false,
            prefer_character_input: false,
        };
        assert_eq!(
            key_bytes(&event("enter", Modifiers::default())),
            Some(b"\r".to_vec())
        );
        assert_eq!(
            key_bytes(&event("up", Modifiers::default())),
            Some(b"\x1b[A".to_vec())
        );
        assert_eq!(
            key_bytes(&event(
                "tab",
                Modifiers {
                    shift: true,
                    ..Default::default()
                }
            )),
            Some(b"\x1b[Z".to_vec())
        );
        assert_eq!(
            key_bytes(&event(
                "c",
                Modifiers {
                    control: true,
                    ..Default::default()
                }
            )),
            Some(vec![3])
        );
    }

    #[test]
    fn shell_starts_in_requested_folder() {
        let folder = tempfile::tempdir().unwrap();
        let (mut master, mut reader, mut child) =
            spawn_shell(folder.path(), OsStr::new("/bin/sh")).unwrap();
        master.write_all(b"pwd\nexit\n").unwrap();
        for _ in 0..200 {
            if child.try_wait().unwrap().is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        if child.try_wait().unwrap().is_none() {
            let _ = child.kill();
            let _ = child.wait();
            panic!("interactive shell did not exit");
        }
        unsafe {
            libc::fcntl(reader.as_raw_fd(), libc::F_SETFL, libc::O_NONBLOCK);
        }
        let mut output = Vec::new();
        let _ = reader.read_to_end(&mut output);
        assert!(String::from_utf8_lossy(&output).contains(folder.path().to_str().unwrap()));
    }
}
