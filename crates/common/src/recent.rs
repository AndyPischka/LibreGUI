// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! The files opened or saved last, newest first. Each program has a list of
//! its own, beside the folder of the backups.

use std::fs;
use std::path::{Path, PathBuf};

use crate::programs::Program;

const KEEP: usize = 10;

pub struct Recent {
    store: PathBuf,
    pub files: Vec<PathBuf>,
    /// Endings of files that stay in the list without being shown.
    skip: &'static [&'static str],
}

fn ends_in(file: &Path, extensions: &[&str]) -> bool {
    let own = file
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default();
    extensions.iter().any(|e| own.eq_ignore_ascii_case(e))
}

impl Recent {
    /// The list of `program`. Writer's once held the presentations too:
    /// Impress takes them over when it has no list yet, and Writer passes
    /// them over.
    pub fn of(program: Program, backups: &Path) -> Self {
        let shared = backups.with_file_name("recent.txt");
        match program {
            Program::Writer => Self::load(shared, Program::Impress.extensions()),
            Program::Impress => {
                let store = backups.with_file_name("recent-slides.txt");
                if !store.exists() {
                    let mut files = Self::read(&shared);
                    files.retain(|file| ends_in(file, program.extensions()));
                    Self::write(&store, &files);
                }
                Self::load(store, &[])
            }
            Program::Calc => Self::load(backups.with_file_name("recent-sheets.txt"), &[]),
        }
    }

    fn load(store: PathBuf, skip: &'static [&'static str]) -> Self {
        let mut files = Self::read(&store);
        files.retain(|file| !ends_in(file, skip));
        Self { store, files, skip }
    }

    fn read(store: &Path) -> Vec<PathBuf> {
        let text = fs::read_to_string(store).unwrap_or_default();
        text.lines().map(PathBuf::from).take(KEEP).collect()
    }

    fn write(store: &Path, files: &[PathBuf]) {
        let text: String = files
            .iter()
            .filter_map(|file| file.to_str())
            .map(|file| format!("{file}\n"))
            .collect();
        if let Some(directory) = store.parent() {
            let _ = fs::create_dir_all(directory);
        }
        if let Err(e) = fs::write(store, text) {
            eprintln!("{}: {e}", store.display());
        }
    }

    /// Puts `file` first and remembers the list for the next run.
    pub fn add(&mut self, file: &Path) {
        // Other windows may have added theirs.
        let mut files = Self::read(&self.store);
        files.retain(|other| other != file);
        files.insert(0, file.to_owned());
        files.truncate(KEEP);
        Self::write(&self.store, &files);
        files.retain(|file| !ends_in(file, self.skip));
        self.files = files;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newest_first_without_doubles() {
        let directory = std::env::temp_dir().join(format!("libregui-r{}", std::process::id()));
        let store = directory.join("recent.txt");
        let mut recent = Recent::load(store.clone(), &[]);
        for name in ["a.odt", "b.odt", "a.odt"] {
            recent.add(Path::new(name));
        }
        assert_eq!(
            Recent::load(store.clone(), &[]).files,
            ["a.odt", "b.odt"].map(PathBuf::from)
        );
        for number in 0..20 {
            recent.add(Path::new(&format!("{number}.odt")));
        }
        assert_eq!(Recent::load(store, &[]).files.len(), KEEP);
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn old_recent_files_are_divided() {
        let directory = std::env::temp_dir().join(format!("libregui-rd{}", std::process::id()));
        fs::create_dir_all(&directory).unwrap();
        let backups = directory.join("backups");
        let old = directory.join("recent.txt");
        fs::write(&old, "a.odt\nb.odp\nc.docx\nd.PPTX\n").unwrap();
        let paths = |names: &[&str]| names.iter().map(PathBuf::from).collect::<Vec<_>>();

        let slides = Recent::of(Program::Impress, &backups);
        assert_eq!(slides.files, paths(&["b.odp", "d.PPTX"]));
        let mut writer = Recent::of(Program::Writer, &backups);
        assert_eq!(writer.files, paths(&["a.odt", "c.docx"]));
        writer.add(Path::new("e.odt"));
        assert_eq!(writer.files, paths(&["e.odt", "a.odt", "c.docx"]));

        // Once only: what Writer opens later stays Writer's.
        fs::write(&old, "f.odp\n").unwrap();
        let slides = Recent::of(Program::Impress, &backups);
        assert_eq!(slides.files, paths(&["b.odp", "d.PPTX"]));
        fs::remove_dir_all(directory).unwrap();
    }
}
