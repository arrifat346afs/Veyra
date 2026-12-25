//! GitHub release discovery and pacman package updates.
use serde::Deserialize;
use std::process::Command;

#[derive(Clone, Debug)]
pub struct Release {
    pub version: String,
    pub package: String,
    pub package_size: Option<u64>,
}

pub enum Check {
    Unsupported,
    Current,
    Available(Release),
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    size: Option<u64>,
}
#[derive(Deserialize)]
struct Latest {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}

fn version(value: &str) -> Option<[u64; 3]> {
    let parts = value
        .strip_prefix('v')
        .unwrap_or(value)
        .split('.')
        .map(str::parse)
        .collect::<Result<Vec<u64>, _>>()
        .ok()?;
    parts.try_into().ok()
}

fn select(json: &[u8], current: &str) -> Result<Option<Release>, String> {
    let latest: Latest = serde_json::from_slice(json).map_err(|error| error.to_string())?;
    let tag = latest
        .tag_name
        .strip_prefix('v')
        .unwrap_or(&latest.tag_name);
    let newer = version(tag)
        .zip(version(current))
        .is_some_and(|(new, old)| new > old);
    if latest.draft || latest.prerelease || !newer {
        return Ok(None);
    }
    let prefix = format!("veyra-{tag}-");
    let suffix = format!("-{}.pkg.tar.zst", std::env::consts::ARCH);
    let package = latest
        .assets
        .into_iter()
        .filter_map(|asset| {
            let revision = asset.name.strip_prefix(&prefix)?.strip_suffix(&suffix)?;
            if revision.is_empty() || !revision.bytes().all(|byte| byte.is_ascii_digit()) {
                return None;
            }
            Some((revision.parse::<u64>().ok()?, asset))
        })
        .max_by_key(|(revision, _)| *revision);
    Ok(package.map(|(_, asset)| Release {
        version: tag.to_owned(),
        package: asset.name,
        package_size: asset.size.filter(|size| *size > 0),
    }))
}

pub fn check() -> Result<Check, String> {
    // Do not offer system-package installation to portable or development copies.
    let executable = std::env::current_exe().map_err(|error| error.to_string())?;
    let owned = Command::new("pacman")
        .args(["-Qoq", "--"])
        .arg(executable)
        .output();
    if !owned.is_ok_and(|output| {
        output.status.success()
            && output
                .stdout
                .split(|byte| byte.is_ascii_whitespace())
                .any(|name| name == b"veyra")
    }) {
        return Ok(Check::Unsupported);
    }
    let installed = match Command::new("pacman").args(["-Q", "veyra"]).output() {
        Ok(output) if output.status.success() => String::from_utf8_lossy(&output.stdout)
            .split_whitespace()
            .nth(1)
            .unwrap_or("")
            .split('-')
            .next()
            .unwrap_or("")
            .to_owned(),
        _ => return Ok(Check::Unsupported),
    };
    let current = if version(&installed) > version(env!("CARGO_PKG_VERSION")) {
        installed.as_str()
    } else {
        env!("CARGO_PKG_VERSION")
    };
    let output = Command::new("curl")
        .args([
            "--fail",
            "--silent",
            "--show-error",
            "--proto",
            "=https",
            "--connect-timeout",
            "10",
            "--max-time",
            "30",
            "--max-filesize",
            "1048576",
            "--user-agent",
            "Veyra-Updater",
            "https://api.github.com/repos/arrifat346afs/Veyra/releases/latest",
        ])
        .output()
        .map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned());
    }
    select(&output.stdout, current).map(|release| release.map_or(Check::Current, Check::Available))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selects_newer_arch_package_and_excludes_debug_or_unsafe_assets() {
        let json = br#"{"tag_name":"v0.1.12","draft":false,"prerelease":false,"assets":[{"name":"veyra-debug-0.1.12-1-x86_64.pkg.tar.zst","size":9999},{"name":"veyra-0.1.12-1-x86_64.pkg.tar.zst","size":1234},{"name":"veyra-0.1.12-../../bad-x86_64.pkg.tar.zst"}]}"#;
        let result = select(json, "0.1.11").unwrap().unwrap();
        assert_eq!(result.package, "veyra-0.1.12-1-x86_64.pkg.tar.zst");
        assert_eq!(result.package_size, Some(1234));
        assert!(select(json, "0.1.12").unwrap().is_none());
        assert!(select(json, "0.2.0").unwrap().is_none());
        assert!(version("0.1.12/evil").is_none());
        assert!(version("0.1.12-rc1").is_none());
        assert!(select(b"invalid JSON", "0.1.11").is_err());
        let mut preview: serde_json::Value = serde_json::from_slice(json).unwrap();
        preview["prerelease"] = true.into();
        assert!(
            select(&serde_json::to_vec(&preview).unwrap(), "0.1.11")
                .unwrap()
                .is_none()
        );
        preview["prerelease"] = false.into();
        preview["draft"] = true.into();
        assert!(
            select(&serde_json::to_vec(&preview).unwrap(), "0.1.11")
                .unwrap()
                .is_none()
        );
    }
}
