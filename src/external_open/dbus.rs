use std::path::PathBuf;

use url::Url;
use zbus::fdo::{Error, RequestNameFlags};

use super::request::{SHOW_ITEMS, SHOW_ITEM_PROPERTIES};

const SERVICE: &str = "org.freedesktop.FileManager1";
const OBJECT_PATH: &str = "/org/freedesktop/FileManager1";

struct FileManager;

#[zbus::interface(name = "org.freedesktop.FileManager1")]
impl FileManager {
    fn show_folders(&self, uris: Vec<String>, startup_id: String) -> zbus::fdo::Result<()> {
        spawn_window("--", &uris, &startup_id)
    }

    fn show_items(&self, uris: Vec<String>, startup_id: String) -> zbus::fdo::Result<()> {
        spawn_window(SHOW_ITEMS, &uris, &startup_id)
    }

    fn show_item_properties(&self, uris: Vec<String>, startup_id: String) -> zbus::fdo::Result<()> {
        spawn_window(SHOW_ITEM_PROPERTIES, &uris, &startup_id)
    }
}

pub(crate) fn run() -> Result<(), Box<dyn std::error::Error>> {
    futures_lite::future::block_on(async {
        let connection = zbus::connection::Builder::session()?
            .serve_at(OBJECT_PATH, FileManager)?
            .build()
            .await?;
        connection.request_name_with_flags(SERVICE, RequestNameFlags::DoNotQueue.into()).await?;
        connection.closed().await;
        Ok(())
    })
}

fn local_paths(uris: &[String]) -> zbus::fdo::Result<Vec<PathBuf>> {
    if uris.is_empty() {
        return Err(Error::InvalidArgs("Expected at least one local file URI".into()));
    }
    uris.iter().map(|uri| {
        let invalid = || Error::InvalidArgs(format!("Not a local file URI: {uri}"));
        let url = Url::parse(uri).map_err(|_| invalid())?;
        if url.scheme() != "file"
            || !matches!(url.host_str(), None | Some("" | "localhost"))
            || !url.username().is_empty()
            || url.password().is_some()
            || url.query().is_some()
            || url.fragment().is_some()
        {
            return Err(invalid());
        }
        let path = url.to_file_path().map_err(|_| invalid())?;
        if path.as_os_str().as_encoded_bytes().contains(&0) {
            return Err(invalid());
        }
        Ok(path)
    }).collect()
}

fn spawn_window(mode: &str, uris: &[String], startup_id: &str) -> zbus::fdo::Result<()> {
    let paths = local_paths(uris)?;
    let spawn_failed = |error| Error::Failed(format!("Could not launch Veyra: {error}"));
    let mut command = async_process::Command::new(std::env::current_exe().map_err(spawn_failed)?);
    command.arg(mode).args(paths).reap_on_drop(true);
    for key in ["DESKTOP_STARTUP_ID", "XDG_ACTIVATION_TOKEN"] {
        if startup_id.is_empty() {
            command.env_remove(key);
        } else {
            command.env(key, startup_id);
        }
    }
    command.spawn().map_err(spawn_failed)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_local_file_uris_without_losing_path_bytes() {
        use std::os::unix::ffi::OsStrExt;
        let paths = local_paths(&["file://localhost/tmp/a%20b%23c".into(), "file:///tmp/%FF".into()]).unwrap();
        assert_eq!(paths[0], PathBuf::from("/tmp/a b#c"));
        assert_eq!(paths[1].as_os_str().as_bytes(), b"/tmp/\xff");
    }

    #[test]
    fn rejects_an_empty_list_or_any_nonlocal_or_unsafe_uri() {
        assert!(matches!(local_paths(&[]), Err(Error::InvalidArgs(_))));
        for invalid in [
            "https://example.org/path", "smb://server/path", "file://server/path",
            "file://user@localhost/path", "file:///tmp/a%00b", "file:///tmp/path?",
            "file:///tmp/path#",
        ] {
            assert!(matches!(local_paths(&["file:///tmp/local".into(), invalid.into()]), Err(Error::InvalidArgs(_))), "{invalid}");
        }
    }
}
