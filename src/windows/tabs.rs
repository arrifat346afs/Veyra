//! Per-window tab state and navigation commands.
use std::path::PathBuf;
use std::collections::HashMap;
use gpui_kit::{Context, ScrollHandle, Window};
use serde::{Deserialize, Serialize};
use super::MainWindow;

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Session {
    locations: Vec<PathBuf>,
    active: usize,
}

pub(crate) struct Tabs {
    locations: Vec<PathBuf>,
    splits: Vec<Option<super::split_view::SplitView>>,
    histories: Vec<(Vec<PathBuf>, Vec<PathBuf>)>,
    active: usize,
    scrolls: HashMap<PathBuf, ScrollHandle>,
}

impl Tabs {
    pub(crate) fn new(initial: PathBuf) -> Self {
        Self { locations: vec![initial], splits: vec![None], histories: vec![(Vec::new(), Vec::new())], active: 0, scrolls: HashMap::new() }
    }
    pub(crate) fn restore(saved: Option<&Session>, fallback: PathBuf) -> Self {
        let Some(saved) = saved else { return Self::new(fallback); };
        let locations: Vec<_> = saved.locations.iter().filter(|path| super::split_view::restorable(path)).cloned().collect();
        if locations.is_empty() { return Self::new(fallback); }
        let active = saved.locations.iter().take(saved.active).filter(|path| super::split_view::restorable(path)).count().min(locations.len() - 1);
        let splits = (0..locations.len()).map(|_| None).collect();
        let histories = (0..locations.len()).map(|_| (Vec::new(), Vec::new())).collect();
        Self { locations, splits, histories, active, scrolls: HashMap::new() }
    }
    pub(crate) fn session(&self) -> Session {
        Session { locations: self.locations.clone(), active: self.active }
    }
    pub(crate) fn remember_scroll(&mut self, path: PathBuf, scroll: ScrollHandle) {
        self.scrolls.insert(path, scroll);
    }
    pub(crate) fn scroll_for(&self, path: &PathBuf) -> ScrollHandle {
        self.scrolls.get(path).cloned().unwrap_or_default()
    }
    pub(crate) fn locations(&self) -> &[PathBuf] { &self.locations }
    pub(crate) fn active_index(&self) -> usize { self.active }
    pub(crate) fn len(&self) -> usize { self.locations.len() }
    pub(crate) fn update_location(&mut self, path: PathBuf) {
        if let Some(location) = self.locations.get_mut(self.active) { *location = path; }
    }
    fn store_history(&mut self, back: &[PathBuf], forward: &[PathBuf]) {
        if let Some(history) = self.histories.get_mut(self.active) {
            history.0 = back.to_vec();
            history.1 = forward.to_vec();
        }
    }
    fn restore_history(&self) -> (Vec<PathBuf>, Vec<PathBuf>) {
        self.histories.get(self.active).cloned().unwrap_or_default()
    }
    fn store_split(&mut self, split: Option<super::split_view::SplitView>) { self.splits[self.active] = split; }
    fn take_split(&mut self) -> Option<super::split_view::SplitView> { self.splits[self.active].take() }
}

impl MainWindow {
    fn retain_tab_previews(&self, window: &mut Window, cx: &mut Context<Self>) {
        let active = self.selection.geometry.borrow();
        let inactive = self.split_view.as_ref().map(|split| split.inactive.selection.geometry.borrow());
        let paths = active.items.keys().chain(inactive.iter().flat_map(|pane| pane.items.keys()));
        crate::thumbnails::retain_tab_previews(paths, self.thumbnail_generation, window, cx);
    }

    fn store_active_history(&mut self) {
        self.tabs.store_history(&self.back_history, &self.forward_history);
    }

    fn restore_active_history(&mut self) {
        (self.back_history, self.forward_history) = self.tabs.restore_history();
    }

    fn store_split_for_tab(&mut self) {
        if let Some(mut split) = self.split_view.take() {
            self.tabs.remember_scroll(self.current_dir.clone(), self.selection.scroll.clone());
            split.store_active(self);
            self.selection.scroll = self.tabs.scroll_for(&self.current_dir);
            self.tabs.store_split(Some(split));
        }
    }

    fn restore_split_for_tab(&mut self) {
        if let Some(mut split) = self.tabs.take_split() {
            split.restore_active(self);
            self.split_view = Some(split);
            self.remember_location();
        }
    }

    pub(crate) fn open_in_new_tab(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.retain_tab_previews(window, cx);
        self.store_active_history();
        self.store_split_for_tab();
        self.tabs.locations.push(path.clone());
        self.tabs.splits.push(None);
        self.tabs.histories.push((Vec::new(), Vec::new()));
        self.tabs.active = self.tabs.locations.len() - 1;
        self.restore_active_history();
        self.show_tab_directory(path, window, cx);
    }

