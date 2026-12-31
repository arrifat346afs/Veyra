//! GIO network connections and removable places.
use std::path::{Path, PathBuf};

use gio::prelude::*;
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

pub struct ConnectDialog {
    address: Entity<InputState>,
    username: Entity<InputState>,
    password: Entity<InputState>,
    error: Option<String>,
    question: Option<Question>,
}

struct Question {
    message: String,
    choices: Vec<String>,
    answer: async_channel::Sender<usize>,
}

#[derive(Clone)]
pub struct Place {
    name: String,
    key: String,
    path: Option<PathBuf>,
    uri: Option<String>,
    volume_key: Option<String>,
    mounted: bool,
    can_eject: bool,
    can_unmount: bool,
    capacity: Option<(u64, u64)>,
}

impl Place {
    pub fn path(&self) -> Option<&Path> { self.path.as_deref() }
}

fn volume_key(volume: &gio::Volume) -> String {
    volume
        .uuid()
        .or_else(|| volume.identifier("unix-device"))
        .map(|key| key.to_string())
        .unwrap_or_else(|| {
            format!(
                "{}:{}",
                volume.name(),
                volume
                    .activation_root()
                    .map(|root| root.uri().to_string())
                    .unwrap_or_default()
            )
        })
}

fn drive_key(drive: &gio::Drive) -> String {
    drive
        .identifier("unix-device")
        .map(|id| id.to_string())
        .unwrap_or_else(|| drive.name().to_string())
}

fn capacity(root: &gio::File) -> Option<(u64, u64)> {
    let info = root
        .query_filesystem_info(
            "filesystem::size,filesystem::free",
            None::<&gio::Cancellable>,
        )
        .ok()?;
    let total = info.attribute_uint64("filesystem::size");
    (total > 0 && info.has_attribute("filesystem::free"))
        .then(|| (total, info.attribute_uint64("filesystem::free")))
}

fn volume_mount(volume: &gio::Volume, monitor: &gio::VolumeMonitor) -> Option<gio::Mount> {
    volume.get_mount().or_else(|| {
        let uri = volume.activation_root()?.uri();
        monitor
            .mounts()
            .into_iter()
            .find(|mount| mount.root().uri() == uri)
    })
}

pub fn discover() -> Vec<Place> {
    let monitor = gio::VolumeMonitor::get();
    let mut places = Vec::new();
    for volume in monitor.volumes() {
        let mount = volume_mount(&volume, &monitor);
        if volume.get_mount().as_ref().is_some_and(|mount| mount.is_shadowed()) {
            continue;
        }
        let root = mount.as_ref().map(|mount| mount.root()).or_else(|| {
            volume.activation_root().filter(|root| root.path().is_some_and(|path| path.is_dir()))
        });
        let key = volume_key(&volume);
        let drive = volume.drive();
        let name = drive
            .as_ref()
            .map(|drive| format!("{} — {}", drive.name(), volume.name()))
            .unwrap_or_else(|| {
                if volume.activation_root().as_ref().is_some_and(|root| root.uri().starts_with("google-drive:")) {
                    format!("Google Drive — {}", volume.name())
                } else {
                    volume.name().to_string()
                }
            });
        places.push(Place {
            name,
            key: format!("volume:{key}"),
            path: root.as_ref().and_then(|root| root.path()),
            uri: root
                .as_ref()
                .map(|root| root.uri().to_string())
                .or_else(|| volume.activation_root().map(|root| root.uri().to_string())),
            volume_key: Some(key),
            mounted: mount.is_some() || root.is_some(),
            can_eject: mount.as_ref().is_some_and(|mount| mount.can_eject())
                || volume.can_eject()
                || drive.as_ref().is_some_and(|drive| drive.can_eject()),
            can_unmount: mount.as_ref().is_some_and(|mount| mount.can_unmount()),
            capacity: if volume.identifier("class").as_deref() == Some("network") {
                None
            } else {
                root.as_ref().and_then(capacity)
            },
        });
    }
    for drive in monitor.connected_drives() {
        if !drive.is_removable() || !drive.volumes().is_empty() {
            continue;
        }
        let key = drive_key(&drive);
        places.push(Place {
            name: drive.name().to_string(),
            key: format!("drive:{key}"),
            path: None,
            uri: None,
            volume_key: None,
            mounted: false,
            can_eject: drive.can_eject(),
            can_unmount: false,
            capacity: None,
        });
    }
    for mount in monitor.mounts() {
        if mount.volume().is_some() || mount.is_shadowed() {
            continue;
        }
        let root = mount.root();
        let uri = root.uri().to_string();
        if uri == "file:///"
            || root.path() == std::env::var_os("HOME").map(PathBuf::from)
            || root.path() == Some(crate::settings::google_drive::mount_path())
        {
            continue;
        }
        places.push(Place {
            name: mount.name().to_string(),
            key: format!("mount:{uri}"),
            path: root.path(),
            uri: Some(uri),
            volume_key: None,
            mounted: true,
            can_eject: mount.can_eject(),
            can_unmount: mount.can_unmount(),
            capacity: None,
        });
    }
    places.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    places
}

