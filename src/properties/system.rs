//! Local filesystem facts used by the Properties dialog.

use std::{fs, path::Path};

pub(super) struct FolderSummary {
    pub items: usize,
    pub bytes: u64,
}

pub(super) fn folder_summary(path: &Path) -> Result<FolderSummary, String> {
    let mut items = 0;
    let mut pending = vec![path.to_path_buf()];
    let mut total = 0u64;
    while let Some(dir) = pending.pop() {
        let entries = fs::read_dir(&dir).map_err(|error| format!("{}: {error}", dir.display()))?;
        let top_level = dir == path;
        for entry in entries {
            if top_level { items += 1; }
            let entry = entry.map_err(|error| format!("{}: {error}", dir.display()))?;
            let path = entry.path();
            let meta = fs::symlink_metadata(&path).map_err(|error| format!("{}: {error}", path.display()))?;
            if meta.is_dir() { pending.push(path); }
            else if meta.is_file() { total = total.saturating_add(meta.len()); }
        }
    }
    Ok(FolderSummary { items, bytes: total })
}

#[cfg(unix)]
pub fn owner_group(metadata: &fs::Metadata) -> (String, String) {
    use std::os::unix::fs::MetadataExt;
    (account_name(metadata.uid(), true), account_name(metadata.gid(), false))
}

#[cfg(not(unix))]
pub fn owner_group(_: &fs::Metadata) -> (String, String) { ("Unavailable".into(), "Unavailable".into()) }

#[cfg(unix)]
fn account_name(id: u32, user: bool) -> String {
    use std::ffi::CStr;
    let mut buffer = vec![0u8; 16 * 1024];
    unsafe {
        if user {
            let mut record = std::mem::MaybeUninit::<libc::passwd>::uninit();
            let mut result = std::ptr::null_mut();
            if libc::getpwuid_r(id, record.as_mut_ptr(), buffer.as_mut_ptr().cast(), buffer.len(), &mut result) == 0 && !result.is_null() {
                let name = CStr::from_ptr((*result).pw_name).to_string_lossy().into_owned();
                if !name.is_empty() { return name; }
            }
        } else {
            let mut record = std::mem::MaybeUninit::<libc::group>::uninit();
            let mut result = std::ptr::null_mut();
            if libc::getgrgid_r(id, record.as_mut_ptr(), buffer.as_mut_ptr().cast(), buffer.len(), &mut result) == 0 && !result.is_null() {
                let name = CStr::from_ptr((*result).gr_name).to_string_lossy().into_owned();
                if !name.is_empty() { return name; }
            }
        }
    }
    id.to_string()
}

pub fn filesystem_stats(path: &Path) -> Option<(String, u64, u64)> {
    use gio::prelude::*;
    let info = gio::File::for_path(path).query_filesystem_info("filesystem::type,filesystem::size,filesystem::free", None::<&gio::Cancellable>).ok()?;
    let kind = info.attribute_string("filesystem::type").map(|value| value.to_string()).unwrap_or_else(|| "Unknown".into());
    let total = info.attribute_uint64("filesystem::size");
    (total > 0).then(|| (kind, total, info.attribute_uint64("filesystem::free")))
}

pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64; let mut unit = 0;
    while value >= 1024. && unit < UNITS.len() - 1 { value /= 1024.; unit += 1; }
    if unit == 0 { format!("{bytes} B") } else { format!("{value:.1} {}", UNITS[unit]) }
}

#[cfg(unix)]
pub fn toggle_permission(path: &Path, bit: u32) -> Result<(), String> {
    use std::os::unix::fs::{PermissionsExt, MetadataExt};
    let metadata = fs::symlink_metadata(path).map_err(|error| error.to_string())?;
    let mut mode = metadata.mode() & 0o7777;
    mode ^= bit;
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).map_err(|error| error.to_string())
}

pub fn set_executable(path: &Path, enabled: bool) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let metadata = fs::symlink_metadata(path).map_err(|error| error.to_string())?;
    if !metadata.is_file() {
        return Err("Executable permission can only be changed for a regular file.".into());
    }
    let mode = metadata.permissions().mode();
    let mode = if enabled { mode | 0o100 } else { mode & !0o111 };
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).map_err(|error| error.to_string())
}
