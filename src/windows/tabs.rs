//! Per-window tab state and navigation commands.
use std::path::PathBuf;
use gpui_kit::{Context, Window};
use super::MainWindow;

pub(crate) struct Tabs {
    locations: Vec<PathBuf>,
    splits: Vec<Option<super::split_view::SplitView>>,
    active: usize,
}

impl Tabs {
    pub(crate) fn new(initial: PathBuf) -> Self {
        Self { locations: vec![initial], splits: vec![None], active: 0 }
    }
    pub(crate) fn locations(&self) -> &[PathBuf] { &self.locations }
    pub(crate) fn active_index(&self) -> usize { self.active }
    pub(crate) fn len(&self) -> usize { self.locations.len() }
    pub(crate) fn update_location(&mut self, path: PathBuf) {
        if let Some(location) = self.locations.get_mut(self.active) { *location = path; }
    }
    fn store_split(&mut self, split: Option<super::split_view::SplitView>) { self.splits[self.active] = split; }
    fn take_split(&mut self) -> Option<super::split_view::SplitView> { self.splits[self.active].take() }
}

impl MainWindow {
    fn store_split_for_tab(&mut self) {
        if let Some(mut split) = self.split_view.take() {
            split.store_active(self);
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
        self.store_split_for_tab();
        self.tabs.locations.push(path.clone());
        self.tabs.splits.push(None);
        self.tabs.active = self.tabs.locations.len() - 1;
        self.back_history.clear();
        self.forward_history.clear();
        self.load_directory(path, window, cx);
    }

    pub(crate) fn new_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let path = self.current_dir.clone();
        let had_split = self.split_view.is_some();
        self.store_split_for_tab();
        self.tabs.locations.push(path.clone());
        self.tabs.splits.push(None);
        self.tabs.active = self.tabs.locations.len() - 1;
        if had_split { self.load_directory(path, window, cx); }
        else { cx.notify(); self.focus.focus(window, cx); }
    }

    pub(crate) fn switch_tab(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if index >= self.tabs.locations.len() || index == self.tabs.active { return; }
        self.store_split_for_tab();
        self.tabs.active = index;
        let path = self.tabs.locations[index].clone();
        self.back_history.clear();
        self.forward_history.clear();
        self.load_directory(path, window, cx);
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
        self.tabs.locations.remove(index);
        self.tabs.splits.remove(index);
        if index < self.tabs.active {
            self.tabs.active -= 1;
        }
        if !was_active {
            cx.notify();
            return;
        }
        self.split_view = None;
        self.tabs.active = self.tabs.active.min(self.tabs.locations.len() - 1);
        let path = self.tabs.locations[self.tabs.active].clone();
        self.back_history.clear();
        self.forward_history.clear();
        self.load_directory(path, window, cx);
        self.restore_split_for_tab();
    }
}

#[cfg(test)]
mod tests {
    use super::{Tabs, super::split_view::{Pane, SplitView}};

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
}