pub fn place_key(place: &Place) -> String {
    place.key.clone()
}
pub fn place_name(place: &Place) -> String {
    place.name.clone()
}

pub fn is_remote_path(path: &Path) -> bool {
    path.starts_with(gio::glib::user_runtime_dir().join("gvfs"))
}

pub fn signature() -> Vec<String> {
    let monitor = gio::VolumeMonitor::get();
    let mut keys: Vec<_> = monitor
        .volumes()
        .into_iter()
        .map(|volume| {
            format!(
                "{}:{}",
                volume_key(&volume),
                volume
                    .get_mount()
                    .map(|mount| mount.root().uri().to_string())
                    .unwrap_or_default()
            )
        })
        .collect();
    keys.extend(
        monitor
            .mounts()
            .into_iter()
            .map(|mount| mount.root().uri().to_string()),
    );
    keys.sort();
    keys.push(crate::settings::google_drive::signature());
    keys
}

pub fn place_row(place: Place, current: &Path, cx: &mut Context<MainWindow>) -> AnyElement {
    let palette = cx.theme().clone();
    let selected = place.path.as_deref() == Some(current);
    let name = place.name.clone();
    let detail = place
        .capacity
        .map(|(total, free)| {
            format!(
                "{} free of {}",
                crate::properties::system::format_bytes(free),
                crate::properties::system::format_bytes(total)
            )
        })
        .unwrap_or_else(|| {
            if place.mounted && place.path.is_none() {
                "Mounted; path unavailable".into()
            } else if place.mounted {
                "Mounted".into()
            } else {
                "Not mounted".into()
            }
        });
    let click_place = place.clone();
    let menu_place = place.clone();
    let drop_path = place.path.clone();
    let drag_path = place.path.clone();
    let owner = cx.entity().downgrade();
    let icon = if place
        .uri
        .as_deref()
        .is_some_and(|uri| uri.starts_with("mtp:"))
    {
        IconName::Smartphone
    } else if place
        .uri
        .as_deref()
        .is_some_and(|uri| !uri.starts_with("file:"))
    {
        IconName::Globe
    } else {
        IconName::HardDrive
    };
    div()
        .id(place.key.clone())
        .h(px(52.))
        .w_full()
        .flex()
        .items_center()
        .gap(px(10.))
        .px(px(12.))
        .rounded(palette.radius)
        .cursor_pointer()
        .when(selected, |row| crate::layouts::sidebar::selected_row(row, palette.primary))
        .hover(|style| style.bg(palette.primary.opacity(0.14)))
        .on_click(
            cx.listener(move |state, _, window, cx| {
                activate(click_place.clone(), state, window, cx)
            }),
        )
        .on_drop(
            cx.listener(move |state, paths: &ExternalPaths, window, cx| {
                if let Some(destination) = &drop_path {
                    crate::context_menu::actions::copy_paths_to(
                        paths.paths().to_vec(),
                        destination.clone(),
                        state,
                        window,
                        cx,
                    );
                }
            }),
        )
        .on_drop(cx.listener(
            move |state, drag: &crate::components::folder_drag::FolderDrag, window, cx| {
                if let Some(destination) = &drag_path {
                    crate::context_menu::actions::move_paths_to(
                        drag.paths.clone(),
                        destination.clone(),
                        state,
                        window,
                        cx,
                    );
                }
            },
        ))
        .child(Icon::new(icon).size(px(18.)).text_color(palette.primary))
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .flex()
                .flex_col()
                .child(div().text_ellipsis().child(name))
                .child(
                    div()
                        .text_size(px(10.))
                        .text_color(palette.muted_foreground)
                        .text_ellipsis()
                        .child(detail),
                ),
        )
        .context_menu(move |mut menu, _, _| {
            let open_place = menu_place.clone();
            let open_owner = owner.clone();
            menu = menu.item(
                PopupMenuItem::new(if menu_place.mounted { "Open" } else { "Mount" }).on_click(
                    move |_, window, cx| {
                        let _ = open_owner.update(cx, |state, cx| {
                            activate(open_place.clone(), state, window, cx)
                        });
                    },
                ),
            );
            if let Some(path) = &menu_place.path {
                let tab_owner = owner.clone();
                let tab_path = path.clone();
                menu = menu.item(PopupMenuItem::new("Open in new tab").on_click(
                    move |_, window, cx| {
                        let _ = tab_owner.update(cx, |state, cx| {
                            state.open_in_new_tab(tab_path.clone(), window, cx)
                        });
                    },
                ));
                let window_path = path.clone();
                menu = menu.item(PopupMenuItem::new("Open in new window").on_click(
                    move |_, _, cx| {
                        MainWindow::open_at(window_path.clone(), cx);
                    },
                ));
            }
            if menu_place.can_unmount {
                let owner = owner.clone();
                let place = menu_place.clone();
                menu = menu.item(
                    PopupMenuItem::new("Unmount").on_click(move |_, window, cx| {
                        let _ = owner.update(cx, |state, cx| {
                            operate(Operation::Unmount(place.clone()), state, window, cx)
                        });
                    }),
                );
            }
            if menu_place.can_eject {
                let owner = owner.clone();
                let place = menu_place.clone();
                menu = menu.item(PopupMenuItem::new("Eject safely").on_click(
                    move |_, window, cx| {
                        let _ = owner.update(cx, |state, cx| {
                            operate(Operation::Eject(place.clone()), state, window, cx)
                        });
                    },
                ));
            }
            menu
        })
        .into_any_element()
}

