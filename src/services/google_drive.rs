//! Google Drive credentials and rclone/FUSE connection lifecycle.
use std::{
    fs::{self, OpenOptions},
    os::{fd::AsRawFd, unix::fs::OpenOptionsExt},
    path::{Path, PathBuf},
    process::Command,
};

const REMOTE: &str = "veyra-google-drive";

fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
}

fn config_path() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join(".config"))
        .join("veyra/google-drive.conf")
}

pub fn mount_path() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join(".local/share"))
        .join("veyra/google-drive")
}

fn has_token(config: &str) -> bool {
    let mut in_remote = false;
    for line in config.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_remote = line == format!("[{REMOTE}]");
        } else if in_remote
            && line
                .split_once('=')
                .is_some_and(|(key, token)| key.trim() == "token" && !token.trim().is_empty())
        {
            return true;
        }
    }
    false
}

pub fn connected() -> bool {
    fs::read_to_string(config_path()).is_ok_and(|config| has_token(&config))
}

pub fn rclone_installed() -> bool {
    std::env::var_os("PATH").is_some_and(|path| {
        std::env::split_paths(&path).any(|directory| directory.join("rclone").is_file())
    })
}

fn decode_mount_path(path: &str) -> String {
    path.replace("\\040", " ")
        .replace("\\011", "\t")
        .replace("\\012", "\n")
        .replace("\\134", "\\")
}

fn mount_status(mountinfo: &str, path: &Path) -> bool {
    mountinfo.lines().any(|line| {
        let Some((left, right)) = line.split_once(" - ") else {
            return false;
        };
        left.split_whitespace()
            .nth(4)
            .is_some_and(|mount| decode_mount_path(mount) == path.to_string_lossy())
            && right.split_whitespace().next() == Some("fuse.rclone")
    })
}

pub fn mounted() -> bool {
    fs::read_to_string("/proc/self/mountinfo")
        .is_ok_and(|mountinfo| mount_status(&mountinfo, &mount_path()))
}

pub fn signature() -> String {
    let config = config_path();
    let modified = fs::metadata(config)
        .and_then(|metadata| metadata.modified())
        .ok();
    format!("google-drive:{modified:?}:{}", mounted())
}

fn rclone(args: &[&str]) -> Result<(), String> {
    let output = Command::new("rclone")
        .args(args)
        .output()
        .map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                "Install rclone first (on CachyOS: sudo pacman -S rclone).".to_owned()
            } else {
                format!("Could not start rclone: {error}")
            }
        })?;
    if output.status.success() {
        Ok(())
    } else {
        let detail = String::from_utf8_lossy(&output.stderr);
        Err(if detail.trim().is_empty() {
            format!("rclone exited with {}", output.status)
        } else {
            detail.trim().to_owned()
        })
    }
}

fn lock_config() -> Result<fs::File, String> {
    let directory = config_path().parent().unwrap().to_path_buf();
    fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(directory.join("google-drive.lock"))
        .map_err(|error| error.to_string())?;
    if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        return Err("Another Google Drive operation is already running.".into());
    }
    Ok(file)
}

pub fn setup(client_id: String, client_secret: String) -> Result<(), String> {
    if client_id.is_empty()
        || client_secret.is_empty()
        || client_id.contains(['\n', '\r'])
        || client_secret.contains(['\n', '\r'])
    {
        return Err("Enter the client ID and secret from a Google OAuth Desktop app.".into());
    }
    let _lock = lock_config()?;
    if connected() {
        return Err("Google Drive is already connected.".into());
    }
    let config = config_path();
    if config.exists() {
        fs::remove_file(&config).map_err(|error| error.to_string())?;
    }
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&config)
        .map_err(|error| error.to_string())?;
    drop(file);
    let config_arg = config.to_string_lossy().to_string();
    let result = rclone(&[
        "config",
        "create",
        REMOTE,
        "drive",
        "client_id",
        &client_id,
        "client_secret",
        &client_secret,
        "scope",
        "drive",
        "--auto-confirm",
        "--no-output",
        "--config",
        &config_arg,
    ])
    .map_err(|error| {
        error
            .replace(&client_id, "[client ID]")
            .replace(&client_secret, "[client secret]")
    });
    if !connected() {
        let _ = fs::remove_file(config);
    }
    result?;
    if !connected() {
        return Err("Google authorization did not finish. Try Connect again.".into());
    }
    mount_inner()
}

