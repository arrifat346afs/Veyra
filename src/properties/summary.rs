//! The always-visible file identity, location, dates and default application.
use super::*;
use std::{
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

pub(super) fn view(dialog: &Dialog, generation: u64, cx: &mut Context<MainWindow>) -> Div {
    let path = &dialog.path;
    let meta = dialog.metadata.as_ref();
    let directory = meta.is_some_and(fs::Metadata::is_dir);
    let kind = if meta.is_some_and(fs::Metadata::is_symlink) {
        "Symbolic link".into()
    } else if directory {
        "Folder".into()
    } else {
        friendly_type(path)
    };
    let subtitle = match (&dialog.folder, meta) {
        (Some(Ok(folder)), _) => format!("{kind} · {}", system::format_bytes(folder.bytes)),
        (None, _) if directory => "Folder · Calculating…".into(),
        (_, Some(file)) if file.is_file() => format!("{kind} · {}", format_size(file.len())),
        _ => kind,
    };
    let icon = PathBuf::from(crate::components::file_icon::papirus_icon(path, directory));
    let preview = if directory {
        crate::components::folder_icon::view_for_folder(icon, path, 88., cx)
    } else {
        crate::components::file_visual::view(path, icon, true, 88., generation)
    };
    let name = path
        .file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned();
    let identity = div()
        .flex()
        .items_center()
        .gap(px(22.))
        .py(px(6.))
        .child(div().size(px(88.)).flex_shrink_0().child(preview))
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(
                    div()
                        .text_size(px(23.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .whitespace_normal()
                        .child(name),
                )
                .child(
                    div()
                        .text_size(px(15.))
                        .text_color(cx.theme().muted_foreground)
                        .child(subtitle),
                ),
        );
    let location = path.parent().unwrap_or(path).display().to_string();
    let copy = Button::new("copy-properties-location")
        .ghost()
        .icon(IconName::Copy)
        .text_color(cx.theme().primary)
        .tooltip("Copy location")
        .accessibility_label("Copy location")
        .on_click({
            let location = location.clone();
            move |_, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(location.clone()));
            }
        });
    let mut facts = div().flex().flex_col().child(
        row(
            "Location",
            div().min_w(px(0.)).text_ellipsis().child(location),
            cx,
        )
        .child(copy),
    );
    if let Some(result) = &dialog.folder {
        facts = match result {
            Ok(folder) => facts.child(row(
                "Contains",
                format!(
                    "{} {}",
                    folder.items,
                    if folder.items == 1 { "item" } else { "items" }
                ),
                cx,
            )),
            Err(error) => facts.child(div().text_color(cx.theme().danger).child(error.clone())),
        };
    }
    if let Some(meta) = meta {
        facts = facts
            .child(row("Modified", format_time(meta.modified()), cx))
            .child(row("Created", format_time(meta.created()), cx));
    } else {
        facts = facts.child(
            div()
                .text_color(cx.theme().danger)
                .child("File information is unavailable."),
        );
    }
    div()
        .flex()
        .flex_col()
        .gap(px(18.))
        .child(identity)
        .child(facts)
        .when(meta.is_some_and(fs::Metadata::is_file), |body| {
            let path = path.clone();
            let choose = Button::new("set-default-application")
                .ghost()
                .px(px(0.))
                .label("Choose application")
                .child(Icon::new(IconName::ChevronDown).size(px(16.)))
                .tooltip("Choose the default application for this file type")
                .on_click(cx.listener(move |state, _, window, cx| {
                    crate::context_menu::application_chooser::open_default(
                        state,
                        path.clone(),
                        window,
                        cx,
                    );
                }));
            body.child(row("Open with", choose, cx))
        })
}

fn friendly_type(path: &Path) -> String {
    let Some(mime) = mime_guess::from_path(path).first() else {
        return "File".into();
    };
    let extension = path
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_uppercase();
    match (mime.type_().as_str(), extension.as_str()) {
        ("image", _) => format!("{extension} image"),
        ("audio", _) => format!("{extension} audio"),
        ("video", _) => format!("{extension} video"),
        (_, "PDF") => "PDF document".into(),
        (_, "DOC" | "DOCX" | "ODT") => "Text document".into(),
        (_, "XLS" | "XLSX" | "ODS" | "CSV") => "Spreadsheet".into(),
        (_, "PPT" | "PPTX" | "ODP") => "Presentation".into(),
        _ => format!("{extension} file"),
    }
}

fn format_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "kB", "MB", "GB", "TB"];
    let mut amount = bytes as f64;
    let mut unit = 0;
    while amount >= 1000. && unit < UNITS.len() - 1 {
        amount /= 1000.;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{amount:.1} {}", UNITS[unit])
    }
}

pub(super) fn format_time(time: std::io::Result<SystemTime>) -> String {
    let Some(time) = time.ok() else {
        return "Unavailable".into();
    };
    let seconds = match time.duration_since(UNIX_EPOCH) {
        Ok(d) => d.as_secs() as i64,
        Err(e) => -(e.duration().as_secs() as i64) - i64::from(e.duration().subsec_nanos() > 0),
    };
    gio::glib::DateTime::from_unix_local(seconds)
        .and_then(|date| date.format("%b %-d, %Y, %-I:%M %p"))
        .map(|s| s.to_string())
        .unwrap_or_else(|_| "Unavailable".into())
}