pub fn open_connect(state: &mut MainWindow, window: &mut Window, cx: &mut Context<MainWindow>) {
    let address = cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder("smb://server/share, sftp://server/path, or davs://server/path")
    });
    let username = cx.new(|cx| InputState::new(window, cx).placeholder("Username (optional)"));
    let password = cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder("Password (optional)")
            .masked(true)
    });
    address.update(cx, |input, cx| input.focus(window, cx));
    state.connect_dialog = Some(ConnectDialog {
        address,
        username,
        password,
        error: None,
        question: None,
    });
    cx.notify();
}

pub fn connect_view(state: &MainWindow, cx: &mut Context<MainWindow>) -> AnyElement {
    let dialog = state.connect_dialog.as_ref().unwrap();
    let palette = cx.theme().clone();
    div()
        .id("connect-server-dialog")
        .w_full()
        .p(px(22.))
        .rounded(palette.radius)
        .bg(palette.popover)
        .text_color(palette.popover_foreground)
        .border_1()
        .border_color(palette.border)
        .flex()
        .flex_col()
        .gap(px(12.))
        .child(div().text_size(px(20.)).child("Connect to Server"))
        .child(
            div()
                .text_size(px(12.))
                .text_color(palette.muted_foreground)
                .child("Enter an SMB, SFTP, or WebDAV address."),
        )
        .when(dialog.question.is_none(), |view| {
            view.child(Input::new(&dialog.address))
                .child(Input::new(&dialog.username))
                .child(Input::new(&dialog.password))
        })
        .children(
            dialog
                .question
                .as_ref()
                .map(|question| question_view(question, cx)),
        )
        .children(
            dialog
                .error
                .clone()
                .map(|error| div().text_color(palette.danger).child(error)),
        )
        .child(
            div()
                .flex()
                .justify_end()
                .gap(px(8.))
                .child(
                    Button::new("connect-cancel")
                        .label("Cancel")
                        .disabled(state.place_busy && dialog.question.is_none())
                        .on_click(cx.listener(|state, _, _, cx| {
                            if let Some(question) = state
                                .connect_dialog
                                .as_mut()
                                .and_then(|dialog| dialog.question.take())
                            {
                                let _ = question.answer.try_send(usize::MAX);
                            }
                            state.connect_dialog = None;
                            cx.notify();
                        })),
                )
                .when(dialog.question.is_none(), |view| {
                    view.child(
                        Button::new("connect-submit")
                            .label(if state.place_busy {
                                "Connecting…"
                            } else {
                                "Connect"
                            })
                            .primary()
                            .disabled(state.place_busy)
                            .on_click(cx.listener(|state, _, window, cx| {
                                submit_connect(state, window, cx)
                            })),
                    )
                }),
        )
        .into_any_element()
}

