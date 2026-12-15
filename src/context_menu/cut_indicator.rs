//! Shared cut appearance, cached once per clipboard change for all file views.
use gpui_kit::{App, Global};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    time::Duration,
};

#[derive(Default)]
struct CutIndicator {
    clipboard: String,
    paths: HashSet<PathBuf>,
}

impl Global for CutIndicator {}

impl CutIndicator {
    fn update(&mut self, text: String) -> bool {
        if self.clipboard == text {
            return false;
        }
        self.paths = if text.lines().next() == Some("cut") {
            super::files::clipboard_paths(&text).into_iter().collect()
        } else {
            HashSet::new()
        };
        self.clipboard = text;
        true
    }
}

pub(crate) fn set_text(text: String, cx: &mut App) {
    if cx.default_global::<CutIndicator>().update(text) {
        cx.refresh_windows();
    }
}

pub(crate) fn refresh(cx: &mut App) {
    let text = cx
        .read_from_clipboard()
        .and_then(|item| item.text())
        .unwrap_or_default();
    set_text(text, cx);
}

pub(crate) fn start(cx: &mut App) {
    refresh(cx);
    let executor = cx.background_executor().clone();
    // GPUI exposes no clipboard-change subscription. Share one idle poll across all windows.
    cx.spawn(async move |cx| {
        loop {
            executor.timer(Duration::from_millis(500)).await;
            cx.update(refresh);
        }
    })
    .detach();
}

pub(crate) fn opacity(path: &Path, cx: &App) -> f32 {
    if cx
        .try_global::<CutIndicator>()
        .is_some_and(|state| state.paths.contains(path))
    {
        0.45
    } else {
        1.0
    }
}

#[cfg(test)]
mod tests {
    use super::CutIndicator;

    #[test]
    fn cut_paths_persist_until_copy_or_clipboard_replacement() {
        let folder = tempfile::tempdir().unwrap();
        let first = folder.path().join("first # file");
        let second = folder.path().join("second");
        std::fs::write(&first, "a").unwrap();
        std::fs::create_dir(&second).unwrap();
        let uris = format!(
            "{}\n{}",
            url::Url::from_file_path(&first).unwrap(),
            url::Url::from_file_path(&second).unwrap()
        );
        let mut state = CutIndicator::default();
        assert!(state.update(format!("cut\n{uris}")));
        assert!(state.paths.contains(&first));
        assert!(state.paths.contains(&second));
        assert!(!state.update(format!("cut\n{uris}")));
        assert!(state.update(format!("copy\n{uris}")));
        assert!(state.paths.is_empty());
        state.update(format!("cut\n{uris}"));
        state.update("ordinary clipboard text".into());
        assert!(state.paths.is_empty());
    }
}
