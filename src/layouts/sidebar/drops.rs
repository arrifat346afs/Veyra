//! A drop on a place transfers files; a folder dropped between places pins it.

use std::path::Path;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::{Context, ExternalPaths, Hsla, InteractiveElement, StyleRefinement, Styled};

use crate::{components::folder_drag::FolderDrag, context_menu::actions, windows::MainWindow};

pub(super) fn highlight<E: InteractiveElement>(row: E, accent: Hsla) -> E {
    let target = move |style: StyleRefinement| {
        style
            .border_2()
            .border_color(accent)
            .bg(accent.opacity(0.30))
    };
    row.drag_over::<FolderDrag>(move |style, _, _, _| target(style))
        .drag_over::<ExternalPaths>(move |style, _, _, _| target(style))
}

pub(super) fn place<E: InteractiveElement>(row: E, path: &Path, cx: &mut Context<MainWindow>) -> E {
    let is_trash = crate::services::trash::is_trash_location(path);
    if !is_trash && !path.is_absolute() {
        // Recent and Starred are views, not destination directories.
        return row;
    }

    if is_trash {
        return highlight(row, cx.theme().danger)
            .on_drop(cx.listener(|state, drag: &FolderDrag, window, cx| {
                state.selection.selected = drag.paths.iter().cloned().collect();
                actions::run(actions::Command::Trash, state, window, cx);
            }))
            .on_drop(cx.listener(|state, paths: &ExternalPaths, window, cx| {
                state.selection.selected = paths.paths().iter().cloned().collect();
                actions::run(actions::Command::Trash, state, window, cx);
            }));
    }

    let internal = path.to_owned();
    let external = path.to_owned();
    highlight(row, cx.theme().primary)
        .on_drop(cx.listener(move |state, drag: &FolderDrag, window, cx| {
            actions::move_paths_to(drag.paths.clone(), internal.clone(), state, window, cx);
        }))
        .on_drop(
            cx.listener(move |state, paths: &ExternalPaths, window, cx| {
                let sources = paths.paths().to_vec();
                actions::copy_paths_to(sources, external.clone(), state, window, cx);
            }),
        )
}

pub(super) fn bookmark_area<E: InteractiveElement>(sidebar: E, cx: &mut Context<MainWindow>) -> E {
    sidebar.on_drop(cx.listener(|state, drag: &FolderDrag, window, cx| {
        if let [path] = drag.paths.as_slice()
            && path.is_dir()
        {
            actions::bookmark(path, state, window, cx);
        }
    }))
}
