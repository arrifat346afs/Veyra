//! Load ownership, filesystem and embedded metadata only when requested.
use super::*;
use std::path::Path;

pub(super) struct Details {
    owner: String,
    group: String,
    filesystem: String,
    dimensions: Option<(u32, u32)>,
    sections: Result<Vec<image_metadata::Section>, String>,
}

impl Details {
    fn read(path: &Path, meta: &fs::Metadata) -> Self {
        let (owner, group) = system::owner_group(meta);
        let filesystem = system::filesystem_stats(path)
            .map(|(kind, _, _)| kind)
            .unwrap_or_else(|| "Unavailable".into());
        let (dimensions, sections) = if meta.is_file() {
            (
                image::image_dimensions(path).ok(),
                image_metadata::read(path),
            )
        } else {
            (None, Ok(Vec::new()))
        };
        Self {
            owner,
            group,
            filesystem,
            dimensions,
            sections,
        }
    }
}

fn toggle(state: &mut MainWindow, cx: &mut Context<MainWindow>) {
    let Some(dialog) = &mut state.properties_dialog else {
        return;
    };
    dialog.expanded = !dialog.expanded;
    cx.notify();
    if !dialog.expanded || dialog.details_task.is_some() {
        return;
    }
    let Some(metadata) = dialog.metadata.clone() else {
        return;
    };
    let path = dialog.path.clone();
    let work = cx
        .background_executor()
        .spawn(async move { Details::read(&path, &metadata) });
    dialog.details_task = Some(cx.spawn(async move |owner, cx| {
        let details = work.await;
        let _ = owner.update(cx, |state, cx| {
            if let Some(dialog) = &mut state.properties_dialog {
                dialog.details = Some(details);
                cx.notify();
            }
        });
    }));
}

pub(super) fn disclosure(expanded: bool, cx: &mut Context<MainWindow>) -> Stateful<Div> {
    let theme = cx.theme();
    div()
        .id("advanced-properties")
        .w_full()
        .flex()
        .items_center()
        .gap(px(14.))
        .p(px(6.))
        .rounded(theme.radius)
        .cursor_pointer()
        .hover(|style| style.bg(theme.list_hover))
        .child(
            Icon::new(if expanded {
                IconName::ChevronDown
            } else {
                IconName::ChevronRight
            })
            .size(px(17.)),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(3.))
                .child(
                    div()
                        .text_size(px(15.))
                        .font_weight(FontWeight::MEDIUM)
                        .child("Advanced properties"),
                )
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(theme.muted_foreground)
                        .child("Permissions, ownership, filesystem"),
                ),
        )
        .on_click(cx.listener(|state, _, _, cx| toggle(state, cx)))
}

pub(super) fn view(dialog: &Dialog, cx: &mut Context<MainWindow>) -> Div {
    let mut rows = div().flex().flex_col().gap(px(3.));
    let Some(meta) = &dialog.metadata else {
        return rows;
    };
    rows = rows.child(row("Accessed", summary::format_time(meta.accessed()), cx));
    if meta.is_symlink() {
        rows = rows.child(row("Permissions", "Not applicable", cx));
    } else {
        use std::os::unix::fs::PermissionsExt;
        let mode = meta.permissions().mode() & 0o7777;
        rows = rows
            .child(row("Permissions", format!("{mode:04o}"), cx))
            .child(permission_controls(mode, cx));
        if meta.is_file() {
            rows = rows.child(executable::control(mode, cx));
        }
    }
    if let Some(error) = &dialog.error {
        rows = rows.child(
            div()
                .text_size(px(13.))
                .text_color(cx.theme().danger)
                .child(error.clone()),
        );
    }
    let Some(details) = &dialog.details else {
        return rows.child("Reading details…");
    };
    rows = rows
        .child(row("Owner", details.owner.clone(), cx))
        .child(row("Group", details.group.clone(), cx))
        .child(row("Filesystem", details.filesystem.clone(), cx));
    if let Some((width, height)) = details.dimensions {
        let format = mime_guess::from_path(&dialog.path).first_or_octet_stream();
        rows = rows
            .child(row("Dimensions", format!("{width} × {height} pixels"), cx))
            .child(row("Format", format.essence_str().to_owned(), cx));
    }
    match &details.sections {
        Ok(sections) => rows.children(sections.iter().map(|section| {
            div()
                .flex()
                .flex_col()
                .pt(px(10.))
                .child(div().font_weight(FontWeight::SEMIBOLD).child(section.title))
                .children(section.fields.iter().map(|(label, value)| {
                    row(label, div().whitespace_normal().child(value.clone()), cx)
                }))
        })),
        Err(message) => rows.child(
            div()
                .text_size(px(13.))
                .text_color(cx.theme().muted_foreground)
                .child(message.clone()),
        ),
    }
}

pub(super) fn update_permissions(
    state: &mut MainWindow,
    cx: &mut Context<MainWindow>,
    change: impl FnOnce(&Path) -> Result<(), String>,
) {
    let Some(dialog) = &mut state.properties_dialog else {
        return;
    };
    dialog.error = change(&dialog.path).err();
    if let Ok(meta) = fs::symlink_metadata(&dialog.path) {
        dialog.metadata = Some(meta);
    }
    cx.notify();
}

fn permission_controls(mode: u32, cx: &mut Context<MainWindow>) -> Div {
    let mut grid = div().flex().flex_col().gap(px(4.)).child(
        div()
            .flex()
            .items_center()
            .text_size(px(12.))
            .text_color(cx.theme().muted_foreground)
            .child(div().w(relative(0.42)))
            .children(
                ["Read", "Write", "Execute"].map(|label| div().flex_1().text_center().child(label)),
            ),
    );
    for (label, bits) in [
        ("Owner", [0o400, 0o200, 0o100]),
        ("Group", [0o040, 0o020, 0o010]),
        ("Others", [0o004, 0o002, 0o001]),
    ] {
        let mut line = div()
            .flex()
            .items_center()
            .child(div().w(relative(0.42)).text_size(px(14.)).child(label));
        for (name, bit) in ["Read", "Write", "Execute"].into_iter().zip(bits) {
            line = line.child(
                Button::new(format!("permission-{label}-{name}"))
                    .flex_1()
                    .ghost()
                    .accessibility_label(format!("{label} {name}"))
                    .label(if mode & bit != 0 { "✓" } else { "—" })
                    .on_click(cx.listener(move |state, _, _, cx| {
                        update_permissions(state, cx, |path| system::toggle_permission(path, bit));
                    })),
            );
        }
        grid = grid.child(line);
    }
    grid
}
