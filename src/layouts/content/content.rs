//! Main directory content layout: breadcrumb, file grid, and file icons.

use std::{
    fs,
    path::{Path, PathBuf},
};

use gpui_kit::*;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::Icon;
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::prelude::*;
use gpui_kit_assets::IconName;

use crate::windows::MainWindow;

/// Render the active path and its file/folder entries in an icon grid.
pub fn content(
    current_dir: &Path,
    entries: &[PathBuf],
    error: Option<&str>,
    list_view: bool,
    column_view: bool,
    column_paths: &[PathBuf],
    show_hidden: bool,
    search_query: &str,
    preferences: &crate::settings::preferences::Preferences,
    selection: &crate::selection::Selection,
    expanded_folders: &std::collections::HashMap<PathBuf, Vec<PathBuf>>,
    thumbnail_generation: u64,
    picker: bool,
    side: usize,
    cx: &mut Context<MainWindow>,
) -> AnyElement {
    if column_view {
        return columns_content(column_paths, entries, error, preferences, selection, thumbnail_generation, picker, show_hidden, search_query, crate::services::trash::is_trash_location(current_dir), side, cx);
    }
    let icon_size = preferences.icon_size.clamp(48,192) as f32;
    let spacing = [20.,12.,8.,4.][preferences.density.min(3)];
    let palette = cx.theme().clone();
    let list_entries = if list_view {
        super::list_tree::flatten_entries(entries, expanded_folders, show_hidden, search_query, preferences)
    } else {
        entries.iter().cloned().map(|path| (path, 0)).collect()
    };
    let entry_tiles: Vec<_> = list_entries.iter().map(|(entry, depth)| {
        let cut_opacity = crate::context_menu::cut_indicator::opacity(entry, cx);
        let path = entry.clone();
        let drop_destination = path.clone();
        let external_drop_destination = path.clone();
        let is_dir = entry.is_dir();
        let expanded = expanded_folders.contains_key(entry);
        let name = display_name(entry, crate::services::trash::is_trash_location(current_dir));
        let icon = crate::components::file_icon::papirus_icon(entry, is_dir);
        let mut drag_paths: Vec<_> = if selection.selected.contains(entry) {
            selection.selected.iter().cloned().collect()
        } else { vec![entry.clone()] };
        drag_paths.sort();
        let appimage = entry.extension().and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("appimage"));
        let tile = div().id(format!("entry-{}", entry.display())).w(px(icon_size + if picker { 120. } else { 52. })).h_auto()
            .flex().flex_col().items_center().justify_start().gap(px(8.0)).p(px(10.0))
            .rounded(cx.theme().radius).text_color(palette.foreground)
            .on_drag(
                crate::components::folder_drag::FolderDrag { paths: drag_paths },
                crate::components::folder_drag::FolderDrag::preview,
            )
            .external_drag_payload(|drag: &crate::components::folder_drag::FolderDrag, _, _| {
                Some(ExternalDragPayload::Files(FileDragPaths::new(drag.paths.iter().map(|path| (path.clone(), path.is_dir())))))
            })
            .when(is_dir, |tile| tile
                .drag_over::<crate::components::folder_drag::FolderDrag>(|style,_,_,cx| style.bg(cx.theme().primary.opacity(0.28)))
                .on_drop(cx.listener(move |state,drag:&crate::components::folder_drag::FolderDrag,window,cx| {
                    crate::windows::split_view::activate(state, side, window, cx);
                    crate::context_menu::actions::move_paths_to(drag.paths.clone(),drop_destination.clone(),state,window,cx);
                }))
                .on_drop(cx.listener(move |state,paths:&ExternalPaths,window,cx| {
                    crate::windows::split_view::activate(state, side, window, cx);
                    crate::context_menu::actions::copy_paths_to(paths.paths().to_vec(),external_drop_destination.clone(),state,window,cx);
                })))
            .when(list_view, |tile| tile.w_full().h_auto().flex_row().items_center().gap(px(12.)).py(px(4.)).pl(px(10. + *depth as f32 * 20.)))
            .when(list_view && is_dir, |tile| {
                tile.child(super::list_tree::disclosure(path.clone(), expanded, cx))
            })
            .when(list_view && !is_dir, |tile| tile.child(div().w(px(18.)).flex_shrink_0()))
            .child(div().flex().flex_shrink_0().opacity(cut_opacity).child(if is_dir {
                crate::components::folder_icon::view_for_folder(PathBuf::from(icon), entry, if list_view {32.} else {icon_size}, cx)
            } else {
                crate::components::file_visual::view(entry, PathBuf::from(icon), preferences.show_thumbnails || appimage, if list_view {32.} else {icon_size}, thumbnail_generation)
            }))
            .child(div()
                .opacity(cut_opacity)
                .when(list_view, |label| label.flex_1().min_w(px(0.)).text_left())
                .when(!list_view, |label| label.w_full().min_w(px(0.)).text_center())
                .whitespace_normal().text_size(px(preferences.filename_size.clamp(10,24) as f32)).child(name))
            .when(list_view && !preferences.metadata_columns.is_empty(), |tile| tile.child(super::metadata_columns::cells(entry, &preferences.metadata_columns, cx)))
            .when(!list_view && !is_dir && preferences.show_sizes, |tile| tile.child(div().when(list_view, |size| size.w(px(84.)).text_right())
                .opacity(cut_opacity)
                .text_color(palette.muted_foreground).text_size(px(11.0))
                .child(format_file_size(entry))))
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| { if !(event.modifiers().control || event.modifiers().shift) && event.click_count() == 2 {crate::windows::split_view::activate(this,side,window,cx);if crate::services::trash::is_trash_location(&this.current_dir) {this.selection.selected.clear();this.selection.selected.insert(path.clone());crate::context_menu::actions::run(crate::context_menu::actions::Command::Restore,this,window,cx);} else if is_dir {this.navigate_to(path.clone(), window, cx);} else if this.picker.is_some() {crate::picker::accept(this,window,cx);} else if crate::services::archives::is_archive(&path) {this.selection.selected.clear();this.selection.selected.insert(path.clone());crate::context_menu::actions::run(crate::context_menu::actions::Command::Open,this,window,cx);} else {crate::services::navigation::record_recent(&path); if let Err(error) = crate::services::applications::open_default(&path) {crate::context_menu::actions::message(this,"Could not open file",error,window,cx);}}} }))
        ;
        crate::selection::item(tile, entry.clone(), selection, picker, side, cx)
    }).collect();

    let body = div().flex_1().min_h(px(0.)).min_w(px(0.)).h_full().flex().flex_col()
        .child(if let Some(error) = error {
            div().px(px(20.0)).py(px(16.0)).text_color(palette.danger_foreground).child(error.to_owned()).into_any_element()
        } else if list_entries.is_empty() {
            div().px(px(20.0)).py(px(16.0)).text_color(palette.muted_foreground).child("This folder is empty.").into_any_element()
        } else {
            div().flex_1().min_h(px(0.)).w_full().flex().flex_col()
                .when(list_view, |layout| layout.child(super::metadata_columns::header(cx.entity().downgrade(), &preferences.metadata_columns, cx)))
                // Keep the scrollbar outside the scrolled content so its drag origin stays fixed.
                .child(div().relative().flex_1().min_h(px(0.)).w_full()
                    .child(div().id("file-scroll").size_full()
                        .overflow_y_scroll().track_scroll(&selection.scroll)
                        .child(div().w_full().flex().flex_wrap().content_start().gap(px(spacing)).p(px(18.0)).children(entry_tiles)))
                    .vertical_scrollbar(&selection.scroll))
                .into_any_element()
        }).into_any_element();
    crate::selection::area(body,selection,picker,side,cx)
}

