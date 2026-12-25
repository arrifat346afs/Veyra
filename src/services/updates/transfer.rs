//! Stream curl's response to staging while counting bytes successfully written.
use std::{
    fs::File,
    io::{self, Read, Seek, Write},
    path::Path,
    process::{Command, Stdio},
};

pub(super) fn fetch(
    url: &str,
    target: &Path,
    limit: u64,
    mut progress: impl FnMut(u64),
) -> Result<(), String> {
    let mut target = File::create(target).map_err(|error| error.to_string())?;
    let mut errors = tempfile::tempfile().map_err(|error| error.to_string())?;
    let stderr = errors.try_clone().map_err(|error| error.to_string())?;
    let mut child = Command::new("curl")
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
        ])
        .arg(limit.to_string())
        .args(["--output", "-", url])
        .stdout(Stdio::piped())
        .stderr(Stdio::from(stderr))
        .spawn()
        .map_err(|error| error.to_string())?;
    let mut source = child.stdout.take().expect("curl stdout is piped");
    let copied = copy_limited(&mut source, &mut target, limit, &mut progress);
    if copied.is_err() {
        let _ = child.kill();
    }
    let status = child.wait();
    copied.map_err(|error| error.to_string())?;
    if !status.map_err(|error| error.to_string())?.success() {
        errors.rewind().map_err(|error| error.to_string())?;
        let mut detail = Vec::new();
        errors.read_to_end(&mut detail).map_err(|error| error.to_string())?;
        return Err(format!("Download failed: {}", String::from_utf8_lossy(&detail)));
    }
    Ok(())
}

fn copy_limited(
    mut source: impl Read,
    mut target: impl Write,
    limit: u64,
    mut progress: impl FnMut(u64),
) -> io::Result<()> {
    let mut bytes = 0;
    let mut buffer = [0; 32 * 1024];
    loop {
        let read = match source.read(&mut buffer) {
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            result => result?,
        };
        if read == 0 {
            return Ok(());
        }
        bytes += read as u64;
        if bytes > limit {
            return Err(io::Error::other("Download exceeded the file size limit."));
        }
        target.write_all(&buffer[..read])?;
        progress(bytes);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_written_bytes_and_stops_at_size_limit() {
        let source = (&b"abc"[..]).chain(&b"def"[..]);
        let mut target = Vec::new();
        let mut progress = Vec::new();
        let result = copy_limited(source, &mut target, 3, |bytes| progress.push(bytes));
        assert_eq!(result.unwrap_err().to_string(), "Download exceeded the file size limit.");
        assert_eq!(target, b"abc");
        assert_eq!(progress, [3]);
    }
}
