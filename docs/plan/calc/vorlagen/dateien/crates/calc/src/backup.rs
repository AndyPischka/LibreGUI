// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Backups of unsaved spreadsheets, and finding those a crash left behind. They
//! lie next to those of Writer and Impress, which look for other extensions.
//!
//! Each running program holds a lock on `<session>.lock`. A backup whose lock
//! can be taken belongs to a program that no longer runs.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub struct Session {
    directory: PathBuf,
    id: String,
    _lock: File,
}

/// A backup without a running program.
#[derive(Debug, Clone, PartialEq)]
pub struct Orphan {
    pub file: PathBuf,
    /// Where the document belongs; `None` if it was never saved.
    pub original: Option<PathBuf>,
}

impl Orphan {
    pub fn remove(&self) {
        let _ = fs::remove_file(&self.file);
        let _ = fs::remove_file(self.file.with_extension("path"));
    }
}

impl Session {
    pub fn start(directory: &Path) -> io::Result<Self> {
        let directory = std::path::absolute(directory)?;
        fs::create_dir_all(&directory)?;
        let time = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        // No '-' after the session: it separates the document number.
        let id = format!("{}_{}", std::process::id(), time.as_nanos());
        let lock = File::create(directory.join(format!("{id}.lock")))?;
        lock.try_lock()?;
        Ok(Self {
            directory,
            id,
            _lock: lock,
        })
    }

    /// Where the backup of document `doc` goes.
    pub fn file(&self, doc: u32) -> PathBuf {
        self.directory.join(format!("{}-{doc}.ods", self.id))
    }

    /// Records where the backed up document belongs.
    pub fn remember(&self, doc: u32, original: Option<&Path>) {
        let text = original.and_then(Path::to_str).unwrap_or_default();
        let _ = fs::write(self.file(doc).with_extension("path"), text);
    }

    pub fn remove(&self, doc: u32) {
        Orphan {
            file: self.file(doc),
            original: None,
        }
        .remove();
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = fs::remove_file(self.directory.join(format!("{}.lock", self.id)));
    }
}

/// The backups in `directory` that no running program looks after.
pub fn orphans(directory: &Path) -> Vec<Orphan> {
    let entries = fs::read_dir(directory).into_iter().flatten().flatten();
    let mut orphans: Vec<Orphan> = entries
        .map(|entry| entry.path())
        .filter(|file| file.extension().is_some_and(|e| e == "ods"))
        .filter(|file| {
            let name = file
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default();
            // Temporary files of a backup being written start with a dot.
            !name.starts_with('.')
                && name
                    .split_once('-')
                    .is_some_and(|(session, _)| !running(directory, session))
        })
        .map(|file| {
            let original = fs::read_to_string(file.with_extension("path"))
                .ok()
                .filter(|path| !path.is_empty())
                .map(PathBuf::from);
            Orphan { file, original }
        })
        .collect();
    orphans.sort_by(|a, b| a.file.cmp(&b.file));
    orphans
}

fn running(directory: &Path, session: &str) -> bool {
    let lock = File::options()
        .write(true)
        .open(directory.join(format!("{session}.lock")));
    lock.is_ok_and(|lock| lock.try_lock().is_err())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_backups_of_ended_programs_are_offered() {
        let directory = std::env::temp_dir().join(format!("libregui-c{}", std::process::id()));
        let session = Session::start(&directory).unwrap();
        fs::write(session.file(1), "x").unwrap();
        session.remember(1, Some(Path::new("budget.ods")));
        assert_eq!(orphans(&directory), []);

        let file = session.file(1);
        drop(session);
        let found = orphans(&directory);
        let original = Some(PathBuf::from("budget.ods"));
        assert_eq!(found, [Orphan { file, original }]);

        found[0].remove();
        assert_eq!(orphans(&directory), []);
        fs::remove_dir_all(directory).unwrap();
    }
}