fn columns_content(
    paths: &[PathBuf],
    current_entries: &[PathBuf],
    error: Option<&str>,
    preferences: &crate::settings::preferences::Preferences,
    selection: &crate::selection::Selection,
    thumbnail_generation: u64,
    picker: bool,
    show_hidden: bool,
    query: &str,
    in_trash: bool,
    side: usize,
    cx: &mut Context<MainWindow>,
) -> AnyElement {
    let palette = cx.theme().clone();
    let columns = paths.iter().enumerate().map(|(column_index, directory)| {
        let is_current = column_index + 1 == paths.len();
        let mut items = if is_current {
            current_entries.to_vec()
        } else {
            fs::read_dir(directory).into_iter().flatten().filter_map(Result::ok).map(|item| item.path()).collect()
        };
        items.retain(|path| {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            (show_hidden || !name.starts_with('.')) && (if preferences.case_sensitive {name.to_string()} else {name.to_lowercase()}).contains(query)
        });
        items.sort_by(|a,b| {
            let order = a.file_name().cmp(&b.file_name());
            if preferences.folders_first {b.is_dir().cmp(&a.is_dir()).then(order)} else {order}
        });
        let rows = items.into_iter().map(|entry| {
            let cut_opacity = crate::context_menu::cut_indicator::opacity(&entry, cx);
            let path = entry.clone();
            let drop_destination = path.clone();
            let external_drop_destination = path.clone();
            let is_dir = entry.is_dir();
            let name = display_name(&entry, in_trash);
            let icon = crate::components::file_icon::papirus_icon(&entry, is_dir);
            let mut drag_paths: Vec<_> = if selection.selected.contains(&entry) {
                selection.selected.iter().cloned().collect()
            } else { vec![entry.clone()] };
            drag_paths.sort();
            let row = div().id(format!("column-entry-{}",entry.display())).w_full().min_w(px(0.))
                .h_auto().px(px(10.)).py(px(6.)).rounded(cx.theme().radius)
                .flex().items_center().gap(px(9.))
                .on_drag(
                    crate::components::folder_drag::FolderDrag { paths: drag_paths },
                    crate::components::folder_drag::FolderDrag::preview,
                )
                .external_drag_payload(|drag: &crate::components::folder_drag::FolderDrag, _, _| {
                    Some(ExternalDragPayload::Files(FileDragPaths::new(drag.paths.iter().map(|path| (path.clone(), path.is_dir())))))
                })
                .when(is_dir, |row| row
                    .drag_over::<crate::components::folder_drag::FolderDrag>(|style,_,_,cx| style.bg(cx.theme().primary.opacity(0.28)))
                    .on_drop(cx.listener(move |state,drag:&crate::components::folder_drag::FolderDrag,window,cx| {
                        crate::windows::split_view::activate(state, side, window, cx);
                        crate::context_menu::actions::move_paths_to(drag.paths.clone(),drop_destination.clone(),state,window,cx);
                    }))
                    .on_drop(cx.listener(move |state,paths:&ExternalPaths,window,cx| {
                        crate::windows::split_view::activate(state, side, window, cx);
                        crate::context_menu::actions::copy_paths_to(paths.paths().to_vec(),external_drop_destination.clone(),state,window,cx);
                    })))
                .child(div().flex().flex_shrink_0().opacity(cut_opacity).child(if is_dir {
                    crate::components::folder_icon::view_for_folder(PathBuf::from(icon), &entry, 20., cx)
                } else {
                    crate::components::file_visual::view(&entry, PathBuf::from(icon), preferences.show_thumbnails, 20., thumbnail_generation)
                }))
                .child(div().opacity(cut_opacity).flex_1().min_w(px(0.)).whitespace_normal().text_size(px(13.)).child(name))
                .when(is_dir, |row| row.child(Icon::new(IconName::ChevronRight).size(px(14.)).text_color(palette.muted_foreground)))
                .on_click(cx.listener(move |state,event: &ClickEvent,window,cx| {
                    crate::windows::split_view::activate(state, side, window, cx);
                    if is_dir {
                        state.selection.selected.clear();
                        state.selection.selected.insert(path.clone());
                        state.open_column(path.clone(),column_index,window,cx);
                    } else if event.click_count() == 2 && !(event.modifiers().control || event.modifiers().shift) {
                        if state.picker.is_some() {
                            crate::picker::accept(state, window, cx);
                        } else {
                            crate::services::navigation::record_recent(&path);
                            if let Err(error) = crate::services::applications::open_default(&path) {
                                crate::context_menu::actions::message(state, "Could not open file", error, window, cx);
                            }
                        }
                    }
                }));
            crate::selection::item(row, entry, selection, picker, side, cx)
        });
        div().id(format!("column-{column_index}")).flex_1().min_w(px(220.)).max_w(px(420.))
            .h_full().overflow_y_scroll().px(px(6.)).py(px(6.))
            .when(is_current, |column| column.track_scroll(&selection.scroll))
            .border_r_1().border_color(palette.border.opacity(0.55))
            .flex().flex_col().gap(px(2.)).children(rows)
    });
    let body = if let Some(error) = error {
        div().flex_1().px(px(20.)).py(px(16.)).text_color(palette.danger_foreground).child(error.to_owned()).into_any_element()
    } else {
        div().id("column-view").flex_1().min_h(px(0.)).min_w(px(0.)).h_full().flex().overflow_hidden().children(columns).into_any_element()
    };
    crate::selection::area(body,selection,picker,side,cx)
}

pub(crate) fn drag_icon(path: &Path, cx: &mut App) -> AnyElement {
    let icon = PathBuf::from(crate::components::file_icon::papirus_icon(path, path.is_dir()));
    if path.is_dir() {
        crate::components::folder_icon::view_for_folder(icon, path, 40., cx)
    } else {
        crate::components::file_visual::view(path, icon, true, 40., 0)
    }
}

fn format_file_size(path: &Path) -> String {
    match fs::metadata(path) {
        Ok(metadata) => {
            let bytes = metadata.len();
            if bytes < 1024 { format!("{bytes} B") }
            else if bytes < 1024 * 1024 { format!("{:.0} KB", bytes as f64 / 1024.0) }
            else { format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0)) }
        }
        Err(_) => String::new(),
    }
}

fn display_name(path: &Path, in_trash: bool) -> String {
    if in_trash {
        use gio::prelude::*;
        gio::File::for_uri(&path.to_string_lossy())
            .basename()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    } else {
        path.file_name().unwrap_or_default().to_string_lossy().into_owned()
    }
}
