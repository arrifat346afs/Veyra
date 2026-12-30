//! Main file-manager window and its navigation state.
//!
//! `MainWindow` owns the current directory and the directory entries displayed
//! beside the sidebar. Sidebar rows call `navigate_to`; file rows call the same
//! method when they represent a directory. Keeping navigation in this window
//! makes built-in places and user bookmarks behave consistently.

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

use gpui_kit::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::component::{ActiveTheme as _, Theme, ThemeRegistry};

use crate::external_open::{WindowAction, WindowRequest};
use crate::layouts::{content, sidebar, topbar};
use gpui_kit::component::input::{InputState, InputEvent};

#[derive(Clone)]
pub(crate) struct FileOperationProgress {
    pub completed: usize,
    pub total: usize,
    pub current: PathBuf,
}

struct RevealScroll {
    path: PathBuf,
    last_layout: Option<(Size<Pixels>, Point<Pixels>)>,
}

pub struct MainWindow {
    pub(crate) split_view: Option<super::split_view::SplitView>,
    pub(crate) quick_preview: super::quick_preview::State,
    pub(crate) portal_settings: crate::settings::file_picker::State,
    pub(crate) thumbnail_cache: crate::settings::thumbnail_cache::State,
    pub(crate) google_drive: crate::settings::google_drive::State,
    pub(crate) picker: Option<crate::picker::Picker>,
    pub(crate) path_bar: crate::components::path_bar::PathBar,
    pub(crate) thumbnail_generation: u64,
    animate_directory: bool,
    pub(crate) selection: crate::selection::Selection,
    pending_reveal: Option<RevealScroll>,
    pub(crate) settings_sliders: Vec<Entity<gpui_kit::component::slider::SliderState>>,
    pub(crate) menu_appearance_sliders: Vec<Entity<gpui_kit::component::slider::SliderState>>,
    pub(crate) preferences: crate::settings::preferences::Preferences,
    pub(crate) settings_window: Option<AnyWindowHandle>,
    pub(crate) settings_page: usize,
    pub(crate) view_menu_open: bool,
    pub(crate) settings_search: Entity<InputState>,
    pub(crate) custom_theme_path: Entity<InputState>,
    pub(crate) settings_error: Option<String>,
    pub(crate) theme_error: Option<String>,
    _theme_watch: Task<()>,
    _directory_watch: Task<()>,
    pub(crate) focus: FocusHandle,
    pub(crate) application_chooser: Option<crate::context_menu::application_chooser::Chooser>,
    pub(crate) batch_rename: Option<crate::batch_rename::BatchRename>,
    pub(crate) file_dialog: Option<crate::context_menu::dialog::Dialog>,
    pub(crate) connect_dialog: Option<crate::places::ConnectDialog>,
    pub(crate) place_busy: bool,
    pub(crate) properties_dialog: Option<PathBuf>,
    pub(crate) properties_image_details: bool,
    pub(crate) properties_metadata: Option<Vec<crate::properties::image_metadata::Section>>,
    pub(crate) properties_metadata_loading: bool,
    pub(crate) properties_metadata_error: Option<String>,
    pub(crate) properties_folder_size: Option<u64>,
    pub(crate) properties_filesystem: Option<(String, u64, u64)>,
    pub(crate) properties_error: Option<String>,
    pub(crate) file_operation_busy: bool,
    pub(crate) file_operation_progress: Option<FileOperationProgress>,
    pub(crate) undo_history: Vec<crate::context_menu::files::HistoryRecord>,
    pub(crate) redo_history: Vec<crate::context_menu::files::HistoryRecord>,
    pub(crate) cut_clipboard: Option<String>,
    pub(crate) search: Entity<InputState>,
    pub(crate) search_results: Vec<PathBuf>,
    pub(crate) search_request: u64,
    pub(crate) back_history: Vec<PathBuf>,
    pub(crate) forward_history: Vec<PathBuf>,
    pub(crate) tabs: super::tabs::Tabs,
    pub(crate) list_view: bool,
    pub(crate) column_view: bool,
    pub(crate) column_paths: Vec<PathBuf>,
    pub(crate) expanded_folders: HashMap<PathBuf, Vec<PathBuf>>,
    pub(crate) reverse_sort: bool,
    pub(crate) show_sidebar: bool,
    pub(crate) show_hidden: bool,
    /// Directory whose contents are currently visible in the main pane.
    pub(crate) current_dir: PathBuf,
    /// Snapshot of the directory contents, refreshed after each navigation.
    pub(crate) entries: Vec<PathBuf>,
    /// Last filesystem error, shown in the content area instead of hiding it.
    pub(crate) error: Option<String>,
}

