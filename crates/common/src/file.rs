// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! The file of the open document: its path, the lock that keeps others from
//! changing it, as Word does, and its state on disk as we know it.
//!
//! On Windows the system enforces the lock: others can read the file but cannot
//! write, rename or delete it. Linux and macOS only know advisory locks, so the
//! lock file that LibreOffice uses (`.~lock.<name>#`) is written as well.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Tells whether a file has been written since we last saw it.
type Stamp = (SystemTime, u64);

fn stamp(path: &Path) -> Option<Stamp> {
    let metadata = fs::metadata(path).ok()?;
    Some((metadata.modified().ok()?, metadata.len()))
}

/// Whether the document may be saved to a target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveCheck {
    Ready,
    /// Somebody else wrote the file since we read or wrote it.
    ChangedOnDisk,
    ReadOnly,
    InUse,
}

#[derive(Default)]
pub struct OpenFile {
    /// `None` until the document has been saved once.
    path: Option<PathBuf>,
    /// `None` while being saved, and where somebody else has the file.
    lock: Option<FileLock>,
    read_only: bool,
    /// As we read or wrote it.
    seen: Option<Stamp>,
}

impl OpenFile {
    /// Holds the file; read-only if somebody else has it.
    pub fn acquire(path: Option<&Path>) -> Self {
        let mut file = Self {
            path: path.map(Path::to_path_buf),
            seen: path.and_then(stamp),
            ..Self::default()
        };
        file.hold();
        file
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    pub fn is_read_only(&self) -> bool {
        self.read_only
    }

    /// Takes the lock again after it was let go.
    pub fn hold(&mut self) {
        let Some(path) = &self.path else { return };
        if self.lock.is_some() || self.read_only {
            return;
        }
        match FileLock::acquire(path) {
            Ok(lock) => self.lock = Some(lock),
            // A missing file is reported when loading it.
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => {
                eprintln!("{}: {e}", path.display());
                self.read_only = true;
            }
        }
    }

    /// Lets go of the file.
    pub fn release(&mut self) {
        self.lock = None;
    }

    /// Makes sure that saving to `target` loses nothing of others. If it is
    /// ready, the file is let go of, so that the engine can replace it.
    pub fn check_save(&mut self, target: &Path) -> SaveCheck {
        let own = self.path() == Some(target);
        if own && self.read_only {
            return SaveCheck::ReadOnly;
        }
        // Gone is fine, changed is not: someone else's work would be lost.
        if own && stamp(target).is_some_and(|now| Some(now) != self.seen) {
            return SaveCheck::ChangedOnDisk;
        }
        let held = own && self.lock.is_some();
        if !held && target.exists() && FileLock::acquire(target).is_err() {
            return SaveCheck::InUse;
        }
        if own {
            self.release();
        }
        SaveCheck::Ready
    }

    /// The document now is the file at `path`, written just now.
    pub fn saved(&mut self, path: &Path) {
        self.release();
        *self = Self::acquire(Some(path));
    }

    /// The user wants the file as it is now to be replaced.
    pub fn accept_disk(&mut self) {
        self.seen = self.path.as_deref().and_then(stamp);
    }

    /// The document comes from `backup`. A file written after that holds what
    /// the backup does not: saving asks before replacing it.
    pub fn restored_from(&mut self, backup: &Path) {
        let backed_up = stamp(backup);
        if self.seen.zip(backed_up).is_some_and(|(s, b)| s.0 > b.0) {
            self.seen = None;
        }
    }
}

/// Held while the document is open; dropping it releases the file.
struct FileLock {
    /// The lock file, if the directory allowed writing one.
    marker: Option<PathBuf>,
    _file: File,
}

impl FileLock {
    /// Fails if another program has the file, or it cannot be written.
    fn acquire(path: &Path) -> io::Result<Self> {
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
            marker,
            _file: file,
        })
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
        ",{},{},,LibreGUI;",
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

    #[test]
    fn a_file_changed_by_others_is_noticed() {
        let file = document("changed.odt");
        let mut open = OpenFile::acquire(Some(&file));
        assert_eq!(open.check_save(&file), SaveCheck::Ready);
        fs::write(&file, "written by somebody else").unwrap();
        assert_eq!(open.check_save(&file), SaveCheck::ChangedOnDisk);
        open.accept_disk();
        assert_eq!(open.check_save(&file), SaveCheck::Ready);
    }

    #[test]
    fn a_file_held_by_others_is_read_only() {
        let file = document("taken.odt");
        let first = OpenFile::acquire(Some(&file));
        let mut second = OpenFile::acquire(Some(&file));
        assert!(!first.is_read_only() && second.is_read_only());
        assert_eq!(second.check_save(&file), SaveCheck::ReadOnly);
    }

    #[test]
    fn saving_elsewhere_checks_the_new_place() {
        let file = document("here.odt");
        let other = document("there.odt");
        let holder = OpenFile::acquire(Some(&other));
        let mut open = OpenFile::acquire(Some(&file));
        assert_eq!(open.check_save(&other), SaveCheck::InUse);
        drop(holder);
        assert_eq!(open.check_save(&other), SaveCheck::Ready);
        open.saved(&other);
        assert_eq!(open.path(), Some(other.as_path()));
        // The old file is free again.
        assert!(!OpenFile::acquire(Some(&file)).is_read_only());
    }

    #[test]
    fn a_file_written_after_a_backup_is_not_replaced_unasked() {
        let backup = document("backup.odt");
        std::thread::sleep(std::time::Duration::from_millis(50));
        let file = document("newer.odt");
        let mut open = OpenFile::acquire(Some(&file));
        open.restored_from(&backup);
        assert_eq!(open.check_save(&file), SaveCheck::ChangedOnDisk);
    }
}