fn question_view(question: &Question, cx: &mut Context<MainWindow>) -> AnyElement {
    let choices = question
        .choices
        .iter()
        .enumerate()
        .map(|(index, choice)| {
            let choice = choice.clone();
            Button::new(format!("connect-question-{index}"))
                .label(choice)
                .on_click(cx.listener(move |state, _, _, cx| {
                    if let Some(question) = state
                        .connect_dialog
                        .as_mut()
                        .and_then(|dialog| dialog.question.take())
                    {
                        let _ = question.answer.try_send(index);
                    }
                    cx.notify();
                }))
        })
        .collect::<Vec<_>>();
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(question.message.clone())
        .children(choices)
        .into_any_element()
}

fn submit_connect(state: &mut MainWindow, window: &mut Window, cx: &mut Context<MainWindow>) {
    let Some(dialog) = &state.connect_dialog else {
        return;
    };
    let address = dialog.address.read(cx).value().trim().to_owned();
    let username = dialog.username.read(cx).value().to_string();
    let password = dialog.password.read(cx).value().to_string();
    match validate_address(&address) {
        Ok(()) => operate(
            Operation::Connect {
                address,
                username,
                password,
            },
            state,
            window,
            cx,
        ),
        Err(error) => {
            state.connect_dialog.as_mut().unwrap().error = Some(error);
            cx.notify();
        }
    }
}

fn validate_address(address: &str) -> Result<(), String> {
    let url = url::Url::parse(address).map_err(|_| "Enter a valid server address.".to_owned())?;
    if !matches!(url.scheme(), "smb" | "sftp" | "dav" | "davs")
        || url.host_str().is_none()
        || url.password().is_some()
    {
        return Err(
            "Use an smb://, sftp://, dav://, or davs:// address without a password in the URL."
                .into(),
        );
    }
    Ok(())
}

enum Operation {
    Connect {
        address: String,
        username: String,
        password: String,
    },
    Mount(Place),
    Unmount(Place),
    Eject(Place),
}

fn activate(
    place: Place,
    state: &mut MainWindow,
    window: &mut Window,
    cx: &mut Context<MainWindow>,
) {
    if let Some(path) = &place.path {
        state.navigate_to(path.clone(), window, cx);
    } else if place.mounted {
        crate::context_menu::actions::message(
            state,
            "Cannot browse place",
            "GVfs FUSE did not provide a local path for this mount.".into(),
            window,
            cx,
        );
    } else {
        operate(Operation::Mount(place), state, window, cx);
    }
}

fn operate(
    operation: Operation,
    state: &mut MainWindow,
    window: &mut Window,
    cx: &mut Context<MainWindow>,
) {
    if state.place_busy {
        return;
    }
    if state.file_operation_busy && matches!(operation, Operation::Unmount(_) | Operation::Eject(_))
    {
        crate::context_menu::actions::message(
            state,
            "Device busy",
            "Wait for the file operation to finish before unmounting or ejecting.".into(),
            window,
            cx,
        );
        return;
    }
    let connecting = matches!(operation, Operation::Connect { .. });
    let removed_path = match &operation {
        Operation::Unmount(place) | Operation::Eject(place) => place.path.clone(),
        _ => None,
    };
    state.place_busy = true;
    cx.notify();
    let question_sender = if connecting {
        let (sender, receiver) = async_channel::bounded::<Question>(1);
        cx.spawn_in(window, async move |owner, cx| {
            while let Ok(question) = receiver.recv().await {
                let _ = owner.update_in(cx, |state, _, cx| {
                    if let Some(dialog) = &mut state.connect_dialog {
                        dialog.question = Some(question);
                        cx.notify();
                    } else {
                        let _ = question.answer.try_send(usize::MAX);
                    }
                });
            }
        })
        .detach();
        Some(sender)
    } else {
        None
    };
    let executor = cx.background_executor().clone();
    cx.spawn_in(window, async move |owner, cx| {
        let result = executor
            .spawn(async move { run(operation, question_sender) })
            .await;
        let _ = owner.update_in(cx, |state, window, cx| {
            state.place_busy = false;
            match result {
                Ok(Some(path)) => {
                    state.connect_dialog = None;
                    if connecting {
                        cx.notify();
                    } else {
                        state.navigate_to(path, window, cx);
                    }
                }
                Ok(None) => {
                    state.connect_dialog = None;
                    if removed_path
                        .as_ref()
                        .is_some_and(|path| state.current_dir.starts_with(path))
                    {
                        let home = std::env::var_os("HOME")
                            .map(PathBuf::from)
                            .unwrap_or_else(|| PathBuf::from("/"));
                        state.navigate_to(home, window, cx);
                    } else {
                        cx.notify();
                    }
                }
                Err(error) if state.connect_dialog.is_some() => {
                    state.connect_dialog.as_mut().unwrap().error = Some(error);
                    cx.notify();
                }
                Err(_) if connecting => {
                    cx.notify();
                }
                Err(error) => crate::context_menu::actions::message(
                    state,
                    "Place operation failed",
                    error,
                    window,
                    cx,
                ),
            }
        });
    })
    .detach();
}