impl MainWindow {
    pub fn open(picker_request: Option<crate::picker::Request>, cx: &mut App) {
        Self::open_with_location(picker_request, None, WindowAction::Browse, cx);
    }

    pub fn open_at(path: PathBuf, cx: &mut App) {
        Self::open_with_location(None, Some(path), WindowAction::Browse, cx);
    }

    pub(crate) fn open_external(request: WindowRequest, cx: &mut App) {
        Self::open_with_location(None, Some(request.directory), request.action, cx);
    }

    fn open_with_location(
        picker_request: Option<crate::picker::Request>,
        start: Option<PathBuf>,
        action: WindowAction,
        cx: &mut App,
    ) {
        let restore_split = picker_request.is_none() && start.is_none();
        cx.open_window(WindowOptions { app_id: Some("veyra".into()), window_background: WindowBackgroundAppearance::Transparent, ..WindowOptions::default() }, move |window, cx| {
            window.set_window_title(picker_request.as_ref().map(|r| r.title.as_str()).filter(|s| !s.is_empty()).unwrap_or("Veyra"));
            if picker_request.is_some() { window.on_window_should_close(cx, |_,cx| {cx.quit(); true}); }
            let (preferences, settings_error) = match crate::settings::preferences::Preferences::load() {
                Ok(p)=>(p,None), Err(e)=>(Default::default(),Some(e))
            };
            crate::settings::context_menu_appearance::sync(&preferences, cx);
            crate::animations::sync(preferences.animation_preference, cx);
            gpui_kit::component::Theme::change(if preferences.light_theme {gpui_kit::component::ThemeMode::Light} else {gpui_kit::component::ThemeMode::Dark}, Some(window), cx);
            if preferences.custom_theme_enabled && !preferences.custom_theme_path.is_empty() {
                if let Err(error) = crate::settings::theme::apply(&preferences.custom_theme_path, cx) { eprintln!("{error}"); }
            }
            crate::settings::theme::transparent_scrollbar_track(cx);
            crate::settings::rounding::apply(preferences.corner_radius, cx);
            let current_dir = start.or_else(|| preferences.last_location.clone().filter(|path| path.is_dir())).unwrap_or_else(|| {
                let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/"));
                if preferences.home_start { std::env::var_os("HOME").map(PathBuf::from).unwrap_or(cwd) } else { cwd }
            });
            let current_dir = picker_request.as_ref().map(|r| r.initial_directory()).unwrap_or(current_dir);
            let mut tabs = if restore_split { super::tabs::Tabs::restore(preferences.last_tabs.as_ref(), current_dir.clone()) } else { super::tabs::Tabs::new(current_dir.clone()) };
            let current_dir = tabs.locations()[tabs.active_index()].clone();
            let restored_split = if restore_split && preferences.last_location.as_ref() == Some(&current_dir) { preferences.last_split.as_ref().and_then(|saved| saved.restore(&current_dir)) } else { None };
            let (current_dir, split_view) = match restored_split { Some((path, split)) => (path, Some(split)), None => (current_dir, None) };
            tabs.update_location(current_dir.clone());
            let (entries, error) = read_directory(&current_dir);
            let mut selection = crate::selection::Selection::default();
            let mut show_hidden = preferences.show_hidden;
            let mut pending_reveal = None;
            let properties = match action {
                WindowAction::Browse => None,
                WindowAction::Properties(path) => Some(path),
                WindowAction::Reveal(items) => {
                    let mut present = items.into_iter().filter(|path| entries.contains(path));
                    if let Some(first) = present.next() {
                        selection.select_path(&first);
                        selection.selected.extend(present);
                        show_hidden |= selection.selected.iter().any(|path| {
                            path.file_name().is_some_and(|name| name.as_encoded_bytes().starts_with(b"."))
                        });
                        pending_reveal = Some(RevealScroll { path: first, last_layout: None });
                    }
                    None
                }
            };
            let view = cx.new(|cx| {
                let focus = cx.focus_handle();
                focus.focus(window, cx);
                let search = cx.new(|cx| InputState::new(window, cx).placeholder(""));
                cx.subscribe(&search, |_: &mut MainWindow, _, _: &InputEvent, cx| cx.notify()).detach();
                cx.subscribe_in(&search, window, |state, _, event: &InputEvent, _, cx| {
                    if !matches!(event, InputEvent::Change) { return; }
                    let query = state.search.read(cx).value().to_string();
                    let root = state.current_dir.clone();
                    let case_sensitive = state.preferences.case_sensitive;
                    let show_hidden = state.show_hidden;
                    state.search_request = state.search_request.wrapping_add(1);
                    let request = state.search_request;
                    state.search_results.clear();
                    if !query.is_empty() {
                        if root == crate::services::navigation::recent_location()
                            || root == crate::services::navigation::starred_location()
                            || crate::services::trash::is_trash_location(&root) {
                            state.search_results = crate::search::filter_entries(&state.entries, &query, case_sensitive, show_hidden);
                            cx.notify();
                            return;
                        }
                        let executor = cx.background_executor().clone();
                        cx.spawn(async move |state, cx| {
                            let results = executor.spawn(async move {
                                crate::search::files(&root, &query, case_sensitive, show_hidden)
                            }).await;
                            let _ = state.update(cx, |state, cx| {
                                if state.search_request == request {
                                    state.search_results = results;
                                    cx.notify();
                                }
                            });
                        }).detach();
                    }
                    cx.notify();
                }).detach();
                let settings_search = cx.new(|cx| InputState::new(window,cx).placeholder("Search settings"));
                cx.subscribe(&settings_search, |_,_,_: &InputEvent,cx| cx.notify()).detach();
                let custom_theme_path = cx.new(|cx| InputState::new(window,cx).placeholder("/path/to/theme.json"));
                custom_theme_path.update(cx, |input,cx| input.set_value(preferences.custom_theme_path.clone(),window,cx));
                cx.subscribe(&custom_theme_path, |_,_,_: &InputEvent,cx| cx.notify()).detach();
                let path_bar = crate::components::path_bar::PathBar::new(window,cx);
                let path_input = path_bar.input.clone();
                cx.subscribe_in(&path_input, window, |this,_,event: &InputEvent,window,cx| {
                    if !this.path_bar.editing {return;}
                    match event {
                        InputEvent::Change => {
                            this.path_bar.request_id = this.path_bar.request_id.wrapping_add(1);
                            let request = this.path_bar.request_id;
                            let value = this.path_bar.input.read(cx).value().to_string();
                            let current = this.current_dir.clone();
                            this.path_bar.suggestions.clear();
                            this.path_bar.highlighted = None;
                            this.path_bar.error = None;
                            let executor = cx.background_executor().clone();
                            cx.spawn(async move |this,cx| {
                                let found = executor.spawn(async move {
                                    crate::components::path_bar::suggestions::matching_folders(&value,&current)
                                }).await;
                                let _ = this.update(cx, |this,cx| {
                                    if this.path_bar.editing && this.path_bar.request_id == request {
                                        this.path_bar.suggestions = found;
                                        cx.notify();
                                    }
                                });
                            }).detach();
                            cx.notify();
                        }
                        InputEvent::PressEnter { .. } => {
                            if let Some(index) = this.path_bar.highlighted {
                                this.path_bar.accept(index,window,cx);
                                cx.notify();
                            } else {
                                match this.path_bar.resolve(&this.current_dir,cx) {
                                    Ok(path) => {this.navigate_to(path,window,cx);},
                                    Err(error) => {this.path_bar.error=Some(error);cx.notify();},
                                }
                            }
                        }
                        _ => {}
                    }
                }).detach();
                let picker = picker_request.map(|request| {
                    let filename = cx.new(|cx| InputState::new(window,cx).placeholder("File name"));
                    filename.update(cx, |input,cx| input.set_value(request.current_name.clone(),window,cx));
                    cx.subscribe_in(&filename,window,|state,_,event: &InputEvent,window,cx| {
                        if matches!(event,InputEvent::PressEnter {..}) { crate::picker::accept(state,window,cx); }
                        else { if let Some(picker) = &mut state.picker {picker.error=None;} cx.notify(); }
                    }).detach();
                    crate::picker::Picker {request,filename,error:None}
                });
                let settings_sliders = crate::settings::sliders::create(&preferences,cx);
                let menu_appearance_sliders = crate::settings::context_menu_appearance::create(&preferences,cx);
                let theme_watch = crate::settings::theme_watch::start(cx);
                let directory_watch = super::directory_watch::start(cx);
                Self { split_view, quick_preview:Default::default(), application_chooser:None, portal_settings:Default::default(), thumbnail_cache:Default::default(), google_drive:Default::default(), picker, _theme_watch:theme_watch, _directory_watch:directory_watch, theme_error:None, batch_rename:None, file_dialog:None, connect_dialog:None, place_busy:false, properties_dialog:None, properties_image_details:false, properties_metadata:None, properties_metadata_loading:false, properties_metadata_error:None, properties_folder_size:None, properties_filesystem:None, properties_error:None, file_operation_busy:false, file_operation_progress:None, undo_history:vec![], redo_history:vec![], cut_clipboard:None, path_bar, thumbnail_generation: 0, animate_directory: true, selection, pending_reveal, settings_sliders, menu_appearance_sliders, settings_window:None,settings_page:0,settings_search,settings_error,
                    focus, current_dir: current_dir.clone(), entries, error, search, search_results:vec![], search_request:0, back_history: vec![], forward_history: vec![], tabs, list_view: preferences.list_view, column_view: preferences.column_view, column_paths: vec![current_dir], expanded_folders: HashMap::new(), view_menu_open:false, reverse_sort: preferences.reverse_sort, show_sidebar: preferences.show_sidebar, show_hidden, custom_theme_path, preferences }
            });
            if let Some(path) = properties {
                view.update(cx, |state, cx| crate::properties::open(path, state, window, cx));
            }
            if view.read(cx).picker.is_none() {
                view.update(cx, |state, cx| crate::settings::file_picker::run(state, crate::services::portal_setup::Action::Refresh, cx));
            }
            // Override the component root’s opaque background so pane alpha reaches the compositor.
            cx.new(|cx| gpui_kit::base::Root::new(view,window,cx).bg(rgba(0x00000000)))
        }).expect("Failed to open main window");
    }

