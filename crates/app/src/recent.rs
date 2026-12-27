// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The files opened or saved last, newest first.

use std::fs;
use std::path::{Path, PathBuf};

const KEEP: usize = 10;

pub struct Recent {
    store: PathBuf,
    pub files: Vec<PathBuf>,
}

impl Recent {
    pub fn load(store: PathBuf) -> Self {
        let text = fs::read_to_string(&store).unwrap_or_default();
        let files = text.lines().map(PathBuf::from).take(KEEP).collect();
        Self { store, files }
    }

    /// Puts `file` first and remembers the list for the next run.
    pub fn add(&mut self, file: &Path) {
        // Other windows may have added theirs.
        self.files = Self::load(self.store.clone()).files;
        self.files.retain(|other| other != file);
        self.files.insert(0, file.to_owned());
        self.files.truncate(KEEP);
        let text: String = self
            .files
            .iter()
            .filter_map(|file| file.to_str())
            .map(|file| format!("{file}\n"))
            .collect();
        if let Some(directory) = self.store.parent() {
            let _ = fs::create_dir_all(directory);
        }
        if let Err(e) = fs::write(&self.store, text) {
            eprintln!("{}: {e}", self.store.display());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newest_first_without_doubles() {
        let directory = std::env::temp_dir().join(format!("libregui-r{}", std::process::id()));
        let store = directory.join("recent.txt");
        let mut recent = Recent::load(store.clone());
        for name in ["a.odt", "b.odt", "a.odt"] {
            recent.add(Path::new(name));
        }
        assert_eq!(
            Recent::load(store.clone()).files,
            ["a.odt", "b.odt"].map(PathBuf::from)
        );
        for number in 0..20 {
            recent.add(Path::new(&format!("{number}.odt")));
        }
        assert_eq!(Recent::load(store).files.len(), KEEP);
        let _ = fs::remove_dir_all(directory);
    }
}
