//! File clipboard URI lists, including copy/cut markers used by Linux desktops.
use crate::windows::MainWindow;
use gpui_kit::*;
use std::path::PathBuf;
pub fn write(state: &mut MainWindow, paths: &[PathBuf], cut: bool, cx: &mut App) {
    let text = encode(paths, cut);
    state.cut_clipboard = cut.then(|| text.clone());
    cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
    super::cut_indicator::set_text(text, cx);
}

fn encode(paths: &[PathBuf], cut: bool) -> String {
    format!(
        "{}\n{}",
        if cut { "cut" } else { "copy" },
        paths
            .iter()
            .filter_map(|p| url::Url::from_file_path(p).ok())
            .map(|u| u.to_string())
            .collect::<Vec<_>>()
            .join("\n")
    )
}

/// Keep skipped or failed cut sources, and consume entries that have moved away.
pub fn prune_missing(cx: &mut App) {
    let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) else {
        return;
    };
    if let Some(updated) = remaining_cut_text(&text) {
        cx.write_to_clipboard(ClipboardItem::new_string(updated.clone()));
        super::cut_indicator::set_text(updated, cx);
    }
}

fn remaining_cut_text(text: &str) -> Option<String> {
    if text.lines().next() != Some("cut") {
        return None;
    }
    let remaining = super::files::clipboard_paths(text);
    let updated = if remaining.is_empty() {
        String::new()
    } else {
        encode(&remaining, true)
    };
    (updated != text).then_some(updated)
}
pub fn read(state: &MainWindow, cx: &App) -> (Vec<PathBuf>, bool) {
    let text = cx
        .read_from_clipboard()
        .and_then(|i| i.text())
        .unwrap_or_default();
    let cut = text.lines().next() == Some("cut") || state.cut_clipboard.as_ref() == Some(&text);
    (super::files::clipboard_paths(&text), cut)
}

#[cfg(test)]
mod tests {
    use super::{encode, remaining_cut_text};

    #[test]
    fn moving_cut_sources_consumes_only_completed_entries() {
        let root = tempfile::tempdir().unwrap();
        let first = root.path().join("first");
        let skipped = root.path().join("skipped");
        std::fs::write(&first, "a").unwrap();
        std::fs::write(&skipped, "b").unwrap();
        let original = encode(&[first.clone(), skipped.clone()], true);
        assert_eq!(remaining_cut_text(&original), None);
        assert_eq!(
            remaining_cut_text(&encode(std::slice::from_ref(&first), false)),
            None
        );
        std::fs::rename(&first, root.path().join("moved")).unwrap();
        let remaining = remaining_cut_text(&original).unwrap();
        assert_eq!(remaining, encode(std::slice::from_ref(&skipped), true));
        std::fs::remove_file(&skipped).unwrap();
        assert_eq!(remaining_cut_text(&remaining), Some(String::new()));
    }
}