    pub(crate) fn apply_preferences(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        crate::settings::context_menu_appearance::sync(&self.preferences, cx);
        crate::animations::sync(self.preferences.animation_preference, cx);
        self.list_view=self.preferences.list_view;
        self.column_view=self.preferences.column_view;
        if self.column_view { self.column_paths=vec![self.current_dir.clone()]; }
        self.reverse_sort=self.preferences.reverse_sort;
        self.show_hidden=self.preferences.show_hidden;
        self.show_sidebar=self.preferences.show_sidebar;
        if !self.preferences.custom_theme_enabled {
            // Custom JSON replaces the registered theme for its mode. Restore
            // the built-in configs before asking Theme::change to reload it.
            let registry = ThemeRegistry::global(cx);
            let light = registry.default_light_theme().clone();
            let dark = registry.default_dark_theme().clone();
            Theme::update(cx, |theme| {
                theme.light_theme = light;
                theme.dark_theme = dark;
            });
            Theme::change(if self.preferences.light_theme {gpui_kit::component::ThemeMode::Light} else {gpui_kit::component::ThemeMode::Dark},Some(window),cx);
            self.theme_error=None;
        } else if self.preferences.custom_theme_path.trim().is_empty() {
            self.theme_error = None;
        } else {
            self.theme_error=crate::settings::theme::apply(&self.preferences.custom_theme_path,cx).err();
        }
        crate::settings::theme::transparent_scrollbar_track(cx);
        crate::settings::rounding::apply(self.preferences.corner_radius, cx);
        self.settings_error=self.preferences.save().err();
        cx.notify();
    }
    pub(crate) fn set_view_mode(&mut self, mode: usize, cx: &mut Context<Self>) {
        self.list_view = mode == 1;
        self.column_view = mode == 2;
        self.preferences.list_view = self.list_view;
        self.preferences.column_view = self.column_view;
        if self.column_view { self.column_paths = vec![self.current_dir.clone()]; }
        self.view_menu_open = false;
        self.settings_error = self.preferences.save().err();
        cx.notify();
    }
    pub(crate) fn cycle_view_mode(&mut self, cx: &mut Context<Self>) {
        let current = if self.column_view {2} else if self.list_view {1} else {0};
        self.set_view_mode((current + 1) % 3, cx);
    }
    pub(crate) fn open_column(&mut self, path: PathBuf, parent_column: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.path_bar.cancel();
        self.focus.focus(window, cx);
        self.column_paths.truncate(parent_column + 1);
        self.column_paths.push(path.clone());
        let (entries, error) = read_directory(&path);
        self.current_dir = path;
        self.tabs.update_location(self.current_dir.clone());
        self.remember_location();
        self.entries = entries;
        self.error = error;
        self.selection.cursor = None;
        self.selection.anchor = None;
        self.expanded_folders.clear();
        cx.notify();
    }
    pub(crate) fn toggle_expanded_folder(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if self.expanded_folders.remove(&path).is_none() {
            let (entries, error) = read_directory(&path);
            if error.is_none() && !entries.is_empty() { self.expanded_folders.insert(path, entries); }
        }
        cx.notify();
    }
    /// Switch the active location and reload its visible entries.
    pub(crate) fn navigate_to(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        if path != self.current_dir {
            self.back_history.push(self.current_dir.clone());
            self.forward_history.clear();
        }
        self.load_directory(path, window, cx);
    }

