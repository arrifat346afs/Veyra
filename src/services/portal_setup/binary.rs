//! Keep the per-user picker executable current without changing portal registration.
use std::{
    fs,
    io::{self, Read},
    os::unix::fs::PermissionsExt,
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
};

pub(super) fn install(source: &Path, target: &Path) -> io::Result<()> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let parent = target
        .parent()
        .ok_or_else(|| io::Error::other("Missing installation folder"))?;
    fs::create_dir_all(parent)?;
    let temporary = parent.join(format!(
        ".veyra-install-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let mut input = fs::File::open(source)?;
    let mut output = fs::File::create_new(&temporary)?;
    let result = (|| {
        io::copy(&mut input, &mut output)?;
        output.set_permissions(fs::Permissions::from_mode(0o755))?;
        output.sync_all()?;
        // A new request may execute the replacement immediately after rename.
        drop(output);
        fs::rename(&temporary, target)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

pub(super) fn refresh(source: &Path, target: &Path) -> io::Result<()> {
    let mut input = fs::File::open(source)?;
    let mut installed = match fs::File::open(target) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return install(source, target),
        Err(error) => return Err(error),
    };
    if input.metadata()?.len() != installed.metadata()?.len() {
        return install(source, target);
    }
    let mut left = [0; 8192];
    let mut right = [0; 8192];
    loop {
        let len = input.read(&mut left)?;
        if len == 0 {
            return Ok(());
        }
        installed.read_exact(&mut right[..len])?;
        if left[..len] != right[..len] {
            return install(source, target);
        }
    }
}
