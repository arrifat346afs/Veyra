//! Two independently navigable folder panes in one tab.
use std::{
    collections::HashMap,
    mem,
    path::{Path, PathBuf},
};

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;
use serde::{Deserialize, Serialize};

use super::{MainWindow, main_window::read_directory};

pub(crate) struct Pane {
    pub(crate) current_dir: PathBuf,
    pub(crate) entries: Vec<PathBuf>,
    pub(crate) error: Option<String>,
    pub(crate) selection: crate::selection::Selection,
    back_history: Vec<PathBuf>,
    forward_history: Vec<PathBuf>,
    column_paths: Vec<PathBuf>,
    expanded_folders: HashMap<PathBuf, Vec<PathBuf>>,
}

impl Pane {
    pub(crate) fn new(path: PathBuf) -> Self {
        let (entries, error) = read_directory(&path);
        Self {
            current_dir: path.clone(),
            entries,
            error,
            selection: Default::default(),
            back_history: Vec::new(),
            forward_history: Vec::new(),
            column_paths: vec![path],
            expanded_folders: HashMap::new(),
        }
    }
}

pub(crate) struct SplitView {
    pub(crate) inactive: Pane,
    pub(crate) active_side: usize,
    pub(crate) stored_active: Option<Pane>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    left: PathBuf,
    right: PathBuf,
    active_side: usize,
}

impl Session {
    pub(crate) fn capture(state: &MainWindow) -> Option<Self> {
        let split = state.split_view.as_ref()?;
        let (left, right) = if split.active_side == 0 {
            (&state.current_dir, &split.inactive.current_dir)
        } else {
            (&split.inactive.current_dir, &state.current_dir)
        };
        Some(Self {
            left: left.clone(),
            right: right.clone(),
            active_side: split.active_side,
        })
    }

    pub(crate) fn restore(&self, fallback: &Path) -> Option<(PathBuf, SplitView)> {
        if self.active_side > 1 {
            return None;
        }
        let left_valid = restorable(&self.left);
        let right_valid = restorable(&self.right);
        let replacement = if left_valid {
            &self.left
        } else if right_valid {
            &self.right
        } else if restorable(fallback) {
            fallback
        } else {
            return None;
        };
        let left = if left_valid { &self.left } else { replacement };
        let right = if right_valid {
            &self.right
        } else {
            replacement
        };
        let (active, inactive) = if self.active_side == 0 {
            (left, right)
        } else {
            (right, left)
        };
        Some((
            active.to_path_buf(),
            SplitView {
                inactive: Pane::new(inactive.to_path_buf()),
                active_side: self.active_side,
                stored_active: None,
            },
        ))
    }
}

pub(crate) fn restorable(path: &Path) -> bool {
    path.is_dir()
        || path == crate::services::navigation::recent_location()
        || path == crate::services::navigation::starred_location()
        || crate::context_menu::files::is_trash_location(path)
}

impl SplitView {
    pub(crate) fn store_active(&mut self, state: &mut MainWindow) {
        self.stored_active = Some(Pane {
            current_dir: state.current_dir.clone(),
            entries: mem::take(&mut state.entries),
            error: state.error.take(),
            selection: mem::take(&mut state.selection),
            back_history: mem::take(&mut state.back_history),
            forward_history: mem::take(&mut state.forward_history),
            column_paths: mem::take(&mut state.column_paths),
            expanded_folders: mem::take(&mut state.expanded_folders),
        });
    }

    pub(crate) fn restore_active(&mut self, state: &mut MainWindow) {
        let Some(pane) = self.stored_active.take() else {
            return;
        };
        state.current_dir = pane.current_dir;
        state.entries = pane.entries;
        state.error = pane.error;
        state.selection = pane.selection;
        state.back_history = pane.back_history;
        state.forward_history = pane.forward_history;
        state.column_paths = pane.column_paths;
        state.expanded_folders = pane.expanded_folders;
    }
}

pub(crate) fn sort_entries(
    visible: &mut [PathBuf],
    current_dir: &Path,
    all: &[PathBuf],
    preferences: &crate::settings::preferences::Preferences,
    reverse_sort: bool,
) {
    let preserve_navigation_order = current_dir == crate::services::navigation::recent_location()
        || current_dir == crate::services::navigation::starred_location();
    visible.sort_by(|a, b| {
        if preserve_navigation_order {
            return all
                .iter()
                .position(|p| p == a)
                .cmp(&all.iter().position(|p| p == b));
        }
        let order = match preferences.sort_by {
            1 => a
                .metadata()
                .map(|m| m.len())
                .unwrap_or(0)
                .cmp(&b.metadata().map(|m| m.len()).unwrap_or(0)),
            2 => a
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .cmp(&b.metadata().and_then(|m| m.modified()).ok()),
            3 => a.extension().cmp(&b.extension()),
            _ => a.file_name().cmp(&b.file_name()),
        }
        .then_with(|| a.file_name().cmp(&b.file_name()));
        let order = if reverse_sort { order.reverse() } else { order };
        if preferences.folders_first {
            b.is_dir().cmp(&a.is_dir()).then(order)
        } else {
            order
        }
    });
}