    pub(crate) fn go_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(path) = history_step(
            &self.current_dir,
            &mut self.back_history,
            &mut self.forward_history,
        ) {
            self.load_directory(path, window, cx);
        }
    }
    pub(crate) fn go_forward(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(path) = history_step(
            &self.current_dir,
            &mut self.forward_history,
            &mut self.back_history,
        ) {
            self.load_directory(path, window, cx);
        }
    }
    pub(crate) fn load_directory(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        if cx.windows().len() == 1 {
            let departed = crate::thumbnails::release_candidates(
                &self.selection.visible,
                self.split_view.as_ref().map(|split| split.inactive.entries.as_slice()),
                self.preferences.show_thumbnails,
            );
            crate::thumbnails::release(&departed, self.thumbnail_generation, window, cx);
        }
        self.show_directory(path, true, window, cx);
    }

    pub(super) fn show_tab_directory(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.show_directory(path, false, window, cx);
    }

    fn show_directory(&mut self, path: PathBuf, animate: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.animate_directory = animate;
        // All navigation routes end location editing, including sidebar places,
        // bookmarks, history, and opening a folder in the content pane.
        self.path_bar.cancel();
        self.search_request = self.search_request.wrapping_add(1);
        self.search_results.clear();
        self.search.update(cx, |input,cx| input.set_value("",window,cx));
        if let Some(picker) = &mut self.picker {picker.error=None;}
        self.focus.focus(window, cx);
        let (entries, error) = read_directory(&path);
        self.tabs.remember_scroll(self.current_dir.clone(), self.selection.scroll.clone());
        self.selection = Default::default();
        self.selection.scroll = self.tabs.scroll_for(&path);
        self.expanded_folders.clear();
        self.thumbnail_generation = self.thumbnail_generation.wrapping_add(1);
        self.current_dir = path;
        self.tabs.update_location(self.current_dir.clone());
        self.remember_location();
        self.column_paths = vec![self.current_dir.clone()];
        self.entries = entries;
        self.error = error;
        cx.notify();
    }

    pub(crate) fn reconcile_entries_after_operation(&mut self) {
        if crate::services::trash::is_trash_location(&self.current_dir) {
            let (entries, error) = read_directory(&self.current_dir);
            self.entries = entries;
            self.error = error;
        } else {
            self.entries.retain(|entry| entry.exists());
        }
    }

    pub(crate) fn remember_location(&mut self) {
        if self.picker.is_none() {
            self.preferences.last_location = Some(self.current_dir.clone());
            self.preferences.last_tabs = Some(self.tabs.session());
            self.preferences.last_split = super::split_view::Session::capture(self);
            self.settings_error = self.preferences.save().err();
        }
    }

}

