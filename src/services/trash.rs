//! Desktop Trash operations and serialized GVfs Trash access.
use std::{io, path::{Path, PathBuf}};

pub fn trash(paths: &[PathBuf]) -> io::Result<()> {
    trash_with_progress(paths, &mut |_, _, _| {})
}

pub fn trash_with_progress(paths: &[PathBuf], progress: &mut dyn FnMut(usize, usize, &Path)) -> io::Result<()> {
    // GIO implements the desktop trash spec, including mounted volumes.
    for (index, path) in paths.iter().enumerate() {
        progress(index, paths.len(), path);
        let output = std::process::Command::new("gio").arg("trash").arg("--").arg(path).output()?;
        if !output.status.success() {
            return Err(io::Error::other(String::from_utf8_lossy(&output.stderr).trim().to_owned()));
        }
        progress(index + 1, paths.len(), path);
    }
    Ok(())
}

pub const TRASH_URI: &str = "trash:///";
static TRASH_ACCESS: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub fn restore_originals(originals: &[PathBuf]) -> io::Result<()> {
    restore_originals_with_progress(originals, &mut |_, _, _| {})
}

pub fn restore_originals_with_progress(originals: &[PathBuf], progress: &mut dyn FnMut(usize, usize, &Path)) -> io::Result<()> {
    use gio::prelude::*;
    let entries = read_trash()?;
    for (index, original) in originals.iter().enumerate() {
        progress(index, originals.len(), original);
        let original_name = original.to_string_lossy();
        let trashed = entries.iter().find_map(|entry| {
            let file = gio::File::for_uri(&entry.to_string_lossy());
            let info = file
                .query_info("trash::orig-path", gio::FileQueryInfoFlags::NONE, None::<&gio::Cancellable>)
                .ok()?;
            (info.attribute_byte_string("trash::orig-path").as_deref() == Some(original_name.as_ref()))
                .then_some(file)
        }).ok_or_else(|| io::Error::other(format!("No Trash entry for {}", original.display())))?;
        trashed
            .move_(&gio::File::for_path(original), gio::FileCopyFlags::NONE, None::<&gio::Cancellable>, None)
            .map_err(|error| io::Error::other(error.to_string()))?;
        progress(index + 1, originals.len(), original);
    }
    Ok(())
}

pub fn is_trash_location(path: &Path) -> bool {
    path == Path::new(TRASH_URI)
}

/// Return trash children as GIO URIs so the trash backend remains in control
/// of files from both the home trash and mounted-volume trash locations.
pub fn read_trash() -> io::Result<Vec<PathBuf>> {
    use gio::prelude::*;
    let _access = TRASH_ACCESS.lock().unwrap();
    let trash = gio::File::for_uri(TRASH_URI);
    let enumerator = trash
        .enumerate_children("standard::name", gio::FileQueryInfoFlags::NONE, None::<&gio::Cancellable>)
        .map_err(|error| io::Error::other(error.to_string()))?;
    let mut entries = Vec::new();
    while let Some(info) = enumerator
        .next_file(None::<&gio::Cancellable>)
        .map_err(|error| io::Error::other(error.to_string()))?
    {
        let child = trash.child(&info.name());
        entries.push(PathBuf::from(child.uri().as_str()));
    }
    entries.sort();
    Ok(entries)
}

pub fn originals_for_trash(paths: &[PathBuf]) -> io::Result<Vec<PathBuf>> {
    use gio::prelude::*;
    paths.iter().map(|path| {
        let trashed = gio::File::for_uri(&path.to_string_lossy());
        let info = trashed
            .query_info("trash::orig-path", gio::FileQueryInfoFlags::NONE, None::<&gio::Cancellable>)
            .map_err(|error| io::Error::other(error.to_string()))?;
        let original = info
            .attribute_byte_string("trash::orig-path")
            .ok_or_else(|| io::Error::other("Trash entry has no original location"))?;
        Ok(PathBuf::from(original.as_str()))
    }).collect()
}

pub fn empty_trash_with_progress(progress: &mut dyn FnMut(usize, usize, &Path)) -> io::Result<()> {
    empty_trash_with_command(progress, Path::new("gio"))
}

fn empty_trash_with_command(progress: &mut dyn FnMut(usize, usize, &Path), command: &Path) -> io::Result<()> {
    // The directory watcher must not enumerate GVfs Trash while it is being emptied.
    let _access = TRASH_ACCESS.lock().unwrap();
    let trash = Path::new(TRASH_URI);
    progress(0, 1, trash);
    let output = std::process::Command::new(command).args(["trash", "--empty"]).output()?;
    if !output.status.success() {
        return Err(io::Error::other(String::from_utf8_lossy(&output.stderr).trim().to_owned()));
    }
    progress(1, 1, trash);
    Ok(())
}

pub fn delete_from_trash_with_progress(paths: &[PathBuf], progress: &mut dyn FnMut(usize, usize, &Path)) -> io::Result<()> {
    for (index, path) in paths.iter().enumerate() {
        progress(index, paths.len(), path);
        delete_trash_file(&gio::File::for_uri(&path.to_string_lossy()))?;
        progress(index + 1, paths.len(), path);
    }
    Ok(())
}

pub(crate) fn delete_trash_file(file: &gio::File) -> io::Result<()> {
    use gio::prelude::*;
    if let Ok(enumerator) = file.enumerate_children(
        "standard::type,standard::name",
        gio::FileQueryInfoFlags::NONE,
        None::<&gio::Cancellable>,
    ) {
        while let Some(info) = enumerator
            .next_file(None::<&gio::Cancellable>)
            .map_err(|error| io::Error::other(error.to_string()))?
        {
            delete_trash_file(&file.child(&info.name()))?;
        }
    }
    file.delete(None::<&gio::Cancellable>)
        .map_err(|error| io::Error::other(error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    #[test]
    fn empty_trash_waits_for_enumeration_to_finish() {
        use std::{os::unix::fs::PermissionsExt, sync::mpsc, time::{Duration, Instant}};
        let temp = tempfile::tempdir().unwrap();
        let command = temp.path().join("gio-stub");
        let started = temp.path().join("started");
        let release = temp.path().join("release");
        fs::write(&command, format!(
            "#!/bin/sh\ntouch '{}'\nwhile [ ! -e '{}' ]; do sleep 0.01; done\n",
            started.display(), release.display()
        )).unwrap();
        fs::set_permissions(&command, fs::Permissions::from_mode(0o755)).unwrap();
        let empty = std::thread::spawn(move || empty_trash_with_command(&mut |_, _, _| {}, &command));
        let deadline = Instant::now() + Duration::from_secs(5);
        while !started.exists() && Instant::now() < deadline { std::thread::sleep(Duration::from_millis(10)); }
        assert!(started.exists(), "empty command did not start");
        let (ready_tx, ready_rx) = mpsc::channel();
        let (done_tx, done_rx) = mpsc::channel();
        let enumeration = std::thread::spawn(move || {
            ready_tx.send(()).unwrap();
            let result = read_trash();
            done_tx.send(result).unwrap();
        });
        ready_rx.recv().unwrap();
        let blocked = done_rx.recv_timeout(Duration::from_millis(100)).is_err();
        fs::write(release, "").unwrap();
        empty.join().unwrap().unwrap();
        enumeration.join().unwrap();
        assert!(blocked, "Trash enumeration ran while emptying was active");
    }
}
