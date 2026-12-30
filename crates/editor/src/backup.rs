// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! Backups of unsaved documents, and finding those a crash left behind.
//!
//! Each running program holds a lock on `<session>.lock`. A backup whose lock
//! can be taken belongs to a program that no longer runs.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use protocol::DocKind;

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

/// The format of backups, which keeps everything.
pub fn extension(kind: DocKind) -> &'static str {
    match kind {
        DocKind::Text => "odt",
        DocKind::Slides => "odp",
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
    pub fn file(&self, doc: u32, kind: DocKind) -> PathBuf {
        let extension = extension(kind);
        self.directory
            .join(format!("{}-{doc}.{extension}", self.id))
    }

    /// Records where the backed up document belongs.
    pub fn remember(&self, doc: u32, kind: DocKind, original: Option<&Path>) {
        let text = original.and_then(Path::to_str).unwrap_or_default();
        let _ = fs::write(self.file(doc, kind).with_extension("path"), text);
    }

    pub fn remove(&self, doc: u32, kind: DocKind) {
        Orphan {
            file: self.file(doc, kind),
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

/// The backups in `directory` with the extension `own` that no running program
/// looks after.
pub fn orphans(directory: &Path, own: &str) -> Vec<Orphan> {
    let entries = fs::read_dir(directory).into_iter().flatten().flatten();
    let mut orphans: Vec<Orphan> = entries
        .map(|entry| entry.path())
        .filter(|file| file.extension().is_some_and(|e| e == own))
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
        let directory = std::env::temp_dir().join(format!("libregui-b{}", std::process::id()));
        let session = Session::start(&directory).unwrap();
        fs::write(session.file(1, DocKind::Text), "x").unwrap();
        session.remember(1, DocKind::Text, Some(Path::new("letter.odt")));
        assert_eq!(orphans(&directory, "odt"), []);

        let file = session.file(1, DocKind::Text);
        drop(session);
        let found = orphans(&directory, "odt");
        let original = Some(PathBuf::from("letter.odt"));
        assert_eq!(found, [Orphan { file, original }]);

        found[0].remove();
        assert_eq!(orphans(&directory, "odt"), []);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn each_program_finds_only_its_backups() {
        let directory = std::env::temp_dir().join(format!("libregui-p{}", std::process::id()));
        let session = Session::start(&directory).unwrap();
        let text = session.file(1, DocKind::Text);
        let slides = session.file(2, DocKind::Slides);
        fs::write(&text, "x").unwrap();
        fs::write(&slides, "x").unwrap();
        drop(session);

        let found = |own| {
            orphans(&directory, own)
                .into_iter()
                .map(|orphan| orphan.file)
                .collect::<Vec<_>>()
        };
        assert_eq!(found(extension(DocKind::Text)), [text]);
        assert_eq!(found(extension(DocKind::Slides)), [slides]);
        fs::remove_dir_all(directory).unwrap();
    }
}