pub(crate) fn view(
    state: &mut MainWindow,
    active_content: AnyElement,
    cx: &mut Context<MainWindow>,
) -> AnyElement {
    let split = state.split_view.as_mut().unwrap();
    let other_side = 1 - split.active_side;
    let pane = &mut split.inactive;
    let mut visible: Vec<_> = pane
        .entries
        .iter()
        .filter(|path| {
            state.show_hidden
                || !path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .starts_with('.')
        })
        .cloned()
        .collect();
    sort_entries(
        &mut visible,
        &pane.current_dir,
        &pane.entries,
        &state.preferences,
        state.reverse_sort,
    );
    let selection_visible: Vec<_> = if state.list_view && !state.column_view {
        crate::layouts::content::list_tree::flatten_entries(
            &visible,
            &pane.expanded_folders,
            state.show_hidden,
            "",
            &state.preferences,
        )
        .into_iter()
        .map(|(path, _)| path)
        .collect()
    } else {
        visible.clone()
    };
    pane.selection.geometry.borrow_mut().items.clear();
    if !state.column_view {
        pane.selection
            .selected
            .retain(|path| selection_visible.contains(path));
    }
    if pane
        .selection
        .cursor
        .as_ref()
        .is_some_and(|path| !selection_visible.contains(path))
    {
        pane.selection.cursor = None;
        pane.selection.anchor = None;
    }
    pane.selection.visible = selection_visible;
    let other_content = crate::layouts::content::content(
        &pane.current_dir,
        &visible,
        pane.error.as_deref(),
        state.list_view,
        state.column_view,
        &pane.column_paths,
        state.show_hidden,
        "",
        &state.preferences,
        &pane.selection,
        &pane.expanded_folders,
        state.thumbnail_generation,
        false,
        other_side,
        cx,
    );
    let palette = cx.theme().clone();
    let active_header = pane_header(&state.current_dir, split.active_side, true, cx);
    let other_header = pane_header(&pane.current_dir, other_side, false, cx);
    let other_status = div()
        .h(px(30.))
        .flex_shrink_0()
        .px(px(12.))
        .flex()
        .items_center()
        .justify_between()
        .text_size(px(12.))
        .text_color(palette.muted_foreground)
        .child(format!("{} items", visible.len()))
        .children(crate::layouts::content::selection_status::summary(
            &pane.selection.selected,
        ));
    let active = div()
        .id(format!("split-pane-{}", split.active_side))
        .flex_1()
        .min_w(px(0.))
        .h_full()
        .flex()
        .flex_col()
        .child(active_header)
        .child(active_content);
    let other = div()
        .id(format!("split-pane-{other_side}"))
        .flex_1()
        .min_w(px(0.))
        .h_full()
        .flex()
        .flex_col()
        .child(other_header)
        .child(other_content)
        .child(other_status);
    let divider = div().w(px(1.)).flex_shrink_0().h_full().bg(palette.border);
    let row = div()
        .id("split-view")
        .flex_1()
        .min_h(px(0.))
        .min_w(px(0.))
        .w_full()
        .flex();
    if split.active_side == 0 {
        row.child(active).child(divider).child(other)
    } else {
        row.child(other).child(divider).child(active)
    }
    .into_any_element()
}

pub(crate) fn toggle(state: &mut MainWindow, window: &mut Window, cx: &mut Context<MainWindow>) {
    if state.picker.is_some()
        || state.file_dialog.is_some()
        || state.batch_rename.is_some()
        || state.properties_dialog.is_some()
        || state.application_chooser.is_some()
        || state.file_operation_busy
    {
        return;
    }
    if state.split_view.is_some() {
        state.split_view = None;
    } else {
        state.split_view = Some(SplitView {
            inactive: Pane::new(state.current_dir.clone()),
            active_side: 0,
            stored_active: None,
        });
    }
    state.focus.focus(window, cx);
    state.remember_location();
    cx.notify();
}

pub(crate) fn activate(
    state: &mut MainWindow,
    side: usize,
    window: &mut Window,
    cx: &mut Context<MainWindow>,
) {
    let Some(split) = &mut state.split_view else {
        return;
    };
    if split.active_side == side {
        return;
    }
    mem::swap(&mut state.current_dir, &mut split.inactive.current_dir);
    mem::swap(&mut state.entries, &mut split.inactive.entries);
    mem::swap(&mut state.error, &mut split.inactive.error);
    mem::swap(&mut state.selection, &mut split.inactive.selection);
    mem::swap(&mut state.back_history, &mut split.inactive.back_history);
    mem::swap(
        &mut state.forward_history,
        &mut split.inactive.forward_history,
    );
    mem::swap(&mut state.column_paths, &mut split.inactive.column_paths);
    mem::swap(
        &mut state.expanded_folders,
        &mut split.inactive.expanded_folders,
    );
    split.active_side = side;
    state.path_bar.cancel();
    state.search_request = state.search_request.wrapping_add(1);
    state.search_results.clear();
    state
        .search
        .update(cx, |input, cx| input.set_value("", window, cx));
    state.tabs.update_location(state.current_dir.clone());
    state.remember_location();
    state.focus.focus(window, cx);
    cx.notify();
}

