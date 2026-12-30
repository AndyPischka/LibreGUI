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

pub struct Session {
    directory: PathBuf,
    id: String,
    /// The format of the backups, which tells the programs' apart.
    extension: &'static str,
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
    pub fn start(directory: &Path, extension: &'static str) -> io::Result<Self> {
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
            extension,
            _lock: lock,
        })
    }

    /// Where the backup of document `doc` goes.
    pub fn file(&self, doc: u32) -> PathBuf {
        let name = format!("{}-{doc}.{}", self.id, self.extension);
        self.directory.join(name)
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

/// The backups in `directory` with `extension` that no running program looks
/// after.
pub fn orphans(directory: &Path, extension: &str) -> Vec<Orphan> {
    let entries = fs::read_dir(directory).into_iter().flatten().flatten();
    let mut orphans: Vec<Orphan> = entries
        .map(|entry| entry.path())
        .filter(|file| file.extension().is_some_and(|e| e == extension))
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

/// When the next backup is due: after `idle` seconds without input, or
/// `at_most` seconds after the first change it lacks.
#[derive(Debug, Clone, Copy)]
pub struct Schedule {
    pub idle: f64,
    pub at_most: f64,
    first: Option<f64>,
    last: f64,
}

impl Default for Schedule {
    fn default() -> Self {
        Self {
            idle: 2.0,
            at_most: 30.0,
            first: None,
            last: 0.0,
        }
    }
}

impl Schedule {
    /// The document has changed.
    pub fn changed(&mut self, time: f64) {
        self.first.get_or_insert(time);
        self.last = time;
    }

    /// Nothing changed, but the next backup is to wait for a pause again.
    pub fn postpone(&mut self, time: f64) {
        self.last = time;
    }

    /// The seconds until a backup is due; zero or less means now.
    pub fn wait(&self, now: f64) -> f64 {
        let first = self.first.unwrap_or(now);
        (self.last + self.idle).min(first + self.at_most) - now
    }

    /// The seconds since the last change.
    pub fn quiet(&self, now: f64) -> f64 {
        now - self.last
    }

    /// A backup has been asked for.
    pub fn taken(&mut self) {
        self.first = None;
    }

    /// Another document: nothing is due.
    pub fn reset(&mut self) {
        self.first = None;
        self.last = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn directory(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("libregui-{name}{}", std::process::id()))
    }

    #[test]
    fn only_backups_of_ended_programs_are_offered() {
        let directory = directory("b");
        let session = Session::start(&directory, "odt").unwrap();
        fs::write(session.file(1), "x").unwrap();
        session.remember(1, Some(Path::new("letter.odt")));
        assert_eq!(orphans(&directory, "odt"), []);

        let file = session.file(1);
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
        let directory = directory("p");
        let extensions = ["odt", "odp", "ods"];
        let files = extensions.map(|extension| {
            let session = Session::start(&directory, extension).unwrap();
            let file = session.file(1);
            fs::write(&file, "x").unwrap();
            file
        });
        for (extension, file) in extensions.into_iter().zip(files) {
            let found: Vec<_> = orphans(&directory, extension)
                .into_iter()
                .map(|orphan| orphan.file)
                .collect();
            assert_eq!(found, [file]);
        }
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn a_backup_waits_for_a_pause_but_not_for_ever() {
        let mut schedule = Schedule::default();
        schedule.changed(10.0);
        assert_eq!(schedule.wait(10.0), 2.0);
        schedule.changed(39.0);
        assert_eq!(schedule.wait(39.0), 1.0);
        schedule.taken();
        schedule.changed(50.0);
        assert_eq!(schedule.wait(50.0), 2.0);
    }
}
