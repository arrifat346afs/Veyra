//! Download into private staging, verify the release checksum, prepare it for the authenticated installer.
use super::{RELEASES, Release};
use std::{fs, path::PathBuf, process::Command};

pub fn download(release: &Release) -> Result<PathBuf, String> {
    let cache = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".cache")))
        .ok_or("Could not find your cache folder.")?
        .join("veyra/updates");
    fs::create_dir_all(&cache).map_err(|error| error.to_string())?;
    let directory = tempfile::Builder::new()
        .prefix("update-")
        .tempdir_in(cache)
        .map_err(|error| error.to_string())?;
    let package = directory.path().join(&release.package);
    let checksum = directory.path().join("checksums");
    let base = format!("{RELEASES}/v{}", release.version);
    for (url, target, limit) in [
        (format!("{base}/{}", release.package), &package, "536870912"),
        (
            format!(
                "{base}/veyra-arch-{}.pkg.tar.zst.sha256",
                std::env::consts::ARCH
            ),
            &checksum,
            "1048576",
        ),
    ] {
        let output = Command::new("curl")
            .args([
                "--fail",
                "--location",
                "--silent",
                "--show-error",
                "--proto",
                "=https",
                "--proto-redir",
                "=https",
                "--connect-timeout",
                "15",
                "--max-time",
                "600",
                "--max-filesize",
                limit,
                "--output",
            ])
            .arg(target)
            .arg(url)
            .output()
            .map_err(|error| error.to_string())?;
        if !output.status.success() {
            return Err(format!(
                "Download failed: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }
    }
    let manifest = fs::read_to_string(checksum).map_err(|error| error.to_string())?;
    verify_checksum(&package, &manifest, &release.package)?;
    // Inspect package identity before installation can be authorized.
    let info = Command::new("pacman")
        .args(["-Qp", "--"])
        .arg(&package)
        .output()
        .map_err(|error| error.to_string())?;
    let identity = String::from_utf8_lossy(&info.stdout);
    if !info.status.success()
        || identity.split_whitespace().next() != Some("veyra")
        || identity
            .split_whitespace()
            .nth(1)
            .is_none_or(|v| !v.starts_with(&format!("{}-", release.version)))
    {
        return Err("The downloaded file is not the expected Veyra package.".into());
    }
    let _ = directory.keep();
    Ok(package)
}

fn verify_checksum(package: &std::path::Path, manifest: &str, name: &str) -> Result<(), String> {
    let expected = checksum_for(manifest, name)
        .ok_or("The release does not contain a valid package checksum.")?;
    let actual = Command::new("sha256sum")
        .arg("--")
        .arg(package)
        .output()
        .map_err(|error| error.to_string())?;
    if !actual.status.success()
        || String::from_utf8_lossy(&actual.stdout)
            .split_whitespace()
            .next()
            != Some(expected)
    {
        return Err(
            "The downloaded package failed its checksum check. Please try downloading again."
                .into(),
        );
    }
    Ok(())
}

fn checksum_for<'a>(manifest: &'a str, name: &str) -> Option<&'a str> {
    manifest.lines().find_map(|line| {
        let (hash, file) = line.split_once(char::is_whitespace)?;
        let file = file.trim().trim_start_matches('*').trim_start_matches("./");
        (file == name && hash.len() == 64 && hash.bytes().all(|byte| byte.is_ascii_hexdigit()))
            .then_some(hash)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn checksum_matches_only_the_exact_package() {
        let hash = "a".repeat(64);
        let manifest = format!("{hash}  ./veyra-debug.pkg.tar.zst\n{hash}  ./veyra.pkg.tar.zst\n");
        assert_eq!(
            checksum_for(&manifest, "veyra.pkg.tar.zst"),
            Some(hash.as_str())
        );
        assert_eq!(checksum_for(&manifest, "other.pkg.tar.zst"), None);
        assert_eq!(
            checksum_for("bad  ./veyra.pkg.tar.zst", "veyra.pkg.tar.zst"),
            None
        );
    }

    #[test]
    fn changed_download_fails_verification() {
        let directory = tempfile::tempdir().unwrap();
        let package = directory.path().join("veyra.pkg.tar.zst");
        fs::write(&package, "original").unwrap();
        let output = Command::new("sha256sum").arg(&package).output().unwrap();
        let text = String::from_utf8(output.stdout).unwrap();
        let hash = text.split_whitespace().next().unwrap();
        let manifest = format!("{hash}  veyra.pkg.tar.zst");
        assert!(verify_checksum(&package, &manifest, "veyra.pkg.tar.zst").is_ok());
        fs::write(&package, "changed").unwrap();
        assert!(verify_checksum(&package, &manifest, "veyra.pkg.tar.zst").is_err());
    }
}
