//! Themed file icon lookup and loading.
use std::{fs, path::{Path, PathBuf}, process::Command, sync::{Arc, OnceLock}};
use gpui_kit::*;
use gio::prelude::Cast;

/// Load a theme icon for use as a file visual fallback.
pub(crate) fn load_image(icon: &Resource, window: &mut Window, cx: &mut App)
    -> Option<Result<Arc<RenderImage>, ImageCacheError>>
{
    window.use_asset::<ImgResourceLoader>(icon, cx)
}

/// Resolve an icon from the active Papirus theme, including user-installed overrides.
pub(crate) fn papirus_icon(path: &Path, is_dir: bool) -> String {
    if is_dir {
        let name = path.file_name().and_then(|name| name.to_str()).unwrap_or("").to_lowercase();
        let themed = match name.as_str() {
            "documents" => "folder-documents",
            "downloads" => "folder-download",
            "pictures" | "images" => "folder-pictures",
            "music" => "folder-music",
            "videos" => "folder-videos",
            "public" => "folder-publicshare",
            "templates" => "folder-templates",
            _ => "folder",
        };
        return find_papirus_icon("places", themed)
            .or_else(|| find_papirus_icon("places", "folder"))
            .unwrap_or_default();
    }

    let filename = path.file_name().and_then(|name| name.to_str()).unwrap_or("").to_lowercase();
    let extension = path.extension().and_then(|extension| extension.to_str()).unwrap_or("").to_lowercase();
    let icon = if filename.ends_with(".tar.zst") || filename.ends_with(".tzst") {
        "application-x-compressed-tar"
    } else if filename.ends_with(".tar.gz") || filename.ends_with(".tgz") {
        "application-x-compressed-tar"
    } else if filename.ends_with(".tar.bz2") || filename.ends_with(".tbz") || filename.ends_with(".tbz2") {
        "application-x-bzip-compressed-tar"
    } else if filename.ends_with(".tar.xz") || filename.ends_with(".txz") {
        "application-x-lzma-compressed-tar"
    } else { match extension.as_str() {
        "json" => "application-json",
        "zip" => "application-zip",
        "7z" => "application-x-archive",
        "rar" => "application-x-rar",
        "gz" => "application-x-gzip",
        "bz2" => "application-x-bzip-compressed-tar",
        "xz" => "application-x-lzma-compressed-tar",
        "zst" | "tar" => "application-x-archive",
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" => "image-x-generic",
        "mp3" | "wav" | "flac" | "ogg" => "audio-x-generic",
        "mp4" | "mkv" | "mov" | "webm" => "video-x-generic",
        _ => "text-x-generic",
    }};
    let archive = matches!(extension.as_str(), "zip" | "7z" | "rar" | "gz" | "bz2" | "xz" | "zst" | "tar")
        || filename.ends_with(".tar.gz") || filename.ends_with(".tar.bz2")
        || filename.ends_with(".tar.xz") || filename.ends_with(".tar.zst")
        || filename.ends_with(".tgz") || filename.ends_with(".tbz")
        || filename.ends_with(".tbz2") || filename.ends_with(".txz")
        || filename.ends_with(".tzst");
    let (content_type, _) = gio::content_type_guess(path.file_name(), None);
    let mime_icons = gio::content_type_get_icon(content_type.as_str())
        .downcast_ref::<gio::ThemedIcon>()
        .map(|icon| icon.names())
        .unwrap_or_default();
    mime_icons.iter()
        .find_map(|name| find_papirus_icon("mimetypes", name.as_str()))
        .or_else(|| find_papirus_icon("mimetypes", icon))
        .or_else(|| archive.then(|| find_papirus_icon("mimetypes", "application-x-archive")).flatten())
        .or_else(|| archive.then(|| find_papirus_icon("mimetypes", "package-x-generic")).flatten())
        .or_else(|| find_papirus_icon("mimetypes", "text-x-generic"))
        .unwrap_or_default()
}

/// Resolve system theme names and all XDG icon directories once per process.
/// User icon directories come first so local theme overrides beat packaged ones.
fn find_papirus_icon(category: &str, name: &str) -> Option<String> {
    static THEME_DIRS: OnceLock<Vec<PathBuf>> = OnceLock::new();
    let theme_dirs = THEME_DIRS.get_or_init(resolve_papirus_theme_dirs);
    let sizes = ["128x128", "96x96", "84x84", "64x64", "48x48", "42x42", "32x32", "24x24", "22x22", "16x16", "scalable", "symbolic"];

    // First honor the selected theme's user overrides at every size, then its
    // packaged assets. This is how an icon theme's per-user customizations work.
    for theme_dir in theme_dirs {
        for size in sizes {
            let icon = theme_dir.join(size).join(category).join(format!("{name}.svg"));
            if icon.is_file() { return Some(icon.to_string_lossy().into_owned()); }
        }
    }
    None
}

fn resolve_papirus_theme_dirs() -> Vec<PathBuf> {
    let mut selected_themes = Vec::<String>::new();
    if let Some(theme) = std::env::var("GTK_ICON_THEME").ok().filter(|theme| !theme.is_empty()) {
        selected_themes.push(theme);
    }

    // Read the desktop's current value. GTK settings files can be stale when
    // the desktop environment keeps its live preference in GSettings.
    if let Ok(output) = Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "icon-theme"])
        .output()
    {
        if output.status.success() {
            let theme = String::from_utf8_lossy(&output.stdout).trim().trim_matches('\'').to_owned();
            if !theme.is_empty() && !selected_themes.contains(&theme) {
                selected_themes.push(theme);
            }
        }
    }

    if let Some(home) = std::env::var_os("HOME") {
        for settings in [
            PathBuf::from(&home).join(".config/gtk-4.0/settings.ini"),
            PathBuf::from(&home).join(".config/gtk-3.0/settings.ini"),
        ] {
            if let Ok(contents) = fs::read_to_string(settings) {
                if let Some(theme) = contents.lines().find_map(|line| {
                    line.trim().strip_prefix("gtk-icon-theme-name=")
                        .map(|name| name.trim().trim_matches('"').to_owned())
                }).filter(|theme| !theme.is_empty()) {
                    if !selected_themes.contains(&theme) { selected_themes.push(theme); }
                    break;
                }
            }
        }
    }

    for fallback in ["Papirus-Dark", "Papirus", "Adwaita", "breeze", "breeze-dark"] {
        if !selected_themes.iter().any(|theme| theme == fallback) {
            selected_themes.push(fallback.to_owned());
        }
    }

    let home = std::env::var_os("HOME").map(PathBuf::from);
    let mut icon_data_dirs = Vec::new();
    if let Some(data_home) = std::env::var_os("XDG_DATA_HOME") {
        icon_data_dirs.push(PathBuf::from(data_home).join("icons"));
    } else if let Some(home) = &home {
        icon_data_dirs.push(home.join(".local/share/icons"));
    }
    if let Some(home) = &home { icon_data_dirs.push(home.join(".icons")); }
    let data_dirs = std::env::var_os("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    icon_data_dirs.extend(std::env::split_paths(&data_dirs).map(|dir| dir.join("icons")));

    selected_themes.iter().flat_map(|theme| {
        icon_data_dirs.iter().map(move |icons_dir| icons_dir.join(theme))
    }).filter(|theme_dir| theme_dir.is_dir()).collect()
}

