//! Launch AppImages directly, without a MIME handler or shell command line.
use gio::prelude::*;
use std::{path::Path, process::Stdio};

pub fn is_appimage(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("appimage"))
}

pub fn can_run(path: &Path) -> bool {
    is_appimage(path)
        && path.is_file()
        && gio::File::for_path(path)
            .query_info(
                "access::can-execute",
                gio::FileQueryInfoFlags::NONE,
                None::<&gio::Cancellable>,
            )
            .is_ok_and(|info| info.boolean("access::can-execute"))
}

fn spawn(path: &Path) -> Result<async_process::Child, String> {
    if !can_run(path) {
        return Err("Open Properties and enable ‘Allow executing file as program’ before running this AppImage.".into());
    }
    // An absolute path avoids PATH lookup and remains valid after changing cwd.
    let path = std::path::absolute(path).map_err(|error| error.to_string())?;
    async_process::Command::new(&path)
        .current_dir(path.parent().ok_or("The AppImage has no parent folder.")?)
        .stdin(Stdio::null())
        .spawn()
        .map_err(|error| format!("{}: {error}", path.display()))
}

pub fn run(path: &Path) -> Result<(), String> {
    // async-process reaps detached children without blocking the UI or killing the app.
    spawn(path).map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, os::unix::fs::PermissionsExt};

    #[test]
    fn permissions_control_availability_and_launch_uses_the_literal_path() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("Example $(touch injected) #.AppImage");
        fs::write(
            &path,
            "#!/bin/sh\npwd > working-directory\nprintf launched > result\n",
        )
        .unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
        assert!(!can_run(&path));
        assert!(run(&path).unwrap_err().contains("Properties"));
        assert!(
            super::super::applications::open_default(&path)
                .unwrap_err()
                .contains("Properties")
        );
        assert!(!folder.path().join("result").exists());

        crate::properties::system::set_executable(&path, true).unwrap();
        assert!(can_run(&path));
        let mut child = spawn(&path).unwrap();
        assert!(
            futures_lite::future::block_on(child.status())
                .unwrap()
                .success()
        );
        assert_eq!(
            fs::read_to_string(folder.path().join("result")).unwrap(),
            "launched"
        );
        assert_eq!(
            fs::read_to_string(folder.path().join("working-directory"))
                .unwrap()
                .trim(),
            folder.path().to_str().unwrap()
        );
        assert!(!folder.path().join("injected").exists());
        crate::properties::system::set_executable(&path, false).unwrap();
        assert!(!can_run(&path));
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o644
        );
    }

    #[test]
    fn ordinary_files_directories_and_missing_appimages_are_not_runnable() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("notes.txt");
        fs::write(&file, "text").unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(!can_run(&file));
        let directory = folder.path().join("folder.appimage");
        fs::create_dir(&directory).unwrap();
        assert!(!can_run(&directory));
        assert!(!can_run(&folder.path().join("missing.APPIMAGE")));

        let invalid = folder.path().join("broken.APPIMAGE");
        fs::write(&invalid, "not an executable format").unwrap();
        fs::set_permissions(&invalid, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(can_run(&invalid));
        let error = super::super::applications::open_default(&invalid).unwrap_err();
        assert!(error.contains("broken.APPIMAGE"));
        assert!(!error.contains("default application"));

        let link = folder.path().join("link.AppImage");
        std::os::unix::fs::symlink(&file, &link).unwrap();
        assert!(crate::properties::system::set_executable(&link, false).is_err());
        assert_eq!(
            fs::metadata(&file).unwrap().permissions().mode() & 0o777,
            0o755
        );
    }
}