fn history_step(
    current: &Path,
    source: &mut Vec<PathBuf>,
    destination: &mut Vec<PathBuf>,
) -> Option<PathBuf> {
    let destination_path = source.pop()?;
    destination.push(current.to_path_buf());
    Some(destination_path)
}

/// Read a directory safely: inaccessible paths become a user-visible message.
pub(crate) fn read_directory(path: &PathBuf) -> (Vec<PathBuf>, Option<String>) {
    if path == &crate::services::navigation::recent_location() {
        return (crate::services::navigation::recent().into_iter().filter(|p| p.exists()).collect(), None);
    }
    if path == &crate::services::navigation::starred_location() {
        return (crate::services::navigation::starred().into_iter().filter(|p| p.exists()).collect(), None);
    }
    if crate::services::trash::is_trash_location(path) {
        return match crate::services::trash::read_trash() {
            Ok(entries) => (entries, None),
            Err(error) => (Vec::new(), Some(format!("Trash: {error}"))),
        };
    }
    match fs::read_dir(path) {
        Ok(items) => {
            let mut entries: Vec<_> = items.filter_map(Result::ok).map(|item| item.path()).collect();
            // Directories first, then alphabetical order, which is predictable
            // for navigation and makes the basic browser easier to scan.
            entries.sort_by_key(|entry| (!entry.is_dir(), entry.file_name().unwrap_or_default().to_string_lossy().to_lowercase()));
            (entries, None)
        }
        Err(error) => (Vec::new(), Some(format!("{}: {error}", path.display()))),
    }
}

