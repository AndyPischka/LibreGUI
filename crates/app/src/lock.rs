// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Keeps the open document from being changed by others, as Word does.
//!
//! On Windows the system enforces this: others can read the file but cannot
//! write, rename or delete it. Linux and macOS only know advisory locks, so the
//! lock file that LibreOffice uses (`.~lock.<name>#`) is written as well.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

/// Held while the document is open; dropping it releases the file.
pub struct FileLock {
    path: PathBuf,
    /// The lock file, if the directory allowed writing one.
    marker: Option<PathBuf>,
    _file: File,
}

impl FileLock {
    /// Fails if another program has the file, or it cannot be written.
    pub fn acquire(path: &Path) -> io::Result<Self> {
        // Unix would let a read-only file be replaced.
        if fs::metadata(path)?.permissions().readonly() {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let file = exclusive(path)?;
        let marker = marker(path);
        match fs::read_to_string(&marker) {
            // A crash left ours behind: the system lock shows nobody holds it.
            Ok(text) if text == entry() => {}
            Ok(_) => return Err(io::ErrorKind::ResourceBusy.into()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
        let marker = fs::write(&marker, entry()).is_ok().then_some(marker);
        Ok(Self {
            path: path.to_owned(),
            marker,
            _file: file,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for FileLock {
    fn drop(&mut self) {
        if let Some(marker) = &self.marker {
            let _ = fs::remove_file(marker);
        }
    }
}

#[cfg(windows)]
fn exclusive(path: &Path) -> io::Result<File> {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_SHARE_READ: u32 = 1;
    // Asking for write access too makes a second holder fail.
    File::options()
        .read(true)
        .write(true)
        .share_mode(FILE_SHARE_READ)
        .open(path)
}

#[cfg(not(windows))]
fn exclusive(path: &Path) -> io::Result<File> {
    let file = File::options().read(true).write(true).open(path)?;
    file.try_lock()?;
    Ok(file)
}

fn marker(path: &Path) -> PathBuf {
    let mut name = std::ffi::OsString::from(".~lock.");
    name.push(path.file_name().unwrap_or_default());
    name.push("#");
    path.with_file_name(name)
}

/// The content of our lock file, in LibreOffice's format: name, system user,
/// host, time and profile, the latter naming this program.
fn entry() -> String {
    let user = std::env::var(if cfg!(windows) { "USERNAME" } else { "USER" });
    // These characters separate the fields.
    let plain = |text: String| text.replace([',', ';', '\\'], "_");
    format!(
        ",{},{},,LibreGui;",
        plain(user.unwrap_or_default()),
        plain(host())
    )
}

#[cfg(windows)]
fn host() -> String {
    std::env::var("COMPUTERNAME").unwrap_or_default()
}

#[cfg(unix)]
fn host() -> String {
    let mut name = [0u8; 256];
    // SAFETY: the buffer is as long as stated.
    let result = unsafe { libc::gethostname(name.as_mut_ptr().cast(), name.len()) };
    let end = name.iter().position(|&b| b == 0).unwrap_or(name.len());
    match result {
        0 => String::from_utf8_lossy(&name[..end]).into_owned(),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn document(name: &str) -> PathBuf {
        let directory = std::env::temp_dir().join(format!("libregui-l{}", std::process::id()));
        fs::create_dir_all(&directory).unwrap();
        let file = directory.join(name);
        fs::write(&file, "content").unwrap();
        file
    }

    #[test]
    fn one_holder_at_a_time() {
        let file = document("held.odt");
        let lock = FileLock::acquire(&file).unwrap();
        assert!(FileLock::acquire(&file).is_err());
        assert_eq!(fs::read_to_string(&file).unwrap(), "content");
        assert!(marker(&file).exists());
        #[cfg(windows)]
        {
            assert!(fs::write(&file, "changed").is_err());
            assert!(fs::remove_file(&file).is_err());
        }
        drop(lock);
        assert!(!marker(&file).exists());
        fs::write(&file, "changed").unwrap();
    }

    #[test]
    fn lock_files_of_others_count_and_our_stale_ones_do_not() {
        let file = document("marked.odt");
        fs::write(marker(&file), ",someone,elsewhere,01.01.2026 12:00,x;").unwrap();
        assert!(FileLock::acquire(&file).is_err());
        assert!(marker(&file).exists(), "not ours to remove");

        fs::write(marker(&file), entry()).unwrap();
        drop(FileLock::acquire(&file).unwrap());
        assert!(!marker(&file).exists());
    }

    #[test]
    fn read_only_files_are_not_locked() {
        let file = document("readonly.odt");
        let mut permissions = fs::metadata(&file).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&file, permissions.clone()).unwrap();
        assert!(FileLock::acquire(&file).is_err());
        #[allow(clippy::permissions_set_readonly_false)]
        permissions.set_readonly(false);
        fs::set_permissions(&file, permissions).unwrap();
    }
}