    pub(crate) fn new_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let path = self.current_dir.clone();
        let had_split = self.split_view.is_some();
        if had_split { self.retain_tab_previews(window, cx); }
        self.store_active_history();
        self.store_split_for_tab();
        self.tabs.locations.push(path.clone());
        self.tabs.splits.push(None);
        self.tabs.histories.push((Vec::new(), Vec::new()));
        self.tabs.active = self.tabs.locations.len() - 1;
        self.restore_active_history();
        if had_split { self.show_tab_directory(path, window, cx); }
        else { self.remember_location(); cx.notify(); self.focus.focus(window, cx); }
    }

    pub(crate) fn switch_tab(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if index >= self.tabs.locations.len() || index == self.tabs.active { return; }
        self.retain_tab_previews(window, cx);
        self.store_active_history();
        self.store_split_for_tab();
        self.tabs.active = index;
        let path = self.tabs.locations[index].clone();
        self.restore_active_history();
        self.show_tab_directory(path, window, cx);
        self.restore_split_for_tab();
    }

    pub(crate) fn close_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_tab_at(self.tabs.active, window, cx);
    }

    pub(crate) fn close_tab_at(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if index >= self.tabs.locations.len() { return; }
        if self.tabs.locations.len() == 1 {
            window.remove_window();
            return;
        }
        let was_active = index == self.tabs.active;
        if was_active {
            self.retain_tab_previews(window, cx);
            self.store_active_history();
        }
        self.tabs.locations.remove(index);
        self.tabs.splits.remove(index);
        self.tabs.histories.remove(index);
        if index < self.tabs.active {
            self.tabs.active -= 1;
        }
        if !was_active {
            self.remember_location();
            cx.notify();
            return;
        }
        self.split_view = None;
        self.tabs.active = self.tabs.active.min(self.tabs.locations.len() - 1);
        let path = self.tabs.locations[self.tabs.active].clone();
        self.restore_active_history();
        self.show_tab_directory(path, window, cx);
        self.restore_split_for_tab();
    }
}

#[cfg(test)]
mod tests {
    use super::{Session, Tabs, super::split_view::{Pane, SplitView}};
    use gpui_kit::{point, px};

    #[test]
    fn split_state_stays_with_its_tab() {
        let folder = tempfile::tempdir().unwrap();
        let mut tabs = Tabs::new(folder.path().to_path_buf());
        tabs.store_split(Some(SplitView { inactive: Pane::new(folder.path().to_path_buf()), active_side: 1, stored_active: None }));
        tabs.locations.push(folder.path().join("other"));
        tabs.splits.push(None);
        tabs.active = 1;
        assert!(tabs.take_split().is_none());
        tabs.active = 0;
        assert_eq!(tabs.take_split().unwrap().active_side, 1);
    }

    #[test]
    fn navigation_history_stays_with_its_tab() {
        let mut tabs = Tabs::new("/first".into());
        let first_back = vec!["/root".into()];
        let first_forward = vec!["/future".into()];
        tabs.store_history(&first_back, &first_forward);

        tabs.locations.push("/second".into());
        tabs.splits.push(None);
        tabs.histories.push((Vec::new(), Vec::new()));
        tabs.active = 1;
        assert_eq!(tabs.restore_history(), (Vec::new(), Vec::new()));
        tabs.store_history(&["/home".into()], &[]);

        tabs.active = 0;
        assert_eq!(tabs.restore_history(), (first_back, first_forward));
        tabs.active = 1;
        assert_eq!(tabs.restore_history(), (vec!["/home".into()], Vec::new()));
    }

    #[test]
    fn restores_existing_tabs_and_active_folder() {
        let first = tempfile::tempdir().unwrap();
        let second = tempfile::tempdir().unwrap();
        let missing = first.path().join("removed");
        let saved = Session { locations: vec![first.path().into(), missing, second.path().into()], active: 2 };
        let tabs = Tabs::restore(Some(&saved), first.path().into());
        assert_eq!(tabs.locations(), &[first.path().to_path_buf(), second.path().to_path_buf()]);
        assert_eq!(tabs.active_index(), 1);
        assert_eq!(tabs.session().active, 1);
    }

    #[test]
    fn remembers_scroll_handle_for_folder() {
        let mut tabs = Tabs::new("/first".into());
        let scroll = tabs.scroll_for(&"/first".into());
        scroll.set_offset(point(px(0.), px(-120.)));
        tabs.remember_scroll("/first".into(), scroll);
        assert_eq!(tabs.scroll_for(&"/first".into()).offset().y, px(-120.));
        assert_eq!(tabs.scroll_for(&"/other".into()).offset().y, px(0.));
    }

    #[test]
    fn duplicate_tab_paths_keep_the_selected_tab() {
        let folder = tempfile::tempdir().unwrap();
        let saved = Session { locations: vec![folder.path().into(), folder.path().into()], active: 1 };
        assert_eq!(Tabs::restore(Some(&saved), folder.path().into()).active_index(), 1);
    }
}