impl Render for MainWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.theme().clone();
        let query = self.search.read(cx).value().to_string();
        let name_query = crate::search::filename_query(&query);
        let query = if self.preferences.case_sensitive {name_query} else {name_query.to_lowercase()};
        let source = if self.search.read(cx).value().is_empty() {&self.entries} else {&self.search_results};
        let mut visible: Vec<_> = source.iter().filter(|path| {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            self.picker.as_ref().is_none_or(|p| p.request.allows(path)) && (self.show_hidden || !name.starts_with('.')) && (if self.preferences.case_sensitive {name.to_string()} else {name.to_lowercase()}).contains(&query)
        }).cloned().collect();
        super::split_view::sort_entries(&mut visible, &self.current_dir, &self.entries, &self.preferences, self.reverse_sort);
        let window_width = f32::from(window.viewport_size().width);
        let toolbar = topbar::topbar(self, window, cx);
        let path_bar = crate::components::path_bar::view(self, cx);
        let selection_visible: Vec<_> = if self.list_view && !self.column_view {
            crate::layouts::content::list_tree::flatten_entries(&visible, &self.expanded_folders, self.show_hidden, &query, &self.preferences)
                .into_iter().map(|(path, _)| path).collect()
        } else { visible.clone() };
        self.selection.geometry.borrow_mut().items.clear();
        if !self.column_view { self.selection.selected.retain(|path| selection_visible.contains(path)); }
        if self.selection.cursor.as_ref().is_some_and(|path| !selection_visible.contains(path)) {
            self.selection.cursor = None;
            self.selection.anchor = None;
        }
        self.selection.visible = selection_visible;
        if let Some(mut reveal) = self.pending_reveal.take()
            && self.selection.cursor.as_ref() == Some(&reveal.path)
            && self.selection.selected.contains(&reveal.path)
            && reveal.last_layout.is_none_or(|(_, offset)| offset == self.selection.scroll.offset())
        {
            let viewport = window.viewport_size();
            if reveal.last_layout.is_some_and(|(size, _)| size == viewport) {
                self.pending_reveal = Some(reveal);
            } else {
                // Prepaint measures nested tiles and rows. Creating a tiled
                // window can produce more than one compositor resize, so
                // adjust on a new layout until the user scrolls or moves away.
                cx.on_next_frame(window, move |state, window, cx| {
                    if state.selection.cursor.as_ref() != Some(&reveal.path)
                        || !state.selection.selected.contains(&reveal.path)
                    {
                        return;
                    }
                    if window.viewport_size() == viewport
                        && state.selection.scroll_path_into_view(&reveal.path)
                    {
                        cx.notify();
                    }
                    reveal.last_layout = Some((viewport, state.selection.scroll.offset()));
                    state.pending_reveal = Some(reveal);
                });
            }
        }
        let main_content = content::content(
            &self.current_dir,
            &visible,
            self.error.as_deref(),
            self.list_view,
            self.column_view,
            &self.column_paths,
            self.show_hidden,
            &query,
            &self.preferences,
            &self.selection,
            &self.expanded_folders,
            self.thumbnail_generation,
            self.picker.is_some(),
            self.split_view.as_ref().map_or(0, |split| split.active_side),
            cx,
        );
        let active_content = div().flex_1().min_h(px(0.)).min_w(px(0.)).flex().flex_col()
            .child(main_content)
            .child(div().id("directory-status").w_full().flex_shrink_0()
                .flex().items_center().justify_between().px(px(12.)).py(px(6.))
                .text_size(px(12.)).text_color(palette.muted_foreground)
                .child(format!("{} items", visible.len()))
                .children(crate::layouts::content::selection_status::summary(&self.selection.selected).map(|summary|
                    div().px(px(10.)).py(px(4.)).rounded(cx.theme().radius).bg(palette.popover).text_color(palette.popover_foreground).child(summary))));
        let active_content = if self.animate_directory {
            crate::animations::fade_in(
                active_content,
                format!("directory-transition-{}", self.thumbnail_generation),
                crate::animations::DIRECTORY,
                cx,
            ).into_any_element()
        } else {
            active_content.into_any_element()
        };
        let browser = if self.split_view.is_some() {
            super::split_view::view(self, active_content, cx)
        } else { active_content };
        // A shared navigation frame overlays the continuous file background.
        let frame = crate::layouts::frame::Frame::default();
        let workspace = div().flex_1().min_h(px(0.)).min_w(px(0.)).flex().flex_col()
            .pr(px(12.)).pb(px(12.))
            .child(div().relative().flex_1().min_h(px(0.)).min_w(px(0.)).flex().flex_col()
                .child(frame.measure_pane())
                .child(div().flex_1().min_h(px(0.)).min_w(px(0.)).flex().flex_col()
                    .rounded(palette.radius).overflow_hidden()
                    .child(path_bar).child(browser)));
        let mut body = div().flex().flex_1().w_full().min_h(px(0.)).min_w(px(0.));
        if self.show_sidebar {
            body = body.child(sidebar::sidebar(&self.current_dir, cx));
        } else {
            body = body.pl(px(12.));
        }
        let mut root = div().relative().size_full().flex().flex_col().rounded(palette.radius).overflow_hidden().text_color(palette.foreground)
            .bg(palette.muted.opacity(self.preferences.window_alpha()))
            .child(frame.background(palette.background.opacity(self.preferences.foreground_alpha()), palette.radius));
        root = root.child(toolbar).child(body.child(div().flex_1().min_h(px(0.)).min_w(px(0.)).h_full().flex().flex_col()
            .when(self.tabs.len() > 1, |column| column.child(crate::layouts::tabs::view(self, cx)))
            .child(workspace)
            .children(self.picker.as_ref().map(|_| crate::picker::footer(self,cx)))));
        if self.path_bar.editing { root = root.child(crate::components::path_bar::suggestions_overlay(self,window_width,cx)); }
        if self.file_operation_busy && self.file_dialog.is_none() {
            let status = self.file_operation_progress.as_ref().map(|progress| {
                let current = progress.current.file_name().unwrap_or_default().to_string_lossy();
                format!("Working… {} of {} · {current}", progress.completed, progress.total)
            }).unwrap_or_else(|| "Working…".to_owned());
            root = root.child(crate::components::menu_surface::style(div().absolute().bottom(px(16.)).right(px(16.)).p(px(12.)).rounded(cx.theme().radius), cx).child(status));
        }
        if self.place_busy && self.connect_dialog.is_none() {
            root = root.child(crate::components::menu_surface::style(div().absolute().bottom(px(16.)).right(px(16.)).p(px(12.))
                .rounded(cx.theme().radius), cx)
                .child("Working with device… Keep it connected."));
        }
        if let Some(error) = crate::settings::google_drive::error_view(self, cx) { root = root.child(error); }
        if self.file_dialog.is_some() { root = root.child(crate::context_menu::dialog::view(self,cx)); }
        if let Some(path) = self.properties_dialog.clone() { root = root.child(crate::properties::view(&path,self,cx)); }
        if self.batch_rename.is_some() { root = root.child(crate::batch_rename::view(self,cx)); }
        if self.application_chooser.is_some() {root=root.child(crate::context_menu::application_chooser::view(self,cx));}
        if self.picker.is_none() && self.file_dialog.is_none() && self.properties_dialog.is_none()
            && self.application_chooser.is_none() && self.batch_rename.is_none() && self.connect_dialog.is_none() {
            root = root.children(crate::updates::view(cx));
        }
        let root = root
            .on_mouse_down(MouseButton::Navigate(NavigationDirection::Back), cx.listener(super::mouse_navigation::back))
            .on_mouse_down(MouseButton::Navigate(NavigationDirection::Forward), cx.listener(super::mouse_navigation::forward));
        crate::keyboard_shortcuts::attach(root, &self.focus, cx)
    }
}

#[cfg(test)]
mod navigation_history_tests {
    use super::history_step;
    use std::path::PathBuf;

    #[test]
    fn back_and_forward_follow_history_and_stop_at_boundaries() {
        let mut back = vec![PathBuf::from("/a"), PathBuf::from("/b")];
        let mut forward = Vec::new();
        let mut current = PathBuf::from("/c");

        current = history_step(&current, &mut back, &mut forward).unwrap();
        assert_eq!(current, PathBuf::from("/b"));
        assert_eq!(back, [PathBuf::from("/a")]);
        assert_eq!(forward, [PathBuf::from("/c")]);

        current = history_step(&current, &mut back, &mut forward).unwrap();
        assert_eq!(current, PathBuf::from("/a"));
        assert_eq!(history_step(&current, &mut back, &mut forward), None);

        current = history_step(&current, &mut forward, &mut back).unwrap();
        assert_eq!(current, PathBuf::from("/b"));
        current = history_step(&current, &mut forward, &mut back).unwrap();
        assert_eq!(current, PathBuf::from("/c"));
        assert_eq!(history_step(&current, &mut forward, &mut back), None);
    }
}