fn run(
    operation: Operation,
    question_sender: Option<async_channel::Sender<Question>>,
) -> Result<Option<PathBuf>, String> {
    let context = gio::glib::MainContext::new();
    context
        .with_thread_default(|| {
            let monitor = gio::VolumeMonitor::get();
            match operation {
                Operation::Connect {
                    address,
                    username,
                    password,
                } => {
                    let mut url = url::Url::parse(&address).map_err(|error| error.to_string())?;
                    if !username.is_empty() {
                        url.set_username(&username)
                            .map_err(|_| "Invalid username.")?;
                    }
                    let has_user = !url.username().is_empty();
                    let file = gio::File::for_uri(url.as_str());
                    if file.path().as_ref().is_some_and(|path| path.is_dir()) {
                        return Ok(file.path());
                    }
                    let auth = gio::MountOperation::new();
                    auth.connect_ask_password(
                        move |auth, _, default_user, default_domain, flags| {
                            if !has_user
                                && password.is_empty()
                                && flags.contains(gio::AskPasswordFlags::ANONYMOUS_SUPPORTED)
                            {
                                auth.set_anonymous(true);
                                auth.reply(gio::MountOperationResult::Handled);
                                return;
                            }
                            if flags.contains(gio::AskPasswordFlags::NEED_USERNAME) {
                                auth.set_username(Some(if username.is_empty() {
                                    default_user
                                } else {
                                    &username
                                }));
                            }
                            if flags.contains(gio::AskPasswordFlags::NEED_DOMAIN) {
                                auth.set_domain(Some(default_domain));
                            }
                            if flags.contains(gio::AskPasswordFlags::NEED_PASSWORD)
                                && password.is_empty()
                            {
                                auth.reply(gio::MountOperationResult::Aborted);
                            } else {
                                auth.set_password(Some(&password));
                                auth.reply(gio::MountOperationResult::Handled);
                            }
                        },
                    );
                    if let Some(sender) = question_sender {
                        auth.connect_local("ask-question", false, move |values| {
                            let operation = values[0].get::<gio::MountOperation>().unwrap();
                            let message = values[1].get::<String>().unwrap();
                            let choices = values[2].get::<Vec<String>>().unwrap();
                            let (answer, response) = async_channel::bounded(1);
                            if sender
                                .send_blocking(Question {
                                    message,
                                    choices,
                                    answer,
                                })
                                .is_ok()
                            {
                                match response.recv_blocking() {
                                    Ok(index) if index != usize::MAX => {
                                        operation.set_choice(index as i32);
                                        operation.reply(gio::MountOperationResult::Handled);
                                    }
                                    _ => operation.reply(gio::MountOperationResult::Aborted),
                                }
                            } else {
                                operation.reply(gio::MountOperationResult::Aborted);
                            }
                            None
                        });
                    }
                    context
                        .block_on(
                            file.mount_enclosing_volume_future(
                                gio::MountMountFlags::NONE,
                                Some(&auth),
                            ),
                        )
                        .map_err(|error| error.to_string())?;
                    let path = file.path().filter(|path| path.is_dir()).ok_or(
                        "The server mounted, but GVfs FUSE did not provide a browsable local path.",
                    )?;
                    Ok(Some(path))
                }
                Operation::Mount(place) => {
                    let key = place
                        .volume_key
                        .ok_or("This drive has no mountable volume.")?;
                    let volume = monitor
                        .volumes()
                        .into_iter()
                        .find(|volume| volume_key(volume) == key)
                        .ok_or("The volume is no longer available.")?;
                    context
                        .block_on(
                            volume.mount_future(
                                gio::MountMountFlags::NONE,
                                gio::MountOperation::NONE,
                            ),
                        )
                        .map_err(|error| error.to_string())?;
                    let path = volume_mount(&volume, &monitor)
                        .and_then(|mount| mount.root().path())
                        .or_else(|| volume.activation_root().and_then(|root| root.path()))
                        .filter(|path| path.is_dir())
                        .ok_or("The volume mounted, but no browsable local path is available.")?;
                    Ok(Some(path))
                }
                action @ (Operation::Unmount(_) | Operation::Eject(_)) => {
                    let eject = matches!(action, Operation::Eject(_));
                    let place = match action {
                        Operation::Unmount(place) | Operation::Eject(place) => place,
                        _ => unreachable!(),
                    };
                    let mount = place.uri.as_ref().and_then(|uri| {
                        monitor
                            .mounts()
                            .into_iter()
                            .find(|mount| mount.root().uri().as_str() == uri)
                    });
                    if let Some(mount) = mount.filter(|mount| !eject || mount.can_eject()) {
                        if eject {
                            context.block_on(mount.eject_with_operation_future(
                                gio::MountUnmountFlags::NONE,
                                gio::MountOperation::NONE,
                            ))
                        } else {
                            context.block_on(mount.unmount_with_operation_future(
                                gio::MountUnmountFlags::NONE,
                                gio::MountOperation::NONE,
                            ))
                        }
                        .map_err(|error| error.to_string())?;
                    } else if eject {
                        if let Some(key) = place.volume_key {
                            let volume = monitor
                                .volumes()
                                .into_iter()
                                .find(|volume| volume_key(volume) == key)
                                .ok_or("The volume is no longer available.")?;
                            if volume.can_eject() {
                                context
                                    .block_on(volume.eject_with_operation_future(
                                        gio::MountUnmountFlags::NONE,
                                        gio::MountOperation::NONE,
                                    ))
                                    .map_err(|error| error.to_string())?;
                            } else if let Some(drive) =
                                volume.drive().filter(|drive| drive.can_eject())
                            {
                                context
                                    .block_on(drive.eject_with_operation_future(
                                        gio::MountUnmountFlags::NONE,
                                        gio::MountOperation::NONE,
                                    ))
                                    .map_err(|error| error.to_string())?;
                            } else {
                                return Err("The volume cannot be ejected.".into());
                            }
                        } else if let Some(key) = place.key.strip_prefix("drive:") {
                            let drive = monitor
                                .connected_drives()
                                .into_iter()
                                .find(|drive| drive_key(drive) == key)
                                .ok_or("The drive is no longer available.")?;
                            context
                                .block_on(drive.eject_with_operation_future(
                                    gio::MountUnmountFlags::NONE,
                                    gio::MountOperation::NONE,
                                ))
                                .map_err(|error| error.to_string())?;
                        } else {
                            return Err("The place cannot be ejected.".into());
                        }
                    } else {
                        return Err("The mount is no longer available.".into());
                    }
                    Ok(None)
                }
            }
        })
        .map_err(|error| error.to_string())?
}

#[cfg(test)]
mod tests {
    use super::validate_address;
    use gio::prelude::*;

    #[test]
    fn only_supported_server_addresses_without_embedded_secrets() {
        for address in [
            "smb://server/share",
            "sftp://host/path",
            "davs://host/path",
            "dav://host/path",
        ] {
            assert!(validate_address(address).is_ok());
        }
        for address in [
            "file:///etc",
            "https://host/",
            "smb://user:password@host/share",
            "smb://",
            "nonsense",
        ] {
            assert!(validate_address(address).is_err());
        }
    }

    #[test]
    fn gio_question_choices_are_readable() {
        let operation = gio::MountOperation::new();
        operation.connect_local("ask-question", false, |values| {
            assert_eq!(values[1].get::<String>().unwrap(), "Trust this host?");
            assert_eq!(values[2].get::<Vec<String>>().unwrap(), ["Trust", "Cancel"]);
            None
        });
        operation.emit_by_name::<()>(
            "ask-question",
            &[
                &"Trust this host?",
                &vec!["Trust".to_string(), "Cancel".to_string()],
            ],
        );
    }
}