pub(crate) fn close_pane(
    state: &mut MainWindow,
    side: usize,
    window: &mut Window,
    cx: &mut Context<MainWindow>,
) {
    if state
        .split_view
        .as_ref()
        .is_some_and(|split| split.active_side == side)
    {
        activate(state, 1 - side, window, cx);
    }
    state.split_view = None;
    state.focus.focus(window, cx);
    state.remember_location();
    cx.notify();
}

pub(crate) fn handle_key(
    state: &mut MainWindow,
    event: &KeyDownEvent,
    window: &mut Window,
    cx: &mut Context<MainWindow>,
) -> bool {
    if state.file_dialog.is_some()
        || state.batch_rename.is_some()
        || state.picker.is_some()
        || state.properties_dialog.is_some()
        || state.application_chooser.is_some()
        || state.file_operation_busy
    {
        return false;
    }
    let key = event.keystroke.key.as_str();
    let modifiers = event.keystroke.modifiers;
    if key == "f3" && modifiers == Modifiers::default() {
        if !event.is_held {
            toggle(state, window, cx);
        }
    } else if key == "f3"
        && modifiers
            == (Modifiers {
                control: true,
                ..Default::default()
            })
        && state.split_view.is_some()
    {
        if !event.is_held {
            let other = 1 - state.split_view.as_ref().unwrap().active_side;
            activate(state, other, window, cx);
        }
    } else {
        return false;
    }
    cx.stop_propagation();
    true
}

pub(crate) fn pane_header(
    path: &PathBuf,
    side: usize,
    active: bool,
    cx: &mut Context<MainWindow>,
) -> AnyElement {
    let palette = cx.theme().clone();
    let label = path.display().to_string();
    div()
        .id(format!("split-header-{side}"))
        .h(px(35.))
        .flex_shrink_0()
        .px(px(12.))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.))
        .cursor_pointer()
        .bg(if active {
            palette.primary.opacity(0.16)
        } else {
            palette.muted.opacity(0.35)
        })
        .text_size(px(12.))
        .text_color(if active {
            palette.primary
        } else {
            palette.muted_foreground
        })
        .child(div().flex_1().min_w(px(0.)).overflow_hidden().child(label))
        .child(
            div()
                .id(format!("close-split-pane-{side}"))
                .aria_label("Close split pane")
                .px(px(6.))
                .cursor_pointer()
                .child("×")
                .on_click(cx.listener(move |state, _, window, cx| {
                    cx.stop_propagation();
                    close_pane(state, side, window, cx);
                })),
        )
        .on_click(cx.listener(move |state, _, window, cx| activate(state, side, window, cx)))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{Pane, Session, sort_entries};
    use crate::settings::preferences::Preferences;

    #[test]
    fn new_pane_reads_its_own_folder_and_sorting_uses_view_preferences() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::create_dir(folder.path().join("a-folder")).unwrap();
        std::fs::write(folder.path().join("z-file"), b"a").unwrap();
        let pane = Pane::new(folder.path().to_path_buf());
        assert!(pane.error.is_none());
        assert_eq!(pane.entries.len(), 2);
        let mut visible = pane.entries.clone();
        sort_entries(
            &mut visible,
            &pane.current_dir,
            &pane.entries,
            &Preferences::default(),
            false,
        );
        assert_eq!(visible[0], folder.path().join("a-folder"));
        let mut preferences = Preferences::default();
        preferences.folders_first = false;
        sort_entries(
            &mut visible,
            &pane.current_dir,
            &pane.entries,
            &preferences,
            true,
        );
        assert_eq!(visible[0], folder.path().join("z-file"));
    }

    #[test]
    fn saved_split_restores_both_sides_and_active_side() {
        let left = tempfile::tempdir().unwrap();
        let right = tempfile::tempdir().unwrap();
        let mut preferences = Preferences::default();
        preferences.last_split = Some(Session {
            left: left.path().to_path_buf(),
            right: right.path().to_path_buf(),
            active_side: 1,
        });
        let loaded: Preferences =
            serde_json::from_str(&serde_json::to_string(&preferences).unwrap()).unwrap();
        let (active, split) = loaded.last_split.unwrap().restore(left.path()).unwrap();
        assert_eq!(active, right.path());
        assert_eq!(split.inactive.current_dir, left.path());
        assert_eq!(split.active_side, 1);
        assert!(
            serde_json::from_str::<Preferences>("{}")
                .unwrap()
                .last_split
                .is_none()
        );
    }

    #[test]
    fn missing_saved_side_falls_back_to_existing_folder() {
        let right = tempfile::tempdir().unwrap();
        let saved = Session {
            left: right.path().join("missing"),
            right: right.path().to_path_buf(),
            active_side: 0,
        };
        let (active, split) = saved.restore(right.path()).unwrap();
        assert_eq!(active, right.path());
        assert_eq!(split.inactive.current_dir, right.path());
        assert!(
            Session {
                active_side: 2,
                ..saved
            }
            .restore(right.path())
            .is_none()
        );
    }
}