pub fn mount() -> Result<(), String> {
    let _lock = lock_config()?;
    mount_inner()
}

fn mount_inner() -> Result<(), String> {
    if !connected() {
        return Err("Connect Google Drive before mounting it.".into());
    }
    if mounted() {
        return Ok(());
    }
    let path = mount_path();
    fs::create_dir_all(&path).map_err(|error| error.to_string())?;
    if fs::read_dir(&path)
        .map_err(|error| error.to_string())?
        .next()
        .is_some()
    {
        return Err("The Google Drive mount folder is not empty.".into());
    }
    let config = config_path();
    let path_arg = path.to_string_lossy().to_string();
    let config_arg = config.to_string_lossy().to_string();
    rclone(&[
        "mount",
        &format!("{REMOTE}:"),
        &path_arg,
        "--config",
        &config_arg,
        "--vfs-cache-mode",
        "writes",
        "--daemon",
    ])?;
    if mounted() {
        Ok(())
    } else {
        Err("rclone finished, but Google Drive did not mount.".into())
    }
}

pub fn unmount() -> Result<(), String> {
    let _lock = lock_config()?;
    unmount_inner()
}

fn unmount_inner() -> Result<(), String> {
    if !mounted() {
        return Ok(());
    }
    let output = Command::new("fusermount3")
        .arg("-u")
        .arg(mount_path())
        .output()
        .map_err(|error| format!("Could not unmount Google Drive: {error}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_owned())
    }
}

pub fn remove() -> Result<(), String> {
    let _lock = lock_config()?;
    remove_connection(&config_path(), unmount_inner)
}

fn remove_connection(
    config: &Path,
    unmount: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    // Keep credentials for retry if a busy mount cannot be safely unmounted.
    unmount()?;
    match fs::remove_file(config) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!(
            "Could not remove the Google Drive connection: {error}"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::{has_token, mount_status, remove_connection};
    use std::path::Path;

    #[test]
    fn token_requires_a_nonempty_value() {
        assert!(!has_token("[veyra-google-drive]\ntype = drive\ntoken = \n"));
        assert!(!has_token("[other]\ntoken = abc\n"));
        assert!(has_token(
            "[veyra-google-drive]\ntype = drive\ntoken = {\"access_token\":\"x\"}\n"
        ));
        assert!(has_token(
            "[veyra-google-drive]\ntoken={\"access_token\":\"x\"}\n"
        ));
    }

    #[test]
    fn only_rclone_mount_at_the_exact_path_counts() {
        let path = Path::new("/home/a b/.local/share/veyra/google-drive");
        let mountinfo = "30 20 0:45 / /home/a\\040b/.local/share/veyra/google-drive rw - fuse.rclone veyra-google-drive: rw\n";
        assert!(mount_status(mountinfo, path));
        assert!(!mount_status(mountinfo, Path::new("/home/a b/other")));
        assert!(!mount_status(
            &mountinfo.replace("fuse.rclone", "ext4"),
            path
        ));
    }
    #[test]
    fn removal_requires_successful_unmount_and_only_removes_credentials() {
        let directory = tempfile::tempdir().unwrap();
        let config = directory.path().join("google-drive.conf");
        let other = directory.path().join("unrelated.conf");
        std::fs::write(&config, "saved credentials").unwrap();
        std::fs::write(&other, "keep").unwrap();
        assert!(remove_connection(&config, || Err("Drive is busy".into())).is_err());
        assert_eq!(
            std::fs::read_to_string(&config).unwrap(),
            "saved credentials"
        );
        remove_connection(&config, || Ok(())).unwrap();
        assert!(!config.exists());
        assert_eq!(std::fs::read_to_string(&other).unwrap(), "keep");
        remove_connection(&config, || Ok(())).unwrap();
        std::fs::create_dir(&config).unwrap();
        assert!(remove_connection(&config, || Ok(())).is_err());
        assert!(config.is_dir());
    }
}
