//! Request desktop authorization without collecting or retaining passwords in Veyra.
use std::{
    fs::{self, File},
    io::Read,
    path::Path,
    process::{Command, Stdio},
};

#[derive(Debug, PartialEq, Eq)]
pub enum InstallResult {
    Installed,
    Cancelled,
}

fn command(pkexec: &Path, package: &Path) -> Command {
    let mut command = Command::new(pkexec);
    // The Install button confirms this transaction; polkit obtains administrator authorization.
    command
        .args([
            "--disable-internal-agent",
            "/usr/bin/pacman",
            "-U",
            "--noconfirm",
            "--",
        ])
        .arg(package)
        .stdin(Stdio::null());
    command
}

pub fn install(package: &Path) -> Result<InstallResult, String> {
    if !package.is_file() {
        return Err("The downloaded package is missing. Download it again.".into());
    }
    let package = package.canonicalize().map_err(|error| error.to_string())?;
    let log_path = package
        .parent()
        .ok_or("The package has no parent folder.")?
        .join("install.log");
    let log = File::create(&log_path).map_err(|error| error.to_string())?;
    // A file keeps pacman output connected even if Veyra closes during installation.
    let status = command(Path::new("/usr/bin/pkexec"), &package)
        .stdout(log.try_clone().map_err(|error| error.to_string())?).stderr(log)
        .status().map_err(|error| format!("Could not open administrator authentication. Install polkit and start your desktop's authentication agent. {error}"))?;
    let mut output = String::new();
    let _ =
        fs::File::open(log_path).and_then(|file| file.take(16 * 1024).read_to_string(&mut output));
    result(status.code(), &output)
}

fn result(code: Option<i32>, output: &str) -> Result<InstallResult, String> {
    match code {
        Some(0) => Ok(InstallResult::Installed),
        Some(126) => Ok(InstallResult::Cancelled),
        Some(127) => Err(format!(
            "Administrator authentication failed. Make sure a graphical polkit authentication agent is running, then try again.\n{}",
            output.trim()
        )),
        _ => Err(format!(
            "The update could not be installed. {}",
            output.trim()
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn package_is_passed_literally_to_the_fixed_installer_without_a_shell() {
        let package = Path::new("/tmp/a $(touch injected); b.pkg.tar.zst");
        let command = command(Path::new("/usr/bin/pkexec"), package);
        assert_eq!(command.get_program(), "/usr/bin/pkexec");
        let args: Vec<_> = command.get_args().collect();
        assert_eq!(
            args,
            [
                "--disable-internal-agent",
                "/usr/bin/pacman",
                "-U",
                "--noconfirm",
                "--",
                package.to_str().unwrap()
            ]
        );
    }
    #[test]
    fn cancellation_and_failure_are_not_reported_as_success() {
        assert_eq!(result(Some(0), "").unwrap(), InstallResult::Installed);
        assert_eq!(result(Some(126), "").unwrap(), InstallResult::Cancelled);
        assert!(
            result(Some(127), "no agent")
                .unwrap_err()
                .contains("authentication agent")
        );
        assert!(
            result(Some(1), "database is locked")
                .unwrap_err()
                .contains("database is locked")
        );
    }
}
